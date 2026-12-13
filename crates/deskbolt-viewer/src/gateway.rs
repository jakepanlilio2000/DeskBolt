//! A local, read-only view of one explicitly shared, authenticated session.
use crate::session::DecodedFrame;
use futures_util::{SinkExt, StreamExt};
use std::{
    io,
    net::SocketAddr,
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};
use tokio::{
    io::AsyncWriteExt,
    net::{TcpListener, TcpStream},
    task::{JoinHandle, JoinSet},
    time::timeout,
};
use tokio_tungstenite::{
    accept_hdr_async_with_config,
    tungstenite::{
        Message,
        handshake::server::{Request, Response},
        protocol::WebSocketConfig,
    },
};
type Video = Arc<Mutex<Option<Arc<DecodedFrame>>>>;
const PAGE: &str = include_str!("viewer.html");
pub(crate) fn address() -> Option<SocketAddr> {
    static ENDPOINT: OnceLock<Option<SocketAddr>> = OnceLock::new();
    *ENDPOINT.get_or_init(|| {
        std::env::args()
            .collect::<Vec<_>>()
            .windows(2)
            .find(|pair| pair[0] == "--web-gateway")
            .and_then(|pair| pair[1].parse::<SocketAddr>().ok())
            .filter(|a| a.ip().is_loopback() && a.port() != 0)
    })
}

pub(crate) struct Share {
    pub url: String,
    task: JoinHandle<()>,
}
impl Drop for Share {
    fn drop(&mut self) {
        self.task.abort();
    }
}
impl Share {
    pub fn start(addr: SocketAddr, rt: &tokio::runtime::Handle, video: Video) -> io::Result<Self> {
        if !addr.ip().is_loopback() {
            return Err(io::Error::other("Choose a loopback address."));
        }
        let socket = std::net::TcpListener::bind(addr)?;
        let addr = socket.local_addr()?;
        socket.set_nonblocking(true)?;
        let _guard = rt.enter();
        let listener = TcpListener::from_std(socket)?;
        let secret = deskbolt_proto::random_bytes::<32>().map_err(io::Error::other)?;
        let token = deskbolt_proto::format_fingerprint(&secret)
            .replace(':', "")
            .to_ascii_lowercase();
        let url = format!("http://{addr}/#{token}");
        let task = rt.spawn(async move {
            let mut clients = JoinSet::new();
            loop {
                tokio::select! {
                    _=clients.join_next(),if !clients.is_empty()=>{}
                    result=listener.accept()=>{
                        let Ok((tcp,peer))=result else{break};
                        if peer.ip().is_loopback()&&clients.len()<4 {
                            clients.spawn(serve(tcp,addr,token.clone(),video.clone()));
                        }
                    }
                }
            }
        });
        Ok(Self { url, task })
    }
}
fn authorized(req: &Request, addr: SocketAddr, protocol: &str) -> bool {
    let headers = req.headers();
    req.uri()
        .path_and_query()
        .is_some_and(|v| v.as_str() == "/screen")
        && headers
            .get("Host")
            .is_some_and(|h| h == addr.to_string().as_str())
        && headers
            .get("Origin")
            .is_some_and(|h| h == format!("http://{addr}").as_str())
        && headers
            .get("Sec-WebSocket-Protocol")
            .is_some_and(|h| h == protocol)
}

