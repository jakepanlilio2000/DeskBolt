//! Admission uses a relay operator key. A separate, private invitation
//! authenticates the two endpoints before they start the host TLS session.
use ring::{
    hmac,
    rand::{SecureRandom, SystemRandom},
};
use std::{collections::HashMap, io, net::SocketAddr, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt, copy_bidirectional},
    net::{TcpListener, TcpStream, UdpSocket},
    sync::{Mutex, Semaphore, oneshot},
    time::timeout,
};
const WAIT: Duration = Duration::from_secs(90);
const PREFACE: Duration = Duration::from_secs(5);
type Id = [u8; 32];
type Rooms = Arc<Mutex<HashMap<Id, (u8, oneshot::Sender<TcpStream>)>>>;
fn random() -> io::Result<Id> {
    let mut b = [0; 32];
    SystemRandom::new()
        .fill(&mut b)
        .map_err(|_| io::Error::other("Random generator unavailable"))?;
    Ok(b)
}
pub fn operator_key() -> io::Result<hmac::Key> {
    let key = std::env::var("DESKBOLT_RELAY_KEY").unwrap_or_default();
    if key.len() < 32 {
        return Err(io::Error::other(
            "Set DESKBOLT_RELAY_KEY to a random secret of at least 32 characters.",
        ));
    }
    Ok(hmac::Key::new(hmac::HMAC_SHA256, key.as_bytes()))
}

pub async fn serve(listener: TcpListener, udp: UdpSocket, key: hmac::Key) -> io::Result<()> {
    let rooms = Rooms::default();
    let permits = Arc::new(Semaphore::new(128));
    let mut packet = [0; 97];
    loop {
        tokio::select! {
            result=listener.accept()=>{
                let (stream,_)=result?;
                let Ok(permit)=permits.clone().try_acquire_owned() else {continue};
                let rooms=rooms.clone();
                let key=key.clone();
                tokio::spawn(async move {
                    let _permit=permit;
                    let _=pair(stream,rooms,key).await;
                });
            }
            Ok((96,peer))=udp.recv_from(&mut packet)=>{
                if hmac::verify(&key,&packet[..64],&packet[64..96]).is_ok() {
                    let mut reply=[0;96];
                    let addr=peer.to_string();
                    reply[..addr.len()].copy_from_slice(addr.as_bytes());
                    let tag=hmac::sign(&key,&[&packet[..32],&reply[..64]].concat());
                    reply[64..].copy_from_slice(tag.as_ref());
                    let _=udp.send_to(&reply,peer).await;
                }
            }
        }
    }
}

async fn pair(mut stream: TcpStream, rooms: Rooms, key: hmac::Key) -> io::Result<()> {
    let mut header = [0; 65];
    let nonce = random()?;
    timeout(PREFACE, async {
        stream.write_all(&nonce).await?;
        stream.read_exact(&mut header).await
    })
    .await??;
    let role = header[0];
    if role > 1
        || hmac::verify(
            &key,
            &[b"admit".as_slice(), &nonce, &header[..33]].concat(),
            &header[33..],
        )
        .is_err()
    {
        return Ok(());
    }
    let id: Id = header[1..33].try_into().unwrap();
    let (tx, rx) = oneshot::channel();
    {
        let mut map = rooms.lock().await;
        if let Some((other, _)) = map.get(&id) {
            if *other != role {
                let (_, tx) = map.remove(&id).unwrap();
                let _ = tx.send(stream);
            }
            return Ok(());
        }
        map.insert(id, (role, tx));
    }
    let mut other = match timeout(WAIT, rx).await {
        Ok(Ok(s)) => s,
        _ => {
            rooms.lock().await.retain(|_, (_, tx)| !tx.is_closed());
            return Ok(());
        }
    };
    stream.write_u8(1).await?;
    other.write_u8(1).await?;
    timeout(
        Duration::from_secs(8 * 3600),
        copy_bidirectional(&mut stream, &mut other),
    )
    .await??;
    Ok(())
}

fn invitation(code: &str) -> io::Result<hmac::Key> {
    if !(20..=128).contains(&code.len())
        || !code
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return Err(io::Error::other(
            "Use a random session code of 20 to 128 letters or digits.",
        ));
    }
    Ok(hmac::Key::new(hmac::HMAC_SHA256, code.as_bytes()))
}

async fn prove(stream: &mut TcpStream, key: &hmac::Key, role: u8) -> io::Result<()> {
    let nonce = random()?;
    stream.write_all(&nonce).await?;
    let mut peer = [0; 32];
    stream.read_exact(&mut peer).await?;
    let data = |role: u8, a: Id, b: Id| [b"deskbolt-pair-v1".as_slice(), &[role], &a, &b].concat();
    stream
        .write_all(hmac::sign(key, &data(role, nonce, peer)).as_ref())
        .await?;
    let mut proof = [0; 32];
    stream.read_exact(&mut proof).await?;
    hmac::verify(key, &data(role ^ 1, peer, nonce), &proof)
        .map_err(|_| io::Error::other("Invitation rejected"))
}

