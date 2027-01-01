// SPDX-License-Identifier: GPL-3.0-only

//! The camera itself: a live picture, photos, and video with sound. It runs in a thread of its own, only as long as
//! somebody looks at it, and lets go of the camera when that ends. Nothing is written but what was asked for.
use crate::{problem_list::Problem, problems::{note, Detail}, words::tr, hand::{Hand, Kind, Knob, Was}, seal::{self, Front, Public, Sealed}, stream}; use std::{path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering::SeqCst}, mpsc::*, Arc, Mutex, OnceLock}, time::{Duration, Instant}};
use windows::{core::*, Win32::{Foundation::RPC_E_CHANGED_MODE, Graphics::Imaging::*, Media::MediaFoundation::*, System::Com::{StructuredStorage::{CreateStreamOnHGlobal, PROPBAG2}, *}}};

/// A whole picture as the camera gives it: light for each point, colour for each four (NV12).
#[derive(Clone)]
pub struct Frame { pub w: usize, pub h: usize, pub b: Vec<u8>, /** Colours of high definition (BT.709), and light from 0 to 255 in place of 16 to 235. */ pub hd: bool, pub full: bool }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Default, PartialOrd, Ord)]
pub struct Size { pub w: u32, pub h: u32, pub fps: u32 }
#[derive(Clone, Default)]
pub struct Told {
    pub frame: Option<Arc<Frame>>, /** Largest first. */ pub sizes: Vec<Size>, pub size: Size, pub names: Vec<String>, pub name: String,
    pub since: Option<Instant>, /** It hears something, too. */ pub sound: bool, /** What was saved last, counted. */ pub saved: Option<(u32, PathBuf)>, /** Why it ended, or didn't save. */ pub fault: Option<&'static str>, pub over: bool,
    /** What can be set by hand, and how it stands. */ pub knobs: Vec<Knob>, /** What still has to be put back. */ pub owed: Vec<Was>, /** So many pictures of a burst or a time-lapse. */ pub taken: u32,
}
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Want { pub name: String, pub size: Size, /** What a run before couldn't put back, by the camera's name. */ pub owed: Vec<(String, Vec<Was>)> }
/// Where it goes. With a key it is locked: then `path` is only what it is called, and the file itself has a name that says nothing.
#[derive(Clone)]
pub struct To { pub path: PathBuf, pub key: Option<Public> }
impl From<PathBuf> for To { fn from(path: PathBuf) -> To { To { path, key: None } } }
impl To {
    /// The file it really becomes.
    fn real(&self) -> Result<PathBuf> { if self.key.is_none() { return Ok(self.path.clone()); } Ok(self.path.with_file_name(seal::name().map_err(|_| Error::from(E_FAIL))?)) }
    fn front(&self) -> Front { Front { name: self.path.file_name().unwrap_or_default().to_string_lossy().into(), at: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()), ..Front::default() } }
}
enum Order { Photo { to: To, png: bool, /** Only the sheet of paper in it, made straight. */ sheet: bool }, Record { to: To, sound: bool }, Burst { to: To, n: u32, png: bool }, Lapse { to: To, every: Duration }, /** No value: by itself. */ Set(Kind, Option<i32>), Stop, End }
pub struct Cam { told: Arc<Mutex<Told>>, tx: Sender<Order> }
impl Cam {
    /// Calls with every new picture, and when something else is new.
    pub fn start(want: Want, call: impl Fn() + Send + 'static) -> Cam {
        let (tx, rx) = channel(); let told = Arc::new(Mutex::new(Told::default())); let t = told.clone();
        std::thread::spawn(move || { let r = unsafe { run(&want, &rx, &t, &call) }; let mut o = lock(&t); o.over = true; o.frame = None; o.since = None; if let Err(e) = r { let c = e.code().0 as u32; if !matches!(c, 0x80070490 | 0xc00d3ea2 | 0xc00d3e85 | 0x8007001f | 0x80070037) { note(Problem::Camera, Detail::System(c as i32)); } o.fault = Some(why(&e)); } drop(o); call(); });
        Cam { told, tx }
    }
    pub fn told(&self) -> Told { lock(&self.told).clone() }
    pub fn photo(&self, to: impl Into<To>, png: bool) { let _ = self.tx.send(Order::Photo { to: to.into(), png, sheet: false }); }
    pub fn sheet(&self, to: impl Into<To>, png: bool) { let _ = self.tx.send(Order::Photo { to: to.into(), png, sheet: true }); }
    pub fn record(&self, to: impl Into<To>, sound: bool) { let _ = self.tx.send(Order::Record { to: to.into(), sound }); }
    /// So many pictures, as fast as they come, into a folder of their own.
    pub fn burst(&self, to: impl Into<To>, n: u32, png: bool) { self.anew(); let _ = self.tx.send(Order::Burst { to: to.into(), n, png }); }
    /// One picture every so often, played as a video with thirty a second.
    pub fn lapse(&self, to: impl Into<To>, every: Duration) { self.anew(); let _ = self.tx.send(Order::Lapse { to: to.into(), every }); }
    pub fn set(&self, k: Kind, v: Option<i32>) { if let Some(o) = lock(&self.told).knobs.iter_mut().find(|o| o.kind == k) { o.auto = v.is_none(); if let Some(v) = v { o.now = v; } } let _ = self.tx.send(Order::Set(k, v)); }
    fn anew(&self) { let mut o = lock(&self.told); if o.since.is_none() { o.taken = 0; } }
    /// Said where it says why something wasn't saved.
    pub fn refuse(&self, why: &'static str) { lock(&self.told).fault = Some(why); }
    pub fn stop(&self) { let _ = self.tx.send(Order::Stop); }
    /// Waits for nothing. What was recorded is finished first.
    pub fn end(&self) { let _ = self.tx.send(Order::End); }
}
impl Drop for Cam { fn drop(&mut self) { self.end(); } }
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
const NO_CAMERA: HRESULT = HRESULT(0x80070490u32 as i32);
fn why(e: &Error) -> &'static str { match e.code().0 as u32 {
    0x80070490 => tr("There is no camera."), 0x80070005 => tr("Windows' own privacy settings keep the camera from Sekisho."), 0xc00d3ea2 | 0xc00d3e85 | 0x8007001f | 0x80070037 => tr("The camera went off."),
    0xc00d3ea3 | 0xc00d3704 | 0x80070020 | 0x800700aa => tr("Another program holds the camera for itself."), 0x80070070 => tr("There is no room left on the drive."), _ => tr("The camera gave no picture.") } }
fn why_not(e: &Error) -> &'static str { note(Problem::Save, Detail::System(e.code().0)); match e.code().0 as u32 { 0x80070070 | 0x80070027 => tr("There is no room left on the drive."), 0x80070005 => tr("Windows doesn't let it save in that folder."), _ => tr("It couldn't be saved.") } }
type Saved = std::result::Result<PathBuf, &'static str>;

