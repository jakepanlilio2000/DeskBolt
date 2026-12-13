use crate::client::Session;
use deskbolt_proto::{
    ChannelId::FileTransfer,
    FileTransferMsg as Msg, SyncEntry, TransferDir,
    hash_tree::{DEFAULT_EXCLUDE_GLOBS, HASH_PAGE_SIZE, safe_relative_path, scan_hash_page},
    partial_file::{FILE_CHUNK_BYTES, digest, resume_source},
};
use std::{collections::HashMap, path::Path};
use tokio::{fs, io::AsyncReadExt};

fn exclusions() -> Vec<String> {
    DEFAULT_EXCLUDE_GLOBS.lines().map(str::to_owned).collect()
}

async fn request(session: &mut Session, msg: Msg) -> Result<Msg, String> {
    session.send(FileTransfer, &msg).await?;
    session.recv(FileTransfer).await
}

async fn remote_tree(
    session: &mut Session,
    root: &str,
) -> Result<HashMap<String, SyncEntry>, String> {
    let mut cursor = None;
    let mut tree = HashMap::new();
    loop {
        let reply = request(
            session,
            Msg::HashTreeReq {
                root: root.into(),
                cursor,
                page_size: HASH_PAGE_SIZE,
                exclude_globs: exclusions(),
            },
        )
        .await?;
        let Msg::HashTreeResp {
            root: returned,
            entries,
            next_cursor,
            error: None,
        } = reply
        else {
            return Err("Cannot read the remote directory.".into());
        };
        if returned != root
            || entries.len() > HASH_PAGE_SIZE as usize
            || next_cursor
                .as_ref()
                .is_some_and(|next| entries.last().is_none_or(|e| &e.rel_path != next))
        {
            return Err("Invalid remote directory page.".into());
        }
        for entry in entries {
            if !safe_relative_path(&entry.rel_path)
                || tree.insert(entry.rel_path.clone(), entry).is_some()
            {
                return Err("Invalid or repeated remote entry.".into());
            }
        }
        if next_cursor.is_none() {
            return Ok(tree);
        }
        cursor = next_cursor;
    }
}

pub async fn mirror(session: &mut Session, local: &Path, remote: &str) -> Result<u64, String> {
    let root = local.canonicalize().map_err(|e| e.to_string())?;
    if !root.is_dir() {
        return Err("Select a local directory.".into());
    }
    let tree = remote_tree(session, remote).await?;
    let mut count = 0;
    let mut cursor = None;
    loop {
        let (entries, next) =
            scan_hash_page(root.clone(), cursor, HASH_PAGE_SIZE, exclusions()).await?;
        for entry in entries {
            let rel = &entry.rel_path;
            if !safe_relative_path(rel) {
                return Err("Unsupported file name.".into());
            }
            let old = tree.get(rel);
            if let Some(other) = old {
                if other.is_dir != entry.is_dir {
                    return Err("File and directory names conflict.".into());
                }
                if entry.is_dir || (entry.sha256 == other.sha256 && entry.size == other.size) {
                    continue;
                }
            }
            let path = format!("{}/{rel}", remote.trim_end_matches(['/', '\\']));
            if entry.is_dir {
                if !matches!(
                    request(session, Msg::MkdirReq { path }).await?,
                    Msg::MkdirResp {
                        ok: true,
                        error: None
                    }
                ) {
                    return Err("Cannot create a remote directory.".into());
                }
            } else {
                let source = root.join(rel);
                if !source.canonicalize().is_ok_and(|p| p.starts_with(&root)) {
                    return Err("Source path changed.".into());
                }
                count += 1;
                upload(session, count, &source, &path, &entry, old.is_some()).await?;
            }
        }
        if next.is_none() {
            return Ok(count);
        }
        cursor = next;
    }
}

