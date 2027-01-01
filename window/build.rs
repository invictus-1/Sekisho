// SPDX-License-Identifier: GPL-3.0-only
#[path = "../resources.rs"] mod resources;
fn main() {
    println!("cargo:rerun-if-changed=../resources.rs"); resources::embed("../assets/sekisho.ico", "Sekisho", "sekisho.exe");
    // The gate that the setup brings. A trial build without it can't set anything up.
    let gate = std::env::var("SEKISHO_GATE").unwrap_or_else(|_| "../target/release-build/release/sekisho-gate.exe".into()); println!("cargo:rerun-if-env-changed=SEKISHO_GATE"); println!("cargo:rerun-if-changed={gate}"); std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("gate"), std::fs::read(&gate).unwrap_or_default()).unwrap();
    println!("cargo:rerun-if-changed=window.manifest");
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    for a in ["/MANIFEST:EMBED".to_string(), "/MANIFESTUAC:NO".into(), format!("/MANIFESTINPUT:{dir}\\window.manifest"),
        // DLLs come from System32 only, never from beside the program.
        "/DEPENDENTLOADFLAG:0x800".into()] { println!("cargo:rustc-link-arg-bins={a}"); }
}
