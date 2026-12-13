use tokio::net::{TcpListener, UdpSocket};

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let addr = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "127.0.0.1:4900".to_owned());
    if matches!(addr.as_str(), "--help" | "-h") {
        println!(
            "DeskBolt Relay [address:port] (default 127.0.0.1:4900). Set DESKBOLT_RELAY_KEY on all participants."
        );
        return Ok(());
    }
    let key = deskbolt_relay::operator_key()?;
    let listener = TcpListener::bind(&addr).await?;
    let udp = UdpSocket::bind(listener.local_addr()?).await?;
    println!("Listening on {} (TCP and UDP)", listener.local_addr()?);
    deskbolt_relay::serve(listener, udp, key).await
}
