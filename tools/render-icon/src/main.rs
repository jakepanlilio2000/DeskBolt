use std::io;
use std::path::PathBuf;

use resvg::{tiny_skia, usvg};

const ICON: &[u8] = include_bytes!("../../../assets/icon.svg");
const SIZES: [u32; 2] = [256, 512];

fn render(tree: &usvg::Tree, size: u32) -> tiny_skia::Pixmap {
    let mut pixmap = tiny_skia::Pixmap::new(size, size).expect("valid icon dimensions");
    let transform = tiny_skia::Transform::from_scale(
        size as f32 / tree.size().width(),
        size as f32 / tree.size().height(),
    );
    resvg::render(tree, transform, &mut pixmap.as_mut());
    pixmap
}

fn ico(tree: &usvg::Tree) -> Vec<u8> {
    let sizes = [16, 24, 32, 48, 64, 128, 256];
    let mut dir = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut images = Vec::new();
    for size in sizes {
        let bytes = render(tree, size).encode_png().unwrap();
        let offset = 6 + sizes.len() * 16 + images.len();
        dir.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        dir.extend((bytes.len() as u32).to_le_bytes());
        dir.extend((offset as u32).to_le_bytes());
        images.extend(bytes);
    }
    dir.extend(images);
    dir
}
fn icns(tree: &usvg::Tree) -> Vec<u8> {
    let mut buf = b"icns\0\0\0\0".to_vec();
    for (size, code) in [
        (16, b"icp4"),
        (32, b"icp5"),
        (64, b"icp6"),
        (128, b"ic07"),
        (256, b"ic08"),
        (512, b"ic09"),
        (1024, b"ic10"),
    ] {
        let png = render(tree, size).encode_png().unwrap();
        buf.extend(code);
        buf.extend(((png.len() + 8) as u32).to_be_bytes());
        buf.extend(png);
    }
    let len = buf.len() as u32;
    buf[4..8].copy_from_slice(&len.to_be_bytes());
    buf
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "Provide an output directory.")
        })?;
    let tree = usvg::Tree::from_data(ICON, &usvg::Options::default())?;
    std::fs::create_dir_all(&output)?;
    for size in SIZES {
        render(&tree, size).save_png(output.join(format!("deskbolt-{size}.png")))?;
    }
    std::fs::write(output.join("deskbolt.ico"), ico(&tree))?;
    std::fs::write(output.join("deskbolt.icns"), icns(&tree))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_containers_have_decodable_payloads() {
        let tree = usvg::Tree::from_data(ICON, &usvg::Options::default()).unwrap();
        let bytes = ico(&tree);
        assert_eq!(&bytes[..6], &[0, 0, 1, 0, 7, 0]);
        for entry in bytes[6..].chunks_exact(16).take(7) {
            let off = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
            let len = u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
            let pix = tiny_skia::Pixmap::decode_png(&bytes[off..off + len]).unwrap();
            assert_eq!(pix.width() as u8, entry[0]);
        }
        let mac = icns(&tree);
        assert_eq!(&mac[..4], b"icns");
        assert_eq!(
            u32::from_be_bytes(mac[4..8].try_into().unwrap()) as usize,
            mac.len()
        );
        let mut remaining = &mac[8..];
        while !remaining.is_empty() {
            let len = u32::from_be_bytes(remaining[4..8].try_into().unwrap()) as usize;
            tiny_skia::Pixmap::decode_png(&remaining[8..len]).unwrap();
            remaining = &remaining[len..];
        }
    }
    #[test]
    fn both_pngs_decode_at_the_requested_size_and_have_visible_pixels() {
        let tree = usvg::Tree::from_data(ICON, &usvg::Options::default()).unwrap();
        for size in SIZES {
            let png = render(&tree, size).encode_png().unwrap();
            let decoded = tiny_skia::Pixmap::decode_png(&png).unwrap();
            assert_eq!((decoded.width(), decoded.height()), (size, size));
            assert!(decoded.pixels().iter().any(|pixel| pixel.alpha() == 255));
            assert_eq!(decoded.pixel(0, 0).unwrap().alpha(), 0);
        }
    }
}