// ---- colours ----
/// One point as 0x00RRGGBB.
#[inline] fn rgb(y: i32, u: i32, v: i32, hd: bool, full: bool) -> u32 {
    let (k, off, rv, gu, gv, bu) = match (hd, full) { (true, false) => (1192, 16, 1836, 218, 546, 2163), (false, false) => (1192, 16, 1634, 401, 832, 2066), (true, true) => (1024, 0, 1613, 192, 479, 1900), (false, true) => (1024, 0, 1436, 352, 731, 1815) };
    let (c, u, v) = ((y - off) * k + 512, u - 128, v - 128); let f = |x: i32| (x >> 10).clamp(0, 255) as u32; f(c + rv * v) << 16 | f(c - gu * u - gv * v) << 8 | f(c + bu * u)
}
impl Frame {
    /// As large as it is shown. Four points are mixed for each, or a smaller picture would sparkle.
    pub fn shown(&self, w: usize, h: usize, mirror: bool) -> Vec<u32> {
        let mut out = vec![0u32; w * h]; if w == 0 || h == 0 || self.w < 2 || self.h < 2 { return out; }
        let parts = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 4); let rows = h.div_ceil(parts); let (yy, uv) = self.b.split_at(self.w * self.h);
        // Where each column comes from: the two points, and how much of the second.
        let cols: Vec<(usize, usize, i32)> = (0..w).map(|x| { let x = if mirror { w - 1 - x } else { x }; near(x, w, self.w) }).collect();
        std::thread::scope(|s| for (n, part) in out.chunks_mut(rows * w).enumerate() { let cols = &cols; s.spawn(move || for (i, row) in part.chunks_mut(w).enumerate() {
            let (a, b, t) = near(n * rows + i, h, self.h); let (ra, rb, c) = (&yy[a * self.w..][..self.w], &yy[b * self.w..][..self.w], &uv[(a / 2) * self.w..][..self.w]);
            for (o, &(p, q, s)) in row.iter_mut().zip(cols) {
                let up = ra[p] as i32 * (64 - s) + ra[q] as i32 * s; let dn = rb[p] as i32 * (64 - s) + rb[q] as i32 * s; let y = (up * (64 - t) + dn * t + 2048) >> 12; let k = p & !1; *o = 0xff00_0000 | rgb(y, c[k] as i32, c[k + 1] as i32, self.hd, self.full);
            }
        }); });
        out
    }
    /// The middle of it, as large as the whole. So many hundredths.
    pub fn closer(&self, zoom: i32) -> Frame {
        let (w, h) = (self.w, self.h); let cut = |n: usize| (n * 100 / zoom.max(100) as usize / 2 * 2).clamp(2, n); let (cw, ch) = (cut(w), cut(h)); let (x0, y0) = ((w - cw) / 4 * 2, (h - ch) / 4 * 2); let mut b = vec![0u8; w * h * 3 / 2]; let (yy, uv) = self.b.split_at(w * h); let (oy, ouv) = b.split_at_mut(w * h);
        let parts = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 4); let rows = h.div_ceil(parts * 2) * 2;
        let (cy, cc): (Vec<_>, Vec<_>) = ((0..w).map(|x| near(x, w, cw)).collect(), (0..w / 2).map(|x| near(x, w / 2, cw / 2)).collect());
        let mix = |a: u8, b: u8, c: u8, d: u8, s: i32, t: i32| (((a as i32 * (64 - s) + b as i32 * s) * (64 - t) + (c as i32 * (64 - s) + d as i32 * s) * t + 2048) >> 12) as u8;
        std::thread::scope(|sc| for (n, (py, pc)) in oy.chunks_mut(rows * w).zip(ouv.chunks_mut(rows / 2 * w)).enumerate() { let (cy, cc) = (&cy, &cc); sc.spawn(move || {
            for (i, row) in py.chunks_mut(w).enumerate() { let (a, b, t) = near(n * rows + i, h, ch); let (ra, rb) = (&yy[(y0 + a) * w + x0..][..cw], &yy[(y0 + b) * w + x0..][..cw]); for (o, &(p, q, s)) in row.iter_mut().zip(cy) { *o = mix(ra[p], ra[q], rb[p], rb[q], s, t); } }
            for (i, row) in pc.chunks_mut(w).enumerate() { let (a, b, t) = near(n * rows / 2 + i, h / 2, ch / 2); let (ra, rb) = (&uv[(y0 / 2 + a) * w + x0..][..cw], &uv[(y0 / 2 + b) * w + x0..][..cw]); for (o, &(p, q, s)) in row.chunks_mut(2).zip(cc) { for k in 0..2 { o[k] = mix(ra[p * 2 + k], ra[q * 2 + k], rb[p * 2 + k], rb[q * 2 + k], s, t); } } }
        }); });
        Frame { w, h, b, hd: self.hd, full: self.full }
    }
    pub fn bgr(&self) -> Vec<u8> { let mut o = Vec::with_capacity(self.w * self.h * 3); let (yy, uv) = self.b.split_at(self.w * self.h); for y in 0..self.h { for x in 0..self.w { let c = (y / 2) * self.w + (x & !1); let p = rgb(yy[y * self.w + x] as i32, uv[c] as i32, uv[c + 1] as i32, self.hd, self.full); o.extend([p as u8, (p >> 8) as u8, (p >> 16) as u8]); } } o }
}
fn near(at: usize, of: usize, from: usize) -> (usize, usize, i32) { let p = ((at * 2 + 1) * from * 64 / (of * 2)).saturating_sub(32); let far = (from / of / 2).max(1); let a = (p / 64).min(from - 1); (a, (a + far).min(from - 1), if from / of >= 2 { 32 } else { (p % 64) as i32 }) }

// ---- files ----
/// Where pictures go. A folder that OneDrive carries to Microsoft is left out on purpose.
pub fn folder() -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Pictures, SHGetKnownFolderPath, KF_FLAG_DEFAULT}; let home = PathBuf::from(std::env::var_os("USERPROFILE")?);
    let p = unsafe { let p = SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None).ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); PathBuf::from(s?) };
    let clouds: Vec<PathBuf> = ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"].iter().filter_map(std::env::var_os).map(PathBuf::from).collect(); Some(place(&p, &home, &clouds))
}
fn place(pictures: &Path, home: &Path, clouds: &[PathBuf]) -> PathBuf { let low = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase()); let p = low(pictures); if clouds.iter().any(|c| !c.as_os_str().is_empty() && p.starts_with(low(c))) || p.components().any(|c| c.as_os_str().to_string_lossy().starts_with("onedrive")) { home.join("Sekisho") } else { pictures.join("Sekisho") } }
static GIVEN: Mutex<Vec<PathBuf>> = Mutex::new(vec![]);
/// A name by the time that isn't taken yet, and never the same twice: the one before may still be on its way to the drive.
pub fn free(dir: &Path, ext: &str) -> PathBuf { named(dir, &format!(".{ext}")) }
/// A folder for the pictures of one burst.
pub fn burst(dir: &Path) -> PathBuf { named(dir, " burst") }
fn named(dir: &Path, end: &str) -> PathBuf {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }; let n = format!("{}-{:02}-{:02} {:02}.{:02}.{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    let mut given = lock(&GIVEN); let p = (1..1000).map(|i| dir.join(if i == 1 { format!("{n}{end}") } else { format!("{n} ({i}){end}") })).find(|p| !given.contains(p) && !p.exists() && !unfinished(p).exists()).unwrap_or_else(|| dir.join(format!("{n} (more){end}"))); given.push(p.clone()); p
}
/// Under this name until it is whole.
fn unfinished(p: &Path) -> PathBuf { p.with_file_name(format!("unfinished {}", p.file_name().unwrap_or_default().to_string_lossy())) }
/// PNG or JPEG by Windows' own means, in memory. It says nothing in there about the place, the camera or the PC.
pub fn encode(w: u32, h: u32, bgr: &[u8], png: bool, good: f32) -> Result<Vec<u8>> { unsafe {
    let c = CoInitializeEx(None, COINIT_MULTITHREADED); if c.is_err() && c != RPC_E_CHANGED_MODE { return Err(c.into()); }
    let i: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?; let s = CreateStreamOnHGlobal(Default::default(), true)?;
    let e = i.CreateEncoder(if png { &GUID_ContainerFormatPng } else { &GUID_ContainerFormatJpeg }, std::ptr::null())?; e.Initialize(&s, WICBitmapEncoderNoCache)?; let (mut o, mut b) = (None, None); e.CreateNewFrame(&mut o, &mut b)?; let o = o.ok_or(E_FAIL)?;
    if !png { if let Some(b) = &b { let n = w!("ImageQuality"); let p = PROPBAG2 { pstrName: PWSTR(n.as_ptr() as _), ..Default::default() }; b.Write(1, &p, &windows::Win32::System::Variant::VARIANT::from(good))?; } }
    o.Initialize(b.as_ref())?; o.SetSize(w, h)?; let mut k = GUID_WICPixelFormat24bppBGR; o.SetPixelFormat(&mut k)?; if k != GUID_WICPixelFormat24bppBGR { return Err(E_FAIL.into()); } o.WritePixels(h, w * 3, bgr)?; o.Commit()?; e.Commit()?;
    let mut n = 0; s.Seek(0, STREAM_SEEK_END, Some(&mut n))?; s.Seek(0, STREAM_SEEK_SET, None)?; let mut v = vec![0; n as usize]; let mut at = 0; while at < v.len() { let mut got = 0; s.Read(v[at..].as_mut_ptr() as _, (v.len() - at) as u32, Some(&mut got)).ok()?; if got == 0 { return Err(E_FAIL.into()); } at += got as usize; } Ok(v)
} }
/// A small one, to find it again.
fn thumb(f: &Frame) -> Vec<u8> {
    for (most, good) in [(480, 0.8), (320, 0.7)] { let k = (most as f32 / f.w.max(f.h) as f32).min(1.0); let (w, h) = (((f.w as f32 * k) as usize).max(1), ((f.h as f32 * k) as usize).max(1)); let b: Vec<u8> = f.shown(w, h, false).iter().flat_map(|p| [*p as u8, (p >> 8) as u8, (p >> 16) as u8]).collect(); if let Ok(v) = encode(w as u32, h as u32, &b, false, good) { if v.len() < 60_000 { return v; } } } vec![]
}
/// Under another name until it is whole.
fn save(f: &Frame, to: &To, png: bool, group: &str) -> Result<()> {
    let b = encode(f.w as u32, f.h as u32, &f.bgr(), png, 0.94)?; if let Some(d) = to.path.parent() { std::fs::create_dir_all(d)?; } let real = to.real()?; let part = unfinished(&real);
    let made = (|| -> Result<()> { match &to.key { None => std::fs::write(&part, &b)?, Some(k) => { let mut s = Sealed::new(&part, k).map_err(|_| Error::from(E_FAIL))?; std::io::Write::write_all(&mut s, &b)?; s.finish(&Front { w: f.w as u32, h: f.h as u32, group: group.into(), thumb: thumb(f), ..to.front() })?; } } Ok(std::fs::rename(&part, &real)?) })();
    made.inspect_err(|_| { let _ = std::fs::remove_file(&part); })
}
const E_FAIL: HRESULT = HRESULT(0x80004005u32 as i32);

