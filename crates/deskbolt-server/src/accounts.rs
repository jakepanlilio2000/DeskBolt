use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use deskbolt_proto::{ChannelId, SessionMode, StoredCredential};
use serde::{Deserialize, Serialize};
use totp_rs::{Algorithm, Secret, TOTP};

use crate::config::decode_stored_credential;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum Role { Admin, Support, ReadOnly, FileTransferOnly }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum Channel { VideoTiles, Input, FileTransfer, Terminal, Tunnel, SysAdmin, Comms, PowerControl }

impl Channel {
    fn mask(self) -> u16 {
        let wire = match self {
            Self::VideoTiles => ChannelId::VideoTiles, Self::Input => ChannelId::Input,
            Self::FileTransfer => ChannelId::FileTransfer, Self::Terminal => ChannelId::Terminal,
            Self::Tunnel => ChannelId::Tunnel, Self::SysAdmin => ChannelId::SysAdmin,
            Self::Comms => ChannelId::Comms, Self::PowerControl => ChannelId::PowerControl,
        };
        1 << wire as u8
    }
}

impl Role {
    fn channels(self) -> &'static [Channel] {
        use Channel::{Comms, FileTransfer, Input, PowerControl, SysAdmin, Terminal, Tunnel, VideoTiles};
        match self {
            Self::Admin => &[VideoTiles, Input, FileTransfer, Terminal, Tunnel, SysAdmin, Comms, PowerControl],
            Self::Support => &[VideoTiles, Input, FileTransfer, Comms],
            Self::ReadOnly => &[VideoTiles],
            Self::FileTransferOnly => &[FileTransfer],
        }
    }
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UserConfig {
    pub username: String,
    pub role: Role,
    pub password_hash: Option<String>,
    pub totp_secret: Option<String>,
    pub allowed_channels: Option<Vec<Channel>>,
    pub file_roots: Option<Vec<PathBuf>>,
}

impl std::fmt::Debug for UserConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UserConfig").field("username", &self.username).field("role", &self.role).finish_non_exhaustive()
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct UserList {
    pub users: Vec<UserConfig>,
}

pub(crate) struct Account {
    pub username: String,
    pub password: Option<StoredCredential>,
    pub keys: Vec<[u8; 32]>,
    pub access: Access,
    totp: Option<TOTP>,
    last_totp_step: Mutex<Option<u64>>,
}

#[derive(Clone)]
pub(crate) struct Access {
    mask: u16,
    pub(crate) file_roots: Option<Vec<PathBuf>>,
}

impl Access {
    pub(crate) fn allows(&self, channel: ChannelId) -> bool {
        match channel {
            ChannelId::AuthControl => true,
            ChannelId::Clipboard => self.allows(ChannelId::Input) && self.allows(ChannelId::VideoTiles),
            _ => self.mask & (1 << channel as u8) != 0,
        }
    }

    pub(crate) fn allows_mode(&self, mode: SessionMode) -> bool {
        match mode {
            SessionMode::FullControl => self.allows(ChannelId::Input) && self.allows(ChannelId::VideoTiles),
            SessionMode::ViewOnly => self.allows(ChannelId::VideoTiles),
            SessionMode::FileTransfer => self.allows(ChannelId::FileTransfer),
        }
    }

    fn from_user(user: &UserConfig) -> Result<Self, String> {
        let mask = |channels: &[Channel]| channels.iter().fold(0, |mask, item| mask | item.mask());
        let role = mask(user.role.channels());
        let custom = user.allowed_channels.as_ref().map_or(role, |list| mask(list));
        if custom & !role != 0 {
            return Err(format!("Channel overrides exceed the role for {}.", user.username));
        }
        let mut roots = match &user.file_roots {
            Some(roots) => Some(roots.clone()),
            None if user.role == Role::Admin => None,
            None => Some(Vec::new()),
        };
        if let Some(roots) = &mut roots {
            for root in roots {
                let path = crate::files::validate_remote_path(&root.to_string_lossy())?;
                let path = std::fs::canonicalize(path).map_err(|e| format!("Configured file root unavailable: {e}"))?;
                if !path.is_dir() {
                    return Err("Each configured file root must be a directory.".into());
                }
            }
        }
        Ok(Self { mask: custom, file_roots: roots })
    }
}

#[derive(Default)]
pub(crate) struct Directory(BTreeMap<String, Account>);

impl Directory {
    pub(crate) fn is_empty(&self) -> bool { self.0.is_empty() }

    pub(crate) fn get(&self, username: &str) -> Option<&Account> { self.0.get(username) }

