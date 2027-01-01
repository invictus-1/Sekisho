// SPDX-License-Identifier: GPL-3.0-only

//! A camera that exists only inside this program, for the tests: a landscape whose sun moves. Never part of what is given out.
#![allow(clippy::missing_safety_doc)]
use crate::path; use std::{sync::{atomic::*, Mutex}, time::{Duration, Instant}};
use windows::{core::*, Win32::{Foundation::S_OK, Media::MediaFoundation::*, Media::DirectShow::*, System::Com::StructuredStorage::PROPVARIANT}};
/// What build.ps1 looks for, so that this never gets out. A short name alone the compiler takes apart, and what nobody uses the linker leaves out.
static MARK: [u8; 46] = *b"SEKISHO-HAS-THE-MADE-UP-CAMERA-OF-THE-TESTS-IN";
const NONE: GUID = GUID::zeroed();
#[implement(IMFMediaStream)]
struct Stream { q: IMFMediaEventQueue, d: IMFStreamDescriptor, parent: Mutex<Option<IMFMediaSource>>, n: AtomicU32, size: Mutex<(usize, usize)>, still: Mutex<Vec<u8>>, t0: Instant }
/// Like a real one it keeps what it was told, whoever asks next: value and flags by number, those of the lens from 100 on.
pub static TOLD: Mutex<Vec<(i32, i32, i32)>> = Mutex::new(vec![]);
fn range(p: i32) -> Option<[i32; 5]> { match p { 0 => Some([0, 255, 1, 128, 2]), 7 => Some([2800, 6500, 10, 4600, 3]), 104 => Some([-11, -2, 1, -5, 3]), 106 => Some([0, 250, 5, 30, 3]), _ => None } }
pub fn told(p: i32) -> (i32, i32) { TOLD.lock().unwrap().iter().find(|t| t.0 == p).map_or_else(|| { let r = range(p).unwrap_or_default(); (r[3], if r[4] & 1 != 0 { 1 } else { 2 }) }, |t| (t.1, t.2)) }
#[implement(IMFMediaSource, IAMCameraControl, IAMVideoProcAmp)]
struct Source { q: IMFMediaEventQueue, pd: IMFPresentationDescriptor, s: ComObject<Stream>, seen: AtomicBool }
macro_rules! events { ($t:ident) => { impl IMFMediaEventGenerator_Impl for $t {
    fn GetEvent(&self, f: MEDIA_EVENT_GENERATOR_GET_EVENT_FLAGS) -> Result<IMFMediaEvent> { unsafe { self.q.GetEvent(f.0) } }
    fn BeginGetEvent(&self, c: Ref<IMFAsyncCallback>, s: Ref<IUnknown>) -> Result<()> { unsafe { self.q.BeginGetEvent(c.as_ref(), s.as_ref()) } }
    fn EndGetEvent(&self, r: Ref<IMFAsyncResult>) -> Result<IMFMediaEvent> { unsafe { self.q.EndGetEvent(r.as_ref()) } }
    fn QueueEvent(&self, m: u32, g: *const GUID, h: HRESULT, v: *const PROPVARIANT) -> Result<()> { unsafe { self.q.QueueEventParamVar(m, g, h, v) } }
} } }
events!(Stream_Impl); events!(Source_Impl);
impl IMFMediaStream_Impl for Stream_Impl {
    fn GetMediaSource(&self) -> Result<IMFMediaSource> { self.parent.lock().unwrap().clone().ok_or(MF_E_SHUTDOWN.into()) }
    fn GetStreamDescriptor(&self) -> Result<IMFStreamDescriptor> { Ok(self.d.clone()) }
    fn RequestSample(&self, token: Ref<IUnknown>) -> Result<()> { unsafe {
        let n = self.n.fetch_add(1, Ordering::Relaxed); let (w, h) = *self.size.lock().unwrap(); let due = Duration::from_micros(33_333) * n; if let Some(d) = due.checked_sub(self.t0.elapsed()) { std::thread::sleep(d.min(Duration::from_millis(40))); }
        // The small one is the one that gets cut off.
        if w == 640 && n > 45 { let v = PROPVARIANT::default(); return self.q.QueueEventParamVar(MEError.0 as u32, &NONE, HRESULT(0xc00d3ea2u32 as i32), &v); }
        let mut b = self.still.lock().unwrap(); if b.is_empty() { *b = scene(w, h); } let mut b = b.clone(); sun(&mut b, w, h, n); let more = told(0).0 - 128; if more != 0 { for y in &mut b[..w * h] { *y = (*y as i32 + more / 2).clamp(16, 235) as u8; } } let m = MFCreateMemoryBuffer(b.len() as u32)?; let mut p = std::ptr::null_mut(); m.Lock(&mut p, None, None)?; std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()); m.Unlock()?; m.SetCurrentLength(b.len() as u32)?;
        let s = MFCreateSample()?; s.AddBuffer(&m)?; s.SetSampleTime(MFGetSystemTime())?; s.SetSampleDuration(333_333)?; if let Some(t) = token.as_ref() { s.SetUnknown(&MFSampleExtension_Token, t)?; } self.q.QueueEventParamUnk(MEMediaSample.0 as u32, &NONE, S_OK, &s)
    } }
}
macro_rules! controls { ($t:ident, $from:literal) => { impl $t for Source_Impl {
    fn GetRange(&self, p: i32, a: *mut i32, b: *mut i32, c: *mut i32, d: *mut i32, e: *mut i32) -> Result<()> { let r = range(p + $from).ok_or(Error::from(HRESULT(0x80070490u32 as i32)))?; unsafe { (*a, *b, *c, *d, *e) = (r[0], r[1], r[2], r[3], r[4]); } Ok(()) }
    fn Set(&self, p: i32, v: i32, f: i32) -> Result<()> { let r = range(p + $from).ok_or(Error::from(HRESULT(0x80070490u32 as i32)))?; if v < r[0] || v > r[1] || f & r[4] == 0 { return Err(HRESULT(0x80070057u32 as i32).into()); } let mut t = TOLD.lock().unwrap(); t.retain(|t| t.0 != p + $from); t.push((p + $from, v, f)); Ok(()) }
    fn Get(&self, p: i32, v: *mut i32, f: *mut i32) -> Result<()> { range(p + $from).ok_or(Error::from(HRESULT(0x80070490u32 as i32)))?; unsafe { (*v, *f) = told(p + $from); } Ok(()) }
} } }
controls!(IAMCameraControl_Impl, 100); controls!(IAMVideoProcAmp_Impl, 0);
impl IMFMediaSource_Impl for Source_Impl {
    fn GetCharacteristics(&self) -> Result<u32> { Ok(MFMEDIASOURCE_IS_LIVE.0 as u32) }
    fn CreatePresentationDescriptor(&self) -> Result<IMFPresentationDescriptor> { unsafe { self.pd.Clone() } }
    fn Start(&self, _: Ref<IMFPresentationDescriptor>, _: *const GUID, v: *const PROPVARIANT) -> Result<()> { unsafe {
        if let Ok(f) = self.s.d.GetMediaTypeHandler()?.GetCurrentMediaType()?.GetUINT64(&MF_MT_FRAME_SIZE) { *self.s.size.lock().unwrap() = ((f >> 32) as usize, f as u32 as usize); }
        let s: IMFMediaStream = self.s.to_interface(); *self.s.parent.lock().unwrap() = Some(self.to_object().to_interface()); let e = if self.seen.swap(true, Ordering::SeqCst) { MEUpdatedStream } else { MENewStream };
        self.q.QueueEventParamUnk(e.0 as u32, &NONE, S_OK, &s)?; self.q.QueueEventParamVar(MESourceStarted.0 as u32, &NONE, S_OK, v)?; self.s.q.QueueEventParamVar(MEStreamStarted.0 as u32, &NONE, S_OK, v)
    } }
    fn Stop(&self) -> Result<()> { unsafe { let v = PROPVARIANT::default(); self.q.QueueEventParamVar(MESourceStopped.0 as u32, &NONE, S_OK, &v)?; self.s.q.QueueEventParamVar(MEStreamStopped.0 as u32, &NONE, S_OK, &v) } }
    fn Pause(&self) -> Result<()> { Err(MF_E_INVALID_STATE_TRANSITION.into()) }
    fn Shutdown(&self) -> Result<()> { unsafe { *self.s.parent.lock().unwrap() = None; let _ = self.s.q.Shutdown(); let _ = self.q.Shutdown(); Ok(()) } }
}
pub unsafe fn source() -> Result<IMFMediaSource> {
    std::hint::black_box(&MARK);
    let kind = |w: u64, h: u64| -> Result<IMFMediaType> { let t = MFCreateMediaType()?; t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?; t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?; t.SetUINT64(&MF_MT_FRAME_SIZE, w << 32 | h)?; t.SetUINT64(&MF_MT_FRAME_RATE, 30 << 32 | 1)?; t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, 1 << 32 | 1)?; t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?; t.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?; t.SetUINT32(&MF_MT_DEFAULT_STRIDE, w as u32)?; t.SetUINT32(&MF_MT_YUV_MATRIX, 1)?; Ok(t) };
    let (a, b) = (kind(1280, 720)?, kind(640, 360)?); let d = MFCreateStreamDescriptor(0, &[Some(a.clone()), Some(b)])?; d.GetMediaTypeHandler()?.SetCurrentMediaType(&a)?; let pd = MFCreatePresentationDescriptor(Some(&[Some(d.clone())]))?; pd.SelectStream(0)?;
    let s = ComObject::new(Stream { q: MFCreateEventQueue()?, d, parent: Mutex::new(None), n: AtomicU32::new(0), size: Mutex::new((1280, 720)), still: Mutex::new(vec![]), t0: Instant::now() }); Ok(Source { q: MFCreateEventQueue()?, pd, s, seen: AtomicBool::new(false) }.into())
}
fn yuv(c: u32) -> (u8, u8, u8) { let (r, g, b) = ((c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32); let y = 0.2126 * r + 0.7152 * g + 0.0722 * b; ((16.0 + y * 0.859) as u8, (128.0 + (b - y) / 1.8556 * 0.878) as u8, (128.0 + (r - y) / 1.5748 * 0.878) as u8) }
fn put(b: &mut [u8], w: usize, h: usize, x: usize, y: usize, c: u32, a: u32) { let (l, u, v) = yuv(c); let m = |o: &mut u8, n: u8| *o = ((*o as u32 * (255 - a) + n as u32 * a) / 255) as u8; m(&mut b[y * w + x], l); if x % 2 == 0 && y % 2 == 0 { let at = w * h + y / 2 * w + x; m(&mut b[at], u); m(&mut b[at + 1], v); } }
/// Hills in the evening.
pub fn scene(w: usize, h: usize) -> Vec<u8> {
    let mut b = vec![128u8; w * h * 3 / 2]; let mix = crate::gfx::blend;
    for y in 0..h { let t = y * 510 / h; let c = if t < 280 { mix(0xe9a77d, 0x3c5a78, (t * 255 / 280) as u32) } else { mix(0xf6d9a8, 0xe9a77d, ((t - 280).min(255)) as u32) }; for x in 0..w { put(&mut b, w, h, x, y, c, 255); } }
    for (d, c) in [("M0 360L150 240 260 320 400 170 560 330 680 260 800 340V580H0z", 0x6d6f8c), ("M400 170L352 222 384 214 404 232 428 212 452 222z", 0xf5efe8), ("M0 420Q200 340 420 410Q620 470 800 390V580H0z", 0x3f5566), ("M0 490Q240 420 480 480Q660 520 800 460V580H0z", 0x22343b)] { let k = w as f32 / 800.0; let m = path::fill(&path::map(&path::parse(d), |x, y| (x * k, (y - 75.0) * k)), w, h); for y in 0..h { for x in 0..w { let a = m[y * w + x] as u32; if a > 0 { put(&mut b, w, h, x, y, c, a); } } } }
    b
}
fn sun(b: &mut [u8], w: usize, h: usize, n: u32) { let (cx, cy, r) = ((w as i32 * 5 / 8) + (n % 120) as i32 * w as i32 / 640, h as i32 * 22 / 100, h as i32 / 14); for y in cy - r..=cy + r { for x in cx - r..=cx + r { if (x - cx).pow(2) + (y - cy).pow(2) <= r * r && x >= 0 && x < w as i32 && y >= 0 { put(b, w, h, x as usize, y as usize, 0xfff1cf, 255); } } } }