// ---- the camera ----
unsafe fn attrs() -> Result<IMFAttributes> { let mut a = None; MFCreateAttributes(&mut a, 4)?; a.ok_or(E_FAIL.into()) }
#[cfg(not(any(test, feature = "made-up")))]
unsafe fn found(name: &str) -> Result<(Vec<String>, String, IMFMediaSource)> {
    let a = attrs()?; a.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)?; let (mut l, mut c) = (std::ptr::null_mut(), 0); MFEnumDeviceSources(&a, &mut l, &mut c)?;
    let all: Vec<IMFActivate> = (0..c as usize).filter_map(|i| std::ptr::read(l.add(i))).collect(); CoTaskMemFree(Some(l as _)); if all.is_empty() { return Err(NO_CAMERA.into()); }
    let names: Vec<String> = all.iter().enumerate().map(|(i, d)| { let (mut p, mut n) = (PWSTR::null(), 0); if d.GetAllocatedString(&MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, &mut p, &mut n).is_err() { return format!("Camera {}", i + 1); } let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s }).collect();
    // The one that was chosen, or the first that gives pictures in colour: some laptops have a second one for signing in.
    let mut order: Vec<usize> = (0..all.len()).collect(); order.sort_by_key(|i| names[*i] != name); let mut last = Error::from(NO_CAMERA);
    for i in order { match all[i].ActivateObject::<IMFMediaSource>() { Ok(s) => { if MFCreateSourceReaderFromMediaSource(&s, &keep()?).is_ok_and(|r| !kinds(&r).is_empty()) { return Ok((names.clone(), names[i].clone(), s)); } let _ = all[i].ShutdownObject(); } Err(e) => last = e } }
    Err(last)
}
#[cfg(any(test, feature = "made-up"))]
unsafe fn found(_: &str) -> Result<(Vec<String>, String, IMFMediaSource)> { Ok((vec!["Made-up camera".into(), "Another one".into()], "Made-up camera".into(), crate::made::source()?)) }
#[cfg(not(any(test, feature = "made-up")))]
/// A reader for a look only: it leaves the camera as it is.
unsafe fn keep() -> Result<IMFAttributes> { let a = attrs()?; a.SetUINT32(&MF_SOURCE_READER_DISCONNECT_MEDIASOURCE_ON_SHUTDOWN, 1)?; Ok(a) }

const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32; const AUDIO: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
/// What the camera offers, each size and speed once, and which of its kinds is the best way to it.
unsafe fn kinds(r: &IMFSourceReader) -> Vec<(Size, u32)> {
    let mut v: Vec<(Size, u32, u32)> = vec![];
    for i in 0..400 { let Ok(t) = r.GetNativeMediaType(VIDEO, i) else { break };
        let (Ok(k), Ok(s), Ok(f)) = (t.GetGUID(&MF_MT_SUBTYPE), t.GetUINT64(&MF_MT_FRAME_SIZE), t.GetUINT64(&MF_MT_FRAME_RATE)) else { continue };
        // Plain ones first. Grey ones (for signing in) and depth are no pictures.
        let rank = if k == MFVideoFormat_NV12 { 0 } else if k == MFVideoFormat_YUY2 || k == MFVideoFormat_UYVY { 1 } else if k == MFVideoFormat_MJPG { 2 } else if k == MFVideoFormat_RGB24 || k == MFVideoFormat_RGB32 || k == MFVideoFormat_I420 || k == MFVideoFormat_IYUV || k == MFVideoFormat_YV12 { 3 } else { continue };
        let z = Size { w: (s >> 32) as u32, h: s as u32, fps: ((f >> 32) as f64 / (f as u32).max(1) as f64).round() as u32 }; if z.w < 64 || z.h < 64 || z.w > 16_384 || z.h > 16_384 || z.w % 2 != 0 || z.h % 2 != 0 || z.fps == 0 { continue; }
        match v.iter_mut().find(|o| o.0 == z) { Some(o) => if rank < o.2 { (o.1, o.2) = (i, rank); }, None => v.push((z, i, rank)) }
    }
    v.sort_by_key(|o| std::cmp::Reverse((o.0.w * o.0.h, o.0.fps))); v.into_iter().map(|o| (o.0, o.1)).collect()
}
/// The one that was wanted; or as large as full HD, and not slower than a film.
pub fn best(all: &[Size], want: Size) -> Option<Size> { if all.contains(&want) { return Some(want); } let key = |s: &Size| (s.fps >= 24, s.w * s.h, s.fps.min(30), std::cmp::Reverse(s.fps)); all.iter().filter(|s| s.w * s.h <= 1920 * 1200).max_by_key(|s| key(s)).or_else(|| all.iter().min_by_key(|s| s.w * s.h)).copied() }

