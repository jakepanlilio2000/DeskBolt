use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use std::{
    collections::BTreeMap,
    net::{Ipv4Addr, SocketAddr},
};
const SERVICE: &str = "_deskbolt._tcp.local.";
pub struct Advertisement(ServiceDaemon, String);
impl Drop for Advertisement {
    fn drop(&mut self) {
        let _ = self.0.unregister(&self.1);
        let _ = self.0.shutdown();
    }
}
fn record(addr: SocketAddr, pin: &[u8; 32]) -> Result<ServiceInfo, String> {
    if addr.ip().is_loopback() {
        return Err("Local-only addresses cannot be advertised.".into());
    }
    let fingerprint = crate::format_fingerprint(pin);
    let name = format!(
        "deskbolt-{}",
        fingerprint[..17].replace(':', "").to_lowercase()
    );
    let txt = [("os", std::env::consts::OS), ("sha256", &fingerprint[..])];
    let ip = if addr.ip().is_unspecified() {
        String::new()
    } else {
        addr.ip().to_string()
    };
    let info = ServiceInfo::new(
        SERVICE,
        &name,
        &format!("{name}.local."),
        ip.as_str(),
        addr.port(),
        &txt[..],
    )
    .map_err(|e| e.to_string())?;
    Ok(if ip.is_empty() {
        info.enable_addr_auto()
    } else {
        info
    })
}
pub fn advertise(addr: SocketAddr, pin: &[u8; 32]) -> Result<Advertisement, String> {
    let info = record(addr, pin)?;
    let name = info.get_fullname().to_string();
    let daemon = ServiceDaemon::new().map_err(|e| e.to_string())?;
    let handle = Advertisement(daemon, name);
    handle.0.register(info).map_err(|e| e.to_string())?;
    Ok(handle)
}
pub struct Browser {
    daemon: ServiceDaemon,
    events: mdns_sd::Receiver<ServiceEvent>,
    hosts: BTreeMap<String, (Ipv4Addr, u16, String, String)>,
}
impl Browser {
    pub fn start() -> Result<Self, String> {
        let daemon = ServiceDaemon::new().map_err(|e| e.to_string())?;
        let events = daemon.browse(SERVICE).map_err(|e| e.to_string())?;
        Ok(Self {
            daemon,
            events,
            hosts: BTreeMap::new(),
        })
    }
    pub fn hosts(&mut self) -> impl Iterator<Item = &(Ipv4Addr, u16, String, String)> {
        for event in self.events.try_iter().take(64) {
            match event {
                ServiceEvent::ServiceResolved(info) => {
                    if self.hosts.len() >= 128 {
                        continue;
                    }
                    let Some(ip) = info
                        .get_addresses_v4()
                        .into_iter()
                        .filter(|ip| ip.is_private() || ip.is_link_local())
                        .min()
                    else {
                        continue;
                    };
                    let Some(fp) = info
                        .get_property_val_str("sha256")
                        .filter(|fp| fp.is_ascii())
                        .and_then(|v| crate::parse_fingerprint(v).ok())
                    else {
                        continue;
                    };
                    let os = match info.get_property_val_str("os") {
                        Some("windows") => "Windows",
                        Some("linux") => "Linux",
                        Some("macos") => "macOS",
                        Some("android") => "Android",
                        _ => "Host",
                    };
                    self.hosts.insert(
                        info.get_fullname().to_owned(),
                        (
                            ip,
                            info.get_port(),
                            os.to_owned(),
                            crate::format_fingerprint(&fp),
                        ),
                    );
                }
                ServiceEvent::ServiceRemoved(_, name) => {
                    self.hosts.remove(&name);
                }
                _ => {}
            }
        }
        self.hosts.values()
    }
}
impl Drop for Browser {
    fn drop(&mut self) {
        let _ = self.daemon.stop_browse(SERVICE);
        let _ = self.daemon.shutdown();
    }
}
#[test]
fn discovery_record_contains_identity_and_refuses_loopback() {
    let info = record("0.0.0.0:4899".parse().unwrap(), &[10; 32]).unwrap();
    assert_eq!(info.get_type(), SERVICE);
    assert_eq!(info.get_port(), 4899);
    assert_eq!(info.get_property_val_str("os"), Some(std::env::consts::OS));
    assert_eq!(
        crate::parse_fingerprint(info.get_property_val_str("sha256").unwrap()).unwrap(),
        [10; 32]
    );
    assert!(record("127.0.0.1:4899".parse().unwrap(), &[10; 32]).is_err());
}
