// SPDX-License-Identifier: GPL-3.0-only

//! What we switched off, so exactly that is switched on again. In the part of the registry only administrators can change,
//! and in plain sight, so it can be put back by hand without us.
use super::{text, texts, wide};
use crate::gate::Kind;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Foundation::*, System::Registry::*};

pub const KEY: &str = r"SOFTWARE\Sekisho\Gate\Off";
struct Key(HKEY);
impl Drop for Key { fn drop(&mut self) { unsafe { RegCloseKey(self.0); } } }
fn open(rights: u32) -> Option<Key> { let (k, mut h) = (wide(KEY), null_mut()); (unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, k.as_ptr(), 0, rights | KEY_WOW64_64KEY, &mut h) } == ERROR_SUCCESS).then(|| Key(h)) }

pub fn all() -> Vec<(String, Kind)> {
    let Some(k) = open(KEY_READ) else { return vec![] }; let mut v = vec![];
    for i in 0..1000 { unsafe {
        let (mut n, mut nl, mut d, mut dl) = ([0u16; 512], 512u32, [0u16; 32], 62u32);
        match RegEnumValueW(k.0, i, n.as_mut_ptr(), &mut nl, null(), null_mut(), d.as_mut_ptr() as _, &mut dl) { ERROR_SUCCESS => if let Some(kind) = Kind::read(&text(&d)) { v.push((text(&n), kind)); }, ERROR_NO_MORE_ITEMS => break, _ => {} }
    } }
    v
}
/// True only once it is written down.
pub fn put(id: &str, k: Kind) -> bool { unsafe {
    let (key, mut h) = (wide(KEY), null_mut());
    if RegCreateKeyExW(HKEY_LOCAL_MACHINE, key.as_ptr(), 0, null(), 0, KEY_READ | KEY_WRITE | KEY_WOW64_64KEY, null(), &mut h, null_mut()) != ERROR_SUCCESS { return false; }
    let (h, v, d) = (Key(h), wide(id), wide(k.name()));
    RegSetValueExW(h.0, v.as_ptr(), 0, REG_SZ, d.as_ptr() as _, d.len() as u32 * 2) == ERROR_SUCCESS && RegFlushKey(h.0) == ERROR_SUCCESS
} }
pub fn strike(id: &str) { if let Some(k) = open(KEY_WRITE) { let v = wide(id); unsafe { RegDeleteValueW(k.0, v.as_ptr()); } } }
/// The services stopped for a moment while a microphone goes off. Beside the list of devices, so it can be read by hand too.
const GATE: &str = r"SOFTWARE\Sekisho\Gate";
const SILENT: &str = "Silenced";
/// True only once it is written down.
pub fn silence(names: &[String]) -> bool { unsafe {
    let (key, mut h) = (wide(GATE), null_mut());
    if RegCreateKeyExW(HKEY_LOCAL_MACHINE, key.as_ptr(), 0, null(), 0, KEY_READ | KEY_WRITE | KEY_WOW64_64KEY, null(), &mut h, null_mut()) != ERROR_SUCCESS { return false; }
    let (h, v) = (Key(h), wide(SILENT)); let d: Vec<u16> = names.iter().flat_map(|n| wide(n)).chain([0]).collect();
    RegSetValueExW(h.0, v.as_ptr(), 0, REG_MULTI_SZ, d.as_ptr() as _, d.len() as u32 * 2) == ERROR_SUCCESS && RegFlushKey(h.0) == ERROR_SUCCESS
} }
pub fn silenced() -> Vec<String> { let (k, v, mut b, mut n) = (wide(GATE), wide(SILENT), [0u16; 2048], 4096); if unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, k.as_ptr(), v.as_ptr(), RRF_RT_REG_MULTI_SZ | RRF_SUBKEY_WOW6464KEY, null_mut(), b.as_mut_ptr() as _, &mut n) } == ERROR_SUCCESS { texts(&b) } else { vec![] } }
pub fn heard() { let (k, v) = (wide(GATE), wide(SILENT)); unsafe { RegDeleteKeyValueW(HKEY_LOCAL_MACHINE, k.as_ptr(), v.as_ptr()); } }

/// Everything of ours, once nothing is written down any more.
pub fn forget() -> bool { if !all().is_empty() || !silenced().is_empty() { return false; } let k = wide(r"SOFTWARE\Sekisho"); let r = unsafe { RegDeleteTreeW(HKEY_LOCAL_MACHINE, k.as_ptr()) }; r == ERROR_SUCCESS || r == ERROR_FILE_NOT_FOUND }

/// Everything back on. Returns what didn't come back; that stays written down.
pub fn give_back() -> Vec<String> { let mut left = vec![]; if !super::sound::back() { left.push("Windows' sound".into()); } for (id, _) in all() { if super::devices::on(&id) { strike(&id); } else { left.push(id); } } left }
