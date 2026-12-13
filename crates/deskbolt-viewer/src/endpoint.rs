/// Accept the connection text copied by the host as well as separate fields.
pub(crate) fn split(address: &str, port: &str) -> Result<(String, u16), &'static str> {
    let address = address.trim();
    let (scheme, host) = match address.strip_prefix("quic://") {
        Some(rest) => ("quic://", rest),
        None => ("", address),
    };
    let invalid = "Enter a hostname or IP address, optionally followed by a port.";
    let (host, port) = if let Some(v6) = host.strip_prefix('[') {
        let (ip, tail) = v6.split_once(']').ok_or(invalid)?;
        ip.parse::<std::net::Ipv6Addr>().map_err(|_| invalid)?;
        (
            ip,
            if tail.is_empty() {
                port
            } else {
                tail.strip_prefix(':').ok_or(invalid)?
            },
        )
    } else if host.parse::<std::net::Ipv6Addr>().is_ok() {
        (host, port)
    } else {
        host.split_once(':').unwrap_or((host, port))
    };
    if host.is_empty()
        || host.contains(['/', '\\', '@', '?', '#', '[', ']'])
        || host.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(invalid);
    }
    let port = port
        .trim()
        .parse::<u16>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or("Enter a valid port number (1–65535).")?;
    Ok((format!("{scheme}{host}"), port))
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn pasted_addresses_preserve_the_host_for_certificate_lookup() {
        for (s, host, port) in [
            (" 127.0.0.1:14899 ", "127.0.0.1", 14899),
            ("phone.local", "phone.local", 4899),
            ("quic://phone:5001", "quic://phone", 5001),
            ("[::1]:1234", "::1", 1234),
            ("::1", "::1", 4899),
        ] {
            assert_eq!(split(s, "4899"), Ok((host.to_owned(), port)));
        }
        for bad in [
            "",
            ":123",
            "host:",
            "host:0",
            "host:65536",
            "http://host",
            "a:b:c",
            "[bad]",
            "a@host",
        ] {
            assert!(split(bad, "4899").is_err(), "{bad}");
        }
        assert!(split("phone", "bad").is_err());
    }
}
