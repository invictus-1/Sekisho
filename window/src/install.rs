// SPDX-License-Identifier: GPL-3.0-only

//! Putting Sekisho on this PC and taking it away. The setup is Sekisho itself: called "Sekisho-Setup" it opens the setup's window, and installing
//! writes that same file, and the gate that lies inside it, into Program Files. The window runs as the person; one start of this file with Windows'
//! yes does what needs an administrator. If anything fails, camera and microphone are never left switched off without a gate that can open them.
use sekisho::win::{record, service, setup, text, wide, with_rights}; use crate::words::{key, tr}; use std::{fs, path::{Path, PathBuf}, ptr::{null, null_mut}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::GetFinalPathNameByHandleW, System::{Com::*, Registry::*, SystemInformation::GetSystemWindowsDirectoryW, Threading::*}, UI::{Shell::*, WindowsAndMessaging::*}};

static GATE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/gate"));
pub const VERSION: &str = env!("CARGO_PKG_VERSION"); pub const STEPS: usize = 3;
const ENTRY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Sekisho";
const WM_STEP: u32 = WM_APP + 3;
// How the start with the yes ends. The hub reads them too.
pub const DONE: u32 = 0; /** Sekisho's window doesn't close, or the gate is open and nobody was asked. */ pub const OPEN: u32 = 10; pub const COPY: u32 = 11; pub const LISTED: u32 = 12; pub const FOLDER: u32 = 13; pub const LEFT: u32 = 14; /** The new gate doesn't run: it was taken away again. */ pub const GONE: u32 = 15; /** Not every device came back: nothing was taken away. */ pub const BACK: u32 = 16; /** The older gate goes on. */ pub const OLDER: u32 = 17; /** The new gate runs and keeps everything closed, but something has its name: restart. */ pub const MUTE: u32 = 18;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way { Install, Remove }
/// Whether this start is the setup's: asked for by a word, or by the file's own name.
pub fn way(args: &[String], exe: &Path) -> Option<Way> {
    let has = |s: &str| args.iter().any(|a| a == s); if has("--uninstall") { return Some(Way::Remove); }
    (has("--setup") || exe.file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase().contains("setup"))).then_some(Way::Install)
}
pub fn place() -> Option<PathBuf> { Some(setup::folder()?.join("sekisho.exe")) }
pub fn installed() -> bool { place().is_some_and(|p| p.is_file()) }
/// The version Windows has in its list.
pub fn older() -> Option<String> { let (k, v, mut b, mut n) = (wide(ENTRY), wide("DisplayVersion"), [0u16; 64], 128); (installed() && unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, k.as_ptr(), v.as_ptr(), RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY, null_mut(), b.as_mut_ptr() as _, &mut n) } == ERROR_SUCCESS).then(|| text(&b)) }
/// For everybody at this PC, like the program itself: the Start menu and the desktop.
fn links() -> [Option<PathBuf>; 2] { [CSIDL_COMMON_PROGRAMS, CSIDL_COMMON_DESKTOPDIRECTORY].map(|id| { let mut b = [0u16; 260]; (unsafe { SHGetFolderPathW(null_mut(), id as i32, null_mut(), 0, b.as_mut_ptr()) } >= 0).then(|| PathBuf::from(text(&b)).join("Sekisho.lnk")) }) }
pub fn on_desktop() -> bool { links()[1].as_ref().is_some_and(|l| l.exists()) }

// ---- the person's part ----

