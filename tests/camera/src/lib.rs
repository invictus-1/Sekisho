//! A made-up camera (grey pictures) and a reader, to find out what Windows allows. Only for the throwaway Windows.
#![allow(non_snake_case, clippy::missing_safety_doc)]
use std::{ffi::c_void, sync::{atomic::*, Mutex}, time::{Duration, Instant}};
use windows::{core::*, Win32::{Devices::{DeviceAndDriverInstallation::*, Enumeration::Pnp::*}, Foundation::*, Media::{KernelStreaming::*, MediaFoundation::*}, System::Com::{StructuredStorage::*, *}}};

pub const ID: GUID = GUID::from_u128(0x5b0f6a52_7d1e_4c39_9a44_0c2b8f6e1d77);
const SHARE: GUID = GUID::from_u128(0x44d1a9bc_2999_4238_ae43_0730ceb2ab1b);
const COLOR: GUID = PINNAME_VIDEO_CAPTURE;
const NONE: GUID = GUID::zeroed();

#[implement(IMFMediaStream, IKsControl)]
struct Stream { q: IMFMediaEventQueue, d: IMFStreamDescriptor, parent: Mutex<Option<IMFMediaSource>>, n: AtomicU32 }
#[implement(IMFMediaSourceEx, IMFGetService, IKsControl)]
struct Source { q: IMFMediaEventQueue, pd: IMFPresentationDescriptor, s: ComObject<Stream>, a: IMFAttributes, sa: IMFAttributes, seen: AtomicBool }

macro_rules! events { ($t:ident) => {
    impl IMFMediaEventGenerator_Impl for $t {
        fn GetEvent(&self, f: MEDIA_EVENT_GENERATOR_GET_EVENT_FLAGS) -> Result<IMFMediaEvent> { unsafe { self.q.GetEvent(f.0) } }
        fn BeginGetEvent(&self, c: Ref<IMFAsyncCallback>, s: Ref<IUnknown>) -> Result<()> { unsafe { self.q.BeginGetEvent(c.as_ref(), s.as_ref()) } }
        fn EndGetEvent(&self, r: Ref<IMFAsyncResult>) -> Result<IMFMediaEvent> { unsafe { self.q.EndGetEvent(r.as_ref()) } }
        fn QueueEvent(&self, m: u32, g: *const GUID, h: HRESULT, v: *const PROPVARIANT) -> Result<()> { unsafe { self.q.QueueEventParamVar(m, g, h, v) } }
    }
    impl IKsControl_Impl for $t {
        fn KsProperty(&self, _: *const KSIDENTIFIER, _: u32, _: *mut c_void, _: u32, _: *mut u32) -> Result<()> { Err(HRESULT(0x80070492u32 as i32).into()) }
        fn KsMethod(&self, _: *const KSIDENTIFIER, _: u32, _: *mut c_void, _: u32, _: *mut u32) -> Result<()> { Err(HRESULT(0x80070492u32 as i32).into()) }
        fn KsEvent(&self, _: *const KSIDENTIFIER, _: u32, _: *mut c_void, _: u32, _: *mut u32) -> Result<()> { Err(HRESULT(0x80070492u32 as i32).into()) }
    }
} }
events!(Stream_Impl); events!(Source_Impl);

