use crate::db::HostRow;
use base64::prelude::*;
use deskbolt_proto::{TofuPinPolicy, TofuServerCertVerifier, connect_tls, parse_fingerprint};
use futures_util::{StreamExt, stream};
use serde_json::Value;
use std::{sync::Arc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

const LIMIT: usize = 1024 * 1024;
// Limit requests even when a controller returns an unexpectedly large inventory.
const MAX_SYSTEMS: usize = 8;
const MAX_SENSORS: usize = 96;

fn links<'a>(list: &'a Value, prefix: &str, limit: usize) -> Vec<&'a str> {
    let mut paths = Vec::new();
    for entry in list.as_array().into_iter().flatten() {
        if let Some(path) = entry
            .get("@odata.id")
            .and_then(Value::as_str)
            .and_then(|p| resource(p, prefix).ok())
            .map(|p| p.trim_end_matches('/'))
            && !paths.contains(&path)
        {
            paths.push(path);
            if paths.len() == limit {
                break;
            }
        }
    }
    paths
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
fn chassis(data: &Value) -> Vec<&str> {
    links(&data["Links"]["Chassis"], "/redfish/v1/Chassis/", 4)
}

fn reading(sample: &Value, key: &str, unit: &str, label: &str) -> Option<String> {
    let value = sample.get(key)?.as_f64()?;
    let name = sample
        .get("Name")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty() && s.len() <= 96 && !s.chars().any(char::is_control))
        .unwrap_or(label);
    let health = match sample.pointer("/Status/Health").and_then(Value::as_str) {
        Some("Warning") => " (warning)",
        Some("Critical") => " (critical)",
        _ => "",
    };
    Some(format!("{name}   {value} {unit}{health}"))
}

fn sensor(data: &Value) -> Option<String> {
    let kind = data.get("ReadingType")?.as_str()?;
    let unit = match (kind, data.get("ReadingUnits")?.as_str()?) {
        ("Temperature", "Cel" | "C") => "°C",
        ("Temperature", "[degF]") => "°F",
        ("Rotational" | "Fan", "RPM" | "revolutions/min" | "1/min") => "RPM",
        ("Percent" | "Rotational", "%") => "%",
        ("Voltage", "V") => "V",
        ("Power", "W") => "W",
        ("Current", "A") => "A",
        _ => return None,
    };
    reading(data, "Reading", unit, kind)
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
            let unit = if group == "Fans"
                && sample.get("ReadingUnits").and_then(Value::as_str) == Some("Percent")
            {
                "%"
            } else {
                default_unit
            };
            readings.extend(reading(sample, key, unit, label));
        }
    }
    readings
}
async fn optional(row: &HostRow, path: &str) -> Option<Value> {
    tokio::time::timeout(Duration::from_secs(3), get(row, path))
        .await
        .ok()?
        .ok()
}

async fn sensors(row: &HostRow, base: &str) -> Vec<String> {
    let mut readings = Vec::new();
    let collection = format!("{base}/Sensors");
    let thermal = format!("{base}/Thermal");
    let power = format!("{base}/Power");
    let (modern, a, b) = tokio::join!(
        optional(row, &collection),
        optional(row, &thermal),
        optional(row, &power)
    );
    for item in [a, b].into_iter().flatten() {
        readings.extend(measurements(&item));
    }
    if let Some(list) = modern {
        let paths = links(&list["Members"], &format!("{collection}/"), MAX_SENSORS);
        let mut requests = stream::iter(paths.into_iter().map(str::to_owned).collect::<Vec<_>>())
            .map(|path| async move { sensor(&optional(row, &path).await?) })
            .buffered(4);
        let deadline = tokio::time::Instant::now() + Duration::from_secs(6);
        while let Ok(Some(line)) = tokio::time::timeout_at(deadline, requests.next()).await {
            if let Some(line) = line
                && !readings.contains(&line)
            {
                readings.push(line);
            }
        }
    }
    readings
}

