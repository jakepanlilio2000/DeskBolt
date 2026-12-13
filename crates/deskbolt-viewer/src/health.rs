use crate::db::HostRow;
use base64::prelude::*;
use deskbolt_proto::{TofuPinPolicy, TofuServerCertVerifier, connect_tls, parse_fingerprint};
use serde_json::Value;
use std::{sync::Arc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

const LIMIT: usize = 1024 * 1024;
fn member(response: &Value) -> Result<&str, String> {
    let path = response
        .pointer("/Members/0/@odata.id")
        .and_then(Value::as_str)
        .ok_or("No system listed.")?;
    resource(path, "/redfish/v1/Systems/")
}
fn resource<'a>(path: &'a str, prefix: &str) -> Result<&'a str, String> {
    let id = path
        .strip_suffix('/')
        .unwrap_or(path)
        .strip_prefix(prefix)
        .ok_or("Unexpected hardware resource.")?;
    if id.len() > 128
        || id.is_empty()
        || id == "."
        || id == ".."
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.~".contains(&b))
    {
        return Err("Invalid system identifier.".into());
    }
    Ok(path)
}
fn summary(data: &Value) -> Result<String, String> {
    let metric = |key| {
        data.pointer(key)
            .and_then(Value::as_str)
            .filter(|s| s.len() < 64 && !s.chars().any(char::is_control))
            .unwrap_or("Unknown")
    };
    let status = metric("/Status/Health");
    let power = metric("/PowerState");
    if status == "Unknown" && power == "Unknown" {
        return Err("No health information available.".into());
    }
    Ok(format!(
        "Health: {status}   Power: {power}   Processor: {}   Memory: {}",
        metric("/ProcessorSummary/Status/HealthRollup"),
        metric("/MemorySummary/Status/HealthRollup")
    ))
}
fn response(raw: &[u8]) -> Result<Value, String> {
    let pos = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or("Incomplete response.")?;
    let headers = std::str::from_utf8(&raw[..pos]).map_err(|_| "Invalid response.")?;
    if !matches!(headers.split_whitespace().nth(1), Some("200")) {
        return Err("Hardware health request declined.".into());
    }
    let mut body = &raw[pos + 4..];
    let mut data = Vec::new();
    if headers.lines().any(|l| {
        l.split_once(':').is_some_and(|(k, v)| {
            k.eq_ignore_ascii_case("transfer-encoding") && v.trim().eq_ignore_ascii_case("chunked")
        })
    }) {
        loop {
            let idx = body
                .windows(2)
                .position(|w| w == b"\r\n")
                .ok_or("Missing chunk length.")?;
            let n = std::str::from_utf8(&body[..idx])
                .ok()
                .and_then(|s| usize::from_str_radix(s.split(';').next()?, 16).ok())
                .ok_or("Invalid chunk length.")?;
            body = &body[idx + 2..];
            if n == 0 {
                break;
            }
            if n > LIMIT || body.get(n..n + 2) != Some(b"\r\n") {
                return Err("Incomplete data.".into());
            }
            data.extend_from_slice(&body[..n]);
            body = &body[n + 2..];
        }
        body = &data;
    }
    serde_json::from_slice(body).map_err(|_| "Invalid hardware response.".into())
}
async fn get(row: &HostRow, path: &str) -> Result<Value, String> {
    let name = row
        .oob_host
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(&row.host);
    if !name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"-._:".contains(&b))
    {
        return Err("Invalid management address.".into());
    }
    let pin = parse_fingerprint(
        row.redfish_pin
            .as_deref()
            .ok_or("Set the hardware fingerprint first.")?,
    )
    .map_err(|_| "Invalid fingerprint.")?;
    let tcp = TcpStream::connect((name, row.oob_tls))
        .await
        .map_err(|_| "Hardware endpoint unavailable.")?;
    let (mut stream, _) = connect_tls(
        tcp,
        name,
        Arc::new(TofuServerCertVerifier::new(TofuPinPolicy::ExpectPinned(
            pin,
        ))),
    )
    .await
    .map_err(|_| "Hardware identity or TLS connection failed.")?;
    let mut auth = String::new();
    if let Some(user) = row.oob_username.as_deref() {
        let token = BASE64_STANDARD.encode(format!(
            "{user}:{}",
            row.oob_password.as_deref().unwrap_or("")
        ));
        auth = format!("Authorization: Basic {token}\r\n");
    }
    let name = if name.contains(':') {
        format!("[{name}]")
    } else {
        name.into()
    };
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: {name}:{}\r\n{auth}Accept: application/json\r\nConnection: close\r\n\r\n",
        row.oob_tls
    );
    stream
        .write_all(request.as_bytes())
        .await
        .map_err(|_| "Request failed.")?;
    let mut bytes = Vec::new();
    if let Err(e) = stream
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut bytes)
        .await
        && e.kind() != std::io::ErrorKind::UnexpectedEof
    {
        return Err("Unable to receive hardware response.".into());
    }
    if bytes.len() > LIMIT {
        return Err("Hardware response too large.".into());
    }
    response(&bytes)
}
fn chassis(data: &Value) -> Option<&str> {
    let path = data.pointer("/Links/Chassis/0/@odata.id")?.as_str()?;
    resource(path, "/redfish/v1/Chassis/")
        .ok()
        .map(|s| s.trim_end_matches('/'))
}
fn measurements(data: &Value) -> Vec<String> {
    let mut readings = Vec::new();
    for (group, key, default_unit, label) in [
        ("Temperatures", "ReadingCelsius", "°C", "Temperature"),
        ("Fans", "Reading", "RPM", "Fan"),
        ("Voltages", "ReadingVolts", "V", "Voltage"),
    ] {
        let Some(values) = data.get(group).and_then(Value::as_array) else {
            continue;
        };
        for sample in values.iter().take(128) {
            let Some(value) = sample.get(key).and_then(Value::as_f64) else {
                continue;
            };
            let name = sample
                .get("Name")
                .and_then(Value::as_str)
                .filter(|s| {
                    !s.trim().is_empty() && s.len() <= 96 && !s.chars().any(char::is_control)
                })
                .unwrap_or(label);
            let unit = if group == "Fans"
                && sample.get("ReadingUnits").and_then(Value::as_str) == Some("Percent")
            {
                "%"
            } else {
                default_unit
            };
            let health = match sample.pointer("/Status/Health").and_then(Value::as_str) {
                Some("Warning") => " (warning)",
                Some("Critical") => " (critical)",
                _ => "",
            };
            readings.push(format!("{name}   {value} {unit}{health}"));
        }
    }
    readings
}
async fn sensors(row: &HostRow, base: &str) -> Vec<String> {
    let thermal = format!("{base}/Thermal");
    let power = format!("{base}/Power");
    let bounded = |path| tokio::time::timeout(Duration::from_secs(4), get(row, path));
    let (a, b) = tokio::join!(bounded(&thermal), bounded(&power));
    [a, b]
        .into_iter()
        .flatten()
        .flatten()
        .flat_map(|v| measurements(&v))
        .collect()
}

