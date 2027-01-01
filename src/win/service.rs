// SPDX-License-Identifier: GPL-3.0-only

//! The service: keeps the gate. It starts closed. It opens when somebody with a yes asks, closes when the time is over, and
//! switches off whatever is plugged in or switched on meanwhile. It starts no programs, loads nothing but Windows' own
//! parts, and never goes online.
use super::{devices, now, pipe, record, sound, wide, Handle};
use crate::gate::{step, Calm, Gate, Kind, Order, Quarrel, Stands, Step, What, KINDS};
use std::{ffi::c_void, ptr::{null, null_mut}, sync::{atomic::{AtomicPtr, AtomicU32, Ordering::SeqCst}, mpsc}, time::{Duration, Instant}};
use windows_sys::{core::PWSTR, Win32::{Devices::DeviceAndDriverInstallation::*, Foundation::*, Storage::FileSystem::DELETE, System::{Services::*, Threading::*}, UI::WindowsAndMessaging::PBT_APMSUSPEND}};

pub const NAME: &str = "SekishoGate";
static STOP: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
/// Something was plugged in, switched on or off, or asked.
static WAKE: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static STATUS: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
/// How often somebody else had switched something on while the gate was closed.
static OTHERS: AtomicU32 = AtomicU32::new(0);

/// Somebody asked to close without the pipe: 1 the camera, 2 the microphone.
static CLOSE: AtomicU32 = AtomicU32::new(0);
/// Added to those: Windows' own way to tell a service something. Other programs can crowd the pipe, but not this.
const SHUT: u32 = 128;

/// Started by Windows only. False when it was started by hand.
pub fn run() -> bool { let mut n = wide(NAME); let t = [SERVICE_TABLE_ENTRYW { lpServiceName: n.as_mut_ptr(), lpServiceProc: Some(main) }, SERVICE_TABLE_ENTRYW { lpServiceName: null_mut(), lpServiceProc: None }]; unsafe { StartServiceCtrlDispatcherW(t.as_ptr()) != 0 } }

fn say(state: u32, code: u32) {
    let s = SERVICE_STATUS { dwServiceType: SERVICE_WIN32_OWN_PROCESS, dwCurrentState: state, dwControlsAccepted: if state == SERVICE_RUNNING { SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN | SERVICE_ACCEPT_POWEREVENT } else { 0 }, dwWin32ExitCode: code, dwServiceSpecificExitCode: 0, dwCheckPoint: 0, dwWaitHint: 10_000 };
    unsafe { SetServiceStatus(STATUS.load(SeqCst) as _, &s); }
}
unsafe extern "system" fn told(what: u32, how: u32, _: *mut c_void, _: *mut c_void) -> u32 { match what { SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => { SetEvent(STOP.load(SeqCst)); 0 }
    129..=131 => { CLOSE.fetch_or(what - SHUT, SeqCst); SetEvent(WAKE.load(SeqCst)); 0 }
    // Asleep it closes, and after waking it looks at once: the clock of a waiting program stands still meanwhile.
    SERVICE_CONTROL_POWEREVENT => { if how == PBT_APMSUSPEND { CLOSE.fetch_or(3, SeqCst); } SetEvent(WAKE.load(SeqCst)); 0 } SERVICE_CONTROL_INTERROGATE => 0, _ => ERROR_CALL_NOT_IMPLEMENTED } }
unsafe extern "system" fn changed(_: HCMNOTIFICATION, _: *const c_void, _: CM_NOTIFY_ACTION, _: *const CM_NOTIFY_EVENT_DATA, _: u32) -> u32 { SetEvent(WAKE.load(SeqCst)); 0 }