pub(crate) struct HealthWindow {
    title: String,
    task: tokio::task::JoinHandle<()>,
    result: std::sync::mpsc::Receiver<Result<String, String>>,
    message: Option<String>,
}
impl Drop for HealthWindow {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl HealthWindow {
    pub fn start(ctx: &egui::Context, runtime: &tokio::runtime::Handle, host: HostRow) -> Self {
        let (tx, result) = std::sync::mpsc::channel();
        let title = host.name.clone();
        let repaint = ctx.clone();
        let task = runtime.spawn(async move {
            let _ = tx.send(read(&host).await);
            repaint.request_repaint();
        });
        Self {
            title,
            task,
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
    let list = tokio::time::timeout(Duration::from_secs(6), get(row, "/redfish/v1/Systems"))
        .await
        .map_err(|_| "Hardware health timed out.")??;
    let paths = links(&list["Members"], "/redfish/v1/Systems/", MAX_SYSTEMS);
    if paths.is_empty() {
        return Err("No system listed.".into());
    }
    let mut report = vec![];
    let mut enclosures = vec![];
    let mut systems = stream::iter(paths.into_iter().map(str::to_owned).collect::<Vec<_>>())
        .map(|path| async move {
            {
                let data = optional(row, &path).await;
                (path, data)
            }
        })
        .buffered(3);
    while let Some((path, data)) = systems.next().await {
        let id = path.rsplit('/').next().unwrap_or_default();
        let Some(data) = data else {
            report.push(format!("System {id} is unavailable."));
            continue;
        };
        report.push(format!(
            "System {id}\n{}",
            summary(&data).unwrap_or_else(|e| e)
        ));
        for base in chassis(&data) {
            if enclosures.len() < 4 && !enclosures.iter().any(|s| s == base) {
                enclosures.push(base.to_owned());
            }
        }
    }
    if enclosures.is_empty() {
        report.push("Sensor readings unavailable.".into());
    }
    let mut groups = stream::iter(enclosures)
        .map(|base| async move {
            let lines = sensors(row, &base).await;
            let id = base.rsplit('/').next().unwrap_or_default();
            let details = if lines.is_empty() {
                "Sensor readings unavailable.".into()
            } else {
                lines.join("\n")
            };
            format!("Chassis {id}\n{details}")
        })
        .buffered(2);
    while let Some(group) = groups.next().await {
        report.push(group);
    }
    Ok(report.join("\n\n"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_chassis_links_and_reports_sensor_units() {
        let root = |link: &str| serde_json::json!({"Links":{"Chassis":[{"@odata.id":link}]}});
        assert_eq!(
            chassis(&root("/redfish/v1/Chassis/A.1/")),
            ["/redfish/v1/Chassis/A.1"]
        );
        for link in [
            "https://other/",
            "/redfish/v1/Chassis/..",
            "/redfish/v1/Chassis/a%2Fb",
            "/redfish/v1/Chassis/1//",
            "/redfish/v1/Chassis/1?x",
        ] {
            assert!(chassis(&root(link)).is_empty());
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
    #[tokio::test]
    async fn closing_inventory_cancels_pending_requests() {
        let (tx, closed) = tokio::sync::oneshot::channel::<()>();
        let task = tokio::spawn(async move {
            let _tx = tx;
            std::future::pending::<()>().await;
        });
        let (_, result) = std::sync::mpsc::channel();
        drop(HealthWindow {
            title: String::new(),
            task,
            result,
            message: None,
        });
        assert!(
            tokio::time::timeout(Duration::from_secs(1), closed)
                .await
                .unwrap()
                .is_err()
        );
    }
    #[test]
    fn modern_readings_and_scoped_inventory() {
        let list = serde_json::json!([
            {"@odata.id":"/redfish/v1/Chassis/1/Sensors/a"},
            {"@odata.id":"/redfish/v1/Chassis/1/Sensors/a/"},
            {"@odata.id":"/redfish/v1/Chassis/2/Sensors/b"},
            {"@odata.id":"/redfish/v1/Chassis/1/Sensors/../foo"},
            {"@odata.id":"/redfish/v1/Chassis/1/Sensors/c"},
            {"@odata.id":"/redfish/v1/Chassis/1/Sensors/d"}
        ]);
        assert_eq!(
            links(&list, "/redfish/v1/Chassis/1/Sensors/", 2),
            [
                "/redfish/v1/Chassis/1/Sensors/a",
                "/redfish/v1/Chassis/1/Sensors/c"
            ]
        );
        let mut data = serde_json::json!({"ReadingType":"Temperature","ReadingUnits":"Cel","Reading":41.5,"Name":"Inlet","Status":{"Health":"Critical"}});
        assert_eq!(sensor(&data).unwrap(), "Inlet   41.5 °C (critical)");
        data["ReadingUnits"] = "V".into();
        assert!(sensor(&data).is_none());
        data["ReadingType"] = "Voltage".into();
        assert_eq!(sensor(&data).unwrap(), "Inlet   41.5 V (critical)");
        data["Reading"] = Value::Null;
        assert!(sensor(&data).is_none());
    }
    #[test]
    fn pinned_origin_only_and_power_status() {
        let link = |path| serde_json::json!({"Members":[{"@odata.id":path}]});
        assert_eq!(
            links(
                &link("/redfish/v1/Systems/1")["Members"],
                "/redfish/v1/Systems/",
                8
            )[0],
            "/redfish/v1/Systems/1"
        );
        for url in [
            "https://other/",
            "/redfish/v1/Systems/..",
            "/redfish/v1/Systems/1\r\n",
        ] {
            assert!(links(&link(url)["Members"], "/redfish/v1/Systems/", 8).is_empty());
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
