use flate2::{Compression, write::GzEncoder};
use resvg::{tiny_skia::Pixmap, usvg};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::File,
    io::{Read, Write},
    path::Path,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const HELP: &str = "Build a settings archive for manual installation.\nUsage: deskbolt-pkg-builder --logo LOGO --config FILE --port PORT --out FILE.tar.gz [--package RELEASE --sha256 DIGEST]";
fn settings(raw: &str, port: u16) -> Result<String> {
    if port == 0 {
        return Err("Choose a nonzero port.".into());
    }
    let mut table = raw.parse::<toml::Table>()?;
    for (name, v) in &table {
        let valid = match name.as_str() {
            "port" => v.is_integer(),
            "max_fps" => v.as_integer().is_some_and(|n| (15..=120).contains(&n)),
            "capture_cursor" | "force_view_only" | "single_controller_lock" => v.is_bool(),
            "show_tray_icon" | "confirm_connect" => v.as_bool() == Some(true),
            "start_with_os" | "confirm_default_allow" => v.as_bool() == Some(false),
            _ => false,
        };
        if !valid {
            return Err(
                "Use a settings template with only display, confirmation and port preferences."
                    .into(),
            );
        }
    }
    table.insert("port".into(), toml::Value::Integer(port.into()));
    table.insert("confirm_connect".into(), true.into());
    table.insert("confirm_default_allow".into(), false.into());
    table.insert("show_tray_icon".into(), true.into());
    Ok(toml::to_string(&table)?)
}
fn logo(data: &[u8]) -> Result<Vec<u8>> {
    if data.len() > 4 * 1024 * 1024 {
        return Err("Logo exceeds 4 MiB.".into());
    }
    let pix = if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        let size = data.get(16..24).ok_or("Invalid image.")?;
        if size
            .as_chunks::<4>()
            .0
            .iter()
            .any(|n| u32::from_be_bytes(*n) > 4096)
        {
            return Err("Image exceeds 4096 pixels.".into());
        }
        Pixmap::decode_png(data)?
    } else {
        let mut options = usvg::Options::default();
        options.image_href_resolver.resolve_string = Box::new(|_, _| None);
        let tree = usvg::Tree::from_str(std::str::from_utf8(data)?, &options)?;
        let mut pix = Pixmap::new(512, 512).ok_or("Unable to allocate image.")?;
        let size = tree.size();
        let scale = 512. / size.width().max(size.height());
        let t = usvg::Transform::from_scale(scale, scale).post_translate(
            (512. - size.width() * scale) / 2.,
            (512. - size.height() * scale) / 2.,
        );
        resvg::render(&tree, t, &mut pix.as_mut());
        pix
    };
    if !pix.pixels().iter().any(|p| p.alpha() > 0) {
        return Err("The logo is empty.".into());
    }
    Ok(pix.encode_png()?)
}

