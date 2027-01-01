// SPDX-License-Identifier: GPL-3.0-only

//! Putting the gate on this PC and taking it away. The service's program lies in Program Files, where only administrators
//! can change it. Taking it away first gives everything back, and looks whether it worked.
use super::{now, pipe, record, service, text, wide};
use std::{fs, path::{Path, PathBuf}, ptr::null_mut};
use windows_sys::Win32::{Storage::FileSystem::*, System::{Com::CoTaskMemFree, SystemInformation::GetSystemWindowsDirectoryW}, UI::Shell::*};

const BACK: &str = include_str!("../../assets/Give everything back.cmd");
const BACK_NAME: &str = "Give everything back.cmd";

/// Where Windows says it is, not what a variable says.
pub fn folder() -> Option<PathBuf> { unsafe {
    let mut p = null_mut(); if SHGetKnownFolderPath(&FOLDERID_ProgramFiles, 0, null_mut(), &mut p) != 0 || p.is_null() { return None; }
    let n = (0..).take_while(|&i| *p.add(i) != 0).count(); let s = text(std::slice::from_raw_parts(p, n)); CoTaskMemFree(p as _); Some(Path::new(&s).join("Sekisho"))
} }
pub fn exe() -> Option<PathBuf> { Some(folder()?.join("Sekisho-gate.exe")) }

/// No folder on the way there is a link to somewhere else, and neither is a file of ours in it.
pub fn safe(dir: &Path) -> bool {
    let plain = |p: &Path, folder: bool| fs::symlink_metadata(p).is_ok_and(|m| std::os::windows::fs::MetadataExt::file_attributes(&m) & FILE_ATTRIBUTE_REPARSE_POINT == 0 && m.is_dir() == folder);
    if !dir.is_absolute() || !dir.ancestors().skip(1).all(|p| plain(p, true)) { return false; }
    match fs::read_dir(dir) { Err(e) => e.kind() == std::io::ErrorKind::NotFound && fs::symlink_metadata(dir).is_err(), Ok(mut all) => plain(dir, true) && all.all(|f| f.is_ok_and(|f| plain(&f.path(), false) || f.path().is_dir() && plain(&f.path(), true))) }
}
/// A scanner may hold a new file for a moment.
fn patient(mut f: impl FnMut() -> std::io::Result<()>) -> bool { for n in 0..20 { if n > 0 { std::thread::sleep(std::time::Duration::from_millis(150)); } if f().is_ok() { return true; } } false }
/// These bytes as this file. Written new and not copied, so the mark of a download stays behind. One that still runs is moved
/// aside. The old one is only gone once the new one is there.
pub fn put(bytes: &[u8], to: &Path) -> bool {
    let (new, old) = (to.with_extension("new"), to.with_extension("old")); let _ = fs::remove_file(&new); vacate(&old);
    if fs::write(&new, bytes).is_err() || !patient(|| if fs::read(&new)? == bytes { Ok(()) } else { Err(std::io::ErrorKind::InvalidData.into()) }) { let _ = fs::remove_file(&new); return false; }
    if fs::rename(&new, to).is_ok() { return true; }
    let had = to.exists(); if had && !patient(|| fs::rename(to, &old)) { let _ = fs::remove_file(&new); return false; }
    if !patient(|| fs::rename(&new, to)) { if had { let _ = fs::rename(&old, to); } let _ = fs::remove_file(&new); return false; }
    vacate(&old); true
}
/// Takes a file away. One that runs can't be deleted, but moved: Windows deletes it at its next start, by a name nobody else
/// has. By its own name that would hit the new one, if Sekisho were installed again before.
pub fn vacate(p: &Path) -> bool {
    if fs::remove_file(p).is_ok() || !p.exists() { return true; }
    let mut b = [0u16; 260]; unsafe { GetSystemWindowsDirectoryW(b.as_mut_ptr(), 260) }; let aside = if cfg!(test) { std::env::temp_dir() } else { Path::new(&text(&b)).join("Temp") }; let to = aside.join(format!("sekisho {} {}.tmp", std::process::id(), now())); let (a, b) = (wide(&p.to_string_lossy()), wide(&to.to_string_lossy()));
    unsafe { if MoveFileExW(a.as_ptr(), b.as_ptr(), 0) != 0 { MoveFileExW(b.as_ptr(), std::ptr::null(), MOVEFILE_DELAY_UNTIL_REBOOT); } } !p.exists()
}

/// This program as the gate, or the one that the setup brings. If that fails, an older gate goes on.
pub fn install(new: Option<&[u8]>) -> Result<(), &'static str> {
    let (dir, to) = (folder().ok_or("Windows didn't say where programs go.")?, exe().ok_or("Windows didn't say where programs go.")?);
    if !safe(&dir) { return Err("Sekisho's folder in Program Files leads somewhere else."); } fs::create_dir_all(&dir).map_err(|_| "The folder in Program Files couldn't be made.")?;
    let own = match new { Some(_) => None, None => Some(std::env::current_exe().ok().filter(|m| *m != to).map(fs::read).transpose().map_err(|_| "This program can't read itself.")?) };
    if !service::stop() { return Err("The older gate doesn't stop."); } let back = |e| { service::start(); Err(e) };
    if let Some(b) = new.or(own.as_ref().and_then(|o| o.as_deref())) { if !put(b, &to) { return back("The program couldn't be copied."); } }
    if fs::write(dir.join(BACK_NAME), BACK.replace("\r\n", "\n").replace('\n', "\r\n")).is_err() { return back("The way back couldn't be written."); }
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
    if let (Some(dir), Some(exe)) = (folder(), exe()) { for f in [dir.join(BACK_NAME), exe.with_extension("new"), exe.with_extension("old"), exe] { vacate(&f); } let _ = fs::remove_dir(&dir); }
    Ok(())
}
