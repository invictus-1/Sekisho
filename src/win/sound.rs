// SPDX-License-Identifier: GPL-3.0-only

//! Windows refuses to switch off a microphone somebody is listening to, and the listener goes on. What does cut them off:
//! Windows' sound service stops for a moment, the microphone goes off, the sound comes back. Tried with a real one; the PC
//! is silent for about a second and a half. What is stopped is written down first, so it is started again even after a crash.
use super::{record, service, wide};
use std::{ptr::{null, null_mut}, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, System::{Registry::*, Services::*}};

const SOUND: &str = "Audiosrv";
const USES: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";

struct Key(HKEY);
impl Drop for Key { fn drop(&mut self) { unsafe { RegCloseKey(self.0); } } }
fn key(under: HKEY, name: &str) -> Option<Key> { let (w, mut h) = (wide(name), null_mut()); (unsafe { RegOpenKeyExW(under, w.as_ptr(), 0, KEY_READ | KEY_WOW64_64KEY, &mut h) } == ERROR_SUCCESS).then(|| Key(h)) }
fn inside(k: HKEY, most: u32) -> Vec<String> { let mut v = vec![]; for i in 0..most { let (mut b, mut n) = ([0u16; 256], 256); match unsafe { RegEnumKeyExW(k, i, b.as_mut_ptr(), &mut n, null(), null_mut(), null_mut(), null_mut()) } { ERROR_SUCCESS => v.push(super::text(&b)), ERROR_MORE_DATA => {} _ => break } } v }
fn time(k: &Key, name: &str) -> Option<u64> { let (w, mut t, mut n) = (wide(name), 0u64, 8); (unsafe { RegGetValueW(k.0, null(), w.as_ptr(), RRF_RT_REG_QWORD, null_mut(), &mut t as *mut u64 as _, &mut n) } == ERROR_SUCCESS).then_some(t) }
/// Everybody may write into their own part of this list. Somebody who fills it up must not keep the microphone on: after so
/// many entries or so long it counts as "somebody listens".
struct Look { left: u32, end: Instant }
impl Look { fn enough(&mut self) -> bool { self.left = self.left.saturating_sub(1); self.left == 0 || Instant::now() >= self.end } }
fn using(k: &Key, deeper: u8, l: &mut Look) -> bool { l.enough() || (time(k, "LastUsedTimeStart").is_some_and(|t| t != 0) && time(k, "LastUsedTimeStop") == Some(0)) || (deeper > 0 && inside(k.0, l.left + 1).iter().any(|n| l.enough() || key(k.0, n).is_some_and(|k| using(&k, deeper - 1, l)))) }
/// Whether Windows notes, for anybody signed in, that a program uses a microphone now. Only a hint: after a refusal the sound is stopped anyway.
pub fn listened() -> bool { let mut l = Look { left: 4_000, end: Instant::now() + Duration::from_millis(300) }; key(HKEY_LOCAL_MACHINE, USES).is_some_and(|k| using(&k, 2, &mut l)) || inside(HKEY_USERS, 1_000).iter().filter_map(|u| key(HKEY_USERS, &format!(r"{u}\{USES}"))).any(|k| using(&k, 2, &mut l)) }

/// The services that hang on the sound and run now, in the order they have to stop.
fn hanging() -> Option<Vec<String>> { unsafe {
    let (_m, s) = service::open(SOUND, SC_MANAGER_CONNECT, SERVICE_ENUMERATE_DEPENDENTS)?;
    let (mut b, mut need, mut n) = (vec![0u64; 4096], 0, 0);        // Windows never gives more than this at once; u64 so it lies right in memory
    if EnumDependentServicesW(s.0, SERVICE_ACTIVE, b.as_mut_ptr() as _, 32_768, &mut need, &mut n) == 0 { return None; }
    let all = std::slice::from_raw_parts(b.as_ptr() as *const ENUM_SERVICE_STATUSW, n as usize);
    Some(all.iter().map(|e| { let p = e.lpServiceName; super::text(std::slice::from_raw_parts(p, (0..256).take_while(|&i| *p.add(i) != 0).count())) }).collect())
} }
fn halt(name: &str, end: Instant) -> bool {
    let Some((_m, s)) = service::open(name, SC_MANAGER_CONNECT, SERVICE_STOP | SERVICE_QUERY_STATUS) else { return false };
    unsafe { let mut x = std::mem::zeroed(); ControlService(s.0, SERVICE_CONTROL_STOP, &mut x); }
    service::until(&s, SERVICE_STOPPED, end)
}
fn go(name: &str, end: Instant) -> bool {
    let Some((_m, s)) = service::open(name, SC_MANAGER_CONNECT, SERVICE_START | SERVICE_QUERY_STATUS) else { return false };
    // Somebody switched it off for good meanwhile: that is theirs to decide, and no reason to try for ever.
    unsafe { match StartServiceW(s.0, 0, null()) { 0 => match GetLastError() { ERROR_SERVICE_DISABLED => return true, ERROR_SERVICE_ALREADY_RUNNING => {} _ => return false }, _ => {} } service::until(&s, SERVICE_RUNNING, end) }
}

/// Stops the sound. True once it is silent. Whatever comes of it, `back` has to follow.
pub fn pause() -> bool {
    // Somebody else had stopped it: then it isn't ours to start again.
    if service::open(SOUND, SC_MANAGER_CONNECT, SERVICE_QUERY_STATUS).and_then(|(_m, s)| service::state(&s)).is_some_and(|p| p.dwCurrentState == SERVICE_STOPPED) { return true; }
    let (Some(mut v), end) = (hanging(), Instant::now() + Duration::from_secs(8)) else { return false }; v.push(SOUND.into());
    // Not written down means not stopped.
    record::silence(&v) && v.iter().all(|n| halt(n, end))
}
/// Starts again what `pause` stopped, now or before a crash. True when the sound runs, or nothing was stopped.
pub fn back() -> bool {
    let v = record::silenced(); if v.is_empty() { return true; }
    let end = Instant::now() + Duration::from_secs(8);
    // The sound itself was the last to stop. Without it the rest can't run; a helper that won't start doesn't keep the note alive.
    let ok = v.iter().rev().fold(None, |first, n| { let r = go(n, end); first.or(Some(r)) }).unwrap_or(true);
    if ok { record::heard(); } ok
}