/// One invitation, one TCP connection. No relay credentials are used for direct support.
pub async fn direct_host(address: &str, code: &str) -> io::Result<TcpStream> {
    let key = invitation(code)?;
    let mut tcp = timeout(PREFACE, TcpStream::connect(address)).await??;
    timeout(PREFACE, prove(&mut tcp, &key, 1)).await??;
    Ok(tcp)
}

pub async fn direct_viewer(listener: TcpListener, code: &str) -> io::Result<TcpStream> {
    let key = invitation(code)?;
    if listener.local_addr()?.ip().is_unspecified() {
        return Err(io::Error::other("Choose one local interface."));
    }
    let (mut tcp, _) = timeout(WAIT, listener.accept()).await??;
    drop(listener);
    timeout(PREFACE, prove(&mut tcp, &key, 0)).await??;
    Ok(tcp)
}

pub async fn join(addr: &str, code: &str, host: bool, key: &hmac::Key) -> io::Result<TcpStream> {
    let private = invitation(code)?;
    let mut stream = timeout(PREFACE, TcpStream::connect(addr)).await??;
    stream.set_nodelay(true)?;
    let role = u8::from(host);
    let mut nonce = [0; 32];
    timeout(PREFACE, stream.read_exact(&mut nonce)).await??;
    let id = hmac::sign(&private, b"deskbolt-room-v1");
    let tag = hmac::sign(
        key,
        &[b"admit".as_slice(), &nonce, &[role], id.as_ref()].concat(),
    );
    stream
        .write_all(&[&[role], id.as_ref(), tag.as_ref()].concat())
        .await?;
    if timeout(WAIT, stream.read_u8()).await?? != 1 {
        return Err(io::Error::other("Pairing failed"));
    }
    timeout(PREFACE, prove(&mut stream, &private, role)).await??;
    Ok(stream)
}

pub async fn observed_address(
    udp: &UdpSocket,
    relay: SocketAddr,
    key: &hmac::Key,
) -> io::Result<SocketAddr> {
    let mut query = [0; 96];
    query[..32].copy_from_slice(&random()?);
    let tag = hmac::sign(key, &query[..64]);
    query[64..].copy_from_slice(tag.as_ref());
    udp.send_to(&query, relay).await?;
    let mut reply = [0; 97];
    let (n, source) = timeout(Duration::from_secs(2), udp.recv_from(&mut reply)).await??;
    if source != relay
        || n != 96
        || hmac::verify(key, &[&query[..32], &reply[..64]].concat(), &reply[64..96]).is_err()
    {
        return Err(io::Error::other("Unexpected response"));
    }
    String::from_utf8_lossy(&reply[..64])
        .trim_end_matches('\0')
        .parse()
        .map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn direct_support_requires_matching_codes() {
        let code = "random-test-invitation-code";
        for other in [code, "different-invitation-code"] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap().to_string();
            let (a, b) = tokio::join!(direct_viewer(listener, code), direct_host(&addr, other));
            assert_eq!(a.is_ok(), code == other);
            assert_eq!(b.is_ok(), code == other);
        }
    }

    #[tokio::test]
    async fn relay_pairs_authorized_opposite_roles_and_reports_udp() {
        let tcp = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = tcp.local_addr().unwrap();
        let udp = UdpSocket::bind(addr).await.unwrap();
        let key = invitation("operator-only-example-for-local-test").unwrap();
        let task = tokio::spawn(serve(tcp, udp, key.clone()));
        let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        assert_eq!(
            observed_address(&client, addr, &key).await.unwrap(),
            client.local_addr().unwrap()
        );
        let addr = addr.to_string();
        let code = "random-test-invitation-code";
        assert!(invitation("123456").is_err());
        assert!(
            join(&addr, code, true, &invitation(code).unwrap())
                .await
                .is_err()
        );
        let (mut a, mut b) = timeout(PREFACE, async {
            tokio::try_join!(
                join(&addr, code, true, &key),
                join(&addr, code, false, &key)
            )
        })
        .await
        .unwrap()
        .unwrap();
        a.write_all(b"hello").await.unwrap();
        b.write_all(b"reply").await.unwrap();
        let mut buf = [0; 5];
        b.read_exact(&mut buf).await.unwrap();
        assert_eq!(&buf, b"hello");
        a.read_exact(&mut buf).await.unwrap();
        assert_eq!(&buf, b"reply");
        task.abort();
    }
}
