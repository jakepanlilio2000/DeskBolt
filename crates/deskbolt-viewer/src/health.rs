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
    let id = path
        .trim_end_matches('/')
        .strip_prefix("/redfish/v1/Systems/")
        .ok_or("Invalid system link.")?;
    if id.is_empty()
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
pub async fn read(row: &HostRow) -> Result<String, String> {
    tokio::time::timeout(Duration::from_secs(12), async {
        let list = get(row, "/redfish/v1/Systems").await?;
        summary(&get(row, member(&list)?).await?)
    })
    .await
    .map_err(|_| "Hardware health timed out.")?
}
#[cfg(test)]
mod tests {
    use super::*;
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
