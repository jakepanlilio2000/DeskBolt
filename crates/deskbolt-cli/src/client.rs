use deskbolt_proto::{
    self as proto, ChannelId, ControlMsg, SessionMode, SysAdminMsg, SystemSnapshot, TofuPinPolicy,
    TofuServerCertVerifier, quic::Stream,
};
use rusqlite::{Connection, OpenFlags};
use std::{path::Path, sync::Arc, time::Duration};
use tokio::{net::TcpStream, time::timeout};

pub struct Endpoint {
    host: String,
    port: u16,
    pin: [u8; 32],
}
impl Endpoint {
    pub fn load(path: &Path, name: &str) -> Result<Self, String> {
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|_| "Cannot open the address book. Save a connection in the viewer first.")?;
        Self::lookup(&db, name)
    }
    fn lookup(db: &Connection, name: &str) -> Result<Self, String> {
        let mut query = db
            .prepare(
                "SELECT host,port,pinned_fingerprint,protocol_type,jump_host_id FROM hosts
            WHERE name=?1 COLLATE NOCASE OR uuid=?1 COLLATE NOCASE LIMIT 2",
            )
            .map_err(|_| "Open the address book in the current viewer first.")?;
        let mut rows = query.query([name]).map_err(|e| e.to_string())?;
        let row = rows
            .next()
            .map_err(|e| e.to_string())?
            .ok_or("Unknown saved host.")?;
        if row.get::<_, i64>(3) != Ok(0) || row.get::<_, Option<i64>>(4) != Ok(None) {
            return Err(
                "Select a direct desktop connection. Jump routes require the viewer.".into(),
            );
        }
        let host: String = row.get(0).map_err(|_| "Invalid address.")?;
        let port: u16 = row.get(1).map_err(|_| "Invalid port.")?;
        let raw: String = row
            .get(2)
            .map_err(|_| "Verify the host fingerprint in the viewer first.")?;
        if !raw.is_ascii() || port == 0 || host.trim().is_empty() {
            return Err("Invalid address book entry.".into());
        }
        let pin = proto::parse_fingerprint(&raw).map_err(|_| "Invalid saved fingerprint.")?;
        if rows.next().map_err(|e| e.to_string())?.is_some() {
            return Err("Ambiguous host name. Use a unique UUID.".into());
        }
        Ok(Self { host, port, pin })
    }
}

pub struct Login {
    pub username: Option<String>,
    pub password: Vec<u8>,
    pub totp: Option<String>,
}

