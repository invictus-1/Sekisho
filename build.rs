// SPDX-License-Identifier: GPL-3.0-only
#[path = "resources.rs"] mod resources;
fn main() {
    println!("cargo:rerun-if-changed=gate.manifest");
    if std::env::var("CARGO_CFG_WINDOWS").is_err() { return; }
    println!("cargo:rerun-if-changed=resources.rs"); resources::embed("assets/sekisho.ico", "Sekisho, the gate", "Sekisho-gate.exe");
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    for a in ["/MANIFEST:EMBED".to_string(), "/MANIFESTUAC:NO".into(), format!("/MANIFESTINPUT:{dir}\\gate.manifest"),
        // DLLs come from System32 only, never from beside the program.
        "/DEPENDENTLOADFLAG:0x800".into()] { println!("cargo:rustc-link-arg-bins={a}"); }
    // A clean Windows has no VCRUNTIME140.dll.
    if !std::env::var("CARGO_CFG_TARGET_FEATURE").unwrap_or_default().split(',').any(|f| f == "crt-static") { panic!("build with -C target-feature=+crt-static, as .cargo/config.toml does"); }
}
