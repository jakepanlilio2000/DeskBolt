use crate::config::{ServerConfig, evaluate_ip_access};
use std::net::Ipv4Addr;

/// Settings for one user-approved screen sharing session.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Options {
    address: Ipv4Addr,
    port: u16,
    allowed_viewer: Option<Ipv4Addr>,
    control: bool,
    single_controller: bool,
    clipboard: bool,
    max_fps: u8,
}

pub(crate) fn apply(cfg: &mut ServerConfig, json: &str) -> Result<(), String> {
    let options: Options = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let ip = options.address;
    if !(ip == Ipv4Addr::LOCALHOST || ip.is_private())
        || options.port < 1024
        || !(15..=60).contains(&options.max_fps)
    {
        return Err("Invalid host address, port or frame rate".into());
    }
    if let Some(peer) = options.allowed_viewer {
        evaluate_ip_access(peer.into(), &cfg.ip_allowlist, &cfg.ip_blocklist)?;
        cfg.ip_allowlist = vec![format!("{peer}/32")];
    }
    cfg.bind_addr = ip.to_string();
    cfg.port = options.port;
    cfg.mdns = false;
    cfg.quic = false;
    cfg.max_fps = cfg.max_fps.min(options.max_fps);
    cfg.single_controller_lock |= options.single_controller;
    cfg.force_view_only |= !options.control || !cfg.permissions.full_control;
    cfg.permissions.full_control &= !cfg.force_view_only;
    if cfg.force_view_only || !options.clipboard {
        cfg.clipboard_max_bytes = 0;
    }
    // Screen sharing never grants unrelated administrative capabilities.
    cfg.permissions.file_transfer = false;
    cfg.permissions.terminal = false;
    cfg.permissions.tunnels = false;
    cfg.permissions.power_control &= !cfg.force_view_only;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> serde_json::Value {
        serde_json::json!({
            "address": "127.0.0.1", "port": 5299, "control": false,
            "single_controller": true, "clipboard": true, "max_fps": 30
        })
    }

    #[test]
    fn local_screen_sharing_limits_access() {
        let mut cfg = ServerConfig::for_dir(".".as_ref());
        apply(&mut cfg, &options().to_string()).unwrap();
        assert_eq!(cfg.bind_addr, "127.0.0.1");
        assert_eq!((cfg.port, cfg.max_fps), (5299, 30));
        assert!(cfg.single_controller_lock && cfg.force_view_only);
        assert_eq!(cfg.clipboard_max_bytes, 0);
        assert!(!cfg.permissions.full_control && !cfg.permissions.tunnels);
    }

    #[test]
    fn lan_session_can_only_narrow_existing_policy() {
        let mut cfg = ServerConfig::for_dir(".".as_ref());
        cfg.ip_allowlist = vec!["192.168.1.0/24".into()];
        cfg.force_view_only = true;
        cfg.max_fps = 15;
        let mut request = options();
        request["address"] = "192.168.1.2".into();
        request["control"] = true.into();
        request["allowed_viewer"] = "192.168.2.3".into();
        assert!(apply(&mut cfg, &request.to_string()).is_err());
        request["allowed_viewer"] = "192.168.1.3".into();
        apply(&mut cfg, &request.to_string()).unwrap();
        assert_eq!(cfg.ip_allowlist, ["192.168.1.3/32"]);
        assert_eq!(cfg.bind_addr, "192.168.1.2");
        assert_eq!(cfg.max_fps, 15);
        assert!(cfg.force_view_only && !cfg.permissions.full_control);
    }

    #[test]
    fn invalid_host_settings_cannot_open_a_listener() {
        for (key, value) in [
            ("address", "0.0.0.0".into()),
            ("address", "1.2.3.4".into()),
            ("max_fps", 61.into()),
            ("port", 1023.into()),
            ("port", 65536.into()),
            ("allowed_viewer", "bad".into()),
        ] {
            let mut request = options();
            request[key] = value;
            let mut cfg = ServerConfig::for_dir(".".as_ref());
            assert!(apply(&mut cfg, &request.to_string()).is_err());
        }
    }
}
