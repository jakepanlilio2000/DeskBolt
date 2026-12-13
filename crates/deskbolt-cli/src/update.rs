use ring::{
    digest::{Context, SHA256},
    signature::{ED25519, UnparsedPublicKey},
};
use serde::Deserialize;
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    product: String,
    pub version: String,
    pub target: String,
    size: u64,
    sha256: String,
}

fn bounded(path: &Path, max: u64) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    File::open(path)
        .and_then(|file| file.take(max + 1).read_to_end(&mut data))
        .map_err(|e| e.to_string())?;
    if data.len() as u64 > max {
        return Err("Oversized verification input.".into());
    }
    Ok(data)
}

fn hex_file<const N: usize>(path: &Path) -> Result<[u8; N], String> {
    let mut buf = [0; N];
    let data = bounded(path, (N * 2 + 2) as u64)?;
    hex::decode_to_slice(data.trim_ascii(), &mut buf).map_err(|_| "Invalid hexadecimal input.")?;
    Ok(buf)
}

pub fn check([binary, manifest, sig, key]: &[PathBuf; 4]) -> Result<Manifest, String> {
    let file = File::open(binary).map_err(|e| e.to_string())?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Expected a regular file.".into());
    }
    verify(
        file,
        &bounded(manifest, 4096)?,
        &hex_file::<64>(sig)?,
        &hex_file::<32>(key)?,
    )
}

const DOMAIN: &[u8] = b"DeskBolt host update v1\0";

fn verify(
    mut binary: impl Read,
    manifest: &[u8],
    signature: &[u8],
    key: &[u8],
) -> Result<Manifest, String> {
    UnparsedPublicKey::new(&ED25519, key)
        .verify(&[DOMAIN, manifest].concat(), signature)
        .map_err(|_| "Update signature rejected.")?;
    let info: Manifest = serde_json::from_slice(manifest).map_err(|_| "Invalid manifest.")?;
    if info.product != "deskbolt-server"
        || info.size == 0
        || semver::Version::parse(&info.version).is_err()
        || info.target.is_empty()
        || !info
            .target
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    {
        return Err("Invalid host update metadata.".into());
    }
    let mut expected = [0; 32];
    hex::decode_to_slice(&info.sha256, &mut expected).map_err(|_| "Invalid update digest.")?;
    let mut ctx = Context::new(&SHA256);
    let mut buf = [0; 65536];
    let mut remaining = info.size;
    loop {
        let n = binary.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        remaining = remaining
            .checked_sub(n as u64)
            .ok_or("Unexpected binary size.")?;
        ctx.update(&buf[..n]);
    }
    if remaining != 0 || ctx.finish().as_ref() != expected {
        return Err("Update content mismatch.".into());
    }
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    #[test]
    fn ed25519_binds_host_version_target_and_binary() {
        let pair = Ed25519KeyPair::from_seed_unchecked(&[42; 32]).unwrap();
        let key = pair.public_key().as_ref();
        let binary = &b"fixture"[..];
        let manifest = serde_json::json!({
            "product":"deskbolt-server","version":"1.2.3","target":"aarch64-unknown-linux-gnu",
            "size":binary.len(),"sha256":hex::encode(ring::digest::digest(&SHA256,binary))
        })
        .to_string();
        let bytes = manifest.as_bytes();
        let signature = pair.sign(&[DOMAIN, bytes].concat());
        let sig = signature.as_ref();
        assert_eq!(verify(binary, bytes, sig, key).unwrap().version, "1.2.3");
        assert!(verify(b"tamper!".as_slice(), bytes, sig, key).is_err());
        assert!(verify(&binary[..5], bytes, sig, key).is_err());
        assert!(verify(binary, bytes, sig, &[1; 32]).is_err());
        assert!(
            verify(
                binary,
                manifest.replace("1.2.3", "1.2.4").as_bytes(),
                sig,
                key
            )
            .is_err()
        );
        let wrong = manifest.replace("deskbolt-server", "deskbolt-viewer");
        let signed = pair.sign(&[DOMAIN, wrong.as_bytes()].concat());
        assert!(verify(binary, wrong.as_bytes(), signed.as_ref(), key).is_err());
    }
}