impl IMFMediaStream_Impl for Stream_Impl {
    fn GetMediaSource(&self) -> Result<IMFMediaSource> { self.parent.lock().unwrap().clone().ok_or(MF_E_SHUTDOWN.into()) }
    fn GetStreamDescriptor(&self) -> Result<IMFStreamDescriptor> { Ok(self.d.clone()) }
    fn RequestSample(&self, token: Ref<IUnknown>) -> Result<()> { unsafe {
        std::thread::sleep(Duration::from_millis(33));
        let b = MFCreateMemoryBuffer(640 * 480 * 3 / 2)?; let mut p = std::ptr::null_mut(); b.Lock(&mut p, None, None)?;
        std::ptr::write_bytes(p, (self.n.fetch_add(1, Ordering::Relaxed) % 200) as u8 + 20, 640 * 480); std::ptr::write_bytes(p.add(640 * 480), 128, 640 * 240); b.Unlock()?; b.SetCurrentLength(640 * 480 * 3 / 2)?;
        let s = MFCreateSample()?; s.AddBuffer(&b)?; s.SetSampleTime(MFGetSystemTime())?; s.SetSampleDuration(333333)?;
        if let Some(t) = token.as_ref() { s.SetUnknown(&MFSampleExtension_Token, t)?; }
        self.q.QueueEventParamUnk(MEMediaSample.0 as u32, &NONE, S_OK, &s)
    } }
}
impl IMFMediaSource_Impl for Source_Impl {
    fn GetCharacteristics(&self) -> Result<u32> { Ok(MFMEDIASOURCE_IS_LIVE.0 as u32) }
    fn CreatePresentationDescriptor(&self) -> Result<IMFPresentationDescriptor> { unsafe { self.pd.Clone() } }
    fn Start(&self, _: Ref<IMFPresentationDescriptor>, _: *const GUID, v: *const PROPVARIANT) -> Result<()> { unsafe {
        let s: IMFMediaStream = self.s.to_interface(); let me: IMFMediaSource = self.to_object().to_interface::<IMFMediaSourceEx>().into(); *self.s.parent.lock().unwrap() = Some(me);
        let e = if self.seen.swap(true, Ordering::SeqCst) { MEUpdatedStream } else { MENewStream };
        self.q.QueueEventParamUnk(e.0 as u32, &NONE, S_OK, &s)?; self.q.QueueEventParamVar(MESourceStarted.0 as u32, &NONE, S_OK, v)?;
        self.s.q.QueueEventParamVar(MEStreamStarted.0 as u32, &NONE, S_OK, v)
    } }
    fn Stop(&self) -> Result<()> { unsafe { let v = PROPVARIANT::default(); self.q.QueueEventParamVar(MESourceStopped.0 as u32, &NONE, S_OK, &v)?; self.s.q.QueueEventParamVar(MEStreamStopped.0 as u32, &NONE, S_OK, &v) } }
    fn Pause(&self) -> Result<()> { Err(MF_E_INVALID_STATE_TRANSITION.into()) }
    fn Shutdown(&self) -> Result<()> { unsafe { *self.s.parent.lock().unwrap() = None; let _ = self.s.q.Shutdown(); let _ = self.q.Shutdown(); Ok(()) } }
}
impl IMFMediaSourceEx_Impl for Source_Impl {
    fn GetSourceAttributes(&self) -> Result<IMFAttributes> { Ok(self.a.clone()) }
    fn GetStreamAttributes(&self, _: u32) -> Result<IMFAttributes> { Ok(self.sa.clone()) }
    fn SetD3DManager(&self, _: Ref<IUnknown>) -> Result<()> { Ok(()) }
}
impl IMFGetService_Impl for Source_Impl { fn GetService(&self, _: *const GUID, _: *const GUID, _: *mut *mut c_void) -> Result<()> { Err(MF_E_UNSUPPORTED_SERVICE.into()) } }