/// What the service never needs, it can't do any more: start programs, make code while it runs, load parts that aren't Windows' own.
unsafe fn harden() {
    let set = |p, f: u32| SetProcessMitigationPolicy(p, &f as *const u32 as _, 4);
    set(ProcessDynamicCodePolicy, 1); set(ProcessExtensionPointDisablePolicy, 1); set(ProcessSignaturePolicy, 1); set(ProcessImageLoadPolicy, 0b111); set(ProcessChildProcessPolicy, 1); set(ProcessStrictHandleCheckPolicy, 0b11);
}

unsafe extern "system" fn main(_: u32, _: *mut PWSTR) {
    let n = wide(NAME); let h = RegisterServiceCtrlHandlerExW(n.as_ptr(), Some(told), null()); if h.is_null() { return; }
    STATUS.store(h as _, SeqCst); harden();
    let (stop, wake) = (CreateEventW(null(), 1, 0, null()), CreateEventW(null(), 0, 0, null()));
    if stop.is_null() || wake.is_null() { return say(SERVICE_STOPPED, ERROR_OUTOFMEMORY); }
    STOP.store(stop, SeqCst); WAKE.store(wake, SeqCst); say(SERVICE_START_PENDING, 0);
    let mut f: CM_NOTIFY_FILTER = std::mem::zeroed(); f.cbSize = size_of::<CM_NOTIFY_FILTER>() as u32; f.Flags = CM_NOTIFY_FILTER_FLAG_ALL_DEVICE_INSTANCES; f.FilterType = CM_NOTIFY_FILTER_TYPE_DEVICEINSTANCE;
    let mut watch = null_mut(); let watching = CM_Register_Notification(&f, null(), Some(changed), &mut watch) == CR_SUCCESS;
    // First closed, then it says that it runs.
    let (mut gate, mut quarrel, mut calm, mut failed) = (Gate::default(), Quarrel::default(), Calm::default(), false); settle(&gate, &mut quarrel, &mut calm, &mut failed);
    let (ask, orders) = mpsc::channel::<(Order, mpsc::Sender<String>)>();
    std::thread::spawn(move || {
        // While somebody else has the name nobody can ask, and it stays closed.
        let p = loop { match pipe::Pipe::new() { Some(p) => break p, None => std::thread::sleep(Duration::from_secs(1)) } };
        loop { p.serve(|o| { let (a, b) = mpsc::channel(); if ask.send((o, a)).is_err() { return "gone".into(); } SetEvent(WAKE.load(SeqCst)); b.recv_timeout(Duration::from_secs(30)).unwrap_or_else(|_| "late".into()) }); }
    });
    say(SERVICE_RUNNING, 0); let all = [stop, wake];
    let last = record::past(); for k in KINDS { if last.iter().rev().find(|p| p.kind == k && p.what != What::Meddled && p.what != What::Stuck).is_some_and(|p| matches!(p.what, What::Opened(_))) { record::happened(k, What::Began); } }
    let (mut was, mut stuck) = ([false; 2], false);
    loop {
        // Without Windows' word about new devices, and while something wouldn't go off, it looks by itself.
        let soonest = if KINDS.iter().any(|&k| was[k as usize] && gate.left(k, now()).is_none()) { 0 } else if failed || quarrel.busy(now()) { 3_000 } else if watching { 300_000 } else { 5_000 };
        let wait = gate.next(now()).unwrap_or(u64::MAX).min(soonest) as u32 + 1;
        match WaitForMultipleObjects(2, all.as_ptr(), 0, wait) { WAIT_OBJECT_0 => break, WAIT_FAILED => break, _ => {} }
        let mut waiting = vec![]; let close = |gate: &mut Gate, was: &mut [bool; 2], camera, microphone| { for (k, this) in KINDS.into_iter().zip([camera, microphone]) { if this && gate.left(k, now()).is_some() { record::happened(k, What::Closed); was[k as usize] = false; } } gate.close(camera, microphone); };
        while let Ok((o, back)) = orders.try_recv() {
            match o {
                Order::Close { camera, microphone } => close(&mut gate, &mut was, camera, microphone),
                Order::Open { camera, microphone, minutes } => { if microphone { calm = Calm::default(); } gate.open(camera, microphone, minutes, now()); for (k, this) in KINDS.into_iter().zip([camera, microphone]) { if this { record::happened(k, What::Opened(minutes)); } } }
                Order::Status => {}
            }
            waiting.push(back);
        }
        // After the orders, so an opening that came at the same time doesn't win.
        let c = CLOSE.swap(0, SeqCst); if c != 0 { close(&mut gate, &mut was, c & 1 != 0, c & 2 != 0); }
        if waiting.is_empty() && WaitForSingleObject(stop, 250) == WAIT_OBJECT_0 { break; }        // a device brings several changes at once
        let t = settle(&gate, &mut quarrel, &mut calm, &mut failed);
        for k in KINDS {
            // As it was when the devices were looked at: if the time ran out since then, the next round comes at once.
            let open = gate.left(k, t).is_some(); if was[k as usize] && !open { record::happened(k, What::Over); } was[k as usize] = open;
        }
        // Once each time it begins, not every 3 seconds.
        if failed && !stuck { for k in KINDS { if gate.left(k, now()).is_none() && devices::here(k).iter().any(|i| devices::stands(i) == Stands::On) { record::happened(k, What::Stuck); stuck = true; } } } stuck &= failed;
        for w in waiting { let _ = w.send(tell(&gate)); }
    }
    if !watch.is_null() { CM_Unregister_Notification(watch); }
    say(SERVICE_STOPPED, 0);        // what is off stays off; only the setup and the way back switch it on
}

