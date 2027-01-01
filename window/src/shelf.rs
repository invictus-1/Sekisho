// SPDX-License-Identifier: GPL-3.0-only

//! The locked pictures: where they lie, which there are, and how one is shown or taken out.
use crate::{fill, words::tr, seal::{self, Front, Keep, Sealed, Secret, EXT, KEY}}; use std::{fs, io::{self, Read, Seek}, path::{Path, PathBuf}, sync::{Arc, Mutex}}; use zeroize::Zeroizing;
use windows::{core::*, Win32::{Graphics::Imaging::*, System::Com::*}};

/// One that could be opened. Newest first in every list.
pub struct Shot { pub path: PathBuf, pub front: Front }
impl Shot { /** The name on the drive, which says nothing. */ pub fn file(&self) -> String { self.path.file_name().unwrap_or_default().to_string_lossy().into_owned() } }
/// Ready to be drawn, 0xffRRGGBB.
pub struct Pic { pub w: i32, pub h: i32, pub px: Vec<u32> }
pub fn dir(pictures: &Path) -> PathBuf { pictures.join("Locked") }
/// The key lies beside the pictures, so that a copy of the folder is complete, and once more in the person's own folder.
pub fn keep(pictures: &Path) -> Option<Keep> { Some(Keep { at: [dir(pictures).join(KEY), PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Sekisho").join(KEY)] }) }
fn files(d: &Path) -> Vec<PathBuf> { fs::read_dir(d).map(|l| l.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == EXT) && !p.file_name().unwrap_or_default().to_string_lossy().starts_with("unfinished")).collect()).unwrap_or_default() }
pub fn count(d: &Path) -> usize { files(d).len() }
/// All that this key opens, and how many it doesn't.
pub fn list(d: &Path, s: &Secret) -> (Vec<Shot>, usize) {
    let all = files(d); let n = all.len(); let mut v: Vec<Shot> = side_by_side(all, |path| Sealed::open(&path, s).ok().map(|(_, front)| Shot { path, front })).into_iter().flatten().collect(); in_order(&mut v); let bad = n - v.len(); (v, bad)
}
/// The same with each of them, on several processors when there are many. In the same order.
pub fn side_by_side<A: Send, B: Send>(all: Vec<A>, f: impl Fn(A) -> B + Sync) -> Vec<B> {
    let n = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8).min(all.len().div_ceil(2)); if n < 2 { return all.into_iter().map(f).collect(); } let todo = Mutex::new(all.into_iter().enumerate()); let done = Mutex::new(vec![]);
    std::thread::scope(|s| for _ in 0..n { s.spawn(|| loop { let Some((i, a)) = todo.lock().unwrap_or_else(|e| e.into_inner()).next() else { return }; let b = f(a); done.lock().unwrap_or_else(|e| e.into_inner()).push((i, b)); }); }); let mut v = done.into_inner().unwrap_or_else(|e| e.into_inner()); v.sort_by_key(|o| o.0); v.into_iter().map(|o| o.1).collect()
}
/// Newest first. A burst stays in one piece, also when it took longer than a second and something else was taken in the same one.
pub fn in_order(v: &mut [Shot]) { let mut last = std::collections::HashMap::<String, u64>::new(); for f in v.iter().map(|s| &s.front).filter(|f| !f.group.is_empty()) { let l = last.entry(f.group.clone()).or_default(); *l = f.at.max(*l); } v.sort_by_cached_key(|s| { let f = &s.front; std::cmp::Reverse(match last.get(&f.group) { Some(l) => (*l, f.group.clone(), f.name.clone()), None => (f.at, f.name.clone(), String::new()) }) }); }
pub fn bytes(p: &Path, s: &Secret) -> io::Result<Zeroizing<Vec<u8>>> { let (mut f, _) = Sealed::open(p, s)?; let mut b = Zeroizing::new(vec![]); if f.len() > MOST { return Err(io::ErrorKind::InvalidData.into()); } b.try_reserve_exact(f.len() as usize).map_err(|_| io::ErrorKind::OutOfMemory)?; f.read_to_end(&mut b)?; Ok(b) }
/// No picture is larger. Anybody who can write into the folder can put a file there that claims to be.
const MOST: u64 = 500_000_000;
/// What it is by its first bytes, and how such a file may end. Nothing else ever comes out: a file from a stranger could call itself a program.
fn kind(b: &[u8]) -> Option<&'static [&'static str]> { if b.starts_with(&[0xff, 0xd8, 0xff]) { Some(&["jpg", "jpeg"]) } else if b.starts_with(b"\x89PNG") { Some(&["png"]) } else if b.get(4..8) == Some(b"ftyp") { Some(&["mp4"]) } else { None } }
/// As large as fits into `w` and `h`.
pub fn decode(b: &[u8], w: i32, h: i32) -> Result<Pic> { unsafe {
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let i: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?; let s = i.CreateStream()?; s.InitializeFromMemory(b)?; let f = i.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
    let (mut a, mut c) = (0, 0); f.GetSize(&mut a, &mut c)?; if a == 0 || c == 0 || w < 1 || h < 1 { return Err(HRESULT(0x80004005u32 as i32).into()); } let k = (w as f64 / a as f64).min(h as f64 / c as f64); let (w, h) = (((a as f64 * k) as i32).clamp(1, w), ((c as f64 * k) as i32).clamp(1, h));
    let z = i.CreateBitmapScaler()?; z.Initialize(&f, w as u32, h as u32, WICBitmapInterpolationModeFant)?; let o = i.CreateFormatConverter()?; o.Initialize(&z, &GUID_WICPixelFormat32bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
    let mut raw = vec![0u8; (w * h * 4) as usize]; o.CopyPixels(std::ptr::null(), w as u32 * 4, &mut raw)?; Ok(Pic { w, h, px: raw.chunks_exact(4).map(|p| 0xff00_0000 | (p[2] as u32) << 16 | (p[1] as u32) << 8 | p[0] as u32).collect() })
} }
/// An ordinary copy, readable by everybody, in the ordinary folder. Never over another file.
pub fn out(s: &Shot, k: &Secret, to: &Path) -> std::result::Result<PathBuf, String> {
    let no = |e: io::Error| { match e.raw_os_error() { Some(112 | 39) => tr("There is no room left on the drive.").into(), _ if e.kind() == io::ErrorKind::InvalidData => tr("It was damaged or changed.").into(), _ => fill!("It couldn't be copied: {e}", e = e) } }; fs::create_dir_all(to).map_err(no)?; let (mut f, _) = Sealed::open(&s.path, k).map_err(no)?;
    let mut b = [0; 12]; f.read_exact(&mut b).and_then(|_| f.seek(io::SeekFrom::Start(0))).map_err(no)?; let ends = kind(&b).ok_or_else(|| no(io::ErrorKind::InvalidData.into()))?;
    // The name comes out of a file: nothing in it may lead to another folder.
    let n: String = s.front.name.chars().map(|c| if c.is_control() || r#"\/:*?"<>|"#.contains(c) { '_' } else { c }).collect(); let n = Path::new(if n.trim_matches(['.', ' ']).is_empty() { "Picture" } else { &n }).to_path_buf(); let (stem, ext) = (n.file_stem().unwrap_or_default().to_string_lossy().to_string(), n.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()); let ext = format!(".{}", ends.iter().find(|e| **e == ext).unwrap_or(&ends[0]));
    for i in 1..1000 { let p = to.join(if i == 1 { format!("{stem}{ext}") } else { format!("{stem} ({i}){ext}") }); let mut o = match fs::OpenOptions::new().write(true).create_new(true).open(&p) { Ok(o) => o, Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue, Err(e) => return Err(no(e)) }; return match io::copy(&mut f, &mut o).and_then(|_| o.sync_all()) { Ok(()) => Ok(p), Err(e) => { drop(o); let _ = fs::remove_file(&p); Err(no(e)) } }; } Err(tr("It couldn't be copied.").into())
}
/// Into Windows' Recycle Bin, still locked. Where there is none, Windows asks first.
/// All of them in one go, so that it asks once at most. Returns those that are gone from here.
pub fn bin(all: Vec<PathBuf>) -> Vec<PathBuf> { use windows_sys::Win32::UI::Shell::*; if all.is_empty() { return all; } let w: Vec<u16> = all.iter().flat_map(|p| sekisho::win::wide(&p.to_string_lossy())).chain([0]).collect(); unsafe { let mut o: SHFILEOPSTRUCTW = std::mem::zeroed(); o.wFunc = FO_DELETE; o.pFrom = w.as_ptr(); o.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING) as u16; SHFileOperationW(&mut o); } all.into_iter().filter(|p| !p.exists()).collect() }
/// For the part that plays it.
pub fn stream(p: &Path, s: &Secret) -> io::Result<Arc<Mutex<Sealed>>> { Ok(Arc::new(Mutex::new(Sealed::open(p, s)?.0))) }
/// A password, a recovery key, and both files with it: nothing is written yet.
pub fn fresh(old: Option<(&seal::KeyFile, &Arc<Secret>)>, password: &str) -> seal::Res<(seal::KeyFile, Arc<Secret>, Zeroizing<String>)> { let s = match old { Some((_, s)) => s.clone(), None => Arc::new(Secret::new()?) }; let r = seal::recovery()?; Ok((seal::KeyFile::new(&s, password, &r, old.map(|o| o.0))?, s, r)) }

#[cfg(test)]
mod tests {
    use super::*; use std::io::Write;
    fn put(d: &Path, s: &Secret, name: &str, at: u64, b: &[u8]) { let mut f = Sealed::new(&d.join(seal::name().unwrap()), &s.public()).unwrap(); f.write_all(b).unwrap(); f.finish(&Front { name: name.into(), at, ..Front::default() }).unwrap(); }
    #[test] #[ignore] fn smooth() {
        let d = seal::tests::dir("smooth"); let s = Secret::new().unwrap(); let b = vec![7u8; 300_000]; for i in 0..1500 { let mut f = Sealed::new(&d.join(seal::name().unwrap()), &s.public()).unwrap(); f.write_all(&b[..if i == 0 { b.len() } else { 2000 }]).unwrap(); f.finish(&Front { name: i.to_string(), at: i, thumb: vec![3; 12_000], ..Front::default() }).unwrap(); }
        for _ in 0..3 { let t = std::time::Instant::now(); let (v, bad) = list(&d, &s); eprintln!("opening {} locked ones {:>25.1} ms", v.len(), t.elapsed().as_secs_f64() * 1000.0); assert_eq!((v.len(), bad), (1500, 0)); }
        let mut f = crate::folders::Folders::default(); let a = f.add(0, "a").unwrap(); f.put((0..5000).map(|i| format!("{i:024}.sekisho")), &Default::default(), a).unwrap(); for _ in 0..3 { let t = std::time::Instant::now(); f.write(&d, &s.public()).unwrap(); eprintln!("writing the folders of 5000 {:>23.1} ms", t.elapsed().as_secs_f64() * 1000.0); }
        let t = std::time::Instant::now(); crate::folders::Folders::read(&d, &s).unwrap(); eprintln!("reading them {:>38.1} ms", t.elapsed().as_secs_f64() * 1000.0); fs::remove_dir_all(&d).unwrap();
    }
    #[test] fn a_burst_stays_together() {
        let one = |name: &str, at, group: &str| Shot { path: name.into(), front: Front { name: name.into(), at, group: group.into(), ..Default::default() } }; let g = "x 05 burst";
        let mut v = vec![one("x 05 burst 001.jpg", 5, g), one("x 05.jpg", 5, ""), one("x 05 burst 003.jpg", 6, g), one("x 06.jpg", 6, ""), one("x 05 burst 002.jpg", 5, g), one("x 04.mp4", 4, "")]; in_order(&mut v); let n: Vec<_> = v.iter().map(|s| s.front.name.as_str()).collect(); assert_eq!(n, ["x 06.jpg", "x 05 burst 003.jpg", "x 05 burst 002.jpg", "x 05 burst 001.jpg", "x 05.jpg", "x 04.mp4"]);
    }
    #[test] fn finds_shows_and_takes_out() {
        let d = seal::tests::dir("shelf"); let l = dir(&d); fs::create_dir_all(&l).unwrap(); let s = Secret::new().unwrap(); let px: Vec<u8> = (0..64 * 32).flat_map(|i| if i % 64 < 32 { [200, 30, 30] } else { [20, 20, 220] }).collect(); let b = crate::cam::encode(64, 32, &px, true, 1.0).unwrap();
        put(&l, &s, "old.png", 5, &b); put(&l, &s, "new.png", 9, &b); put(&l, &s, r"..\..\bad:name.png", 7, &b); put(&l, &Secret::new().unwrap(), "theirs", 8, &b); fs::write(l.join(format!("unfinished x.{EXT}")), "x").unwrap(); fs::write(l.join(KEY), "x").unwrap();
        let (v, bad) = list(&l, &s); assert_eq!((v.iter().map(|s| s.front.at).collect::<Vec<_>>(), bad, count(&l)), (vec![9, 7, 5], 1, 4)); let b = bytes(&v[0].path, &s).unwrap(); let p = decode(&b, 32, 100).unwrap(); assert_eq!((p.w, p.h), (32, 16)); assert!(p.px[0] & 0xff > 150 && p.px[31] >> 16 & 0xff > 150, "{:x} {:x}", p.px[0], p.px[31]); assert!(decode(b"rubbish", 9, 9).is_err());
        let a = out(&v[0], &s, &d).unwrap(); assert_eq!((a.clone(), fs::read(&a).unwrap() == *b), (d.join("new.png"), true)); assert_eq!(out(&v[0], &s, &d).unwrap(), d.join("new (2).png")); let c = out(&v[1], &s, &d).unwrap(); assert_eq!(c.parent().unwrap(), d);
        // A file from a stranger that calls itself a program doesn't come out, and a picture never as one.
        put(&l, &s, "game.exe", 20, b"MZ not a picture at all"); put(&l, &s, "holiday.exe", 19, &b); let (v, _) = list(&l, &s); assert!(out(&v[0], &s, &d).is_err() && !d.join("game.exe").exists()); assert_eq!(out(&v[1], &s, &d).unwrap(), d.join("holiday.png")); fs::remove_dir_all(&d).unwrap();
    }
}