unsafe fn run(want: &Want, rx: &Receiver<Order>, told: &Mutex<Told>, call: &dyn Fn()) -> Result<()> {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED); MFStartup(MF_VERSION, MFSTARTUP_FULL)?; let t = Instant::now();
    // Just switched on, it takes a moment until Windows lists it.
    let (names, name, src) = loop { match found(&want.name) { Ok(s) => break s, Err(e) => { if t.elapsed() > Duration::from_secs(6) { return Err(e); } if matches!(rx.recv_timeout(Duration::from_millis(300)), Ok(Order::End) | Err(RecvTimeoutError::Disconnected)) { return Ok(()); } } } };
    let hand = Hand::of(&src); let owed = want.owed.iter().find(|o| o.0 == name).map(|o| o.1.clone()).unwrap_or_default(); lock(told).owed = give_back(&hand, owed);
    let r = look(want, rx, told, call, names, name, &src, &hand); let owed = lock(told).owed.clone(); let left = give_back(&hand, owed); lock(told).owed = left; let _ = src.Shutdown(); r
}
/// As it was before we touched it. What the camera doesn't take now, because it is off for instance, is left for the next time.
unsafe fn give_back(h: &Hand, v: Vec<Was>) -> Vec<Was> { v.into_iter().filter(|(k, v, a)| h.set(*k, *v, *a).is_err()).collect() }
/// The PC doesn't fall asleep in the middle of a recording. The screen may.
unsafe fn awake(on: bool) { use windows::Win32::System::Power::*; SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }); }
struct Burst { to: To, png: bool, left: u32, n: u32, /** On their way to the drive. */ going: Arc<AtomicU32>, all: Vec<std::thread::JoinHandle<std::result::Result<(), &'static str>>> }
impl Burst {
    /// Not more at once than fit into memory: then it leaves one out, and takes the next.
    fn frame(&mut self, f: &Arc<Frame>) -> bool { if self.going.load(SeqCst) < 8 { self.n += 1; self.left -= 1; self.going.fetch_add(1, SeqCst); let (f, g, png, n) = (f.clone(), self.going.clone(), self.png, format!("{:03}.{}", self.n, if self.png { "png" } else { "jpg" })); let group = self.to.front().name; let path = if self.to.key.is_some() { self.to.path.with_file_name(format!("{group} {n}")) } else { self.to.path.join(n) }; let to = To { path, key: self.to.key }; self.all.push(std::thread::spawn(move || { let r = save(&f, &to, png, &group).map_err(|e| why_not(&e)); g.fetch_sub(1, SeqCst); r })); } self.left == 0 }
    fn finish(self, done: &Sender<Saved>) { let done = done.clone(); std::thread::spawn(move || { let (mut good, mut bad) = (0, None); for t in self.all { match t.join().unwrap_or(Err(tr("It couldn't be saved."))) { Ok(()) => good += 1, Err(e) => bad = Some(e) } } if good > 0 { let _ = done.send(Ok(self.to.path)); } if let Some(e) = bad { let _ = done.send(Err(e)); } }); }
}
#[allow(clippy::too_many_arguments)]
unsafe fn look(want: &Want, rx: &Receiver<Order>, told: &Mutex<Told>, call: &dyn Fn(), names: Vec<String>, name: String, src: &IMFMediaSource, hand: &Hand) -> Result<()> {
    let a = attrs()?; a.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)?; a.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?; let r = MFCreateSourceReaderFromMediaSource(src, &a)?;
    let all = kinds(&r); let sizes: Vec<Size> = all.iter().map(|k| k.0).collect(); let size = best(&sizes, want.size).ok_or(E_FAIL)?; let at = all.iter().find(|k| k.0 == size).map_or(0, |k| k.1);
    let _ = r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false); r.SetStreamSelection(VIDEO, true)?; let native = r.GetNativeMediaType(VIDEO, at)?; r.SetCurrentMediaType(VIDEO, None, &native)?;
    let t = MFCreateMediaType()?; t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?; t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?; r.SetCurrentMediaType(VIDEO, None, &t)?;
    let (w, h, hd, full) = shape(&r, native.GetGUID(&MF_MT_SUBTYPE)? == MFVideoFormat_MJPG)?;
    { let mut o = lock(told); o.names = names; o.name = name; o.sizes = sizes; o.size = size; o.knobs = hand.knobs(); }
    let (mut zoom, mut burst, mut lapse): (i32, Option<Burst>, Option<(Duration, Instant)>) = (100, None, None);
    let (mut rec, mut photos, mut n): (Option<Rec>, Vec<(To, bool, bool)>, u32) = (None, vec![], 0); let (done, saved) = channel::<Saved>();
    let mut asleep_kept = false; let mut looked = Instant::now(); let card = Card::ready();
    let over = loop {
        let (mut f, mut ts, mut s) = (0, 0, None); if let Err(e) = r.ReadSample(VIDEO, 0, None, Some(&mut f), Some(&mut ts), Some(&mut s)) { break Err(e); } if f & 3 != 0 { break Err(HRESULT(0xc00d3ea2u32 as i32).into()); }
        let mut new = false;
        if let Some(s) = s { let b = s.ConvertToContiguousBuffer()?; let (mut p, mut l) = (std::ptr::null_mut(), 0); b.Lock(&mut p, None, Some(&mut l))?;
            let need = w * h * 3 / 2; let got = (l as usize >= need).then(|| std::slice::from_raw_parts(p, need).to_vec()); let _ = b.Unlock();
            if let Some(b) = got { let f = Frame { w, h, b, hd, full }; let f = Arc::new(if zoom > 100 { f.closer(zoom) } else { f });
                if burst.as_mut().is_some_and(|b| b.frame(&f)) { if let Some(b) = burst.take() { let mut o = lock(told); o.taken = b.n; o.since = None; b.finish(&done); } } else if let Some(b) = &burst { lock(told).taken = b.n; }
                let now = Instant::now(); let due = match &mut lapse { None => true, Some((every, next)) => now >= *next && { while *next <= now { *next += *every; } true } };
                if let Some(r) = rec.as_mut().filter(|_| due) { let e = if lapse.is_some() { r.still(&f) } else { r.frame(&f, ts) }; if lapse.is_some() { lock(told).taken = r.n; } if let Err(e) = e { lock(told).fault = Some(why_not(&e)); if let Some(r) = rec.take() { finish(r, &done); } lapse = None; lock(told).since = None; } }
                for (to, png, sheet) in photos.drain(..) { let (f, done) = (f.clone(), done.clone()); std::thread::spawn(move || {
                    // Without a sheet all of it is saved: whoever pressed the button wanted something.
                    let one = if sheet { crate::paper::find(&f).and_then(|q| crate::paper::straight(&f, &q)) } else { None }; let r = save(one.as_ref().unwrap_or(&f), &to, png, "").map(|_| to.path).map_err(|e| why_not(&e)); let ok = r.is_ok(); let _ = done.send(r);
                    if sheet && one.is_none() && ok { let _ = done.send(Err(tr("There was no sheet to be seen, so the whole picture is saved."))); }
                }); } lock(told).frame = Some(f); new = true; }
        }
        let mut sets: Vec<(Kind, Option<i32>)> = vec![];
        loop { match rx.try_recv() {
            // A slider gives many, and only the last one counts.
            Ok(Order::Set(k, v)) => { sets.retain(|s| s.0 != k); sets.push((k, v)); }
            Ok(Order::Burst { to, n, png }) => if rec.is_none() && burst.is_none() && n > 0 { let mut o = lock(told); o.fault = None; o.taken = 0; o.since = Some(Instant::now()); burst = Some(Burst { to, png, left: n, n: 0, going: Arc::default(), all: vec![] }); },
            Ok(Order::Lapse { to, every }) => if rec.is_none() && burst.is_none() { match Rec::start(&to, w, h, 30, hd, full, false, card.get()) { Ok(r) => { let mut o = lock(told); o.since = Some(r.t0); o.sound = false; o.taken = 0; o.fault = None; lapse = Some((every.max(Duration::from_millis(50)), r.t0)); rec = Some(r); } Err(e) => lock(told).fault = Some(why_not(&e)) } },
            Ok(Order::Photo { to, png, sheet }) => { lock(told).fault = None; photos.push((to, png, sheet)); }
            Ok(Order::Record { to, sound }) => if rec.is_none() && burst.is_none() { match Rec::start(&to, w, h, size.fps, hd, full, sound, card.get()) { Ok(r) => { let mut o = lock(told); o.since = Some(r.t0); o.sound = sound; o.fault = None; rec = Some(r); } Err(e) => lock(told).fault = Some(why_not(&e)) } },
            Ok(Order::Stop) => { lapse = None; lock(told).since = None; if let Some(r) = rec.take() { finish(r, &done); } if let Some(b) = burst.take() { b.finish(&done); } }
            Ok(Order::End) | Err(TryRecvError::Disconnected) => { if let Some(r) = rec.take() { finish(r, &done); } if let Some(b) = burst.take() { b.finish(&done); } drop(done); for s in saved.iter() { keep_saved(s, &mut n, told); } return Ok(()); }
            Err(TryRecvError::Empty) => break,
        } }
        for (k, v) in sets {
            let Some(was) = lock(told).knobs.iter().find(|o| o.kind == k).cloned() else { continue }; if was.ours { zoom = v.unwrap_or(was.first); continue; }
            // First what it was, so that it can be put back whatever happens.
            if let Ok((n, a)) = hand.get(k) { let mut o = lock(told); if !o.owed.iter().any(|w| w.0 == k) { o.owed.push((k, n, a)); } }
            if hand.set(k, v.unwrap_or(was.now), v.is_none()).is_err() { if let (Ok((n, a)), Some(o)) = (hand.get(k), lock(told).knobs.iter_mut().find(|o| o.kind == k)) { (o.now, o.auto) = (n, a); } } new = true;
        }
        // The end of a video needs room too. Without it nobody could open what there is so far.
        if rec.is_some() && looked.elapsed() > Duration::from_secs(2) { looked = Instant::now(); if rec.as_ref().is_some_and(|r| room(&r.part) < LEAST) { if let Some(r) = rec.take() { finish(r, &done); } lapse = None; let mut o = lock(told); o.since = None; o.fault = Some(tr("The drive is nearly full, so the recording ended. What there was is saved.")); new = true; } }
        if rec.is_some() != asleep_kept { asleep_kept = rec.is_some(); awake(asleep_kept); }
        while let Ok(s) = saved.try_recv() { keep_saved(s, &mut n, told); new = true; } if new { call(); }
    };
    // The gate closed in the middle of it, or the camera was pulled out: what there is so far is kept.
    if let Some(r) = rec.take() { finish(r, &done); } if let Some(b) = burst.take() { b.finish(&done); } drop(done); for s in saved.iter() { keep_saved(s, &mut n, told); } over
}
/// So much stays free on the drive.
const LEAST: u64 = 300_000_000;
/// How much is free where this file lies. Where nobody can say it, there is room.
fn room(f: &Path) -> u64 { let d = HSTRING::from(f.parent().unwrap_or(f).as_os_str()); let mut n = 0; if unsafe { windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(&d, Some(&mut n), None, None) }.is_ok() { n } else { u64::MAX } }
fn keep_saved(s: Saved, n: &mut u32, told: &Mutex<Told>) { let mut o = lock(told); match s { Ok(p) => { *n += 1; o.saved = Some((*n, p)); } Err(e) => { o.fault.get_or_insert(e); } } }
/// Writing the end takes a moment, and the live picture shouldn't stand still for it.
fn finish(r: Rec, done: &Sender<Saved>) { let done = done.clone(); std::thread::spawn(move || { let _ = done.send(r.end().map_err(|e| why_not(&e))); }); }
unsafe fn shape(r: &IMFSourceReader, jpeg: bool) -> Result<(usize, usize, bool, bool)> {
    let t = r.GetCurrentMediaType(VIDEO)?; let s = t.GetUINT64(&MF_MT_FRAME_SIZE)?; let (w, h) = ((s >> 32) as usize, s as u32 as usize);
    let hd = match t.GetUINT32(&MF_MT_YUV_MATRIX) { Ok(1) => true, Ok(2) => false, _ => !jpeg && h >= 720 }; Ok((w, h, hd, t.GetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE) == Ok(1)))
}