pub(crate) struct HealthWindow {
    title: String,
    result: std::sync::mpsc::Receiver<Result<String, String>>,
    message: Option<String>,
}
impl HealthWindow {
    pub fn start(ctx: &egui::Context, runtime: &tokio::runtime::Handle, host: HostRow) -> Self {
        let (tx, result) = std::sync::mpsc::channel();
        let title = host.name.clone();
        let repaint = ctx.clone();
        runtime.spawn(async move {
            let _ = tx.send(read(&host).await);
            repaint.request_repaint();
        });
        Self {
            title,
            result,
            message: None,
        }
    }
    pub fn show(&mut self, ctx: &egui::Context) -> bool {
        let mut open = true;
        if self.message.is_none() {
            self.message = match self.result.try_recv() {
                Ok(response) => Some(response.unwrap_or_else(|e| e)),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    Some("Hardware connection closed.".into())
                }
                Err(_) => None,
            };
        }
        egui::Window::new("Hardware Health")
            .open(&mut open)
            .default_width(480.)
            .show(ctx, |ui| {
                ui.strong(&self.title);
                ui.separator();
                if let Some(result) = &self.message {
                    egui::ScrollArea::vertical()
                        .max_height(420.)
                        .show(ui, |ui| {
                            for line in result.lines() {
                                ui.label(line);
                            }
                        });
                } else {
                    ui.spinner();
                    ui.label("Reading hardware health…");
                }
            });
        open
    }
}

async fn read(row: &HostRow) -> Result<String, String> {
    let data = tokio::time::timeout(Duration::from_secs(12), async {
        let list = get(row, "/redfish/v1/Systems").await?;
        let data = get(row, member(&list)?).await?;
        Ok::<_, String>(data)
    })
    .await
    .map_err(|_| "Hardware health timed out.")??;
    let mut details = summary(&data)?;
    let readings = if let Some(base) = chassis(&data) {
        sensors(row, base).await
    } else {
        Vec::new()
    };
    if readings.is_empty() {
        details.push_str("\nSensor readings unavailable.");
    } else {
        details.push_str("\n\n");
        details.push_str(&readings.join("\n"));
    }
    Ok(details)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_chassis_links_and_reports_sensor_units() {
        let root = |link: &str| serde_json::json!({"Links":{"Chassis":[{"@odata.id":link}]}});
        assert_eq!(
            chassis(&root("/redfish/v1/Chassis/A.1/")),
            Some("/redfish/v1/Chassis/A.1")
        );
        for link in [
            "https://other/",
            "/redfish/v1/Chassis/..",
            "/redfish/v1/Chassis/a%2Fb",
            "/redfish/v1/Chassis/1//",
            "/redfish/v1/Chassis/1?x",
        ] {
            assert!(chassis(&root(link)).is_none());
        }
        let data = serde_json::json!({"Temperatures":[{"ReadingCelsius":45.5,"Name":"CPU","Status":{"Health":"Warning"}},{"ReadingCelsius":null}],"Fans":[{"Reading":3500},{"Reading":30,"ReadingUnits":"Percent"}],"Voltages":[{"ReadingVolts":12.1,"Name":"bad\nlabel"}]});
        assert_eq!(
            measurements(&data),
            [
                "CPU   45.5 °C (warning)",
                "Fan   3500 RPM",
                "Fan   30 %",
                "Voltage   12.1 V"
            ]
        );
    }
    #[test]
    fn pinned_origin_only_and_power_status() {
        let link = |path| serde_json::json!({"Members":[{"@odata.id":path}]});
        assert_eq!(
            member(&link("/redfish/v1/Systems/1")).unwrap(),
            "/redfish/v1/Systems/1"
        );
        for url in [
            "https://other/",
            "/redfish/v1/Systems/..",
            "/redfish/v1/Systems/1\r\n",
        ] {
            assert!(member(&link(url)).is_err());
        }
        let status = serde_json::json!({"Status":{"Health":"OK"},"PowerState":"On"}).to_string();
        let raw = format!(
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{status}\r\n0\r\n\r\n",
            status.len()
        );
        assert!(
            summary(&response(raw.as_bytes()).unwrap())
                .unwrap()
                .contains("Power: On")
        );
        assert!(response(b"HTTP/1.1 302 Found\r\n\r\n{}").is_err());
    }
}
