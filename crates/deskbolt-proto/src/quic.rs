//! One reliable, bidirectional stream per logical channel, opened by the viewer.
//! The adapter preserves the frame API used by the TCP session dispatcher.
use crate::{
    ChannelId, Frame, TlsServerConfig, TofuServerCertVerifier, build_client_config,
    read_frame_async, write_frame_async,
};
use quinn::{
    Connection, Endpoint,
    crypto::rustls::{QuicClientConfig, QuicServerConfig},
};
use std::{io, net::SocketAddr, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncWrite, DuplexStream, duplex},
    sync::mpsc,
    task::JoinSet,
};
pub trait SessionIo: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> SessionIo for T {}
pub type Stream = Box<dyn SessionIo>;
pub use quinn::Incoming;
const CHANNELS: u8 = ChannelId::PowerControl as u8;
const ALPN: &[u8] = b"deskbolt-6";
fn transport() -> Arc<quinn::TransportConfig> {
    let mut settings = quinn::TransportConfig::default();
    settings
        .max_concurrent_uni_streams(0u8.into())
        .max_concurrent_bidi_streams(CHANNELS.into())
        .keep_alive_interval(Some(Duration::from_secs(5)));
    Arc::new(settings)
}
pub fn listen(addr: SocketAddr, config: &TlsServerConfig) -> io::Result<Endpoint> {
    Endpoint::server(server_config(config)?, addr)
}
fn server_config(config: &TlsServerConfig) -> io::Result<quinn::ServerConfig> {
    let mut tls = config.clone();
    tls.alpn_protocols = vec![ALPN.to_vec()];
    let crypto = QuicServerConfig::try_from(tls).map_err(io::Error::other)?;
    let mut cfg = quinn::ServerConfig::with_crypto(Arc::new(crypto));
    cfg.transport_config(transport());
    Ok(cfg)
}
pub async fn connect(
    addr: SocketAddr,
    verifier: Arc<TofuServerCertVerifier>,
) -> io::Result<(Stream, [u8; 32])> {
    let bind = if addr.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    };
    let endpoint = Endpoint::client(bind.parse().unwrap())?;
    let conn = dial(&endpoint, addr, verifier.clone()).await?;
    let pin = verifier
        .observed_fingerprint()
        .ok_or_else(|| io::Error::other("Missing host identity"))?;
    Ok((Box::new(bridge(conn, true)), pin))
}
async fn dial(
    endpoint: &Endpoint,
    addr: SocketAddr,
    verifier: Arc<TofuServerCertVerifier>,
) -> io::Result<Connection> {
    let mut tls = build_client_config(verifier)
        .map_err(io::Error::other)?
        .as_ref()
        .clone();
    tls.alpn_protocols = vec![ALPN.to_vec()];
    let crypto = QuicClientConfig::try_from(tls).map_err(io::Error::other)?;
    let mut cfg = quinn::ClientConfig::new(Arc::new(crypto));
    cfg.transport_config(transport());
    endpoint
        .connect_with(cfg, addr, "deskbolt.local")
        .map_err(io::Error::other)?
        .await
        .map_err(io::Error::other)
}
pub async fn accept(incoming: Incoming) -> io::Result<Stream> {
    let conn = incoming.await.map_err(io::Error::other)?;
    Ok(Box::new(bridge(conn, false)))
}

fn bridge(conn: Connection, client: bool) -> DuplexStream {
    let (app, pipe) = duplex(128 * 1024);
    tokio::spawn(async move {
        let _ = run(conn.clone(), client, pipe).await;
        conn.close(0u8.into(), b"");
    });
    app
}
async fn run(conn: Connection, client: bool, pipe: DuplexStream) -> io::Result<()> {
    let (mut source, mut sink) = tokio::io::split(pipe);
    let (incoming, mut received) = mpsc::channel::<Frame>(8);
    let mut workers = JoinSet::new();
    let mut channels = Vec::new();
    for raw in 1..=CHANNELS {
        let channel = ChannelId::try_from(raw).map_err(io::Error::other)?;
        let (mut send, mut recv) = tokio::time::timeout(Duration::from_secs(5), async {
            if client {
                conn.open_bi().await
            } else {
                conn.accept_bi().await
            }
        })
        .await??;
        // QUIC allocates stream IDs in opening order. Make even idle streams visible.
        if client {
            send.write_all(&[raw]).await?;
        }
        let tx = incoming.clone();
        let (out, mut queue) = mpsc::channel::<Frame>(4);
        channels.push(out);
        workers.spawn(async move {
            if !client {
                let mut byte = [0];
                if recv.read_exact(&mut byte).await.is_err() || byte[0] != raw {
                    return;
                }
            }
            while let Ok(Some(frame)) = read_frame_async(&mut recv).await {
                if frame.channel != channel || tx.send(frame).await.is_err() {
                    break;
                }
            }
        });
        workers.spawn(async move {
            while let Some(frame) = queue.recv().await {
                if write_frame_async(&mut send, channel, frame.flags, &frame.payload)
                    .await
                    .is_err()
                {
                    break;
                }
            }
        });
    }
    workers.spawn(async move {
        while let Some(frame) = received.recv().await {
            if write_frame_async(&mut sink, frame.channel, frame.flags, &frame.payload)
                .await
                .is_err()
            {
                break;
            }
        }
    });
    workers.spawn(async move {
        while let Ok(Some(frame)) = read_frame_async(&mut source).await {
            if channels[frame.channel as usize - 1]
                .send(frame)
                .await
                .is_err()
            {
                break;
            }
        }
    });
    workers.join_next().await;
    Ok(())
}

