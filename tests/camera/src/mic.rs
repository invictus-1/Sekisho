//! Reads a microphone for some seconds and says how much came. Counts only: no sound is kept, written or sent.
use std::{thread::sleep, time::{Duration, Instant}};
use windows::{core::*, Win32::{Devices::DeviceAndDriverInstallation::*, Devices::FunctionDiscovery::PKEY_Device_FriendlyName, Media::Audio::*, System::Com::*}};

unsafe fn all() -> Result<Vec<(String, IMMDevice)>> {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?; let c = e.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
    (0..c.GetCount()?).map(|i| { let d = c.Item(i)?; let n = d.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_FriendlyName)?.to_string(); Ok((n, d)) }).collect()
}
unsafe fn find(name: &str) -> Result<IMMDevice> {
    let a = all()?; if let Some((_, d)) = a.iter().find(|(n, _)| n == name) { return Ok(d.clone()); }
    Err(Error::new(HRESULT(0x80070490u32 as i32), format!("no such microphone; there are: [{}]", a.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(", "))))
}
pub fn read(s: u64, name: &str) -> String {
    let (t, mut n, mut last, mut sound) = (Instant::now(), 0u32, 0, false);
    match unsafe { read_(s, name, &t, &mut n, &mut last, &mut sound) } {
        Ok(()) => format!("OK, {n} pieces in {s} s, last after {last} ms, real sound: {sound}"),
        Err(e) => format!("REFUSED after {n} pieces, last piece at {last} ms, {} ms, real sound: {sound}: {:#x} {}", t.elapsed().as_millis(), e.code().0, e.message()),
    }
}
unsafe fn read_(s: u64, name: &str, t: &Instant, n: &mut u32, last: &mut u128, sound: &mut bool) -> Result<()> {
    let c: IAudioClient = find(name)?.Activate(CLSCTX_ALL, None)?; let f = c.GetMixFormat()?; let wide = (*f).nBlockAlign as usize;
    c.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 2_000_000, 0, f, None)?; let r: IAudioCaptureClient = c.GetService()?; c.Start()?;
    while t.elapsed().as_secs() < s {
        while r.GetNextPacketSize()? > 0 {
            let (mut p, mut k, mut g) = (std::ptr::null_mut(), 0, 0); r.GetBuffer(&mut p, &mut k, &mut g, None, None)?;
            // Only whether anything but silence came; then it is given back unread.
            if !*sound && g & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 == 0 { *sound = std::slice::from_raw_parts(p, k as usize * wide).iter().any(|b| *b != 0); }
            r.ReleaseBuffer(k)?; *n += 1; *last = t.elapsed().as_millis();
        }
        sleep(Duration::from_millis(5));
    }
    c.Stop()
}
/// Who records from it, by Windows' own list; a line whenever it changes.
pub fn who(s: u64, name: &str) { if let Err(e) = unsafe { who_(s, name) } { println!("who ends: {:#x} {}", e.code().0, e.message()); } }
unsafe fn who_(s: u64, name: &str) -> Result<()> {
    let (t, mut before) = (Instant::now(), String::from("-")); let d = find(name)?;
    while t.elapsed().as_secs() < s {
        let l = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?.GetSessionEnumerator()?; let mut now = vec![];
        for i in 0..l.GetCount()? { let x = l.GetSession(i)?; if x.GetState()? == AudioSessionStateActive { now.push(x.cast::<IAudioSessionControl2>()?.GetProcessId()?.to_string()); } }
        let now = now.join(" "); if now != before { println!("who {} ms: recording now: [{now}]", t.elapsed().as_millis()); before = now; }
        sleep(Duration::from_millis(50));
    }
    Ok(())
}
/// The same call the lock makes (src/win/devices.rs, `off`), and what Windows answers. 0 is "done", 23 "refused, in use".
pub fn off(id: &str) { unsafe {
    let (mut d, t) = (0, Instant::now()); let f = CM_Locate_DevNodeW(&mut d, &HSTRING::from(id), CM_LOCATE_DEVNODE_NORMAL); if f != CR_SUCCESS { return println!("not found: {}", f.0); }
    let r = CM_Disable_DevNode(d, CM_DISABLE_PERSIST | CM_DISABLE_UI_NOT_OK); let (mut s, mut p) = (CM_DEVNODE_STATUS_FLAGS(0), CM_PROB(0)); let q = CM_Get_DevNode_Status(&mut s, &mut p, d, 0);
    println!("answer {} after {} ms, status {} {:#x}, problem {}", r.0, t.elapsed().as_millis(), q.0, s.0, p.0);
} }