// ---- video with sound ----
const RATE: i64 = 48_000;
/// 100 nanoseconds, as Windows counts.
fn ticks(d: Duration) -> i64 { (d.as_nanos() / 100) as i64 }
struct Shared { w: IMFSinkWriter, stop: AtomicBool, /** How long the picture is so far. */ upto: AtomicI64 }
// The sink writer may be used from several threads at once, Windows says so.
unsafe impl Send for Shared {} unsafe impl Sync for Shared {}
/// The graphics card, made ready while the picture is already there. Without it each recording takes a second to begin, and the picture stands still meanwhile.
struct Card(IMFDXGIDeviceManager);
// Windows made it for use from several threads.
unsafe impl Send for Card {} unsafe impl Sync for Card {}
impl Card {
    unsafe fn new() -> Result<Card> { Card::on(None) }
    /// On this one, or on the one Windows takes.
    unsafe fn on(a: Option<&windows::Win32::Graphics::Dxgi::IDXGIAdapter>) -> Result<Card> { use windows::Win32::Graphics::{Direct3D::*, Direct3D11::*}; let mut d = None; D3D11CreateDevice(a, if a.is_some() { D3D_DRIVER_TYPE_UNKNOWN } else { D3D_DRIVER_TYPE_HARDWARE }, Default::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, None)?; let d = d.ok_or(E_FAIL)?; let _ = d.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true); let (mut t, mut m) = (0, None); MFCreateDXGIDeviceManager(&mut t, &mut m)?; let m = m.ok_or(E_FAIL)?; m.ResetDevice(&d, t)?; Ok(Card(m)) }
    /// The first time Windows loads all that it needs for a video. A file in memory, which nothing is ever written to, takes that wait off the first recording.
    unsafe fn warm(&self) -> Result<()> { let a = attrs()?; a.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?; a.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?; a.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, &self.0)?; let m = MFCreateMFByteStreamOnStream(&CreateStreamOnHGlobal(Default::default(), true)?)?; let s = MFCreateSinkWriterFromURL(None, &m, &a)?; Rec::picture(&s, 1920, 1080, 30, true, false).map(|_| ()) }
    /// On a thread of its own. There is nothing in it until it is ready, and never anything where there is no such card.
    fn ready() -> Arc<OnceLock<Card>> { let o = Arc::new(OnceLock::new()); let to = o.clone(); std::thread::spawn(move || unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); if MFStartup(MF_VERSION, MFSTARTUP_FULL).is_ok() { if let Ok(c) = Card::new() { let _ = to.set(c); if let Some(c) = to.get() { let _ = c.warm(); } } let _ = MFShutdown(); } }); o }
}
/// A file that was begun and didn't come to anything.
struct Tidy(PathBuf);
impl Drop for Tidy { fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); } }
struct Rec { /** The locked file, and what its front will say. */ lock: Option<(Arc<Mutex<Sealed>>, Front)>, real: PathBuf, s: Arc<Shared>, t0: Instant, base: Option<i64>, step: i64, last: i64, n: u32, to: PathBuf, part: PathBuf, ear: Option<std::thread::JoinHandle<()>> }
impl Rec {
    /// What goes into the file, and what comes from us.
    unsafe fn picture(s: &IMFSinkWriter, w: usize, h: usize, fps: u32, hd: bool, full: bool) -> Result<u32> {
        let video = |k: &GUID| -> Result<IMFMediaType> { let t = MFCreateMediaType()?; t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?; t.SetGUID(&MF_MT_SUBTYPE, k)?; t.SetUINT64(&MF_MT_FRAME_SIZE, (w as u64) << 32 | h as u64)?; t.SetUINT64(&MF_MT_FRAME_RATE, (fps as u64) << 32 | 1)?; t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, 1 << 32 | 1)?; t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?; t.SetUINT32(&MF_MT_YUV_MATRIX, if hd { 1 } else { 2 })?; t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, if full { 1 } else { 2 })?; Ok(t) };
        // About 12 million bits a second for full HD with 30 pictures.
        let o = video(&MFVideoFormat_H264)?; o.SetUINT32(&MF_MT_AVG_BITRATE, ((w * h) as u64 * fps.min(60) as u64 / 5).clamp(1_500_000, 60_000_000) as u32)?; o.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?; let v = s.AddStream(&o)?; s.SetInputMediaType(v, &video(&MFVideoFormat_NV12)?, None)?; Ok(v)
    }
    #[allow(clippy::too_many_arguments)]
    unsafe fn start(to: &To, w: usize, h: usize, fps: u32, hd: bool, full: bool, sound: bool, card: Option<&Card>) -> Result<Rec> { match Rec::make(to, w, h, fps, hd, full, sound, card) { Err(_) if card.is_some() => Rec::make(to, w, h, fps, hd, full, sound, None), r => r } }
    #[allow(clippy::too_many_arguments)]
    unsafe fn make(to: &To, w: usize, h: usize, fps: u32, hd: bool, full: bool, sound: bool, card: Option<&Card>) -> Result<Rec> {
        if let Some(d) = to.path.parent() { std::fs::create_dir_all(d)?; } let real = to.real()?; let part = unfinished(&real); let tidy = Tidy(part.clone()); let a = attrs()?; a.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?; a.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)?; if let Some(c) = card { a.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, &c.0)?; }
        let (s, lock) = match &to.key { None => (MFCreateSinkWriterFromURL(&HSTRING::from(part.as_os_str()), None, &a)?, None), Some(k) => { let f = Arc::new(Mutex::new(Sealed::new(&part, k).map_err(|_| Error::from(E_FAIL))?)); a.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?; (MFCreateSinkWriterFromURL(None, &stream::of(&f)?, &a)?, Some((f, Front { video: true, w: w as u32, h: h as u32, ..to.front() }))) } };
        Rec::picture(&s, w, h, fps, hd, full)?;
        let sound = if sound { let pcm = pcm()?; let o = MFCreateMediaType()?; o.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?; o.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_AAC)?; for (k, n) in [(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16), (&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE as u32), (&MF_MT_AUDIO_NUM_CHANNELS, 2), (&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 24_000)] { o.SetUINT32(k, n)?; } let a = s.AddStream(&o)?; s.SetInputMediaType(a, &pcm, None)?; Some(a) } else { None };
        s.BeginWriting()?; let t0 = Instant::now(); let s = Arc::new(Shared { w: s, stop: AtomicBool::new(false), upto: AtomicI64::new(0) }); let ear = sound.map(|a| { let s = s.clone(); std::thread::spawn(move || unsafe { ear(&s, a, t0) }) });
        std::mem::forget(tidy); Ok(Rec { lock, real, s, t0, base: None, step: 10_000_000 / fps.max(1) as i64, last: -1, n: 0, to: to.path.clone(), part, ear })
    }
    fn first(&mut self, f: &Frame) { if let Some((_, o)) = self.lock.as_mut().filter(|o| o.1.thumb.is_empty()) { o.thumb = thumb(f); } }
    unsafe fn frame(&mut self, f: &Frame, ts: i64) -> Result<()> {
        self.first(f);
        // The camera's own clock for the distances, ours for the beginning.
        let base = *self.base.get_or_insert(ticks(self.t0.elapsed()) - ts); let at = (ts + base).max(self.last + 1).max(0); self.last = at;
        self.s.w.WriteSample(0, &sample(&f.b, at, self.step)?)?; self.n += 1; self.s.upto.store(at + self.step, SeqCst); Ok(())
    }
    /// One after the other, however long it was between them.
    unsafe fn still(&mut self, f: &Frame) -> Result<()> { self.first(f); let at = self.n as i64 * self.step; self.s.w.WriteSample(0, &sample(&f.b, at, self.step)?)?; self.n += 1; self.s.upto.store(at + self.step, SeqCst); Ok(()) }
    fn end(mut self) -> Result<PathBuf> {
        self.s.stop.store(true, SeqCst); if let Some(e) = self.ear.take() { let _ = e.join(); }
        let r = if self.n == 0 { Err(E_FAIL.into()) } else { unsafe { self.s.w.Finalize() } }; let Rec { s, part, to, real, lock, .. } = self; let long = s.upto.load(SeqCst) as u64 / 10_000; drop(s); let r = r.and_then(|_| match lock { Some((f, o)) => Ok(f.lock().unwrap_or_else(|e| e.into_inner()).finish(&Front { long, ..o })?), None => Ok(()) });
        // Not whole: nobody could open it.
        match r { Ok(()) => { std::fs::rename(&part, &real)?; Ok(to) } Err(e) => { let _ = std::fs::remove_file(&part); Err(e) } }
    }
}
unsafe fn sample(b: &[u8], at: i64, long: i64) -> Result<IMFSample> { let m = MFCreateMemoryBuffer(b.len() as u32)?; let mut p = std::ptr::null_mut(); m.Lock(&mut p, None, None)?; std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()); m.Unlock()?; m.SetCurrentLength(b.len() as u32)?; let s = MFCreateSample()?; s.AddBuffer(&m)?; s.SetSampleTime(at)?; s.SetSampleDuration(long)?; Ok(s) }
unsafe fn pcm() -> Result<IMFMediaType> { let t = MFCreateMediaType()?; t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?; t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?; for (k, n) in [(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16), (&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE as u32), (&MF_MT_AUDIO_NUM_CHANNELS, 2), (&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4), (&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, RATE as u32 * 4), (&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)] { t.SetUINT32(k, n)?; } Ok(t) }
/// The sound beside the picture, without holes: where nothing came there is silence, or all that follows would be too early.
struct Tape<'a> { s: &'a Shared, a: u32, /** Written so far, in samples. */ n: i64 }
/// How many samples of silence belong before a piece that began at this time. Small shakes of the clock don't count.
fn hole(written: i64, at: i64) -> i64 { let w = at * RATE / 10_000_000; if w - written > RATE / 25 { w - written } else { 0 } }
impl Tape<'_> {
    unsafe fn put(&mut self, b: &[u8]) { let long = (b.len() / 4) as i64; if long == 0 { return; } let t = |n: i64| n * 10_000_000 / RATE; if let Ok(s) = sample(b, t(self.n), t(long)) { let _ = self.s.w.WriteSample(self.a, &s); } self.n += long; }
    unsafe fn still(&mut self, upto: i64) { let mut k = hole(self.n, upto); while k > 0 { let n = k.min(RATE / 10); self.put(&vec![0; n as usize * 4]); k -= n; } }
}
unsafe fn ear(s: &Shared, a: u32, t0: Instant) {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let mut t = Tape { s, a, n: 0 }; let _ = hear(&mut t, t0);
    // No microphone, or it went off: silence, as long as the picture goes on.
    while !s.stop.load(SeqCst) { t.still(ticks(t0.elapsed())); std::thread::sleep(Duration::from_millis(50)); } t.still(s.upto.load(SeqCst));
}
#[cfg(not(any(test, feature = "made-up")))]
unsafe fn hear(t: &mut Tape, t0: Instant) -> Result<()> {
    let a = attrs()?; a.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_AUDCAP_GUID)?; let src = MFCreateDeviceSource(&a)?;
    let r = (|| -> Result<()> { let r = MFCreateSourceReaderFromMediaSource(&src, None)?; r.SetCurrentMediaType(AUDIO, None, &pcm()?)?; let mut base = None;
        while !t.s.stop.load(SeqCst) { let (mut f, mut ts, mut s) = (0, 0, None); r.ReadSample(AUDIO, 0, None, Some(&mut f), Some(&mut ts), Some(&mut s))?; if f & 3 != 0 { return Err(E_FAIL.into()); }
            if let Some(s) = s { let b = s.ConvertToContiguousBuffer()?; let (mut p, mut l) = (std::ptr::null_mut(), 0); b.Lock(&mut p, None, Some(&mut l))?; let v = std::slice::from_raw_parts(p, l as usize & !3).to_vec(); let _ = b.Unlock(); let long = v.len() as i64 / 4 * 10_000_000 / RATE;
                let base = *base.get_or_insert(ticks(t0.elapsed()) - long - ts); t.still(ts + base); t.put(&v); } }
        Ok(()) })(); let _ = src.Shutdown(); r
}
/// A tone, and a hole in the middle of it.
#[cfg(any(test, feature = "made-up"))]
unsafe fn hear(t: &mut Tape, t0: Instant) -> Result<()> { let mut n = 0i64; std::thread::sleep(Duration::from_millis(150)); while !t.s.stop.load(SeqCst) { std::thread::sleep(Duration::from_millis(10)); let b: Vec<u8> = (0..480).flat_map(|i| { let v = (((n + i) as f64 * 440.0 * std::f64::consts::TAU / RATE as f64).sin() * 6000.0) as i16; let [a, b] = v.to_le_bytes(); [a, b, a, b] }).collect(); n += 480; t.still(ticks(t0.elapsed()) - 100_000); t.put(&b); } Ok(()) }