async fn upload(
    session: &mut Session,
    id: u64,
    path: &Path,
    remote: &str,
    entry: &SyncEntry,
    overwrite: bool,
) -> Result<(), String> {
    let mut file = fs::File::open(path).await.map_err(|e| e.to_string())?;
    let mut restarted = false;
    let (mut offset, mut hash) = loop {
        let ack = request(
            session,
            Msg::TransferStart {
                transfer_id: id,
                direction: TransferDir::Upload,
                remote_path: remote.into(),
                total_bytes: entry.size,
                modified_unix: entry.modified_unix,
                overwrite,
                resume_offset: 0,
                prefix_sha256: None,
            },
        )
        .await?;
        let Msg::TransferStartAck {
            transfer_id,
            accepted: true,
            resume_offset,
            prefix_sha256,
            error: None,
            ..
        } = ack
        else {
            return Err("Upload declined.".into());
        };
        if transfer_id != id {
            return Err("Unexpected upload response.".into());
        }
        let offer = (resume_offset, prefix_sha256);
        let (offset, prefix, hash) = resume_source(&mut file, offer, entry.size)
            .await
            .map_err(|e| e.to_string())?;
        if (offset, prefix) == offer {
            break (offset, hash);
        }
        if restarted {
            return Err("Invalid resume response.".into());
        }
        session
            .send(
                FileTransfer,
                &Msg::FileAbort {
                    transfer_id: id,
                    reason: "Prefix mismatch".into(),
                },
            )
            .await?;
        restarted = true;
    };
    let mut seq = 0u32;
    while offset < entry.size {
        let n = (entry.size - offset).min(FILE_CHUNK_BYTES as u64) as usize;
        let mut data = vec![0; n];
        file.read_exact(&mut data)
            .await
            .map_err(|e| e.to_string())?;
        hash.update(&data);
        let chunk = Msg::FileChunk {
            transfer_id: id,
            offset,
            chunk_seq: seq,
            data,
        };
        let frame = deskbolt_proto::frame::pack_file_message(&chunk, Some(path))
            .map_err(|e| e.to_string())?;
        session.write(frame).await?;
        if session.recv::<Msg>(FileTransfer).await?
            != (Msg::FileAck {
                transfer_id: id,
                acked_seq: seq,
            })
        {
            return Err("Chunk acknowledgement mismatch.".into());
        }
        offset += n as u64;
        seq = seq.checked_add(1).ok_or("File too large.")?;
    }
    let sha256 = digest(&hash);
    if Some(sha256) != entry.sha256
        || file.metadata().await.map_err(|e| e.to_string())?.len() != entry.size
    {
        session
            .send(
                FileTransfer,
                &Msg::FileAbort {
                    transfer_id: id,
                    reason: "Source changed".into(),
                },
            )
            .await?;
        return Err("Source changed during upload.".into());
    }
    match request(
        session,
        Msg::FileComplete {
            transfer_id: id,
            total_bytes: offset,
            sha256,
        },
    )
    .await?
    {
        Msg::FileVerifyResult {
            transfer_id,
            verified: true,
            error: None,
        } if transfer_id == id => Ok(()),
        _ => Err("Upload verification failed.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn mirror_resumes_and_checks_remote_digest() {
        let local = tempfile::tempdir().unwrap();
        fs::write(local.path().join("item.txt"), b"abcdef")
            .await
            .unwrap();
        let (mut client, mut host) = crate::client::tests::pair();
        let task = tokio::spawn(async move {
            assert!(matches!(
                host.recv::<Msg>(FileTransfer).await.unwrap(),
                Msg::HashTreeReq { .. }
            ));
            host.send(
                FileTransfer,
                &Msg::HashTreeResp {
                    root: "/docs".into(),
                    entries: vec![],
                    next_cursor: None,
                    error: None,
                },
            )
            .await
            .unwrap();
            assert!(
                matches!(host.recv::<Msg>(FileTransfer).await.unwrap(),Msg::TransferStart{overwrite:false,remote_path,..} if remote_path=="/docs/item.txt")
            );
            let hash = |b: &[u8]| -> [u8; 32] {
                ring::digest::digest(&ring::digest::SHA256, b)
                    .as_ref()
                    .try_into()
                    .unwrap()
            };
            host.send(
                FileTransfer,
                &Msg::TransferStartAck {
                    transfer_id: 1,
                    accepted: true,
                    exists: false,
                    existing_size: 0,
                    existing_modified_unix: 0,
                    resume_offset: 3,
                    prefix_sha256: Some(hash(b"abc")),
                    error: None,
                },
            )
            .await
            .unwrap();
            assert_eq!(
                host.recv::<Msg>(FileTransfer).await.unwrap(),
                Msg::FileChunk {
                    transfer_id: 1,
                    offset: 3,
                    chunk_seq: 0,
                    data: b"def".to_vec()
                }
            );
            host.send(
                FileTransfer,
                &Msg::FileAck {
                    transfer_id: 1,
                    acked_seq: 0,
                },
            )
            .await
            .unwrap();
            assert_eq!(
                host.recv::<Msg>(FileTransfer).await.unwrap(),
                Msg::FileComplete {
                    transfer_id: 1,
                    total_bytes: 6,
                    sha256: hash(b"abcdef")
                }
            );
            host.send(
                FileTransfer,
                &Msg::FileVerifyResult {
                    transfer_id: 1,
                    verified: true,
                    error: None,
                },
            )
            .await
            .unwrap();
        });
        assert_eq!(mirror(&mut client, local.path(), "/docs").await.unwrap(), 1);
        task.await.unwrap();
    }
}