fn bounded(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err("Choose a regular file.".into());
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err("File exceeds the size limit.".into());
    }
    Ok(bytes)
}
struct Release<'a> {
    name: &'a str,
    bytes: Vec<u8>,
    digest: String,
}
fn verified<'a>(name: &'a str, bytes: Vec<u8>, expected: &str) -> Result<Release<'a>> {
    if !name.to_ascii_lowercase().starts_with("deskbolt-")
        || name.len() > 100
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        || ![
            "-setup.exe",
            ".zip",
            ".dmg",
            ".tar.gz",
            ".deb",
            ".rpm",
            ".AppImage",
            ".pkg.tar.zst",
        ]
        .iter()
        .any(|suffix| name.ends_with(suffix))
    {
        return Err("Choose a desktop release package with its original filename.".into());
    }
    let digest = format!("{:x}", Sha256::digest(&bytes));
    if bytes.is_empty() || !digest.eq_ignore_ascii_case(expected) {
        return Err("Release checksum does not match.".into());
    }
    Ok(Release {
        name,
        bytes,
        digest,
    })
}
fn package(
    out: impl Write,
    config: &str,
    logo: &[u8],
    release: Option<&Release<'_>>,
) -> Result<()> {
    let mut tgz = tar::Builder::new(GzEncoder::new(out, Compression::fast()));
    let mut append = |name: &str, data: &[u8]| -> Result<()> {
        let mut header = tar::Header::new_ustar();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        tgz.append_data(&mut header, name, data)?;
        Ok(())
    };
    append("config.toml", config.as_bytes())?;
    append("logo.png", logo)?;
    append("README.txt",b"Check the installer checksum against the published release before installing. Review the settings with the device owner before applying them. Set up authentication locally. The logo is provided for your distribution materials.\n")?;
    if let Some(release) = release {
        append(release.name, &release.bytes)?;
        append(
            "SHA256SUMS.txt",
            format!("{}  {}\n", release.digest, release.name).as_bytes(),
        )?;
    }
    tgz.into_inner()?.finish()?;
    Ok(())
}
fn main() -> Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    if args == ["--help"] {
        println!("{HELP}");
        return Ok(());
    }
    if !matches!(args.len(), 8 | 12) {
        return Err(HELP.into());
    }
    let value = |name: &str| {
        args.as_chunks::<2>()
            .0
            .iter()
            .find(|p| p[0] == name)
            .map(|p| p[1].as_str())
            .ok_or(HELP)
    };
    let config = settings(
        std::str::from_utf8(&bounded(Path::new(value("--config")?), 1024 * 1024)?)?,
        value("--port")?.parse()?,
    )?;
    let png = logo(&bounded(Path::new(value("--logo")?), 4 * 1024 * 1024)?)?;
    let dest = Path::new(value("--out")?);
    let mut bytes = Vec::new();
    let release = if args.len() == 12 {
        let path = Path::new(value("--package")?);
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or("Invalid release name.")?;
        Some(verified(
            name,
            bounded(path, 128 * 1024 * 1024)?,
            value("--sha256")?,
        )?)
    } else {
        None
    };
    package(&mut bytes, &config, &png, release.as_ref())?;
    File::create_new(dest)?.write_all(&bytes)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_review() {
        for text in [
            "confirm_default_allow=true",
            "password_hash='secret'",
            "[[users]]",
            "show_tray_icon=false",
            "start_with_os=true",
        ] {
            assert!(settings(text, 4899).is_err())
        }
        assert!(settings("", 0).is_err());
    }
    #[test]
    fn preserves_verified_package_and_rejects_invalid_inputs() {
        let bytes = b"fixture";
        let digest = format!("{:x}", Sha256::digest(bytes));
        let name = "DeskBolt-v1-windows-x64-setup.exe";
        assert!(verified(name, vec![0], &digest).is_err());
        assert!(verified("DeskBolt-../outside.zip", bytes.to_vec(), &digest).is_err());
        assert!(verified("DeskBolt-script.cmd", bytes.to_vec(), &digest).is_err());
        let release = verified(name, bytes.to_vec(), &digest).unwrap();
        let mut out = Vec::new();
        package(&mut out, "", b"png", Some(&release)).unwrap();
        let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(out.as_slice()));
        let mut entries = archive.entries().unwrap().skip(3);
        for (expected_name, data) in [
            (name, bytes.as_slice()),
            ("SHA256SUMS.txt", format!("{digest}  {name}\n").as_bytes()),
        ] {
            let mut entry = entries.next().unwrap().unwrap();
            assert_eq!(entry.path().unwrap(), Path::new(expected_name));
            let mut buffer = Vec::new();
            entry.read_to_end(&mut buffer).unwrap();
            assert_eq!(buffer, data);
        }
        assert!(entries.next().is_none());
    }
    #[test]
    fn roundtrip() {
        let png = logo(include_bytes!("../../../assets/icon.svg")).unwrap();
        assert!(logo(&png).is_ok());
        let cfg = settings("port=80", 5123).unwrap();
        assert!(cfg.contains("port = 5123"));
        let mut out = Vec::new();
        package(&mut out, &cfg, &png, None).unwrap();
        let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(out.as_slice()));
        let files = archive
            .entries()
            .unwrap()
            .map(|e| e.unwrap().path().unwrap().into_owned())
            .collect::<Vec<_>>();
        assert_eq!(
            files,
            ["config.toml", "logo.png", "README.txt"].map(std::path::PathBuf::from)
        );
    }
}