pub enum Role {
    Host(Arc<TlsServerConfig>),
    Viewer(Arc<TofuServerCertVerifier>),
}

// Protect candidate exchange from tampering by the forwarding service. Bind
// confirmation to the negotiated QUIC session, including both endpoint nonces.
async fn exchange(
    tcp: &mut tokio::net::TcpStream,
    key: &ring::hmac::Key,
    role: u8,
    body: [u8; 64],
) -> io::Result<[u8; 64]> {
    use ring::hmac;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let tag = hmac::sign(key, &[b"route".as_slice(), &[role], &body].concat());
    tcp.write_all(&body).await?;
    tcp.write_all(tag.as_ref()).await?;
    let mut other = [0; 64];
    let mut signature = [0; 32];
    tcp.read_exact(&mut other).await?;
    tcp.read_exact(&mut signature).await?;
    hmac::verify(
        key,
        &[b"route".as_slice(), &[role ^ 1], &other].concat(),
        &signature,
    )
    .map_err(|_| io::Error::other("Invalid route confirmation"))?;
    Ok(other)
}

pub async fn rendezvous(
    tcp: &mut tokio::net::TcpStream,
    code: &str,
    operator: &ring::hmac::Key,
    role: Role,
) -> io::Result<Option<Stream>> {
    tokio::time::timeout(
        Duration::from_secs(10),
        try_direct(tcp, code, operator, role),
    )
    .await?
}

