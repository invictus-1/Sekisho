// SPDX-License-Identifier: GPL-3.0-only

//! Everything that only Windows has.
pub mod devices;
pub mod pipe;
pub mod record;
pub mod service;
pub mod setup;
pub mod sound;
#[cfg(test)] mod setup_test;

use windows_sys::Win32::{Foundation::*, Security::*, System::{SystemInformation::GetTickCount64, Threading::*}};

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
/// A text that ends with a zero, or with the buffer.
pub fn text(b: &[u16]) -> String { String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]) }
/// Texts that each end with a zero, and the last with two.
pub fn texts(b: &[u16]) -> Vec<String> { b.split(|&c| c == 0).take_while(|s| !s.is_empty()).map(String::from_utf16_lossy).collect() }
pub fn now() -> u64 { unsafe { GetTickCount64() } }
pub fn last() -> u32 { unsafe { GetLastError() } }

pub struct Handle(pub HANDLE);
unsafe impl Send for Handle {}
unsafe impl Sync for Handle {}
impl Drop for Handle { fn drop(&mut self) { if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE { unsafe { CloseHandle(self.0); } } } }

/// Whether this token belongs to an administrator who said yes. Without the yes an administrator's programs run as an ordinary person's.
pub unsafe fn said_yes(token: HANDLE) -> bool {
    let (mut e, mut n) = (TOKEN_ELEVATION { TokenIsElevated: 0 }, 0);
    if GetTokenInformation(token, TokenElevation, &mut e as *mut _ as _, size_of::<TOKEN_ELEVATION>() as u32, &mut n) == 0 || e.TokenIsElevated == 0 { return false; }
    let (mut sid, mut len, mut member) = ([0u8; 68], 68u32, 0);
    CreateWellKnownSid(WinBuiltinAdministratorsSid, std::ptr::null_mut(), sid.as_mut_ptr() as _, &mut len) != 0 && CheckTokenMembership(token, sid.as_mut_ptr() as _, &mut member) != 0 && member != 0
}
/// Whether this program itself runs with a yes.
pub fn with_rights() -> bool {
    unsafe {
        let (mut t, mut d) = (std::ptr::null_mut(), std::ptr::null_mut());
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY | TOKEN_DUPLICATE, &mut t) == 0 { return false; }
        let t = Handle(t);
        if DuplicateToken(t.0, SecurityIdentification, &mut d) == 0 { return false; }
        said_yes(Handle(d).0)
    }
}