#[cfg(test)]
mod tests {
    use super::*; use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    #[track_caller] fn wait(c: &Cam, s: u64, f: impl Fn(&Told) -> bool) -> Told { let t = Instant::now(); loop { let o = c.told(); if f(&o) { return o; } assert!(t.elapsed().as_secs() < s, "nothing came: over {}, fault {:?}, {} sizes, saved {:?}", o.over, o.fault, o.sizes.len(), o.saved); std::thread::sleep(Duration::from_millis(10)); } }
    fn dir(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("sekisho test {} {n}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); d }
    /// Reads a video back: size, pictures, length of the picture and of the sound in ms, the loudest sound, and the longest silence in it.
    unsafe fn back(p: &Path) -> (usize, usize, u32, i64, i64, i32, i64) { back_of(MFCreateSourceReaderFromURL(&HSTRING::from(p.as_os_str()), None).unwrap()) }
    unsafe fn back_of(r: IMFSourceReader) -> (usize, usize, u32, i64, i64, i32, i64) {
        let t = MFCreateMediaType().unwrap(); t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).unwrap(); t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12).unwrap(); r.SetCurrentMediaType(VIDEO, None, &t).unwrap(); let (w, h, ..) = shape(&r, false).unwrap(); let (mut n, mut v) = (0, 0);
        loop { let (mut f, mut ts, mut s) = (0, 0, None); r.ReadSample(VIDEO, 0, None, Some(&mut f), Some(&mut ts), Some(&mut s)).unwrap(); if s.is_some() { n += 1; v = ts; } if f & 2 != 0 { break; } }
        let (mut a, mut loud, mut quiet, mut most) = (0, 0, 0i64, 0i64);
        if r.SetCurrentMediaType(AUDIO, None, &pcm().unwrap()).is_ok() { let z = PROPVARIANT::from(0i64); r.SetCurrentPosition(&GUID::zeroed(), &z).unwrap();
            loop { let (mut f, mut ts, mut s) = (0, 0, None); r.ReadSample(AUDIO, 0, None, Some(&mut f), Some(&mut ts), Some(&mut s)).unwrap(); if let Some(s) = s { a = ts + s.GetSampleDuration().unwrap_or(0); let b = s.ConvertToContiguousBuffer().unwrap(); let (mut p, mut l) = (std::ptr::null_mut(), 0); b.Lock(&mut p, None, Some(&mut l)).unwrap(); for c in std::slice::from_raw_parts(p as *const i16, l as usize / 2).chunks(2) { let x = (c[0] as i32).abs(); loud = loud.max(x); if x < 40 { quiet += 1; most = most.max(quiet); } else { quiet = 0; } } b.Unlock().unwrap(); } if f & 2 != 0 { break; } } }
        (w, h, n, v / 10_000, a / 10_000, loud, most * 1000 / RATE)
    }

