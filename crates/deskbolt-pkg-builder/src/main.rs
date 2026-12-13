use flate2::{Compression, write::GzEncoder};
use resvg::{tiny_skia::Pixmap, usvg};
use std::{
    env,
    fs::{self, File},
    io::Write,
    path::Path,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const HELP: &str = "Build a settings archive for manual installation.\nUsage: deskbolt-pkg-builder --logo LOGO --config FILE --port PORT --out FILE.tar.gz";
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
fn package(out: impl Write, config: &str, logo: &[u8]) -> Result<()> {
    let mut tgz = tar::Builder::new(GzEncoder::new(out, Compression::default()));
    for (name,data) in [("config.toml",config.as_bytes()),("logo.png",logo),("README.txt",b"Review the settings with the device owner before applying them. Set up authentication locally. The logo is provided for your distribution materials.\n".as_slice())]{
 let mut header=tar::Header::new_ustar();
 header.set_size(data.len() as u64);
 header.set_mode(0o644);
 header.set_cksum();
 tgz.append_data(&mut header,name,data)?;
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
    if args.len() != 8 {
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
        &fs::read_to_string(value("--config")?)?,
        value("--port")?.parse()?,
    )?;
    let png = logo(&fs::read(value("--logo")?)?)?;
    let dest = Path::new(value("--out")?);
    let mut bytes = Vec::new();
    package(&mut bytes, &config, &png)?;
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
    fn roundtrip() {
        let png = logo(include_bytes!("../../../assets/icon.svg")).unwrap();
        assert!(logo(&png).is_ok());
        let cfg = settings("port=80", 5123).unwrap();
        assert!(cfg.contains("port = 5123"));
        let mut out = Vec::new();
        package(&mut out, &cfg, &png).unwrap();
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
