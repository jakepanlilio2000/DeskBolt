// The linker accepts a native resource stream. No separate resource compiler is required.
use std::{env, fs, path::PathBuf};

fn resource(out: &mut Vec<u8>, kind: u16, id: u16, flags: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    for word in [0xffff, kind, 0xffff, id, 0, 0, flags, 0, 0, 0, 0, 0] {
        out.extend(word.to_le_bytes());
    }
    out.extend(data);
    out.resize(out.len().next_multiple_of(4), 0);
}

pub fn embed() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=../../assets/icons/deskbolt.ico");
    let icon = include_bytes!("../assets/icons/deskbolt.ico");
    let count = u16::from_le_bytes([icon[4], icon[5]]);
    let mut group = icon[..6].to_vec();
    let mut output = Vec::new();
    resource(&mut output, 0, 0, 0, &[]);
    for (id, entry) in (1..=count).zip(icon[6..].as_chunks::<16>().0) {
        let size = u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
        let offset = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
        resource(&mut output, 3, id, 0x1010, &icon[offset..offset + size]);
        group.extend(&entry[..12]);
        group.extend(id.to_le_bytes());
    }
    resource(&mut output, 14, 1, 0x1030, &group);
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("deskbolt.res");
    fs::write(&path, output).expect("Write application icon");
    println!("cargo:rustc-link-arg-bins={}", path.display());
}
