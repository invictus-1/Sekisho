// SPDX-License-Identifier: GPL-3.0-only

//! Plays a locked video with sound, in a small window of its own inside of ours. Windows' own player reads it through us, piece by piece: no ordinary file is ever made of it.
use crate::{seal::Sealed, stream}; use std::{ptr::null_mut, sync::{atomic::{AtomicBool, Ordering::SeqCst}, Arc, Mutex}};
use windows::{core::*, Win32::{Foundation::RECT, Media::MediaFoundation::*, System::Com::*}}; use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};
#[implement(IMFMediaEngineNotify)]
struct Ear { call: Box<dyn Fn() + Send + Sync>, bad: Arc<AtomicBool>, ready: Arc<AtomicBool> }
impl IMFMediaEngineNotify_Impl for Ear_Impl { fn EventNotify(&self, e: u32, _: usize, _: u32) -> Result<()> { match MF_MEDIA_ENGINE_EVENT(e as i32) { MF_MEDIA_ENGINE_EVENT_ERROR => self.bad.store(true, SeqCst), MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY => self.ready.store(true, SeqCst), MF_MEDIA_ENGINE_EVENT_ENDED | MF_MEDIA_ENGINE_EVENT_PAUSE | MF_MEDIA_ENGINE_EVENT_PLAYING | MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA => {} _ => return Ok(()) } (self.call)(); Ok(()) } }
pub struct Player { e: IMFMediaEngine, h: HWND, at: (i32, i32, i32, i32), bad: Arc<AtomicBool>, ready: Arc<AtomicBool> }
impl Player {
    /// It stands still at the beginning until somebody starts it. Belongs to the thread of the window.
    pub fn new(up: HWND, f: &Arc<Mutex<Sealed>>, quiet: bool, call: impl Fn() + Send + Sync + 'static) -> Result<Player> { unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); MFStartup(MF_VERSION, MFSTARTUP_FULL)?; let c = windows_sys::w!("STATIC"); let h = CreateWindowExW(0, c, windows_sys::w!(""), WS_CHILD, 0, 0, 16, 16, up, null_mut(), null_mut(), std::ptr::null()); if h.is_null() { return Err(Error::from_thread()); }
        let (bad, ready) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false))); let ear: IMFMediaEngineNotify = Ear { call: Box::new(call), bad: bad.clone(), ready: ready.clone() }.into();
        let made = (|| -> Result<IMFMediaEngine> { let mut a = None; MFCreateAttributes(&mut a, 3)?; let a = a.ok_or(Error::empty())?; a.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &ear)?; a.SetUINT64(&MF_MEDIA_ENGINE_PLAYBACK_HWND, h as u64)?; /* BGRA, 8 bits each */ a.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, 87)?;
            let k: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?; let e = k.CreateInstance(0, &a)?; if quiet { e.SetMuted(true)?; } e.SetAutoPlay(false)?; e.cast::<IMFMediaEngineEx>()?.SetSourceFromByteStream(&stream::of(f)?, &BSTR::from("video.mp4"))?; Ok(e) })();
        match made { Ok(e) => Ok(Player { e, h, at: (0, 0, 0, 0), bad, ready }), Err(e) => { DestroyWindow(h); Err(e) } }
    } }
    pub fn place(&mut self, x: i32, y: i32, w: i32, h: i32) { if self.at == (x, y, w, h) { return; } self.at = (x, y, w, h); unsafe { SetWindowPos(self.h, null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE); if let Ok(e) = self.e.cast::<IMFMediaEngineEx>() { let _ = e.UpdateVideoStream(None, Some(&RECT { left: 0, top: 0, right: w, bottom: h }), None); } } }
    /// Only once there is a picture in it: an empty one would be a hole in the page.
    pub fn show(&self, on: bool) { let on = on && self.ready(); unsafe { if (IsWindowVisible(self.h) != 0) != on { ShowWindow(self.h, if on { SW_SHOWNA } else { SW_HIDE }); } } }
    pub fn ready(&self) -> bool { self.ready.load(SeqCst) } pub fn bad(&self) -> bool { self.bad.load(SeqCst) }
    pub fn plays(&self) -> bool { unsafe { !self.e.IsPaused().as_bool() && !self.e.IsEnded().as_bool() } }
    pub fn turn(&self) { unsafe { let _ = if self.plays() { self.e.Pause() } else { self.e.Play() }; } }
    /// At its end Windows still counts it as playing, and a jump back would set it going by itself. So it is paused there.
    pub fn rest(&self) { unsafe { if self.e.IsEnded().as_bool() && !self.e.IsPaused().as_bool() { let _ = self.e.Pause(); } } }
    /// Seconds: where it is, and how long it is.
    pub fn time(&self) -> (f64, f64) { unsafe { let (a, b) = (self.e.GetCurrentTime(), self.e.GetDuration()); (if a.is_finite() { a } else { 0.0 }, if b.is_finite() { b } else { 0.0 }) } }
    pub fn go(&self, s: f64) { unsafe { let _ = self.e.SetCurrentTime(s.clamp(0.0, self.time().1)); } }
}
impl Drop for Player { fn drop(&mut self) { unsafe { let _ = self.e.Shutdown(); DestroyWindow(self.h); } } }

