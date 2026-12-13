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
    let mut tls = config.clone();
    tls.alpn_protocols = vec![ALPN.to_vec()];
    let crypto = QuicServerConfig::try_from(tls).map_err(io::Error::other)?;
    let mut cfg = quinn::ServerConfig::with_crypto(Arc::new(crypto));
    cfg.transport_config(transport());
    Endpoint::server(cfg, addr)
}
pub async fn connect(
    addr: SocketAddr,
    verifier: Arc<TofuServerCertVerifier>,
) -> io::Result<(Stream, [u8; 32])> {
    let mut tls = build_client_config(verifier.clone())
        .map_err(io::Error::other)?
        .as_ref()
        .clone();
    tls.alpn_protocols = vec![ALPN.to_vec()];
    let crypto = QuicClientConfig::try_from(tls).map_err(io::Error::other)?;
    let mut cfg = quinn::ClientConfig::new(Arc::new(crypto));
    cfg.transport_config(transport());
    let bind = if addr.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    };
    let endpoint = Endpoint::client(bind.parse().unwrap())?;
    let conn = endpoint
        .connect_with(cfg, addr, "deskbolt.local")
        .map_err(io::Error::other)?
        .await
        .map_err(io::Error::other)?;
    let pin = verifier
        .observed_fingerprint()
        .ok_or_else(|| io::Error::other("Missing host identity"))?;
    Ok((Box::new(bridge(conn, true)), pin))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{TofuPinPolicy, build_server_config, generate_self_signed_cert};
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
