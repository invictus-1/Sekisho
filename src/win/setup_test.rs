// SPDX-License-Identifier: GPL-3.0-only
use super::setup::*; use std::{fs, path::{Path, PathBuf}};
fn dir(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("sekisho setup {n} {}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); d }
#[test] fn a_new_one_takes_the_old_ones_place() {
    let d = dir("put"); let to = d.join("x.exe"); assert!(put(b"one", &to) && put(b"two", &to)); assert_eq!(fs::read(&to).unwrap(), b"two"); assert_eq!(fs::read_dir(&d).unwrap().count(), 1);
    // While it runs. What ran is moved aside then, which only an administrator can finish.
    fs::copy(Path::new(&std::env::var("windir").unwrap()).join(r"System32\PING.EXE"), &to).unwrap(); let mut c = std::process::Command::new(&to).args(["-n", "20", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
    let fine = put(b"three", &to); let now = fs::read(&to); c.kill().unwrap(); c.wait().unwrap(); assert!(fine); assert_eq!(now.unwrap(), b"three"); assert!(!d.join("x.new").exists());
    for f in fs::read_dir(std::env::temp_dir()).unwrap().flatten() { if f.file_name().to_string_lossy().starts_with(&format!("sekisho {} ", std::process::id())) { fs::remove_file(f.path()).unwrap(); } } assert!(vacate(&to) && vacate(&to) && !to.exists()); fs::remove_dir_all(&d).unwrap();
}
#[test] fn a_folder_that_leads_elsewhere_is_refused() {
    let d = dir("links"); let real = d.join("real"); fs::create_dir(&real).unwrap(); let l = d.join("Sekisho"); assert!(safe(&l) && safe(&real) && !safe(Path::new("Sekisho")));
    assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&l).arg(&real).stdout(std::process::Stdio::null()).status().unwrap().success()); assert!(!safe(&l) && !safe(&l.join("deeper")) && !safe(&d.join("Sekisho").join("x"))); fs::remove_dir(&l).unwrap(); fs::remove_dir_all(&d).unwrap();
}