async fn try_direct(
    tcp: &mut tokio::net::TcpStream,
    code: &str,
    operator: &ring::hmac::Key,
    role: Role,
) -> io::Result<Option<Stream>> {
    use ring::hmac;
    let host = matches!(role, Role::Host(_));
    let side = u8::from(host);
    let relay = tcp.peer_addr()?;
    let key = hmac::Key::new(hmac::HMAC_SHA256, code.as_bytes());
    let local = SocketAddr::new(tcp.local_addr()?.ip(), 0);
    let socket = tokio::net::UdpSocket::bind(local).await.ok();
    let mut candidate = [0; 64];
    if let Some(udp) = &socket
        && let Ok(observed) = deskbolt_relay::observed_address(udp, relay, operator).await
    {
        let text = observed.to_string();
        if text.len() < 48 {
            candidate[..text.len()].copy_from_slice(text.as_bytes());
        }
    }
    let nonce = crate::random_bytes::<16>().map_err(io::Error::other)?;
    candidate[48..].copy_from_slice(&nonce);
    let peer = exchange(tcp, &key, side, candidate).await?;
    if candidate[0] == 0 || peer[0] == 0 {
        return Ok(None);
    }
    let Some(udp) = socket else { return Ok(None) };
    let remote: SocketAddr = String::from_utf8_lossy(&peer[..48])
        .trim_end_matches('\0')
        .parse()
        .map_err(io::Error::other)?;
    let context = if host {
        [&candidate[48..], &peer[48..]].concat()
    } else {
        [&peer[48..], &candidate[48..]].concat()
    };
    let attempt = async {
        if remote.port() == 0
            || remote.ip().is_multicast()
            || remote.ip().is_unspecified()
            || remote.ip().is_loopback() != local.ip().is_loopback()
        {
            return None;
        }
        let punch = hmac::sign(&key, &[b"punch".as_slice(), &context].concat());
        for _ in 0..3 {
            udp.send_to(punch.as_ref(), remote).await.ok()?;
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        let endpoint = Endpoint::new(
            Default::default(),
            None,
            udp.into_std().ok()?,
            Arc::new(quinn::TokioRuntime),
        )
        .ok()?;
        let conn = match role {
            Role::Host(config) => {
                endpoint.set_server_config(Some(server_config(&config).ok()?));
                let incoming = endpoint.accept().await?;
                if incoming.remote_address() != remote {
                    return None;
                }
                incoming.await.ok()?
            }
            Role::Viewer(verifier) => dial(&endpoint, remote, verifier).await.ok()?,
        };
        let mut binding = [0; 32];
        conn.export_keying_material(&mut binding, b"deskbolt-support-v1", &context)
            .ok()?;
        // The authenticated TCP confirmation carries only a digest.
        Some((conn, crate::sha256_fingerprint(&binding)))
    };
    let direct = tokio::time::timeout(Duration::from_secs(3), attempt)
        .await
        .ok()
        .flatten();
    let mut result = [0; 64];
    result[..32].copy_from_slice(&context);
    if let Some((_, proof)) = &direct {
        result[32..].copy_from_slice(proof);
    }
    let other = exchange(tcp, &key, side, result).await?;
    if other != result {
        return Ok(None);
    }
    Ok(direct.map(|(conn, _)| Box::new(bridge(conn, !host)) as Stream))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{TofuPinPolicy, build_server_config, generate_self_signed_cert};
    #[tokio::test]
    async fn paired_udp_path_binds_to_the_pinned_host() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let udp = tokio::net::UdpSocket::bind(addr).await.unwrap();
        let operator = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, &[7; 32]);
        let task = tokio::spawn(deskbolt_relay::serve(listener, udp, operator.clone()));
        let id = generate_self_signed_cert(&[]).unwrap();
        let cfg = build_server_config(id.cert_der, id.key_der).unwrap();
        let verifier = Arc::new(TofuServerCertVerifier::new(TofuPinPolicy::ExpectPinned(
            id.fingerprint,
        )));
        let code = "disposable-loopback-invitation";
        let addr = addr.to_string();
        let (mut a, mut b) = tokio::try_join!(
            deskbolt_relay::join(&addr, code, true, &operator),
            deskbolt_relay::join(&addr, code, false, &operator)
        )
        .unwrap();
        let (a, b) = tokio::try_join!(
            rendezvous(&mut a, code, &operator, Role::Host(cfg)),
            rendezvous(&mut b, code, &operator, Role::Viewer(verifier))
        )
        .unwrap();
        let (mut a, mut b) = (a.unwrap(), b.unwrap());
        task.abort();
        write_frame_async(&mut a, ChannelId::AuthControl, 0, b"direct")
            .await
            .unwrap();
        let frame = tokio::time::timeout(Duration::from_secs(3), read_frame_async(&mut b))
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(frame.payload, b"direct");
    }

    #[tokio::test]
    async fn blocked_udp_keeps_the_tls_relay_available() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        // Keep the datagram responder on a different port to simulate blocked UDP.
        let udp = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let operator = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, &[9; 32]);
        let task = tokio::spawn(deskbolt_relay::serve(listener, udp, operator.clone()));
        let id = generate_self_signed_cert(&[]).unwrap();
        let cfg = build_server_config(id.cert_der, id.key_der).unwrap();
        let verifier = Arc::new(TofuServerCertVerifier::new(TofuPinPolicy::ExpectPinned(
            id.fingerprint,
        )));
        let code = "another-disposable-invitation";
        tokio::time::timeout(Duration::from_secs(8), async {
            let (mut a, mut b) = tokio::try_join!(
                deskbolt_relay::join(&addr, code, true, &operator),
                deskbolt_relay::join(&addr, code, false, &operator)
            )
            .unwrap();
            let result = tokio::try_join!(
                rendezvous(&mut a, code, &operator, Role::Host(cfg.clone())),
                rendezvous(&mut b, code, &operator, Role::Viewer(verifier.clone()))
            )
            .unwrap();
            assert!(matches!(result, (None, None)));
            let (mut a, (mut b, pin)) = tokio::try_join!(
                crate::accept_tls(a, cfg),
                crate::connect_tls(b, "localhost", verifier)
            )
            .unwrap();
            assert_eq!(pin, id.fingerprint);
            write_frame_async(&mut a, ChannelId::AuthControl, 0, b"fallback")
                .await
                .unwrap();
            assert_eq!(
                read_frame_async(&mut b).await.unwrap().unwrap().payload,
                b"fallback"
            );
        })
        .await
        .unwrap();
        task.abort();
    }

    #[tokio::test]
    async fn quic_loopback_round_trip_and_pin() {
        tokio::time::timeout(Duration::from_secs(6), async {
            let id = generate_self_signed_cert(&[]).unwrap();
            let cfg = build_server_config(id.cert_der, id.key_der).unwrap();
            let server = listen("127.0.0.1:0".parse().unwrap(), &cfg).unwrap();
            let addr = server.local_addr().unwrap();
            let verifier = Arc::new(TofuServerCertVerifier::new(TofuPinPolicy::ExpectPinned(
                id.fingerprint,
            )));
            let (host, viewer) = tokio::join!(
                async { accept(server.accept().await.unwrap()).await },
                connect(addr, verifier)
            );
            let mut host = host.unwrap();
            let (mut viewer, pin) = viewer.unwrap();
            assert_eq!(pin, id.fingerprint);
            for raw in 1..=CHANNELS {
                let channel = ChannelId::try_from(raw).unwrap();
                write_frame_async(&mut viewer, channel, 0, &[raw; 64])
                    .await
                    .unwrap();
                let packet = read_frame_async(&mut host).await.unwrap().unwrap();
                assert_eq!(packet.channel, channel);
                write_frame_async(&mut host, channel, 0, &packet.payload)
                    .await
                    .unwrap();
                assert_eq!(read_frame_async(&mut viewer).await.unwrap(), Some(packet));
            }
        })
        .await
        .unwrap();
    }
}