async fn serve(mut tcp: TcpStream, addr: SocketAddr, token: String, video: Video) {
    let protocol = format!("view-{token}");
    let handshake = async {
        let mut buf = [0; 8];
        loop {
            let n = tcp.peek(&mut buf).await.ok()?;
            if n == 0 {
                return None;
            }
            if n == buf.len() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        if &buf == b"GET / HT" {
            use tokio::io::AsyncReadExt;
            let mut request = [0; 8192];
            let mut end = 0;
            while !request[..end].windows(4).any(|v| v == b"\r\n\r\n") {
                let n = tcp.read(&mut request[end..]).await.ok()?;
                if n == 0 {
                    return None;
                }
                end += n;
            }
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src ws://{addr}; frame-ancestors 'none'\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{PAGE}",
                PAGE.len()
            );
            tcp.write_all(response.as_bytes()).await.ok()?;
            tcp.shutdown().await.ok()?;
            return None;
        }
        let cfg = WebSocketConfig::default()
            .max_message_size(Some(1024))
            .max_frame_size(Some(1024));
        #[allow(clippy::result_large_err)]
        let callback = |req: &Request, mut response: Response| {
            if !authorized(req, addr, &protocol) {
                return Err(tokio_tungstenite::tungstenite::http::Response::builder()
                    .status(403)
                    .body(None)
                    .unwrap());
            }
            response
                .headers_mut()
                .insert("Sec-WebSocket-Protocol", protocol.parse().unwrap());
            Ok(response)
        };
        accept_hdr_async_with_config(tcp, callback, Some(cfg))
            .await
            .ok()
    };
    let Ok(Some(mut socket)) = timeout(Duration::from_secs(4), handshake).await else {
        return;
    };
    let mut last = None;
    let mut tick = tokio::time::interval(Duration::from_millis(200));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            _=socket.next()=>break,
            _=tick.tick()=>{
                let Some(frame)=video.lock().unwrap().clone() else{continue};
                if last==Some(frame.seq){continue}
                last=Some(frame.seq);
                let Ok(Some(bytes))=tokio::task::spawn_blocking(move||png_frame(&frame)).await else{break};
                if !matches!(timeout(Duration::from_secs(5),socket.send(Message::Binary(bytes.into()))).await,Ok(Ok(()))){break}
            }
        }
    }
}
fn png_frame(frame: &DecodedFrame) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, frame.width, frame.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_compression(png::Compression::Fast);
    encoder
        .write_header()
        .ok()?
        .write_image_data(&frame.rgba)
        .ok()?;
    Some(bytes)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn browser_serves_embedded_page_and_authenticated_frame() {
        use tokio::io::AsyncReadExt;
        use tokio_tungstenite::{client_async, tungstenite::client::IntoClientRequest};
        timeout(Duration::from_secs(5), async {
            let video = Arc::new(Mutex::new(Some(Arc::new(DecodedFrame {
                seq: 1,
                width: 1,
                height: 1,
                rgba: vec![1, 2, 3, 255],
            }))));
            let share = Share::start(
                "127.0.0.1:0".parse().unwrap(),
                &tokio::runtime::Handle::current(),
                video,
            )
            .unwrap();
            let (host, token) = share
                .url
                .strip_prefix("http://")
                .unwrap()
                .split_once("/#")
                .unwrap();
            let mut http = TcpStream::connect(host).await.unwrap();
            http.write_all(format!("GET / HTTP/1.1\r\nHost: {host}\r\n\r\n").as_bytes())
                .await
                .unwrap();
            let mut page = String::new();
            http.read_to_string(&mut page).await.unwrap();
            assert!(page.ends_with(PAGE));
            let mut request = format!("ws://{host}/screen").into_client_request().unwrap();
            request
                .headers_mut()
                .insert("Origin", format!("http://{host}").parse().unwrap());
            request.headers_mut().insert(
                "Sec-WebSocket-Protocol",
                format!("view-{token}").parse().unwrap(),
            );
            let (mut socket, _) = client_async(request, TcpStream::connect(host).await.unwrap())
                .await
                .unwrap();
            let frame = socket.next().await.unwrap().unwrap().into_data();
            assert!(frame.starts_with(b"\x89PNG"));
        })
        .await
        .unwrap();
    }

    #[test]
    fn browser_requires_both_local_origin_and_session_token() {
        let addr = "127.0.0.1:8443".parse().unwrap();
        let req = Request::builder()
            .uri("/screen")
            .header("Host", "127.0.0.1:8443")
            .header("Origin", "http://127.0.0.1:8443")
            .header("Sec-WebSocket-Protocol", "view-secret")
            .body(())
            .unwrap();
        assert!(authorized(&req, addr, "view-secret"));
        assert!(!authorized(&req, addr, "wrong"));
        let mut other = req;
        other
            .headers_mut()
            .insert("Origin", "http://example.invalid".parse().unwrap());
        assert!(!authorized(&other, addr, "view-secret"));
        let image = png_frame(&DecodedFrame {
            seq: 1,
            width: 1,
            height: 1,
            rgba: vec![0, 0, 0, 255],
        })
        .unwrap();
        assert!(image.starts_with(b"\x89PNG"));
    }
}