/// All of it. `quiet` is the hub's way: nobody is asked anything but by Windows, and nobody's call is cut off.
pub fn work(way: Way, desktop: bool, forget: bool, quiet: bool, step: impl FnMut(usize)) -> Option<u32> {
    if quiet && way == Way::Install && service::number().is_some() && sekisho::win::pipe::ask("status").and_then(|s| crate::page::stands(&s)).is_some_and(|k| k.iter().any(|k| k.open)) { return Some(OPEN); }
    let seen = unsafe { let c = wide("SekishoWindow"); let h = FindWindowW(c.as_ptr(), null()); !h.is_null() && IsWindowVisible(h) != 0 };
    let code = with_yes(&match way { Way::Install => format!("--install {{thread}} {}", desktop as u8), Way::Remove => "--remove {thread}".into() }, step);
    // The files count, not only the number: a scanner can take one away again.
    let code = if code == Some(DONE) && installed() != (way == Way::Install) { Some(if way == Way::Install { COPY } else { LEFT }) } else { code };
    if quiet && seen && way == Way::Install && code.is_some() && installed() { start(); }
    if way == Way::Remove && code == Some(DONE) { tidy(forget); } code
}
/// Something is on though its gate is closed: then the last page must not say that everything is off.
pub fn on_still() -> bool { sekisho::win::pipe::ask("status").and_then(|s| crate::page::stands(&s)).is_none_or(|k| k.iter().any(|k| !k.open && k.on > 0)) }
pub const STILL: &str = key("The gate runs, but not everything went off yet. Open Sekisho: its page Gate says what is still on.");
/// The installed Sekisho, always as the person: with a yes still on this program, Windows' own desktop starts it.
pub fn start() -> bool { let Some(p) = place() else { return false }; if with_rights() { windows().is_some_and(|w| std::process::Command::new(w.join("explorer.exe")).arg(p).spawn().is_ok()) } else { std::process::Command::new(p).spawn().is_ok() } }
fn windows() -> Option<PathBuf> { let mut b = [0u16; 260]; (unsafe { GetSystemWindowsDirectoryW(b.as_mut_ptr(), 260) } != 0).then(|| PathBuf::from(text(&b))) }
/// The problem log always goes: the three files it has. If the person wants it, also what they set and who used the camera. Never the key of the
/// locked pictures: without it only the recovery key would be left, and they stay. Their folders go if nothing else is in them.
fn tidy(all: bool) {
    let Some(d) = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Sekisho")) else { return }; let clear = |d: &Path, names: &[&str]| { if let Some(h) = held(d) { for n in names { let _ = fs::remove_file(d.join(n)); } drop(h); let _ = fs::remove_dir(d); } };
    clear(&d.join("Problems"), &["problems.txt", "problems.tmp", "open.txt"]); if all { clear(&d, &["settings.txt", "settings.new", "used.txt", "used.new", "licences.txt"]); }
}
/// This folder, held so that nobody can put another one or a link in its place meanwhile. Nothing when it is one already: with an administrator's rights that would reach anywhere.
fn held(d: &Path) -> Option<fs::File> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle}; let f = fs::OpenOptions::new().access_mode(GENERIC_READ).share_mode(3).custom_flags(0x0220_0000).open(d).ok()?;        // a folder, and a link itself instead of where it leads
    let mut b = [0u16; 1024]; if !(1..1024).contains(&unsafe { GetFinalPathNameByHandleW(f.as_raw_handle() as HANDLE, b.as_mut_ptr(), 1024, 0) }) { return None; } (text(&b).strip_prefix(r"\\?\")?.eq_ignore_ascii_case(&d.to_string_lossy()) && f.metadata().ok().is_some_and(|m| m.is_dir())).then_some(f)
}

/// Starts this same file with Windows' yes and waits for it. Nothing: Windows got no yes.
fn with_yes(args: &str, mut step: impl FnMut(usize)) -> Option<u32> { unsafe {
    // Held until the end: otherwise another program could lie under this name when Windows asks, and get the yes. In Program Files nobody can do that.
    let _held = if std::env::current_exe().ok() == place() { None } else { let Some(m) = running() else { return Some(COPY) }; Some(m) };
    let exe = wide(&std::env::current_exe().ok()?.to_string_lossy()); let mut m: MSG = std::mem::zeroed(); PeekMessageW(&mut m, null_mut(), WM_USER, WM_USER, PM_NOREMOVE);        // from now on this thread gets messages
    let com = CoInitializeEx(null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32) >= 0; let (v, a) = (wide("runas"), wide(&args.replace("{thread}", &GetCurrentThreadId().to_string())));
    let mut i: SHELLEXECUTEINFOW = std::mem::zeroed(); i.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32; i.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI; i.lpVerb = v.as_ptr(); i.lpFile = exe.as_ptr(); i.lpParameters = a.as_ptr(); i.nShow = SW_SHOWNORMAL;
    let mut code = None; if ShellExecuteExW(&mut i) != 0 && !i.hProcess.is_null() {
        loop { let r = MsgWaitForMultipleObjects(1, &i.hProcess, 0, INFINITE, QS_ALLINPUT); while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 { if m.message == WM_STEP && m.hwnd.is_null() { step(m.wParam.min(STEPS)); } else { DispatchMessageW(&m); } } if r != WAIT_OBJECT_0 + 1 { break; } }
        let mut c = 0; code = (GetExitCodeProcess(i.hProcess, &mut c) != 0).then_some(c); CloseHandle(i.hProcess);
    }
    if com { CoUninitialize(); } code
} }

/// What to say when it didn't all work.
pub fn explain(code: Option<u32>, way: Way) -> &'static str { match (code, way) {
    (Some(DONE), _) => "", (None, _) => tr("Nothing was changed: Windows didn't get your yes."),
    (Some(OPEN), _) => tr("Nothing was changed: Sekisho is still open. Close it, then try again."),
    (Some(FOLDER), _) => tr("Nothing was changed: Sekisho's folder in Program Files leads somewhere else, or can't be read."),
    (Some(COPY), _) => tr("Sekisho couldn't be put into Program Files. A virus scanner may have stopped it. Your camera and microphone work as before."),
    (Some(LISTED), _) => tr("Sekisho is there, but Windows didn't take it into its list of apps. Try again."),
    (Some(GONE), _) => tr("The gate didn't start, so it was taken away again. Your camera and microphone are switched on. Restart the PC, then try again."),
    (Some(OLDER), _) => tr("The gate couldn't be renewed, so the older one goes on. Restart the PC, then try again."),
    (Some(MUTE), _) => tr("The new gate runs and keeps everything closed, but another program stands in its way. Restart the PC, then open Sekisho."),
    (Some(BACK), Way::Install) => tr("The gate didn't start, and something is still switched off. Restart the PC, then start this setup again. By hand: Device Manager, right-click the camera or the microphone, Enable device."),
    (Some(BACK), _) => tr("Something didn't switch on again, so nothing was removed. Restart the PC, then try again. By hand: Device Manager, right-click the camera or the microphone, Enable device."),
    (Some(LEFT), _) => tr("Some of Sekisho couldn't be removed. Camera and microphone are switched on. Restart the PC, then try again."),
    (Some(_), Way::Install) => tr("It stopped before it was done. A virus scanner may have ended it. Try again."), (Some(_), Way::Remove) => tr("It stopped before it was done. A virus scanner may have ended it. Try again."),
} }