/// Brings every device to where it belongs.
fn settle(gate: &Gate, quarrel: &mut Quarrel, calm: &mut Calm, failed: &mut bool) -> u64 {
    let before = *failed; *failed = !sound::back(); let t = now();        // after a crash in the middle of it
    for k in KINDS {
        let open = gate.left(k, t).is_some();
        let ours: Vec<String> = record::all().into_iter().filter(|(_, x)| *x == k).map(|(i, _)| i).collect();
        let mut them = ours.clone(); if !open { them.extend(devices::here(k).into_iter().filter(|i| !ours.iter().any(|o| o.eq_ignore_ascii_case(i)))); }
        let mut close = vec![];
        for id in them {
            let mine = ours.contains(&id);
            match step(open, devices::stands(&id), mine) {
                Step::Nothing => {}
                // Not written down means not switched off: it must always be possible to put it back.
                Step::NoteAndOff => if record::put(&id, k) { close.push(id); } else { *failed = true; },
                Step::OffAgain => if quarrel.may(&id, t) { if !before { OTHERS.fetch_add(1, SeqCst); record::happened(k, What::Meddled); } close.push(id); } else { *failed = true; },
                Step::Back => if devices::on(&id) { record::strike(&id); } else { *failed = true; },
            }
        }
        if !close.is_empty() && !shut(k, &close, calm) { *failed = true; }
    }
    // A part that went off while the sound wasn't allowed to stop: whoever listened there is cut off as soon as it is.
    if calm.owes && gate.left(Kind::Microphone, t).is_some() { calm.owes = false; }
    if calm.owes { if calm.may(now()) { let (quiet, heard) = (sound::pause(), sound::back()); calm.went(quiet && heard, now()); } *failed |= calm.owes; } t
}
/// Switches these off. Whoever listens to a microphone is cut off. True once all of them are off and the sound is back.
fn shut(k: Kind, ids: &[String], calm: &mut Calm) -> bool {
    let all = || ids.iter().filter(|i| !devices::off(i)).count() == 0;
    if k == Kind::Camera { return all(); }
    // With a listener the sound stops first: a refusal leaves "restart needed" behind. Without one nobody notices anything.
    // Where only a part goes off, nothing would tell whether somebody goes on listening. So there it always stops.
    let (may, part) = (calm.may(now()), ids.iter().any(|i| devices::part(i))); if !(may && (part || sound::listened())) { if all() { calm.owes |= part; return true; } if !may { return false; } }
    ids.iter().for_each(|i| devices::unmark(i));
    let quiet = sound::pause(); let off = all(); let heard = sound::back();
    // A part that went off while the sound went on: whoever listened may still listen.
    let well = off && (quiet || !(part || calm.owes)); calm.went(well, now()); calm.owes |= off && part && !quiet; well && heard
}