    pub(crate) fn load(users: &[UserConfig], authorized_keys: &Path) -> Result<Self, String> {
        if users.is_empty() { return Ok(Self::default()); }
        if users.len() > 256 { return Err("Too many configured accounts.".into()); }
        let authorized = match std::fs::read_to_string(authorized_keys) {
            Ok(content) => content,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("Could not read authorized_keys: {e}")),
        };
        let mut keys = BTreeMap::<&str, Vec<[u8; 32]>>::new();
        for (index, line) in authorized.lines().enumerate() {
            let row = line.trim();
            if row.is_empty() || row.starts_with('#') { continue; }
            let mut columns = row.split_whitespace();
            let Some((user, key_type, blob)) = columns.next().zip(columns.next()).zip(columns.next())
                .map(|((user, key_type), blob)| (user, key_type, blob)) else {
                return Err(format!("Malformed authorized_keys entry on line {}.", index + 1));
            };
            let key = (key_type == "ssh-ed25519").then(|| decode_key(blob)).flatten()
                .ok_or_else(|| format!("Expected an Ed25519 public key on line {}.", index + 1))?;
            if !users.iter().any(|account| account.username == user) {
                return Err(format!("Unknown account on authorized_keys line {}.", index + 1));
            }
            keys.entry(user).or_default().push(key);
        }
        let mut accounts = BTreeMap::new();
        for user in users {
            let username = &user.username;
            if username.is_empty() || username.len() > 64 || !username.bytes().all(|b| b.is_ascii_alphanumeric()
                || matches!(b, b'.' | b'_' | b'-' | b'@'))
            {
                return Err("Each account must have a valid username.".into());
            }
            let password = user.password_hash.as_deref().map(decode_stored_credential).transpose()?;
            let keys = keys.remove(username.as_str()).unwrap_or_default();
            if password.is_none() && keys.is_empty() {
                return Err(format!("Configure a password or public key for {username}."));
            }
            let totp = user.totp_secret.as_deref().map(totp_from_secret).transpose()?;
            let account = Account {
                username: username.clone(), password, keys, access: Access::from_user(user)?,
                totp, last_totp_step: Mutex::new(None),
            };
            if accounts.insert(username.clone(), account).is_some() {
                return Err(format!("Duplicate account {username}."));
            }
        }
        Ok(Self(accounts))
    }
}

fn decode_key(blob: &str) -> Option<[u8; 32]> {
    let data = base64::engine::general_purpose::STANDARD.decode(blob).ok()?;
    let raw = data.strip_prefix(b"\x00\x00\x00\x0bssh-ed25519\x00\x00\x00\x20")?;
    raw.try_into().ok()
}

fn totp_from_secret(secret: &str) -> Result<TOTP, String> {
    let bytes = Secret::Encoded(secret.to_owned()).to_bytes()
        .map_err(|_| "The TOTP secret must be Base32.".to_owned())?;
    TOTP::new(Algorithm::SHA1, 6, 1, 30, bytes).map_err(|_| "Invalid TOTP secret.".into())
}

impl Account {
    pub(crate) fn verify_totp(&self, code: Option<&str>) -> bool {
        let Some(totp) = &self.totp else { return true };
        let Some(code) = code.filter(|code| code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit())) else {
            return false;
        };
        let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else { return false };
        accept_code(totp, code, now.as_secs(), &self.last_totp_step)
    }
}

fn accept_code(totp: &TOTP, code: &str, seconds: u64, last_step: &Mutex<Option<u64>>) -> bool {
    let current = seconds / totp.step;
    let Ok(mut previous) = last_step.lock() else { return false };
    if let Some(step) = (current.saturating_sub(1)..=current.saturating_add(1))
        .find(|&step| previous.is_none_or(|previous| step > previous)
            && totp.generate(step * totp.step) == code)
    {
        *previous = Some(step);
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totp_accepts_an_rfc_vector_once_and_rejects_stale_and_incorrect_codes() {
        let otp = totp_from_secret("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ").unwrap();
        let used = Mutex::new(None);
        assert!(!accept_code(&otp, "000000", 59, &used));
        assert!(accept_code(&otp, "287082", 59, &used));
        assert!(!accept_code(&otp, "287082", 59, &used));
        assert!(!accept_code(&otp, "287082", 180, &used));
    }

    #[test]
    fn rbac_roles_denies_escalation_and_implicit_clipboard() {
        let mut user = UserConfig {
            username: "operator".into(), role: Role::ReadOnly, password_hash: None, totp_secret: None,
            allowed_channels: None, file_roots: None,
        };
        let access = Access::from_user(&user).unwrap();
        assert!(access.allows_mode(SessionMode::ViewOnly));
        assert!(!access.allows_mode(SessionMode::FullControl));
        assert!(!access.allows(ChannelId::Clipboard));
        assert!(!access.allows(ChannelId::Terminal));
        user.allowed_channels = Some(vec![Channel::Input]);
        assert!(Access::from_user(&user).is_err());
    }
}