unsafe fn attrs() -> Result<IMFAttributes> { let mut a = None; MFCreateAttributes(&mut a, 4)?; Ok(a.unwrap()) }
unsafe fn source() -> Result<IMFMediaSource> {
    let t = MFCreateMediaType()?; t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?; t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?; t.SetUINT64(&MF_MT_FRAME_SIZE, 640 << 32 | 480)?; t.SetUINT64(&MF_MT_FRAME_RATE, 30 << 32 | 1)?; t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, 1 << 32 | 1)?;
    t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?; t.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?; t.SetUINT32(&MF_MT_DEFAULT_STRIDE, 640)?; t.SetUINT32(&MF_MT_SAMPLE_SIZE, 640 * 480 * 3 / 2)?;
    let d = MFCreateStreamDescriptor(0, &[Some(t.clone())])?; d.GetMediaTypeHandler()?.SetCurrentMediaType(&t)?;
    let sa = attrs()?;
    for x in [&sa, &d.cast::<IMFAttributes>()?] { x.SetGUID(&MF_DEVICESTREAM_STREAM_CATEGORY, &COLOR)?; x.SetUINT32(&MF_DEVICESTREAM_STREAM_ID, 0)?; x.SetUINT32(&MF_DEVICESTREAM_FRAMESERVER_SHARED, 1)?; x.SetUINT32(&MF_DEVICESTREAM_ATTRIBUTE_FRAMESOURCE_TYPES, 1)?; }
    let pd = MFCreatePresentationDescriptor(Some(&[Some(d.clone())]))?; pd.SelectStream(0)?;
    let s = ComObject::new(Stream { q: MFCreateEventQueue()?, d, parent: Mutex::new(None), n: AtomicU32::new(0) });
    let x: IMFMediaSourceEx = Source { q: MFCreateEventQueue()?, pd, s, a: attrs()?, sa, seen: AtomicBool::new(false) }.into(); Ok(x.into())
}

