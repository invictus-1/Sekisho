// SPDX-License-Identifier: GPL-3.0-only

//! Putting the gate on this PC and taking it away. The service's program lies in Program Files, where only administrators
//! can change it. Taking it away first gives everything back, and looks whether it worked.
use super::{pipe, record, service, text, wide};
use std::{fs, path::{Path, PathBuf}, ptr::null_mut};
use windows_sys::Win32::{Storage::FileSystem::*, System::Com::CoTaskMemFree, UI::Shell::*};

const BACK: &str = include_str!("../../assets/Give everything back.cmd");
const BACK_NAME: &str = "Give everything back.cmd";

/// Where Windows says it is, not what a variable says.
pub fn folder() -> Option<PathBuf> { unsafe {
    let mut p = null_mut(); if SHGetKnownFolderPath(&FOLDERID_ProgramFiles, 0, null_mut(), &mut p) != 0 || p.is_null() { return None; }
    let n = (0..).take_while(|&i| *p.add(i) != 0).count(); let s = text(std::slice::from_raw_parts(p, n)); CoTaskMemFree(p as _); Some(Path::new(&s).join("Sekisho"))
} }
pub fn exe() -> Option<PathBuf> { Some(folder()?.join("Sekisho-gate.exe")) }

pub fn install() -> Result<(), &'static str> {
    let (dir, to, me) = (folder().ok_or("Windows didn't say where programs go.")?, exe().ok_or("Windows didn't say where programs go.")?, std::env::current_exe().map_err(|_| "This program doesn't know where it is.")?);
    fs::create_dir_all(&dir).map_err(|_| "The folder in Program Files couldn't be made.")?;
    if fs::symlink_metadata(&dir).map_or(true, |m| std::os::windows::fs::MetadataExt::file_attributes(&m) & FILE_ATTRIBUTE_REPARSE_POINT != 0) { return Err("In place of Sekisho's folder there is a link to somewhere else."); }
    if !service::stop() { return Err("The older gate doesn't stop."); }
    if me != to { let new = dir.join("Sekisho-gate.new"); fs::copy(&me, &new).and_then(|_| fs::rename(&new, &to)).map_err(|_| "The program couldn't be copied.")?; }
    fs::write(dir.join(BACK_NAME), BACK.replace("\r\n", "\n").replace('\n', "\r\n")).map_err(|_| "The way back couldn't be written.")?;
    if !service::enter(&to.to_string_lossy()) { return Err("Windows didn't take the service."); }
    if !service::start() { return Err("The service doesn't start."); }
    pipe::ask("status").map(|_| ()).ok_or("The service doesn't answer.")
}

/// Returns what didn't come back. Then nothing is taken away, so it can be tried again.
pub fn uninstall() -> Result<(), Vec<String>> {
    if !service::stop() { return Err(vec!["The service doesn't stop.".into()]); }
    let left = record::give_back(); if !left.is_empty() { return Err(left); }
    if !service::leave() { return Err(vec!["Windows keeps the service in its list.".into()]); }
    record::forget();
    if let (Some(dir), Some(exe)) = (folder(), exe()) {
        for f in [dir.join(BACK_NAME), exe] { if fs::remove_file(&f).is_err() && f.exists() { later(&f); } }
        if fs::remove_dir(&dir).is_err() && dir.exists() { later(&dir); }
    }
    Ok(())
}
/// A program can't take itself away while it runs: Windows does it at the next start.
fn later(p: &Path) { let w = wide(&p.to_string_lossy()); unsafe { MoveFileExW(w.as_ptr(), std::ptr::null(), MOVEFILE_DELAY_UNTIL_REBOOT); } }