// ---- the administrator's part ----

/// `--install <thread> <desktop>` or `--remove <thread>`. Whoever isn't an administrator with a yes gets nothing.
pub fn from_args(a: &[String]) -> Option<u32> {
    let i = a.iter().position(|a| a == "--install" || a == "--remove")?; let n = |k: usize| a.get(i + k).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0); if !with_rights() { return Some(COPY); }
    let step = |s: usize| unsafe { if n(1) != 0 { PostThreadMessageW(n(1), WM_STEP, s, 0); } }; Some(if a[i] == "--install" { install(step, n(2) == 1) } else { remove(step) })
}
fn install(step: impl Fn(usize), desktop: bool) -> u32 {
    let (Some(dir), Some(exe), Some((path, me))) = (setup::folder(), place(), me()) else { return COPY }; if GATE.is_empty() { return COPY; }
    if !setup::safe(&dir) { return FOLDER; } if !close_open() { return OPEN; } let first = !exe.is_file(); if fs::create_dir_all(&dir).is_err() { return COPY; }
    if !path.to_string_lossy().eq_ignore_ascii_case(&exe.to_string_lossy()) && !setup::put(&me, &exe) { let _ = fs::remove_dir(&dir); return COPY; } step(1);
    // In the list before anything goes off: if it ends in the middle, there is a way to take it away.
    list(&exe, false); let had = service::there(); let gate = match setup::install(Some(GATE)) { Ok(()) => DONE,
        // One that runs stays, whatever it answers: any program can take its name for a moment, and that must never open the gate.
        Err(_) if had && service::number().is_some() => if sekisho::win::pipe::ask("status").is_some() { OLDER } else { MUTE },
        // Never switched off without a gate that can open it. The gate's own program goes with it; the way back by hand stays if something is still off.
        Err(_) => if setup::uninstall().is_ok() && record::all().is_empty() { GONE } else { BACK } };
    // Nothing half of a first try stays.
    if gate == GONE && first { setup::vacate(&exe); unlist(); let _ = fs::remove_dir(&dir); return GONE; }
    step(2); let l = links(); let listed = list(&exe, gate == DONE) && l[0].as_ref().is_some_and(|l| link(l, &exe)); if let Some(l) = &l[1] { if desktop { link(l, &exe); } else { let _ = fs::remove_file(l); } }
    // Without that Windows goes on showing the picture that the older version had.
    unsafe { windows_sys::Win32::UI::Shell::SHChangeNotify(windows_sys::Win32::UI::Shell::SHCNE_ASSOCCHANGED as i32, windows_sys::Win32::UI::Shell::SHCNF_IDLIST, std::ptr::null(), std::ptr::null()); }
    if gate != DONE { return gate; } if !listed { return LISTED; } step(3); DONE
}
fn remove(step: impl Fn(usize)) -> u32 {
    let (Some(dir), Some(exe)) = (setup::folder(), place()) else { return FOLDER }; if !setup::safe(&dir) { return FOLDER; } if !close_open() { return OPEN; } step(1);
    // First everything comes back. Only then anything goes.
    if setup::uninstall().is_err() || !record::all().is_empty() { return BACK; } step(2);
    for l in links().into_iter().flatten() { let _ = fs::remove_file(l); } for f in ["new", "old"].map(|e| exe.with_extension(e)) { setup::vacate(&f); } if !setup::vacate(&exe) || setup::exe().is_none_or(|e| e.exists()) { return LEFT; } let _ = fs::remove_dir(&dir);
    unlist(); step(3); DONE
}
fn unlist() { let k = wide(ENTRY); unsafe { RegDeleteKeyExW(HKEY_LOCAL_MACHINE, k.as_ptr(), KEY_WOW64_64KEY, 0); } }
/// This program's file, held so that nobody can put another one in its place, and what is in it. The setup lies in a folder that others can write to,
/// and between Windows' yes and here somebody could have changed it: only the file that really runs is taken.
fn me() -> Option<(PathBuf, Vec<u8>)> { use std::io::Read; let (mut f, p) = running()?; let mut all = vec![]; f.read_to_end(&mut all).ok()?; Some((p, all)) }
fn running() -> Option<(fs::File, PathBuf)> {
    #[link(name = "ntdll")] unsafe extern "system" { fn NtQueryInformationProcess(p: HANDLE, what: i32, out: *mut core::ffi::c_void, n: u32, got: *mut u32) -> i32; }
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle}; let f = fs::OpenOptions::new().access_mode(GENERIC_READ | GENERIC_EXECUTE).share_mode(1).open(std::env::current_exe().ok()?).ok()?;
    let (h, mut b) = (f.as_raw_handle() as HANDLE, [0u16; 1024]); const RUNS_FROM: i32 = 44; if unsafe { NtQueryInformationProcess(GetCurrentProcess(), RUNS_FROM, &h as *const HANDLE as _, size_of::<HANDLE>() as u32, null_mut()) } != 0 { return None; }
    if !(1..1024).contains(&unsafe { GetFinalPathNameByHandleW(h, b.as_mut_ptr(), 1024, 0) }) { return None; } let p = text(&b); Some((f, PathBuf::from(p.strip_prefix(r"\\?\").unwrap_or(&p))))
}
/// Asks Sekisho's windows to close, and waits until their programs are gone: a recording is finished first. Anybody can name a window like ours, so
/// only the program in Program Files is waited for.
fn close_open() -> bool { unsafe {
    let (c, mut all, mut h): (_, Vec<sekisho::win::Handle>, _) = (wide("SekishoWindow"), vec![], null_mut()); for _ in 0..500 {
        h = FindWindowExW(null_mut(), h, c.as_ptr(), null()); if h.is_null() { break; } let mut p = 0; GetWindowThreadProcessId(h, &mut p); PostMessageW(h, WM_CLOSE, 1, 0); let o = sekisho::win::Handle(OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, 0, p)); if o.0.is_null() { continue; }
        let (mut b, mut n) = ([0u16; 1024], 1024); if QueryFullProcessImageNameW(o.0, 0, b.as_mut_ptr(), &mut n) != 0 && place().is_some_and(|q| q.to_string_lossy().eq_ignore_ascii_case(&text(&b))) { all.push(o); }
    }
    let end = Instant::now() + Duration::from_secs(20); all.iter().all(|p| WaitForSingleObject(p.0, end.saturating_duration_since(Instant::now()).as_millis() as u32) == WAIT_OBJECT_0)
} }
/// Windows' list of apps. The version only once the gate is the new one too: otherwise nobody would offer the update again.
fn list(exe: &Path, done: bool) -> bool { unsafe {
    let (e, mut k) = (wide(ENTRY), null_mut()); if RegCreateKeyExW(HKEY_LOCAL_MACHINE, e.as_ptr(), 0, null(), 0, KEY_WRITE | KEY_WOW64_64KEY, null(), &mut k, null_mut()) != ERROR_SUCCESS { return false; } let x = exe.display();
    let say = |n: &str, v: String| { let (n, v) = (wide(n), wide(&v)); RegSetValueExW(k, n.as_ptr(), 0, REG_SZ, v.as_ptr() as _, v.len() as u32 * 2) == ERROR_SUCCESS }; let count = |n: &str, v: u32| { let n = wide(n); RegSetValueExW(k, n.as_ptr(), 0, REG_DWORD, &v as *const u32 as _, 4) == ERROR_SUCCESS };
    let ok = say("DisplayName", "Sekisho".into()) && (!done || say("DisplayVersion", VERSION.into())) && say("Publisher", "invictus-1".into()) && say("DisplayIcon", x.to_string()) && say("InstallLocation", exe.parent().map_or(String::new(), |d| d.display().to_string())) && say("UninstallString", format!("\"{x}\" --uninstall")) && say("QuietUninstallString", format!("\"{x}\" --uninstall --quiet")) && say("ModifyPath", format!("\"{x}\" --setup")) && count("NoRepair", 1) && count("EstimatedSize", ((fs::metadata(exe).map_or(0, |m| m.len()) + GATE.len() as u64) / 1024) as u32);
    RegCloseKey(k); ok
} }
fn link(at: &Path, exe: &Path) -> bool {
    use windows::{core::{Interface, PCWSTR as P}, Win32::{System::Com::{CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED}, UI::Shell::{IShellLinkW, ShellLink}}}; let w = |p: &Path| wide(&p.to_string_lossy()); let (a, x, d, s) = (w(at), w(exe), w(exe.parent().unwrap_or(exe)), wide(tr("Camera and microphone, only when you say so")));
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); (|| { let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?; l.SetPath(P(x.as_ptr()))?; l.SetWorkingDirectory(P(d.as_ptr()))?; l.SetDescription(P(s.as_ptr()))?; l.cast::<IPersistFile>()?.Save(P(a.as_ptr()), true) })().is_ok() && at.is_file() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn known_by_name_or_word() {
        let m = |a: &[&str], exe: &str| way(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>(), Path::new(exe)); assert_eq!(m(&[], r"C:\x\Sekisho-Setup-1.0.0 (1).exe"), Some(Way::Install)); assert_eq!(m(&["--setup"], r"C:\x\sekisho.exe"), Some(Way::Install)); assert_eq!(m(&["--uninstall", "--quiet"], r"C:\x\sekisho.exe"), Some(Way::Remove)); assert_eq!(m(&[], r"C:\setup\sekisho.exe"), None, "only the file's own name counts");
        if !with_rights() { assert_eq!(from_args(&["--remove".into(), "0".into()]), Some(COPY), "nothing without a yes"); } assert_eq!(from_args(&["--setup".into()]), None);
        let (p, b) = me().unwrap(); assert!(fs::read(&p).unwrap() == b && p.to_string_lossy().eq_ignore_ascii_case(&std::env::current_exe().unwrap().to_string_lossy()));
    }
    #[test] fn every_end_has_its_words() { for w in [Way::Install, Way::Remove] { assert_eq!(explain(Some(DONE), w), ""); for c in [None, Some(OPEN), Some(COPY), Some(LISTED), Some(FOLDER), Some(LEFT), Some(GONE), Some(BACK), Some(OLDER), Some(MUTE), Some(0xc000_0005)] { assert!(!explain(c, w).is_empty()); } } }
}