    /// The whole way with a camera that exists only in here: it looks, takes two pictures, records with sound, and lets go.
    #[test] fn looks_takes_and_records() {
        let d = dir("whole"); let c = Cam::start(Want::default(), || {}); let t = wait(&c, 10, |t| t.frame.is_some()); assert_eq!((t.size, t.name.as_str(), t.names.len()), (Size { w: 1280, h: 720, fps: 30 }, "Made-up camera", 2)); assert_eq!(t.sizes.len(), 2);
        for (i, png) in [(1, true), (2, false)] { let to = free(&d, if png { "png" } else { "jpg" }); c.photo(to.clone(), png); let t = wait(&c, 10, |t| t.saved.as_ref().is_some_and(|s| s.0 == i)); assert_eq!(t.saved.unwrap().1, to); let b = std::fs::read(&to).unwrap(); assert!(b.starts_with(if png { b"\x89PNG" } else { b"\xff\xd8\xff" })); for w in [&b"Exif"[..], b"tEXt", b"iTXt", b"tIME", b"http://"] { assert!(!b.windows(w.len()).any(|x| x == w), "the picture says more than it shows: {}", String::from_utf8_lossy(w)); } }
        let to = free(&d, "mp4"); c.record(to.clone(), true); wait(&c, 10, |t| t.since.is_some()); std::thread::sleep(Duration::from_millis(2500)); c.stop(); let t = wait(&c, 15, |t| t.saved.as_ref().is_some_and(|s| s.0 == 3)); assert!(t.since.is_none() && t.fault.is_none()); assert_eq!(t.saved.unwrap().1, to);
        let (w, h, n, v, a, loud, still) = unsafe { back(&to) }; assert_eq!((w, h), (1280, 720)); assert!(n >= 40, "{n} pictures"); assert!((2000..3600).contains(&v), "picture {v} ms"); assert!((v - a).abs() < 250, "picture {v} ms, sound {a} ms"); assert!(loud > 3000, "{loud}"); assert!((80..700).contains(&still), "silence at the beginning {still} ms");
        // Ended in the middle of a recording: it is whole all the same.
        let to = free(&d, "mp4"); c.record(to.clone(), false); wait(&c, 10, |t| t.since.is_some()); std::thread::sleep(Duration::from_millis(700)); c.end(); let t = wait(&c, 15, |t| t.over); assert_eq!(t.saved.unwrap(), (4, to.clone())); let b = unsafe { back(&to) }; assert!(b.2 > 5 && b.4 == 0, "{b:?}");
        assert!(!std::fs::read_dir(&d).unwrap().any(|f| f.unwrap().file_name().to_string_lossy().starts_with("unfinished"))); std::fs::remove_dir_all(&d).unwrap();
    }
    /// Where the time goes, one after the other in turns, with the card kept.
    #[test] #[ignore] fn turns() { unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED); MFStartup(MF_VERSION, MFSTARTUP_FULL).unwrap(); let d = dir("turns"); let c = Card::new().unwrap(); let t = Instant::now(); c.warm().unwrap(); eprintln!("warm {:.0} ms", t.elapsed().as_secs_f64() * 1000.0); let mut n = 0;
        for name in ["card", "card", "card", "without", "card", "without", "card", "card", "without", "card", "pause", "card", "card", "pause", "without", "card"] { if name == "pause" { std::thread::sleep(Duration::from_secs(4)); eprintln!("4 s later"); continue; }
            n += 1; let t = Instant::now(); let r = Rec::make(&To { path: d.join(format!("{n}.mp4")), key: None }, 1920, 1080, 30, true, false, false, (name == "card").then_some(&c)).unwrap(); let a = t.elapsed(); let t = Instant::now(); let mut r = r; let f = Frame { w: 1920, h: 1080, b: vec![90; 1920 * 1080 * 3 / 2], hd: true, full: false }; for i in 0..10 { r.frame(&f, i * 333_333).unwrap(); } let b = t.elapsed(); let t = Instant::now(); let _ = r.end(); eprintln!("{name:<8} begins {:>5.0} ms, ten pictures {:>5.0} ms, ends {:>5.0} ms", a.as_secs_f64() * 1000.0, b.as_secs_f64() * 1000.0, t.elapsed().as_secs_f64() * 1000.0); }
        let _ = std::fs::remove_dir_all(&d);
    } }
    /// What was recorded looks like what the camera gave, with the graphics card made ready and without, also where the height doesn't divide by 16.
    #[test] fn the_picture_is_right() { unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED); MFStartup(MF_VERSION, MFSTARTUP_FULL).unwrap(); let d = dir("right"); let c = Card::new().ok(); eprintln!("with a card: {}", c.is_some()); if let Some(c) = &c { c.warm().unwrap(); }
        for c in [c.as_ref(), None] { for (w, h) in [(1920, 1080), (1280, 720), (640, 480)] {
            let to = free(&d, "mp4"); let f = Frame { w, h, b: crate::made::scene(w, h), hd: h > 576, full: false }; let mut r = match c { Some(_) => Rec::make(&To { path: to.clone(), key: None }, w, h, 30, f.hd, false, false, c), None => Rec::start(&To { path: to.clone(), key: None }, w, h, 30, f.hd, false, false, None) }.unwrap(); for i in 0..20 { r.frame(&f, i * 333_333).unwrap(); } r.end().unwrap();
            let r = MFCreateSourceReaderFromURL(&HSTRING::from(to.as_os_str()), None).unwrap(); let t = MFCreateMediaType().unwrap(); t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).unwrap(); t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12).unwrap(); r.SetCurrentMediaType(VIDEO, None, &t).unwrap(); let (mut n, mut last) = (0, vec![]);
            loop { let (mut k, mut ts, mut s) = (0, 0, None); r.ReadSample(VIDEO, 0, None, Some(&mut k), Some(&mut ts), Some(&mut s)).unwrap(); if let Some(s) = s { n += 1; let b = s.ConvertToContiguousBuffer().unwrap(); let (mut p, mut l) = (std::ptr::null_mut(), 0); b.Lock(&mut p, None, Some(&mut l)).unwrap(); last = std::slice::from_raw_parts(p, l as usize).to_vec(); b.Unlock().unwrap(); } if k & 2 != 0 { break; } }
            let far = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b) as u64).sum::<u64>() as f64 / a.len() as f64; assert!(last.len() >= w * h * 3 / 2, "{}", last.len()); let turned: Vec<u8> = f.b[..w * h].iter().rev().copied().collect(); assert!(far(&turned, &last) > 15.0, "it would notice"); let (bright, colour) = (far(&f.b[..w * h], &last), far(&f.b[w * h..], &last[last.len() * 2 / 3..])); eprintln!("{} {w} x {h}: {n} pictures, off by {bright:.4} and {colour:.4}, upside down by {:.1}", c.is_some(), far(&turned, &last)); assert!(n == 20 && bright < 4.0 && colour < 4.0);
        } } std::fs::remove_dir_all(&d).unwrap();
    } }
    /// How long it takes until a recording begins, locked and not.   cargo test --release begins -- --ignored --nocapture
    #[test] #[ignore] fn begins() { let d = dir("begins"); let c = Cam::start(Want::default(), || {}); wait(&c, 10, |t| t.frame.is_some()); let key = Some(seal::Secret::new().unwrap().public()); for key in [None, key, None, key] { let t = Instant::now(); c.record(To { path: free(&d, "mp4"), key }, true); wait(&c, 10, |t| t.since.is_some()); println!("{} {:?}", if key.is_some() { "locked" } else { "ordinary" }, t.elapsed()); std::thread::sleep(Duration::from_millis(500)); let n = c.told().saved.map_or(0, |s| s.0); c.stop(); wait(&c, 10, |t| t.saved.as_ref().is_some_and(|s| s.0 > n)); } c.end(); wait(&c, 10, |t| t.over); std::fs::remove_dir_all(&d).unwrap(); }
    /// Locked from the first byte on: a photo, a burst, a video with sound. Without the key there is nothing to be seen on the drive, with it all is there.
    #[test] fn locked_at_once() {
        let d = dir("locked"); let s = seal::Secret::new().unwrap(); let key = Some(s.public()); let c = Cam::start(Want::default(), || {}); wait(&c, 10, |t| t.frame.is_some()); let to = |p: PathBuf| To { path: p, key };
        let (a, b, v) = (free(&d, "jpg"), burst(&d), free(&d, "mp4")); c.photo(to(a.clone()), false); let t = wait(&c, 10, |t| t.saved.as_ref().is_some_and(|s| s.0 == 1)); assert_eq!(t.saved.unwrap().1, a); c.burst(to(b.clone()), 5, false); wait(&c, 10, |t| t.saved.as_ref().is_some_and(|s| s.0 == 2)); c.record(to(v.clone()), true); wait(&c, 10, |t| t.since.is_some());
        // In the middle of it nothing on the drive looks like a video.
        std::thread::sleep(Duration::from_millis(2200)); for f in std::fs::read_dir(&d).unwrap() { let f = f.unwrap(); let b = std::fs::read(f.path()).unwrap(); assert!(b.starts_with(b"SEKISHO")); for w in [&b"ftyp"[..], b"moov", b"mdat", b"avc1", b"JFIF", b"burst", b".jpg"] { assert!(!b.windows(w.len()).any(|x| x == w), "{}", String::from_utf8_lossy(w)); } } c.stop(); let t = wait(&c, 15, |t| t.saved.as_ref().is_some_and(|s| s.0 == 3)); assert_eq!((t.fault, t.saved.unwrap().1), (None, v.clone()));
        let mut all: Vec<_> = std::fs::read_dir(&d).unwrap().map(|f| { let f = f.unwrap(); assert!(f.file_name().to_string_lossy().ends_with(".sekisho") && f.file_name().len() == 32); Sealed::open(&f.path(), &s).unwrap() }).collect(); all.sort_by_key(|f| f.1.name.clone()); assert_eq!(all.len(), 7); assert_eq!(all.iter().filter(|f| f.1.group == b.file_name().unwrap().to_string_lossy()).count(), 5); assert!(all.iter().all(|f| f.1.thumb.starts_with(b"\xff\xd8") && f.1.w == 1280 && f.1.h == 720));
        let n = |p: &Path| p.file_name().unwrap().to_string_lossy().to_string(); let at = all.iter().position(|f| f.1.name == n(&a)).unwrap(); let mut o = vec![]; std::io::Read::read_to_end(&mut all[at].0, &mut o).unwrap(); assert!(o.starts_with(b"\xff\xd8") && o.ends_with(b"\xff\xd9")); let at = all.iter().position(|f| f.1.name == n(&v)).unwrap(); let (f, t) = all.swap_remove(at); assert!(t.video && (1500..3500).contains(&t.long), "{}", t.long);
        let (w, h, k, p, q, loud, _) = unsafe { back_of(MFCreateSourceReaderFromByteStream(&stream::of(&Arc::new(Mutex::new(f))).unwrap(), None).unwrap()) }; assert_eq!((w, h), (1280, 720)); assert!(k > 30 && (p - q).abs() < 250 && loud > 3000, "{k} {p} {q} {loud}"); c.end(); wait(&c, 10, |t| t.over); drop(all); std::fs::remove_dir_all(&d).unwrap();
    }
    /// By hand, closer, many at once, and one every so often. The camera is left as it was found.
    #[test] fn by_hand_burst_and_lapse() {
        use crate::{hand::ALL, made::{told, TOLD}}; let mine = ALL[1]; assert_eq!(mine, Kind::Shutter); let d = dir("hand");
        // Something a run before left behind, for this camera and for another.
        TOLD.lock().unwrap().push((106, 200, 2)); let c = Cam::start(Want { owed: vec![("Another one".into(), vec![(Kind::Focus, 5, false)]), ("Made-up camera".into(), vec![(Kind::Focus, 30, true)])], ..Want::default() }, || {});
        let t = wait(&c, 10, |t| t.frame.is_some()); assert_eq!(told(106), (30, 1), "put back first"); assert!(t.owed.is_empty()); assert_eq!(t.knobs.iter().map(|k| (k.kind, k.auto, k.can_auto, k.ours)).collect::<Vec<_>>(), [(Kind::Light, false, false, false), (Kind::Shutter, true, true, false), (Kind::Focus, true, true, false), (Kind::White, true, true, false), (Kind::Zoom, false, false, true)]);
        let light = |t: &Told| { let f = t.frame.as_ref().unwrap(); f.b[..f.w * f.h].iter().map(|b| *b as u64).sum::<u64>() / (f.w * f.h) as u64 }; let before = light(&t); for v in 130..=228 { c.set(Kind::Light, Some(v)); } c.set(Kind::Shutter, Some(-8)); wait(&c, 5, |t| t.owed.len() == 2 && light(t) > before + 25); assert_eq!((told(0), told(104)), ((228, 2), (-8, 2))); assert_eq!(c.told().owed, [(Kind::Light, 128, false), (Kind::Shutter, -5, true)]);
        c.set(Kind::Shutter, None); wait(&c, 5, |_| told(104).1 == 1); c.set(Kind::Light, Some(9999)); wait(&c, 5, |t| t.knobs[0].now == 228);
        // Three times as close: the white top of the mountain is no longer in it.
        c.set(Kind::Light, Some(128)); let white = |t: &Told| { let f = t.frame.as_ref().unwrap(); f.b[f.w * f.h * 3 / 10..f.w * f.h / 2].iter().filter(|b| **b > 210).count() }; let few = white(&wait(&c, 5, |t| light(t) < before + 5)); c.set(Kind::Zoom, Some(300)); wait(&c, 5, |t| few > 500 && white(t) == 0); c.set(Kind::Zoom, Some(100)); wait(&c, 5, |t| white(t) > few / 2);
        let to = burst(&d); c.burst(to.clone(), 12, false); let t = wait(&c, 15, |t| t.saved.as_ref().is_some_and(|s| s.0 == 1)); assert_eq!((t.saved.unwrap().1, t.taken, t.since.is_none(), t.fault), (to.clone(), 12, true, None)); let mut n: Vec<String> = std::fs::read_dir(&to).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect(); n.sort(); assert_eq!((n.len(), n[0].as_str(), n[11].as_str()), (12, "001.jpg", "012.jpg"));
        // Stopped in the middle.
        let to = burst(&d); c.burst(free(&d, "nothing"), 9, false); c.stop(); std::thread::sleep(Duration::from_millis(200)); let t = c.told(); assert!(t.fault.is_none() && t.saved.unwrap().0 == 1, "stopped before the first one"); c.burst(to.clone(), 1000, false); wait(&c, 5, |t| t.taken >= 5 && t.taken < 1000); c.stop(); let t = wait(&c, 10, |t| t.saved.as_ref().is_some_and(|s| s.0 == 2)); let n = std::fs::read_dir(&to).unwrap().count(); assert!((5..200).contains(&n), "{n}"); assert!(t.since.is_none());
        let to = free(&d, "mp4"); c.lapse(to.clone(), Duration::from_millis(200)); wait(&c, 10, |t| t.taken >= 8); c.stop(); let t = wait(&c, 15, |t| t.saved.as_ref().is_some_and(|s| s.0 == 3)); assert_eq!(t.fault, None); let b = unsafe { back(&to) }; assert!(b.0 == 1280 && (8..14).contains(&b.2) && b.3 < 500 && b.4 == 0, "{b:?}");
        c.end(); let t = wait(&c, 10, |t| t.over); assert!(t.owed.is_empty()); assert_eq!((told(0), told(104).1), ((128, 2), 1), "as it was found"); std::fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn the_middle_as_large_as_the_whole() {
        // A grey field with a light square in the middle of it, a quarter as wide.
        let (w, h) = (64, 48); let mut b = vec![100u8; w * h * 3 / 2]; for y in 18..30 { for x in 24..40 { b[y * w + x] = 200; } } for y in 9..15 { for x in 12..20 { b[w * h + y * w + x * 2] = 60; } } let f = Frame { w, h, b, hd: true, full: false }; let g = f.closer(400); assert_eq!(g.b.len(), f.b.len()); assert!(g.b[..w * h].iter().all(|b| *b == 200) && g.b[w * h..].chunks(2).all(|c| c == [60, 100])); let g = f.closer(200); let l = |x: usize, y: usize| g.b[y * w + x]; assert_eq!((l(32, 24), l(2, 2), l(60, 24), l(20, 24)), (200, 100, 100, 200)); assert_eq!(f.closer(100).b, f.b); for z in [105, 133, 399] { assert_eq!(f.closer(z).b.len(), f.b.len()); }
    }
    /// The gate closes while it records.
    #[test] fn cut_off_it_keeps_what_there_is() {
        let d = dir("cut"); let c = Cam::start(Want { name: String::new(), size: Size { w: 640, h: 360, fps: 30 }, ..Want::default() }, || {}); let t = wait(&c, 10, |t| t.frame.is_some()); assert_eq!(t.size.w, 640); let to = free(&d, "mp4"); c.record(to.clone(), false); wait(&c, 10, |t| t.since.is_some()); let t = wait(&c, 25, |t| t.over); assert_eq!(t.fault, Some("The camera went off.")); assert_eq!(t.saved.unwrap().1, to); assert!(unsafe { back(&to) }.2 > 5); std::fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn a_drive_without_room_or_right() { let f = Frame { w: 2, h: 2, b: vec![128; 6], hd: true, full: true }; let d = dir("no"); let p = d.join("a file"); std::fs::write(&p, "x").unwrap(); assert!(save(&f, &p.join("x.png").into(), true, "").is_err()); std::fs::remove_dir_all(&d).unwrap(); }
    #[test] fn colours() {
        for hd in [true, false] { assert_eq!((rgb(16, 128, 128, hd, false), rgb(235, 128, 128, hd, false), rgb(0, 128, 128, hd, true), rgb(255, 128, 128, hd, true)), (0, 0xffffff, 0, 0xffffff)); }
        let red = rgb(63, 102, 240, true, false); assert!(red >> 16 > 250 && red >> 8 & 255 < 6 && red & 255 < 6, "{red:06x}"); let red = rgb(81, 90, 240, false, false); assert!(red >> 16 > 250 && red >> 8 & 255 < 6 && red & 255 < 6, "{red:06x}");
        // Left half black, right half white: shown smaller, larger, and mirrored.
        let (w, h) = (64, 32); let mut b = vec![16u8; w * h]; for r in b.chunks_mut(w) { r[w / 2..].fill(235); } b.extend(vec![128; w * h / 2]); let f = Frame { w, h, b, hd: true, full: false }; for (x, y) in [(16, 8), (64, 32), (200, 100), (7, 3)] { let p = f.shown(x, y, false); assert_eq!((p.len(), p[0], p[x - 1]), (x * y, 0xff00_0000, 0xffff_ffff)); let p = f.shown(x, y, true); assert_eq!((p[0], p[x - 1]), (0xffff_ffff, 0xff00_0000)); } assert!(f.shown(0, 5, false).is_empty());
    }
    /// By hand: cargo test --release --offline cost -- --ignored --nocapture
    #[test] #[ignore] fn cost() {
        let f = Frame { w: 1920, h: 1080, b: vec![90; 1920 * 1080 * 3 / 2], hd: true, full: false }; let ms = |n: &str, g: &mut dyn FnMut()| { let t = Instant::now(); for _ in 0..60 { g(); } println!("{n}: {:.2} ms", t.elapsed().as_secs_f64() * 1000.0 / 60.0); };
        ms("shown 800x450", &mut || { std::hint::black_box(f.shown(800, 450, true)); }); ms("shown 1400x790", &mut || { std::hint::black_box(f.shown(1400, 790, true)); }); ms("closer", &mut || { std::hint::black_box(f.closer(230)); }); ms("copied", &mut || { std::hint::black_box(f.b.clone()); }); ms("the made-up scene's copy", &mut || { std::hint::black_box(crate::made::scene(1280, 720)); });
        let mut v = crate::page::tests::made_up(true); v.live.on = true; v.live.told.frame = Some(Arc::new(f.clone())); let mut c = crate::gfx::Canvas::new(1.0); c.resize(1280, 800); let q = crate::gfx::R::new(176, 64, 800, 450); ms("drawn alone", &mut || crate::page::picture(&mut c, &v, q)); ms("whole page", &mut || { crate::page::draw(&mut c, &v); });
    }
    #[test] #[ignore] fn smooth() { unsafe {
        use windows::Win32::Graphics::Dxgi::*; let _ = CoInitializeEx(None, COINIT_MULTITHREADED); MFStartup(MF_VERSION, MFSTARTUP_FULL).unwrap(); let d = dir("smooth"); let mut n = 0; let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
        let mut go = |name: &str, c: Option<&Card>| { let mut v = vec![]; for _ in 0..3 { n += 1; let t = Instant::now(); match Rec::make(&To { path: d.join(format!("{n}.mp4")), key: None }, 1920, 1080, 30, true, false, true, c) { Ok(r) => { v.push(format!("{:.0} ms", ms(t))); let _ = r.end(); } Err(e) => v.push(format!("{e}")) } } eprintln!("{name:<50} {}", v.join(", ")); };
        go("without", None); let f: IDXGIFactory1 = CreateDXGIFactory1().unwrap(); let mut all = vec![]; for i in 0.. { let Ok(a) = f.EnumAdapters1(i) else { break }; let k = a.GetDesc1().unwrap(); all.push((String::from_utf16_lossy(&k.Description).trim_end_matches('\0').to_string(), a)); }
        let t = Instant::now(); if let Ok(c) = Card::new() { eprintln!("the card is ready after {:.0} ms", ms(t)); go("with the one Windows takes", Some(&c)); } for (name, a) in &all { let t = Instant::now(); match Card::on(Some(&a.cast().unwrap())) { Ok(c) => { eprintln!("{name}: ready after {:.0} ms", ms(t)); go(name, Some(&c)); } Err(e) => eprintln!("{name}: {e}") } } go("without, again", None); let _ = std::fs::remove_dir_all(&d);
    } }
    #[test] fn chooses_and_names() {
        let s = |w, h, fps| Size { w, h, fps }; let all = [s(3840, 2160, 30), s(1920, 1080, 60), s(1920, 1080, 30), s(1920, 1080, 5), s(1280, 720, 30)]; assert_eq!(best(&all, Size::default()), Some(s(1920, 1080, 30))); assert_eq!(best(&all, s(3840, 2160, 30)), Some(s(3840, 2160, 30))); assert_eq!(best(&[s(1920, 1080, 5), s(1280, 720, 30)], Size::default()), Some(s(1280, 720, 30))); assert_eq!(best(&[s(4000, 3000, 10)], Size::default()), Some(s(4000, 3000, 10))); assert_eq!(best(&[], Size::default()), None);
        assert_eq!((hole(0, 0), hole(0, 100_000), hole(0, 1_500_000), hole(48_000, 10_000_000), hole(50_000, 10_000_000)), (0, 0, 7200, 0, 0));
        let p = |s: &str| PathBuf::from(s); assert_eq!(place(&p(r"C:\Users\A\Pictures"), &p(r"C:\Users\A"), &[p(r"C:\Users\A\OneDrive")]), p(r"C:\Users\A\Pictures\Sekisho")); assert_eq!(place(&p(r"C:\Users\A\onedrive\Pictures"), &p(r"C:\Users\A"), &[p(r"C:\Users\A\OneDrive")]), p(r"C:\Users\A\Sekisho")); assert_eq!(place(&p(r"C:\Users\A\OneDrive - Work\Bilder"), &p(r"C:\Users\A"), &[]), p(r"C:\Users\A\Sekisho"));
        let d = dir("names"); let a = free(&d, "png"); std::fs::write(&a, "x").unwrap(); let b = free(&d, "png"); assert!(a != b && !b.exists()); assert!(free(&d, "png") != b); std::fs::remove_dir_all(&d).unwrap();
    }
}
