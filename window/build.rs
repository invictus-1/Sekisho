// SPDX-License-Identifier: GPL-3.0-only
#[path = "../resources.rs"] mod resources;
fn main() {
    words();
    println!("cargo:rerun-if-changed=../resources.rs"); resources::embed("../assets/sekisho.ico", "Sekisho", "sekisho.exe");
    // The gate that the setup brings. A trial build without it can't set anything up.
    let gate = std::env::var("SEKISHO_GATE").unwrap_or_else(|_| "../target/release-build/release/sekisho-gate.exe".into()); println!("cargo:rerun-if-env-changed=SEKISHO_GATE"); println!("cargo:rerun-if-changed={gate}"); std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("gate"), std::fs::read(&gate).unwrap_or_default()).unwrap();
    println!("cargo:rerun-if-changed=window.manifest");
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    for a in ["/MANIFEST:EMBED".to_string(), "/MANIFESTUAC:NO".into(), format!("/MANIFESTINPUT:{dir}\\window.manifest"),
        // DLLs come from System32 only, never from beside the program.
        "/DEPENDENTLOADFLAG:0x800".into()] { println!("cargo:rustc-link-arg-bins={a}"); }
    // That flag doesn't reach what those load themselves, and the setup lies in a folder where anybody may put a file. So these wait
    // until they are needed, and by then `main` has told Windows to look in System32 only.
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") { println!("cargo:rustc-link-arg-bins=delayimp.lib"); println!("cargo:rustc-link-arg-bins=/IGNORE:4199"); for d in LATER { println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{d}.dll"); } }
}
const LATER: [&str; 19] = ["advapi32", "mf", "mfplat", "mfreadwrite", "mfsensorgroup", "mfplay", "evr", "d3d11", "dxgi", "dwrite", "d2d1", "dwmapi", "wtsapi32", "version", "uiautomationcore", "windowscodecs", "propsys", "userenv", "winmm"];
/// Every text of `lang/*.json`: the keys in order, and each language's texts in the same order. An empty one is missing.
fn words() {
    println!("cargo:rerun-if-changed=lang");
    let all: Vec<(&str, serde_json::Map<String, serde_json::Value>)> = ["en", "de", "es", "ru", "zh", "ja", "ko"].iter().map(|l| (*l, serde_json::from_str(&std::fs::read_to_string(format!("lang/{l}.json")).unwrap()).unwrap_or_else(|e| panic!("lang/{l}.json: {e}")))).collect();
    let mut keys: Vec<&str> = all.iter().flat_map(|l| l.1.keys().map(|k| k.as_str())).collect();
    keys.sort_unstable();
    keys.dedup();
    let out = |name: &str, s: String| std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join(name), s).unwrap();
    for (l, t) in &all {
        let text = |k: &&str| match t.get(*k) { Some(serde_json::Value::String(s)) => s.clone(), Some(serde_json::Value::Array(a)) => a.iter().map(|f| f.as_str().unwrap()).collect::<Vec<_>>().join("\u{1}"), _ => String::new() };
        out(&format!("words.{l}"), keys.iter().map(text).collect::<Vec<_>>().join("\0"));
    }
    out("words.keys", keys.join("\0"));
}