#[implement(IMFActivate)]
struct Act { a: IMFAttributes, s: Mutex<Option<IMFMediaSource>> }
impl IMFActivate_Impl for Act_Impl {
    fn ActivateObject(&self, r: *const GUID, p: *mut *mut c_void) -> Result<()> { unsafe { let s = source()?; *self.s.lock().unwrap() = Some(s.clone()); s.query(r, p).ok() } }
    fn ShutdownObject(&self) -> Result<()> { Ok(()) }
    fn DetachObject(&self) -> Result<()> { *self.s.lock().unwrap() = None; Ok(()) }
}
macro_rules! pass { ($s:ident . $f:ident ( $($x:expr),* )) => { unsafe { (Interface::vtable(&$s.a).$f)(Interface::as_raw(&$s.a), $($x),*).ok() } } }
macro_rules! get { ($s:ident . $f:ident ( $($x:expr),* )) => { unsafe { let mut o = std::mem::zeroed(); (Interface::vtable(&$s.a).$f)(Interface::as_raw(&$s.a), $($x,)* &mut o).ok().map(|_| o) } } }
impl IMFAttributes_Impl for Act_Impl {
    fn GetItem(&self, g: *const GUID, v: *mut PROPVARIANT) -> Result<()> { pass!(self.GetItem(g, v as _)) }
    fn GetItemType(&self, g: *const GUID) -> Result<MF_ATTRIBUTE_TYPE> { get!(self.GetItemType(g)) }
    fn CompareItem(&self, g: *const GUID, v: *const PROPVARIANT) -> Result<BOOL> { get!(self.CompareItem(g, v as _)) }
    fn Compare(&self, t: Ref<IMFAttributes>, m: MF_ATTRIBUTES_MATCH_TYPE) -> Result<BOOL> { unsafe { self.a.Compare(t.as_ref(), m) } }
    fn GetUINT32(&self, g: *const GUID) -> Result<u32> { get!(self.GetUINT32(g)) }
    fn GetUINT64(&self, g: *const GUID) -> Result<u64> { get!(self.GetUINT64(g)) }
    fn GetDouble(&self, g: *const GUID) -> Result<f64> { get!(self.GetDouble(g)) }
    fn GetGUID(&self, g: *const GUID) -> Result<GUID> { get!(self.GetGUID(g)) }
    fn GetStringLength(&self, g: *const GUID) -> Result<u32> { get!(self.GetStringLength(g)) }
    fn GetString(&self, g: *const GUID, p: PWSTR, n: u32, l: *mut u32) -> Result<()> { pass!(self.GetString(g, p, n, l)) }
    fn GetAllocatedString(&self, g: *const GUID, p: *mut PWSTR, l: *mut u32) -> Result<()> { pass!(self.GetAllocatedString(g, p, l)) }
    fn GetBlobSize(&self, g: *const GUID) -> Result<u32> { get!(self.GetBlobSize(g)) }
    fn GetBlob(&self, g: *const GUID, p: *mut u8, n: u32, l: *mut u32) -> Result<()> { pass!(self.GetBlob(g, p, n, l)) }
    fn GetAllocatedBlob(&self, g: *const GUID, p: *mut *mut u8, l: *mut u32) -> Result<()> { pass!(self.GetAllocatedBlob(g, p, l)) }
    fn GetUnknown(&self, g: *const GUID, r: *const GUID, p: *mut *mut c_void) -> Result<()> { pass!(self.GetUnknown(g, r, p)) }
    fn SetItem(&self, g: *const GUID, v: *const PROPVARIANT) -> Result<()> { pass!(self.SetItem(g, v as _)) }
    fn DeleteItem(&self, g: *const GUID) -> Result<()> { pass!(self.DeleteItem(g)) }
    fn DeleteAllItems(&self) -> Result<()> { pass!(self.DeleteAllItems()) }
    fn SetUINT32(&self, g: *const GUID, v: u32) -> Result<()> { pass!(self.SetUINT32(g, v)) }
    fn SetUINT64(&self, g: *const GUID, v: u64) -> Result<()> { pass!(self.SetUINT64(g, v)) }
    fn SetDouble(&self, g: *const GUID, v: f64) -> Result<()> { pass!(self.SetDouble(g, v)) }
    fn SetGUID(&self, g: *const GUID, v: *const GUID) -> Result<()> { pass!(self.SetGUID(g, v)) }
    fn SetString(&self, g: *const GUID, v: &PCWSTR) -> Result<()> { pass!(self.SetString(g, *v)) }
    fn SetBlob(&self, g: *const GUID, p: *const u8, n: u32) -> Result<()> { pass!(self.SetBlob(g, p, n)) }
    fn SetUnknown(&self, g: *const GUID, u: Ref<IUnknown>) -> Result<()> { unsafe { self.a.SetUnknown(g, u.as_ref()) } }
    fn LockStore(&self) -> Result<()> { pass!(self.LockStore()) }
    fn UnlockStore(&self) -> Result<()> { pass!(self.UnlockStore()) }
    fn GetCount(&self) -> Result<u32> { get!(self.GetCount()) }
    fn GetItemByIndex(&self, i: u32, g: *mut GUID, v: *mut PROPVARIANT) -> Result<()> { pass!(self.GetItemByIndex(i, g, v as _)) }
    fn CopyAllItems(&self, d: Ref<IMFAttributes>) -> Result<()> { unsafe { self.a.CopyAllItems(d.as_ref()) } }
}
#[implement(IClassFactory)]
struct Fab;
impl IClassFactory_Impl for Fab_Impl {
    fn CreateInstance(&self, _: Ref<IUnknown>, r: *const GUID, p: *mut *mut c_void) -> Result<()> { unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL)?; let a: IMFActivate = Act { a: attrs()?, s: Mutex::new(None) }.into(); a.query(r, p).ok() } }
    fn LockServer(&self, _: BOOL) -> Result<()> { Ok(()) }
}
#[no_mangle] pub unsafe extern "system" fn DllGetClassObject(c: *const GUID, r: *const GUID, p: *mut *mut c_void) -> HRESULT { if *c != ID { return CLASS_E_CLASSNOTAVAILABLE; } let f: IClassFactory = Fab.into(); f.query(r, p) }
#[no_mangle] pub extern "system" fn DllCanUnloadNow() -> HRESULT { S_FALSE }
/// For rundll32, a program signed by Microsoft: reads for 3 seconds and writes what came into the file named.
#[no_mangle] pub unsafe extern "system" fn ReadW(_: HWND, _: HINSTANCE, line: PCWSTR, _: i32) { let _ = std::fs::write(line.to_string().unwrap_or_default().trim(), read(1, 3)); }

