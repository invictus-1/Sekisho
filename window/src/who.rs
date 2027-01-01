// SPDX-License-Identifier: GPL-3.0-only

//! Who uses the camera and the microphone now, by Windows' own word. Looks only; takes no picture and no sound.
use std::{collections::HashMap, sync::{atomic::{AtomicBool, Ordering::SeqCst}, Mutex}, time::Duration};
use windows::{core::*, Win32::{Media::{Audio::*, MediaFoundation::*}, System::Com::*}};
use windows_sys::Win32::{Foundation::CloseHandle, Storage::FileSystem::*, System::Threading::*};

/// Camera by camera, the programs that get pictures from it.
static CAMERA: Mutex<Option<HashMap<String, Vec<u32>>>> = Mutex::new(None);
/// Windows couldn't be asked. That isn't the same as nobody.
static BLIND: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];
pub fn blind() -> [bool; 2] { [BLIND[0].load(SeqCst), BLIND[1].load(SeqCst)] }
static MICROPHONE: Mutex<Vec<u32>> = Mutex::new(Vec::new());
/// Only then there is anybody to look for.
pub static LISTEN: AtomicBool = AtomicBool::new(false);

pub fn camera() -> Vec<u32> { let mut v: Vec<u32> = CAMERA.lock().unwrap_or_else(|e| e.into_inner()).iter().flatten().flat_map(|c| c.1.clone()).collect(); v.sort(); v.dedup(); v }
/// Every camera went off. Windows says nothing then about who was cut off (seen with a real one), so they would stay for good. Was there anybody?
pub fn cut() -> bool { CAMERA.lock().unwrap_or_else(|e| e.into_inner()).take().is_some_and(|c| c.values().any(|v| !v.is_empty())) }
pub fn microphone() -> Vec<u32> { MICROPHONE.lock().unwrap_or_else(|e| e.into_inner()).clone() }

#[implement(IMFSensorActivitiesReportCallback)]
struct Told(Box<dyn Fn() + Send + Sync>);
impl IMFSensorActivitiesReportCallback_Impl for Told_Impl { fn OnActivitiesReport(&self, r: Ref<IMFSensorActivitiesReport>) -> Result<()> { unsafe {
    let r = r.ok()?;
    for i in 0..r.GetCount()? {
        let (d, mut b, mut n) = (r.GetActivityReport(i)?, [0u16; 512], 0); let _ = d.GetSymbolicLink(&mut b, &mut n); let name = sekisho::win::text(&b); let mut v = vec![];
        for j in 0..d.GetProcessCount()? { let p = d.GetProcessActivity(j)?; if p.GetStreamingState()?.as_bool() { v.push(p.GetProcessId()?); } }
        CAMERA.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(name, v);
    }
    (self.0)(); Ok(())
} } }

unsafe fn listeners() -> Result<Vec<u32>> {
    let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?; let c = e.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?; let mut v = vec![];
    for i in 0..c.GetCount()? {
        // One that goes away in between doesn't hide the others.
        let Ok(l) = c.Item(i).and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)).and_then(|m| m.GetSessionEnumerator()) else { continue };
        for k in 0..l.GetCount()? { let Ok(s) = l.GetSession(k) else { continue }; if s.GetState() == Ok(AudioSessionStateActive) { if let Ok(p) = s.cast::<IAudioSessionControl2>().and_then(|s| s.GetProcessId()) { v.push(p); } } }
    }
    v.sort(); v.dedup(); Ok(v)
}
/// Looks as long as the program runs, and calls when it is different.
pub fn watch(call: impl Fn() + Send + Sync + Clone + 'static) {
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let _ = MFStartup(MF_VERSION, MFSTARTUP_LITE);
        let told: IMFSensorActivitiesReportCallback = Told(Box::new(call.clone())).into(); let mut m: Option<IMFSensorActivityMonitor> = None;
        loop {
            if m.is_none() { m = MFCreateSensorActivityMonitor(&told).and_then(|m| m.Start().map(|_| m)).ok(); }
            let was = blind(); let now = if LISTEN.load(SeqCst) { let l = listeners(); BLIND[1].store(l.is_err(), SeqCst); l.unwrap_or_default() } else { vec![] }; BLIND[0].store(m.is_none(), SeqCst); if blind() != was { call(); }
            let new = { let mut old = MICROPHONE.lock().unwrap_or_else(|e| e.into_inner()); let new = *old != now; *old = now; new }; if new { call(); }
            std::thread::sleep(Duration::from_millis(if LISTEN.load(SeqCst) { 250 } else { 1000 }));
        }
    });
}

/// Signs that can't be seen, or turn the words around them to hide what a file is.
pub fn odd(c: char) -> bool { c.is_control() || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{2028}' | '\u{2029}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}') }
/// A program's path, and the name it gives itself. That name proves nothing, so the path is always shown with it.
pub fn program(pid: u32) -> (String, String) {
    let path = unsafe { let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid); let (mut b, mut n) = (vec![0u16; 1024], 1024u32); let ok = !h.is_null() && QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n) != 0; if !h.is_null() { CloseHandle(h); } if ok { String::from_utf16_lossy(&b[..n as usize]) } else { String::new() } };
    if path.is_empty() { return (format!("program {pid}"), crate::fill!("Program {n}", n = pid)); }
    let file: String = path.rsplit('\\').next().unwrap_or("").chars().filter(|c| !odd(*c)).collect(); let name = says(&path).filter(|s| !s.is_empty()).unwrap_or(file); (path, name)
}
fn says(path: &str) -> Option<String> { unsafe {
    let w = sekisho::win::wide(path); let n = GetFileVersionInfoSizeW(w.as_ptr(), std::ptr::null_mut()); if n == 0 || n > 1 << 20 { return None; }
    let mut b = vec![0u8; n as usize]; if GetFileVersionInfoW(w.as_ptr(), 0, n, b.as_mut_ptr() as _) == 0 { return None; }
    let get = |q: &str| { let (w, mut p, mut l) = (sekisho::win::wide(q), std::ptr::null_mut(), 0u32); (VerQueryValueW(b.as_ptr() as _, w.as_ptr(), &mut p, &mut l) != 0 && l > 0).then(|| std::slice::from_raw_parts(p as *const u16, l as usize)) };
    let t = get(r"\VarFileInfo\Translation").filter(|t| t.len() >= 2).map_or((0x409, 0x4b0), |t| (t[0], t[1]));
    get(&format!(r"\StringFileInfo\{:04x}{:04x}\FileDescription", t.0, t.1)).map(|s| sekisho::win::text(s).chars().filter(|c| !odd(*c)).take(80).collect::<String>().trim().to_string())
} }
#[cfg(test)]
#[test]
fn cut_off_is_gone() { *CAMERA.lock().unwrap() = Some(HashMap::from([("a".into(), vec![7, 9]), ("b".into(), vec![7])])); assert_eq!(camera(), [7, 9]); assert!(cut()); assert!(camera().is_empty() && !cut()); }
#[cfg(test)]
#[test]
fn knows_this_program() { let (p, n) = program(std::process::id()); assert!(p.to_lowercase().ends_with(".exe") && !n.is_empty()); assert!(odd('\u{202e}') && !odd('関')); assert_eq!(program(3).1, "Program 3"); assert_eq!(says(r"C:\Windows\System32\cmd.exe").as_deref(), Some("Windows Command Processor")); }