#[cfg(test)]
mod tests {
    use super::*; use crate::{cam::{Cam, To, Want}, seal, shelf}; use std::time::{Duration, Instant};
    /// A video that was locked while it was taken: it starts, moves on, jumps, and ends. Nothing is shown and nothing is heard.
    #[test] fn plays_what_is_locked() { unsafe {
        let d = seal::tests::dir("play"); let s = seal::Secret::new().unwrap(); let c = Cam::start(Want::default(), || {}); let wait = |f: &dyn Fn() -> bool, what: &str| { let t = Instant::now(); let mut m: MSG = std::mem::zeroed(); while !f() { assert!(t.elapsed().as_secs() < 15, "{what}"); while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 { DispatchMessageW(&m); } std::thread::sleep(Duration::from_millis(5)); } };
        wait(&|| c.told().frame.is_some(), "no picture"); c.record(To { path: d.join("a.mp4"), key: Some(s.public()) }, true); let t = Instant::now(); wait(&|| c.told().since.is_some(), "doesn't record"); println!("begins after {:?}", t.elapsed()); std::thread::sleep(Duration::from_millis(3000)); c.stop(); wait(&|| c.told().saved.is_some(), "not saved"); c.end();
        let v = shelf::list(&d, &s).0; let up = CreateWindowExW(0, windows_sys::w!("STATIC"), windows_sys::w!(""), WS_POPUP, 0, 0, 640, 360, null_mut(), null_mut(), null_mut(), std::ptr::null()); let mut p = Player::new(up, &shelf::stream(&v[0].path, &s).unwrap(), true, || {}).unwrap(); p.place(0, 0, 640, 360);
        wait(&|| p.ready() || p.bad(), "never ready"); assert!(!p.bad()); let (a, long) = p.time(); assert!(a < 0.1 && (2.0..4.0).contains(&long) && !p.plays(), "{a} {long}"); p.turn(); wait(&|| p.time().0 > 0.4, "stands still"); p.turn(); wait(&|| !p.plays(), "doesn't stop"); p.go(long - 0.3); wait(&|| p.time().0 > long - 0.5, "doesn't jump"); p.turn(); wait(&|| !p.plays(), "doesn't end");
        // Back from the end: it rests there until somebody plays it.
        p.rest(); p.go(0.5); wait(&|| p.time().0 < 1.0, "doesn't jump back"); let t = Instant::now(); wait(&|| t.elapsed().as_millis() > 600, ""); assert!(!p.plays() && p.time().0 < 0.7, "{:?}", p.time()); p.turn(); wait(&|| p.time().0 > 1.0, "doesn't go on"); drop(p); DestroyWindow(up); std::fs::remove_dir_all(&d).unwrap();
    } }
}
