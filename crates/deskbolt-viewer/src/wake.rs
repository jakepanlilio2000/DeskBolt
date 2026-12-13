use std::{net::Ipv4Addr, time::Duration};
use tokio::{
    net::TcpStream,
    time::{sleep, timeout},
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Settings {
    pub enabled: bool,
    pub broadcast: String,
    pub wait_secs: u16,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            broadcast: Ipv4Addr::BROADCAST.to_string(),
            wait_secs: 60,
        }
    }
}
impl Settings {
    pub fn validate(&self, mac: &str) -> Result<(), String> {
        if !self.enabled {
            return Ok(());
        }
        let address = self
            .broadcast
            .parse::<Ipv4Addr>()
            .map_err(|_| "Enter an IPv4 broadcast address.")?;
        if !address.is_broadcast() && !(address.is_private() && address.octets()[3] == 255) {
            return Err(
                "Choose the default broadcast or a local subnet broadcast ending in .255.".into(),
            );
        }
        if !(5..=300).contains(&self.wait_secs) {
            return Err("Choose a wait between 5 and 300 seconds.".into());
        }
        let bytes = crate::net_tools::parse_mac_address(mac)?;
        if bytes == [0; 6] || bytes[0] & 1 != 0 {
            return Err("Enter the computer's individual MAC address.".into());
        }
        Ok(())
    }
}
pub(crate) async fn connect(
    host: &str,
    port: u16,
    settings: &Settings,
    mac: &str,
) -> Result<TcpStream, String> {
    settings.validate(mac)?;
    wait_for_host(
        (host, port),
        Duration::from_secs(settings.wait_secs.into()),
        || crate::net_tools::send_wol_packet(mac, &settings.broadcast, 9),
    )
    .await
}
async fn wait_for_host(
    endpoint: (&str, u16),
    limit: Duration,
    wake: impl FnOnce() -> Result<(), String>,
) -> Result<TcpStream, String> {
    let attempt = || timeout(Duration::from_secs(2), TcpStream::connect(endpoint));
    if let Ok(Ok(stream)) = attempt().await {
        return Ok(stream);
    }
    wake()?;
    timeout(limit, async {
        loop {
            sleep(Duration::from_secs(1)).await;
            if let Ok(Ok(stream)) = attempt().await {
                return stream;
            }
        }
    })
    .await
    .map_err(|_| "The computer did not respond before the wake timeout.".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn online_skips_wake_and_offline_wakes_once() {
        let listen = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listen.local_addr().unwrap();
        let endpoint = ("127.0.0.1", addr.port());
        wait_for_host(endpoint, Duration::from_secs(2), || {
            panic!("already online")
        })
        .await
        .unwrap();
        drop(listen);
        let mut active = None;
        wait_for_host(endpoint, Duration::from_secs(3), || {
            active = Some(std::net::TcpListener::bind(addr).unwrap());
            Ok(())
        })
        .await
        .unwrap();
        drop(active);
        assert!(
            wait_for_host(endpoint, Duration::from_millis(25), || Ok(()))
                .await
                .is_err()
        );
    }
    #[test]
    fn saved_wake_options_reject_invalid_destinations() {
        let mut settings = Settings {
            enabled: true,
            ..Default::default()
        };
        assert!(settings.validate("00:11:22:33:44:55").is_ok());
        settings.broadcast = "192.168.0.255".into();
        assert!(settings.validate("00:11:22:33:44:55").is_ok());
        assert!(settings.validate("ff:ff:ff:ff:ff:ff").is_err());
        settings.broadcast = "8.8.8.8".into();
        assert!(settings.validate("00:11:22:33:44:55").is_err());
    }
}
