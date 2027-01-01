// SPDX-License-Identifier: GPL-3.0-only
fn main() {
    println!("cargo:rerun-if-changed=window.manifest");
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    for a in ["/MANIFEST:EMBED".to_string(), "/MANIFESTUAC:NO".into(), format!("/MANIFESTINPUT:{dir}\\window.manifest"),
        // DLLs come from System32 only, never from beside the program.
        "/DEPENDENTLOADFLAG:0x800".into()] { println!("cargo:rustc-link-arg-bins={a}"); }
}