/// One line for each: its name, open or closed, seconds left, how many we hold switched off, how many are on. Then how often others switched one on.
fn tell(gate: &Gate) -> String {
    let (t, held, mut s) = (now(), record::all(), String::new());
    for k in KINDS {
        let left = gate.left(k, t); let on = devices::here(k).iter().filter(|i| devices::stands(i) == Stands::On).count();
        s += &format!("{} {} {} {} {on}\n", k.name(), if left.is_some() { "open" } else { "closed" }, left.unwrap_or(0).div_ceil(1000), held.iter().filter(|(_, x)| *x == k).count());
    }
    s + &format!("others {}", OTHERS.load(SeqCst))
}

// ---- for the setup and the window ----

pub(super) struct Sc(pub(super) SC_HANDLE);
impl Drop for Sc { fn drop(&mut self) { if !self.0.is_null() { unsafe { CloseServiceHandle(self.0); } } } }
pub(super) fn open(name: &str, manager: u32, rights: u32) -> Option<(Sc, Sc)> { unsafe { let m = Sc(OpenSCManagerW(null(), null(), manager)); let n = wide(name); if m.0.is_null() { return None; } let s = Sc(OpenServiceW(m.0, n.as_ptr(), rights)); (!s.0.is_null()).then_some((m, s)) } }
pub(super) fn state(s: &Sc) -> Option<SERVICE_STATUS_PROCESS> { unsafe { let (mut p, mut n): (SERVICE_STATUS_PROCESS, u32) = (std::mem::zeroed(), 0); (QueryServiceStatusEx(s.0, SC_STATUS_PROCESS_INFO, &mut p as *mut _ as _, size_of::<SERVICE_STATUS_PROCESS>() as u32, &mut n) != 0).then_some(p) } }
/// The running service's program number.
pub fn number() -> Option<u32> { let (_m, s) = open(NAME, SC_MANAGER_CONNECT, SERVICE_QUERY_STATUS)?; state(&s).filter(|p| p.dwCurrentState == SERVICE_RUNNING).map(|p| p.dwProcessId) }
pub fn there() -> bool { open(NAME, SC_MANAGER_CONNECT, SERVICE_QUERY_STATUS).is_some() }
pub(super) fn until(s: &Sc, want: u32, end: Instant) -> bool { loop { match state(s) { Some(p) if p.dwCurrentState == want => return true, None => return false, _ if Instant::now() >= end => return false, _ => std::thread::sleep(Duration::from_millis(20)) } } }
fn seconds(n: u64) -> Instant { Instant::now() + Duration::from_secs(n) }