pub struct Session(Stream);
fn describe(e: impl std::fmt::Display) -> String {
    e.to_string()
}
impl Session {
    pub async fn connect(
        endpoint: Endpoint,
        login: Login,
        mode: SessionMode,
    ) -> Result<Self, String> {
        timeout(Duration::from_secs(45), async {
            let Endpoint { host, port, pin } = endpoint;
            let verifier = Arc::new(TofuServerCertVerifier::new(TofuPinPolicy::ExpectPinned(
                pin,
            )));
            let stream: Stream = if let Some(name) = host.strip_prefix("quic://") {
                let addr = tokio::net::lookup_host((name, port))
                    .await
                    .map_err(describe)?
                    .next()
                    .ok_or("No host address.")?;
                proto::quic::connect(addr, verifier)
                    .await
                    .map_err(describe)?
                    .0
            } else {
                let tcp = TcpStream::connect((host.as_str(), port))
                    .await
                    .map_err(describe)?;
                Box::new(
                    proto::connect_tls(tcp, &host, verifier)
                        .await
                        .map_err(describe)?
                        .0,
                )
            };
            let Login {
                username,
                password,
                totp,
            } = login;
            let mut session = Session(stream);
            let nonce = proto::random_bytes().map_err(describe)?;
            let named = username.is_some();
            let hello = match username {
                Some(username) => ControlMsg::AccountHello {
                    proto_version: proto::PROTO_VERSION,
                    client_nonce: nonce,
                    requested_mode: mode,
                    username,
                    method: proto::AccountMethod::Password,
                    video_decoders: Default::default(),
                },
                None => ControlMsg::ClientHello {
                    proto_version: proto::PROTO_VERSION,
                    client_nonce: nonce,
                    requested_mode: mode,
                    client_name: "Address book".into(),
                    video_decoders: Default::default(),
                },
            };
            session.send(ChannelId::AuthControl, &hello).await?;
            let ControlMsg::ServerChallenge {
                server_nonce,
                argon2_salt,
                argon2_m_kib,
                argon2_t,
                argon2_p,
            } = session.recv(ChannelId::AuthControl).await?
            else {
                return Err("Password sign-in unavailable or declined.".into());
            };
            if !(1024..=262144).contains(&argon2_m_kib)
                || !(1..=8).contains(&argon2_t)
                || !(1..=8).contains(&argon2_p)
            {
                return Err("Unsupported password parameters.".into());
            }
            let key = tokio::task::spawn_blocking(move || {
                proto::derive_auth_key(&password, &argon2_salt, argon2_m_kib, argon2_t, argon2_p)
            })
            .await
            .map_err(describe)?
            .map_err(describe)?;
            let client_proof = proto::compute_client_proof(&key, &nonce, &server_nonce, &pin);
            let response = if named {
                ControlMsg::AccountAuth {
                    proof: proto::AccountProof::Password(client_proof),
                    totp,
                }
            } else {
                ControlMsg::ClientAuth { client_proof }
            };
            session.send(ChannelId::AuthControl, &response).await?;
            let ControlMsg::AuthResult {
                accepted: true,
                server_proof,
                granted_mode,
                ..
            } = session.recv(ChannelId::AuthControl).await?
            else {
                return Err("Authentication declined.".into());
            };
            if granted_mode != mode
                || !proto::verify_server_proof(&key, &server_nonce, &nonce, &pin, &server_proof)
            {
                return Err("Host proof or session permissions do not match.".into());
            }
            Ok(session)
        })
        .await
        .map_err(|_| "Connection timed out.".to_string())?
    }
    pub async fn send<T: serde::Serialize>(
        &mut self,
        channel: ChannelId,
        msg: &T,
    ) -> Result<(), String> {
        let frame = proto::pack_message(channel, proto::FLAG_NONE, msg, None).map_err(describe)?;
        self.write(frame).await
    }
    pub async fn write(&mut self, frame: proto::Frame) -> Result<(), String> {
        let channel = frame.channel;
        timeout(
            Duration::from_secs(15),
            proto::write_frame_async(&mut self.0, channel, frame.flags, &frame.payload),
        )
        .await
        .map_err(describe)?
        .map_err(describe)
    }
    pub async fn recv<T: serde::de::DeserializeOwned>(
        &mut self,
        channel: ChannelId,
    ) -> Result<T, String> {
        timeout(Duration::from_secs(35), async {
            loop {
                let frame = proto::read_frame_async(&mut self.0)
                    .await
                    .map_err(describe)?
                    .ok_or("Host disconnected.")?;
                if frame.channel == channel {
                    return proto::unpack_message(&frame).map_err(describe);
                }
                if frame.channel == ChannelId::AuthControl {
                    match proto::unpack_message(&frame).map_err(describe)? {
                        ControlMsg::Ping { timestamp_ms } => {
                            self.send(ChannelId::AuthControl, &ControlMsg::Pong { timestamp_ms })
                                .await?
                        }
                        ControlMsg::Error { .. } | ControlMsg::Disconnect { .. } => {
                            return Err("Host declined the request.".into());
                        }
                        _ => {}
                    }
                }
            }
        })
        .await
        .map_err(|_| "Host response timed out.".to_owned())?
    }
    pub async fn health(&mut self) -> Result<proto::HostHealth, String> {
        self.send(ChannelId::SysAdmin, &SysAdminMsg::HealthReq)
            .await?;
        match self.recv(ChannelId::SysAdmin).await? {
            SysAdminMsg::HealthResp(stats) => Ok(stats),
            _ => Err("Health report unavailable.".into()),
        }
    }
    pub async fn snapshot(&mut self) -> Result<SystemSnapshot, String> {
        self.send(ChannelId::SysAdmin, &SysAdminMsg::SystemSnapshotReq)
            .await?;
        match self.recv(ChannelId::SysAdmin).await? {
            SysAdminMsg::SystemSnapshotResp {
                snapshot,
                error: None,
            } => Ok(snapshot),
            _ => Err("Snapshot unavailable.".into()),
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    #[tokio::test]
    async fn pinned_tls_accepts_account_proof_and_rejects_wrong_pin() {
        let identity = proto::generate_self_signed_cert(&[]).unwrap();
        let pin = identity.fingerprint;
        let config = proto::build_server_config(identity.cert_der, identity.key_der).unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let host = tokio::spawn(async move {
            let (tcp, _) = listener.accept().await.unwrap();
            assert!(proto::accept_tls(tcp, config.clone()).await.is_err());
            let (tcp, _) = listener.accept().await.unwrap();
            let mut session = Session(Box::new(proto::accept_tls(tcp, config).await.unwrap()));
            let ControlMsg::AccountHello {
                client_nonce,
                username,
                requested_mode,
                ..
            } = session.recv(ChannelId::AuthControl).await.unwrap()
            else {
                panic!()
            };
            assert_eq!(username, "operator");
            let server_nonce = [12; 32];
            let salt = [42; 16];
            let key = proto::derive_auth_key(b"fixture", &salt, 1024, 1, 1).unwrap();
            session
                .send(
                    ChannelId::AuthControl,
                    &ControlMsg::ServerChallenge {
                        server_nonce,
                        argon2_salt: salt,
                        argon2_m_kib: 1024,
                        argon2_t: 1,
                        argon2_p: 1,
                    },
                )
                .await
                .unwrap();
            let ControlMsg::AccountAuth {
                proof: proto::AccountProof::Password(proof),
                totp,
            } = session.recv(ChannelId::AuthControl).await.unwrap()
            else {
                panic!()
            };
            assert_eq!(totp.as_deref(), Some("012345"));
            assert!(proto::verify_client_proof(
                &key,
                &client_nonce,
                &server_nonce,
                &pin,
                &proof
            ));
            session
                .send(
                    ChannelId::AuthControl,
                    &ControlMsg::AuthResult {
                        accepted: true,
                        server_proof: proto::compute_server_proof(
                            &key,
                            &server_nonce,
                            &client_nonce,
                            &pin,
                        ),
                        granted_mode: requested_mode,
                        retry_after_secs: 0,
                        reason: String::new(),
                    },
                )
                .await
                .unwrap();
            assert_eq!(
                session
                    .recv::<SysAdminMsg>(ChannelId::SysAdmin)
                    .await
                    .unwrap(),
                SysAdminMsg::SystemSnapshotReq
            );
            session
                .send(
                    ChannelId::SysAdmin,
                    &SysAdminMsg::SystemSnapshotResp {
                        snapshot: fixture(),
                        error: None,
                    },
                )
                .await
                .unwrap();
        });
        let connect = |fingerprint| {
            Session::connect(
                Endpoint {
                    host: "127.0.0.1".into(),
                    port,
                    pin: fingerprint,
                },
                Login {
                    username: Some("operator".into()),
                    password: b"fixture".to_vec(),
                    totp: Some("012345".into()),
                },
                SessionMode::FullControl,
            )
        };
        assert!(connect([0; 32]).await.is_err());
        let mut session = connect(pin).await.unwrap();
        assert_eq!(session.snapshot().await.unwrap(), fixture());
        host.await.unwrap();
    }

    pub fn pair() -> (Session, Session) {
        let (a, b) = tokio::io::duplex(4096);
        (Session(Box::new(a)), Session(Box::new(b)))
    }
    pub fn fixture() -> SystemSnapshot {
        SystemSnapshot {
            hostname: "lab\"A".into(),
            os_version: "Test".into(),
            uptime_secs: 20,
            cpu_usage_pct: 12.5,
            cpu_cores: 8,
            total_mem_bytes: 512,
            used_mem_bytes: 128,
            processes: vec![],
            services: vec![],
            disks: vec![proto::DiskStat {
                name: "disk".into(),
                mount_point: "/".into(),
                fs_type: "fs".into(),
                total_bytes: 10_000_000_000,
                available_bytes: 10,
            }],
        }
    }
    #[test]
    fn lookup_requires_unique_pinned_direct_host() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE hosts(name,uuid,host,port,pinned_fingerprint,protocol_type,jump_host_id);
            INSERT INTO hosts VALUES('lab','a','localhost',4899,NULL,0,NULL);",
        )
        .unwrap();
        assert!(Endpoint::lookup(&db, "lab").is_err());
        db.execute("UPDATE hosts SET pinned_fingerprint=?1", ["ad".repeat(32)])
            .unwrap();
        assert_eq!(Endpoint::lookup(&db, "LAB").unwrap().pin, [0xad; 32]);
        db.execute_batch(
            "INSERT INTO hosts SELECT 'lab','b',host,port,pinned_fingerprint,0,1 FROM hosts;",
        )
        .unwrap();
        assert!(Endpoint::lookup(&db, "lab").is_err());
        assert!(Endpoint::lookup(&db, "b").is_err());
    }
    #[tokio::test]
    async fn snapshot_uses_authenticated_channel_and_handles_ping() {
        let (a, mut b) = tokio::io::duplex(4096);
        let mut session = Session(Box::new(a));
        let task = tokio::spawn(async move {
            let frame = proto::read_frame_async(&mut b).await.unwrap().unwrap();
            assert_eq!(frame.channel, ChannelId::SysAdmin);
            assert_eq!(
                proto::unpack_message::<SysAdminMsg>(&frame).unwrap(),
                SysAdminMsg::SystemSnapshotReq
            );
            let ping = proto::pack_message(
                ChannelId::AuthControl,
                0,
                &ControlMsg::Ping { timestamp_ms: 5 },
                None,
            )
            .unwrap();
            proto::write_frame_async(&mut b, ping.channel, 0, &ping.payload)
                .await
                .unwrap();
            let reply = proto::read_frame_async(&mut b).await.unwrap().unwrap();
            assert_eq!(
                proto::unpack_message::<ControlMsg>(&reply).unwrap(),
                ControlMsg::Pong { timestamp_ms: 5 }
            );
            let frame = proto::pack_message(
                ChannelId::SysAdmin,
                0,
                &SysAdminMsg::SystemSnapshotResp {
                    snapshot: fixture(),
                    error: None,
                },
                None,
            )
            .unwrap();
            proto::write_frame_async(&mut b, frame.channel, 0, &frame.payload)
                .await
                .unwrap();
        });
        assert_eq!(session.snapshot().await.unwrap(), fixture());
        task.await.unwrap();
    }
}