// ---- the programs' side ----
pub fn make(s: u64) { unsafe {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED); MFStartup(MF_VERSION, MFSTARTUP_FULL).unwrap(); let id = HSTRING::from(format!("{{{ID:?}}}"));
    for (life, l) in [(MFVirtualCameraLifetime_Session, "session"), (MFVirtualCameraLifetime_System, "system")] { for (who, w) in [(MFVirtualCameraAccess_AllUsers, "all"), (MFVirtualCameraAccess_CurrentUser, "me")] {
        match MFCreateVirtualCamera(MFVirtualCameraType_SoftwareCameraSource, life, who, w!("Made-up camera"), &id, None) {
            Err(e) => println!("{l} {w}: refused when made: {:#x} {}", e.code().0, e.message()),
            Ok(c) => match c.Start(None::<&IMFAsyncCallback>) { Err(e) => { println!("{l} {w}: refused at the start: {:#x} {}", e.code().0, e.message()); let _ = c.Remove(); } Ok(()) => { println!("camera made ({l} {w})"); std::thread::sleep(Duration::from_secs(s)); let _ = c.Remove(); return; } },
        }
    } }
    println!("camera NOT made");
} }
static ANSWER: Mutex<Option<(i32, String)>> = Mutex::new(None);
unsafe extern "system" fn made(_: HSWDEVICE, r: HRESULT, _: *const c_void, id: PCWSTR) { *ANSWER.lock().unwrap() = Some((r.0, if id.is_null() { String::new() } else { id.to_string().unwrap_or_default() })); }
/// A device that only stands there as a camera, without pictures: enough to switch it off and on. Gone ("unplugged") when this ends.
pub fn dev(s: u64) { let h = device(w!("SEKISHO"), w!("camera0"), w!("HTREE\\ROOT\\0"), w!("Stand-in camera"), "{ca3e7ab9-b4c3-4ae6-8251-579ef933890f}"); if h.is_some() { std::thread::sleep(Duration::from_secs(s)); } if let Some(h) = h { unsafe { SwDeviceClose(h); } } }
/// A sound device that only stands there: a microphone, and with `speaker` a speaker on the same device, as in a headset.
pub fn sound(s: u64, speaker: bool) { const ENDS: &str = "{c166523c-fe0c-4a94-a586-f1a80cfbbf3e}"; let up = w!("SWD\\SEKISHO\\HEADSET0");
    let mut all = vec![device(w!("SEKISHO"), w!("headset0"), w!("HTREE\\ROOT\\0"), w!("Stand-in headset"), "{4d36e96c-e325-11ce-bfc1-08002be10318}")];
    if speaker { all.push(device(w!("MMDEVAPI"), w!("{0.0.0.00000000}.{5b0f6a52-7d1e-4c39-9a44-0c2b8f6e1d79}"), up, w!("Stand-in speaker"), ENDS)); }
    all.push(device(w!("MMDEVAPI"), w!("{0.0.1.00000000}.{5b0f6a52-7d1e-4c39-9a44-0c2b8f6e1d78}"), up, w!("Stand-in microphone"), ENDS));
    println!("ready"); std::thread::sleep(Duration::from_secs(s)); for h in all.into_iter().rev().flatten() { unsafe { SwDeviceClose(h); } }
}
fn device(by: PCWSTR, name: PCWSTR, up: PCWSTR, says: PCWSTR, class: &str) -> Option<HSWDEVICE> { unsafe {
    let hw: Vec<u16> = "SEKISHO_STAND_IN\0\0".encode_utf16().collect(); let i = SW_DEVICE_CREATE_INFO { cbSize: size_of::<SW_DEVICE_CREATE_INFO>() as u32, pszInstanceId: name, pszzHardwareIds: PCWSTR(hw.as_ptr()), CapabilityFlags: 2, pszDeviceDescription: says, ..Default::default() };
    *ANSWER.lock().unwrap() = None; let h = match SwDeviceCreate(by, up, &i, None, Some(made), None) { Ok(h) => h, Err(e) => { println!("device NOT made: {e:?}"); return None; } };
    for _ in 0..100 { if ANSWER.lock().unwrap().is_some() { break; } std::thread::sleep(Duration::from_millis(100)); }
    let Some((r, id)) = ANSWER.lock().unwrap().clone() else { println!("device NOT made: no answer"); return None }; if r < 0 { println!("device NOT made: {r:#x}"); return None; }
    let (mut d, c) = (0, HSTRING::from(class)); let l = CM_Locate_DevNodeW(&mut d, &HSTRING::from(id.as_str()), CM_LOCATE_DEVNODE_NORMAL);
    let k = CM_Set_DevNode_Registry_PropertyW(d, CM_DRP_CLASSGUID, Some(c.as_ptr() as _), (c.len() as u32 + 1) * 2, 0);
    println!("stand-in made {id} (found {}, class {})", l.0, k.0); Some(h)
} }
pub fn read(share: u32, s: u64) -> String { let t = Instant::now(); let mut n = 0; match unsafe { read_(share, s, &mut n) } { Ok(f) => format!("OK, {n} pictures in {s} s, first after {f} ms"), Err(e) => format!("REFUSED after {n} pictures, {} ms: {:#x} {}", t.elapsed().as_millis(), e.code().0, e.message()) } }
unsafe fn read_(share: u32, s: u64, n: &mut u32) -> Result<u128> {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED); MFStartup(MF_VERSION, MFSTARTUP_FULL)?; let t0 = Instant::now();
    let a = attrs()?; a.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)?;
    let (mut l, mut c) = (std::ptr::null_mut(), 0); MFEnumDeviceSources(&a, &mut l, &mut c)?; if c == 0 { return Err(Error::new(HRESULT(0x80070490u32 as i32), "no camera in the list")); }
    let d = (*l).clone().unwrap(); d.SetUINT32(&SHARE, share)?; let src: IMFMediaSource = d.ActivateObject()?; let r = MFCreateSourceReaderFromMediaSource(&src, None)?;
    let (t, mut first) = (Instant::now(), 0);
    while t.elapsed().as_secs() < s { let (mut f, mut smp) = (0, None); r.ReadSample(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, 0, None, Some(&mut f), None, Some(&mut smp))?; if smp.is_some() { if *n == 0 { first = t0.elapsed().as_millis(); } *n += 1; } if f & 1 != 0 { return Err(Error::new(HRESULT(0x80004005u32 as i32), "stream error")); } }
    let _ = src.Shutdown(); Ok(first)
}
#[implement(IMFSensorActivitiesReportCallback)]
struct Seen(Instant);
impl IMFSensorActivitiesReportCallback_Impl for Seen_Impl { fn OnActivitiesReport(&self, r: Ref<IMFSensorActivitiesReport>) -> Result<()> { unsafe {
    let r = r.ok()?; for i in 0..r.GetCount()? { let d = r.GetActivityReport(i)?; for j in 0..d.GetProcessCount()? { let p = d.GetProcessActivity(j)?; println!("watch {} ms: program {} streams={} mode={}", self.0.elapsed().as_millis(), p.GetProcessId()?, p.GetStreamingState()?.as_bool(), p.GetStreamingMode()?.0); } } Ok(())
} } }
pub fn watch(s: u64) { unsafe {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED); MFStartup(MF_VERSION, MFSTARTUP_FULL).unwrap(); let c: IMFSensorActivitiesReportCallback = Seen(Instant::now()).into();
    match MFCreateSensorActivityMonitor(&c).and_then(|m| m.Start().map(|_| m)) { Ok(m) => { println!("watching"); std::thread::sleep(Duration::from_secs(s)); let _ = m.Stop(); } Err(e) => println!("watch REFUSED {e:?}") }
} }