/// Closes without the pipe. Everybody signed in may do that, as with the pipe. It goes on by itself; look at the devices to know when it's done.
pub fn close(camera: bool, microphone: bool) -> bool { let Some((_m, s)) = open(NAME, SC_MANAGER_CONNECT, SERVICE_USER_DEFINED_CONTROL) else { return false }; let what = SHUT + camera as u32 + 2 * microphone as u32; what != SHUT && unsafe { let mut x = std::mem::zeroed(); ControlService(s.0, what, &mut x) != 0 } }
/// Stops it and waits until its program is gone. True when there is none any more, or none at all.
pub fn stop() -> bool {
    let Some((_m, s)) = open(NAME, SC_MANAGER_CONNECT, SERVICE_STOP | SERVICE_QUERY_STATUS) else { return !there() }; unsafe {
        let p = state(&s).map(|p| p.dwProcessId).filter(|&p| p != 0).map(|p| Handle(OpenProcess(PROCESS_SYNCHRONIZE, 0, p))); let mut x = std::mem::zeroed(); ControlService(s.0, SERVICE_CONTROL_STOP, &mut x);
        until(&s, SERVICE_STOPPED, seconds(25)) && p.is_none_or(|h| h.0.is_null() || WaitForSingleObject(h.0, 5_000) == WAIT_OBJECT_0)
    }
}
/// Puts it into Windows' list, or renews its entry: starts with Windows, as Windows itself, with three rights instead of all, and again after a crash.
pub fn enter(exe: &str) -> bool { unsafe {
    let m = Sc(OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT | SC_MANAGER_CREATE_SERVICE)); if m.0.is_null() { return false; }
    let (n, show, line) = (wide(NAME), wide("Sekisho Gate"), wide(&format!("\"{exe}\" service")));
    let mut s = Sc(CreateServiceW(m.0, n.as_ptr(), show.as_ptr(), SERVICE_ALL_ACCESS, SERVICE_WIN32_OWN_PROCESS, SERVICE_AUTO_START, SERVICE_ERROR_NORMAL, line.as_ptr(), null(), null_mut(), null(), null(), null()));
    if s.0.is_null() {
        if GetLastError() != ERROR_SERVICE_EXISTS { return false; }
        s = Sc(OpenServiceW(m.0, n.as_ptr(), SERVICE_ALL_ACCESS)); let system = wide("LocalSystem");
        if s.0.is_null() || ChangeServiceConfigW(s.0, SERVICE_WIN32_OWN_PROCESS, SERVICE_AUTO_START, SERVICE_ERROR_NORMAL, line.as_ptr(), null(), null_mut(), null(), system.as_ptr(), null(), show.as_ptr()) == 0 { return false; }
    }
    let mut about = wide("Keeps the camera and the microphone switched off until you open the gate in Sekisho."); let d = SERVICE_DESCRIPTIONW { lpDescription: about.as_mut_ptr() }; ChangeServiceConfig2W(s.0, SERVICE_CONFIG_DESCRIPTION, &d as *const _ as _);
    let mut may: Vec<u16> = "SeLoadDriverPrivilege\0SeImpersonatePrivilege\0SeChangeNotifyPrivilege\0\0".encode_utf16().collect(); let r = SERVICE_REQUIRED_PRIVILEGES_INFOW { pmszRequiredPrivileges: may.as_mut_ptr() };
    let mut a = [1_000, 5_000, 30_000].map(|ms| SC_ACTION { Type: SC_ACTION_RESTART, Delay: ms }); let f = SERVICE_FAILURE_ACTIONSW { dwResetPeriod: 86_400, lpRebootMsg: null_mut(), lpCommand: null_mut(), cActions: 3, lpsaActions: a.as_mut_ptr() };
    ChangeServiceConfig2W(s.0, SERVICE_CONFIG_REQUIRED_PRIVILEGES_INFO, &r as *const _ as _) != 0 && ChangeServiceConfig2W(s.0, SERVICE_CONFIG_FAILURE_ACTIONS, &f as *const _ as _) != 0
} }
pub fn start() -> bool { let Some((_m, s)) = open(NAME, SC_MANAGER_CONNECT, SERVICE_START | SERVICE_QUERY_STATUS) else { return false }; unsafe { (StartServiceW(s.0, 0, null()) != 0 || GetLastError() == ERROR_SERVICE_ALREADY_RUNNING) && until(&s, SERVICE_RUNNING, seconds(30)) } }
/// Out of Windows' list.
pub fn leave() -> bool { let Some((_m, s)) = open(NAME, SC_MANAGER_CONNECT, DELETE) else { return !there() }; unsafe { DeleteService(s.0) != 0 || GetLastError() == ERROR_SERVICE_MARKED_FOR_DELETE } }
