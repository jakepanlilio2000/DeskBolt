use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_LOG_BYTES: u64 = 4 * 1024 * 1024;
const ARCHIVES: u8 = 3;
static FILE_LOCK: Mutex<()> = Mutex::new(());

#[derive(serde::Serialize)]
struct Event<'a> {
    version: u8,
    timestamp_unix_ms: u64,
    peer: &'a str,
    event: &'a str,
    detail: String,
}

pub(crate) fn log_audit_event(path: Option<&Path>, peer: &str, event: &str, detail: &str) {
    let Some(path) = path else { return };
    let entry = Event {
        version: 1,
        timestamp_unix_ms: SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
            .as_millis().try_into().unwrap_or(u64::MAX),
        peer,
        event,
        detail: detail.chars().take(512).collect(),
    };
    if let Err(error) = write_event(path, &entry, MAX_LOG_BYTES) {
        tracing::warn!(%error, "Could not write a host audit event");
    }
}

fn archive(path: &Path, index: u8) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".{index}"));
    PathBuf::from(name)
}

fn rotate(path: &Path) -> io::Result<()> {
    let last = archive(path, ARCHIVES);
    match fs::remove_file(last) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    for index in (1..ARCHIVES).rev() {
        match fs::rename(archive(path, index), archive(path, index + 1)) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    fs::rename(path, archive(path, 1))
}

fn write_event(path: &Path, entry: &Event<'_>, limit: u64) -> io::Result<()> {
    let mut line = serde_json::to_vec(entry)?;
    line.push(b'\n');
    let _lock = FILE_LOCK.lock().map_err(|_| io::Error::other("Audit file lock failed."))?;
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    match File::open(path) {
        Ok(mut file) => {
            let size = file.metadata()?.len();
            let mut first_byte = [0];
            let legacy = size != 0 && file.read_exact(&mut first_byte).is_ok() && first_byte[0] != b'{';
            drop(file);
            if size != 0 && (size.saturating_add(line.len() as u64) > limit || legacy) {
                rotate(path)?;
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let mut options = OpenOptions::new();
    options.append(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)?.write_all(&line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotating_jsonl_preserves_whole_records_and_bounds_archives() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("audit.log");
        fs::write(&path, "old\tformat\n").unwrap();
        for index in 0..5 {
            write_event(&path, &Event {
                version: 1, timestamp_unix_ms: index, peer: "127.0.0.1",
                event: "connected", detail: "line\nwith\ttabs".into(),
            }, 130).unwrap();
        }
        for (index, file) in std::iter::once(path.clone())
            .chain((1..=ARCHIVES).map(|index| archive(&path, index))).enumerate()
        {
            let text = fs::read_to_string(file).unwrap();
            assert_eq!(text.lines().count(), 1);
            let event: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert_eq!(event["timestamp_unix_ms"], 4 - index);
            assert_eq!(event["detail"], "line\nwith\ttabs");
        }
        assert!(!archive(&path, ARCHIVES + 1).exists());
    }
}
