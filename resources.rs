// SPDX-License-Identifier: GPL-3.0-only
// Icon and version inside a program, for both build scripts. The writing of resources is Zakki's.
use std::env;
/// Writes them and says where they lie.
pub fn embed(icon: &str, about: &str, file: &str) { let ico = std::fs::read(icon).unwrap(); let res = std::path::Path::new(&env::var("OUT_DIR").unwrap()).join("own.res"); std::fs::write(&res, resources(&[ico], about, file)).unwrap(); println!("cargo:rerun-if-changed={icon}"); println!("cargo:rustc-link-arg-bins={}", res.display()); }
fn resources(all: &[Vec<u8>], about: &str, file: &str) -> Vec<u8> {
    let mut out = vec![];
    resource(&mut out, 0, 0, &[]);
    let mut next = 1u16; for (g, ico) in all.iter().enumerate() {
    let mut group = ico[..6].to_vec();
    for i in 0..u16::from_le_bytes([ico[4], ico[5]]) {
        let e = &ico[6 + i as usize * 16..][..16];
        let n = |i: usize| u32::from_le_bytes(e[i..i + 4].try_into().unwrap()) as usize;
        resource(&mut out, 3, next, &ico[n(12)..n(12) + n(8)]);
        group.extend(&e[..12]);
        group.extend(next.to_le_bytes()); next += 1;
    }
    resource(&mut out, 14, g as u16 + 1, &group);
    }
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let v: Vec<u32> = version.split('.').map(|n| n.parse().unwrap()).collect();
    let (hi, lo) = (v[0] << 16 | v[1], v[2] << 16);
    let fixed: Vec<u8> = [0xfeef_04bd, 0x10000, hi, lo, hi, lo, 0x3f, 0, 0x40004, 1, 0, 0, 0].iter().flat_map(|v: &u32| v.to_le_bytes()).collect();
    let text = |k: &str, s: &str| node(k, 1, s.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()).collect(), &[]);
    let strings = [text("CompanyName", "invictus-1"), text("FileDescription", about), text("FileVersion", &version), text("LegalCopyright", "© 2027 invictus-1. GPLv3"), text("OriginalFilename", file), text("ProductName", "Sekisho"), text("ProductVersion", &version)];
    let table = node("StringFileInfo", 1, vec![], &[node("040904b0", 1, vec![], &strings)]);
    let lang = node("VarFileInfo", 1, vec![], &[node("Translation", 0, vec![0x09, 0x04, 0xb0, 0x04], &[])]);
    resource(&mut out, 16, 1, &node("VS_VERSION_INFO", 0, fixed, &[table, lang]));
    out
}
/// One node of a version resource. Text lengths count characters, others bytes.
fn node(key: &str, text: u16, value: Vec<u8>, kids: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0; 6];
    b.extend(key.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()));
    pad(&mut b);
    b.extend(&value);
    for k in kids { pad(&mut b); b.extend(k); }
    let (all, len) = (b.len() as u16, value.len() as u16 / if text == 1 { 2 } else { 1 });
    b[..2].copy_from_slice(&all.to_le_bytes());
    b[2..4].copy_from_slice(&len.to_le_bytes());
    b[4..6].copy_from_slice(&text.to_le_bytes());
    b
}

fn resource(out: &mut Vec<u8>, ty: u16, id: u16, data: &[u8]) {
    for v in [data.len() as u32, 32, 0xffff | (ty as u32) << 16, 0xffff | (id as u32) << 16, 0, 0x0409_0000, 0, 0] { out.extend(v.to_le_bytes()); }
    out.extend(data);
    pad(out);
}

fn pad(b: &mut Vec<u8>) { while b.len() % 4 != 0 { b.push(0); } }
