use flate2::{Compression, write::GzEncoder};
use resvg::{tiny_skia::Pixmap, usvg};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::File,
    io::{Cursor, Read, Write},
    path::Path,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const HELP: &str = "DeskBolt Package Builder\nBuild a settings archive for manual installation.\nUsage: deskbolt-pkg-builder --logo LOGO --config FILE --port PORT --out FILE.tar.gz|FILE.zip [--package RELEASE --sha256 DIGEST]";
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
    output: &mut Vec<u8>,
    config: &str,
    logo: &[u8],
    release: Option<&Release<'_>>,
    windows: bool,
) -> Result<()> {
    let package_name = release.map_or("Install the desktop app separately.", |r| r.name);
    // The page is static and stays useful on machines without network access.
    let safe_config = config
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let review = format!(
        r#"<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src 'self' file:">
<title>DeskBolt setup</title>
<style>body{{max-width:42rem;margin:5vh auto;padding:1rem;color:#162b47;font:1rem/1.55 system-ui}}
img{{max-width:10rem;max-height:5rem}}pre{{padding:1rem;background:#eef5fc;overflow:auto}}h2{{font-size:1.15rem}}</style>
<img src="logo.png" alt="Organization logo"><h1>DeskBolt setup</h1>
<h2>1. Verify the package</h2><p>{package_name}</p>
<p>Compare the package checksum with the one published for this release. Open the verified package to install the app.</p>
<h2>2. Review the proposed settings</h2><pre>{safe_config}</pre>
<h2>3. Set up this device</h2><p>Review config.toml with the device owner. Keep existing access policies in place.
Choose a password locally and confirm each incoming connection.</p></html>"#
    );
    let mut entries = vec![
        ("config.toml",config.as_bytes()),
        ("logo.png",logo),
        ("README.txt",b"Extract all files together and open Setup.html to review the settings. Verify the installer against the published release checksums before installation.\n".as_slice()),
        ("Setup.html",review.as_bytes()),
    ];
    if let Some(r) = release {
        entries.push((r.name, r.bytes.as_slice()));
    }
    let mut checksums = String::new();
    for (name, data) in &entries {
        let digest = match release {
            Some(r) if r.name == *name => r.digest.clone(),
            _ => format!("{:x}", Sha256::digest(data)),
        };
        checksums.push_str(&format!("{digest}  {name}\n"));
    }
    entries.push(("SHA256SUMS.txt", checksums.as_bytes()));
    if windows {
        let mut zip = zip::ZipWriter::new(Cursor::new(output));
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, data) in entries {
            zip.start_file(name, opts)?;
            zip.write_all(data)?;
        }
        zip.finish()?;
    } else {
        let mut tgz = tar::Builder::new(GzEncoder::new(output, Compression::fast()));
        for (name, data) in entries {
            let mut header = tar::Header::new_ustar();
            header.set_size(data.len() as u64);
            header.set_mode(if name.ends_with(".AppImage") {
                0o755
            } else {
                0o644
            });
            header.set_cksum();
            tgz.append_data(&mut header, name, data)?;
        }
        tgz.into_inner()?.finish()?;
    }
    Ok(())
}
fn main() -> Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    if args == ["--help"] {
        println!("{HELP}");
        return Ok(());
    }
    if args.chunks(2).any(|pair| {
        !matches!(
            pair[0].as_str(),
            "--logo" | "--config" | "--port" | "--out" | "--package" | "--sha256"
        )
    }) {
        eprintln!("Unknown option. Run with --help for available options.");
        std::process::exit(2);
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
    let target = dest.to_string_lossy().to_ascii_lowercase();
    let windows = target.ends_with(".zip");
    if !windows && !target.ends_with(".tar.gz") {
        return Err("Choose an output ending in .zip or .tar.gz.".into());
    }
    package(&mut bytes, &config, &png, release.as_ref(), windows)?;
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
        package(&mut out, "port = 5000", b"png", Some(&release), true).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(out)).unwrap();
        let mut original = Vec::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_end(&mut original)
            .unwrap();
        assert_eq!(original, bytes);
        let mut page = String::new();
        archive
            .by_name("Setup.html")
            .unwrap()
            .read_to_string(&mut page)
            .unwrap();
        assert!(page.contains("port = 5000") && page.contains(name) && page.contains("logo.png"));
        let mut sums = String::new();
        archive
            .by_name("SHA256SUMS.txt")
            .unwrap()
            .read_to_string(&mut sums)
            .unwrap();
        assert_eq!(sums.lines().count(), archive.len() - 1);
        assert!(sums.contains(&format!("{digest}  {name}\n")));
        for line in sums.lines() {
            let (expected, entry) = line.split_once("  ").unwrap();
            let mut data = Vec::new();
            archive
                .by_name(entry)
                .unwrap()
                .read_to_end(&mut data)
                .unwrap();
            assert_eq!(format!("{:x}", Sha256::digest(&data)), expected);
        }
    }
    #[test]
    fn roundtrip() {
        let png = logo(include_bytes!("../../../assets/icon.svg")).unwrap();
        assert!(logo(&png).is_ok());
        let cfg = settings("port=80", 5123).unwrap();
        assert!(cfg.contains("port = 5123"));
        let mut out = Vec::new();
        package(&mut out, &cfg, &png, None, false).unwrap();
        let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(out.as_slice()));
        let files = archive
            .entries()
            .unwrap()
            .map(|e| e.unwrap().path().unwrap().into_owned())
            .collect::<Vec<_>>();
        assert_eq!(
            files,
            [
                "config.toml",
                "logo.png",
                "README.txt",
                "Setup.html",
                "SHA256SUMS.txt"
            ]
            .map(std::path::PathBuf::from)
        );
    }
}
