// SPDX-License-Identifier: GPL-3.0-only

//! How the window asks the service: one short order, one short answer, one asker at a time.
//! The service asks Windows who is asking, never the asker. The asker makes sure it talks to the service, and lends it
//! nothing of its own rights (only its name can be read).
use super::{last, said_yes, service, wide, Handle};
use crate::gate::Order;
use std::{ptr::{null, null_mut}, time::Duration};
use windows_sys::Win32::{Foundation::*, Security::{Authorization::*, *}, Storage::FileSystem::*, System::{Pipes::*, Threading::*, IO::*}};

const NAME: &str = r"\\.\pipe\Sekisho-gate";
/// Windows itself: everything. People signed in at this PC: read and write, but not make another pipe of this name. Over the network: nobody.
const WHO: &str = "D:P(D;;GA;;;NU)(A;;GA;;;SY)(A;;0x12018b;;;IU)(A;;0x12018b;;;BA)";
const ASK: u32 = 0x12018b;
const LONG: usize = 64;
/// How long an asker may take. After that it is the next one's turn.
const PATIENCE: u32 = 1000;

pub struct Pipe { h: Handle, e: Handle }
impl Pipe {
    /// The only one of its name. If somebody took the name before us, there is no pipe and the gate stays closed.
    pub fn new() -> Option<Pipe> { unsafe {
        let (w, mut sd) = (wide(WHO), null_mut());
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(w.as_ptr(), SDDL_REVISION_1, &mut sd, null_mut()) == 0 { return None; }
        let a = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd, bInheritHandle: 0 }; let n = wide(NAME);
        let h = CreateNamedPipeW(n.as_ptr(), PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, 1, 512, 512, 0, &a);
        LocalFree(sd); if h == INVALID_HANDLE_VALUE { return None; }
        let e = CreateEventW(null(), 1, 0, null()); (!e.is_null()).then(|| Pipe { h: Handle(h), e: Handle(e) })
    } }
    /// Starts something and waits for its end, at most this long. Nothing of it is left running afterwards.
    unsafe fn wait(&self, ms: u32, start: impl FnOnce(*mut OVERLAPPED) -> i32) -> Option<u32> {
        let mut o: OVERLAPPED = std::mem::zeroed(); o.hEvent = self.e.0; ResetEvent(self.e.0); let mut n = 0;
        if start(&mut o) == 0 { match last() { ERROR_IO_PENDING => {} ERROR_PIPE_CONNECTED => return Some(0), _ => return None } }
        if WaitForSingleObject(self.e.0, ms) != WAIT_OBJECT_0 { CancelIoEx(self.h.0, &o); GetOverlappedResult(self.h.0, &o, &mut n, 1); return None; }
        (GetOverlappedResult(self.h.0, &o, &mut n, 0) != 0).then_some(n)
    }
    /// Whether the one at the other end is an administrator who said yes.
    unsafe fn yes(&self) -> bool {
        if ImpersonateNamedPipeClient(self.h.0) == 0 { return false; }
        let mut t = null_mut(); let got = OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, 1, &mut t);
        if RevertToSelf() == 0 { std::process::abort(); }        // never go on as somebody else
        got != 0 && said_yes(Handle(t).0)
    }
    /// Serves one asker. `answer` gets only orders that the asker may give.
    pub fn serve(&self, answer: impl FnOnce(Order) -> String) { unsafe {
        if self.wait(INFINITE, |o| ConnectNamedPipe(self.h.0, o)).is_some() {
            let mut b = [0u8; LONG];
            if let Some(n) = self.wait(PATIENCE, |o| ReadFile(self.h.0, b.as_mut_ptr(), LONG as u32, null_mut(), o)) {
                let said = match Order::read(&b[..n as usize]) { None => "what".into(), Some(o) if o.needs_yes() && !self.yes() => "no".into(), Some(o) => answer(o) };
                if self.wait(PATIENCE, |o| WriteFile(self.h.0, said.as_ptr(), said.len() as u32, null_mut(), o)).is_some() { let _ = self.wait(PATIENCE, |o| ReadFile(self.h.0, b.as_mut_ptr(), 1, null_mut(), o)); }        // until it has read it and left
            }
        } else { std::thread::sleep(Duration::from_millis(200)); }
        DisconnectNamedPipe(self.h.0);
    } }
}

/// Asks the service. Nothing when it doesn't run or somebody else answers in its place.
pub fn ask(order: &str) -> Option<String> { unsafe {
    let n = wide(NAME);
    for _ in 0..20 {
        let h = CreateFileW(n.as_ptr(), ASK, 0, null(), OPEN_EXISTING, SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION, null_mut());
        if h == INVALID_HANDLE_VALUE { if last() == ERROR_PIPE_BUSY { WaitNamedPipeW(n.as_ptr(), 500); } else { std::thread::sleep(Duration::from_millis(100)); } continue; }
        let h = Handle(h); let mut p = 0;
        if GetNamedPipeServerProcessId(h.0, &mut p) == 0 || service::number() != Some(p) { return None; }
        let (mode, mut b, mut got) = (PIPE_READMODE_MESSAGE, [0u8; 512], 0);
        if SetNamedPipeHandleState(h.0, &mode, null(), null()) == 0 || WriteFile(h.0, order.as_ptr(), order.len() as u32, &mut got, null_mut()) == 0 || ReadFile(h.0, b.as_mut_ptr(), 512, &mut got, null_mut()) == 0 { return None; }
        return String::from_utf8(b[..got as usize].to_vec()).ok();
    }
    None
} }
