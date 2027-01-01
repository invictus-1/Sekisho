// SPDX-License-Identifier: GPL-3.0-only

//! What this person set, which programs they know, and who used the camera and the microphone. Two small text files in
//! their own folder. Nothing goes anywhere else.
use crate::{words::Lang, cam::Size, hand::{self, Was}}; use std::{fs, path::PathBuf};

/// For how many minutes each of the three ways in opens, one after the other.
pub const TIMES: [u16; 6] = [5, 15, 60, 180, 360, 720];
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Look { Dark, Light, Windows }
#[derive(Clone, PartialEq, Debug)]
pub struct Set { pub look: Look, /** Nothing: as Windows. */ pub lang: Option<Lang>, /** Close at once when a program joins that isn't known. */ pub strict: bool, pub times: [u16; 3], /** Their paths. */ pub known: Vec<String>,
    pub png: bool, /** Seconds. */ pub timer: u8, pub grid: bool, pub mirror: bool, pub sound: bool, /** Nothing: the first one. */ pub camera: String, pub size: Size,
    /** Pictures in a burst. */ pub burst: u8, /** Seconds between two pictures of a time-lapse. */ pub every: u8, /** What has to be put back in a camera, by its name. */ pub owed: Vec<(String, Vec<Was>)>, /** New pictures are locked, once there is a password. */ pub locked: bool }
impl Default for Set { fn default() -> Set { Set { look: Look::Dark, lang: None, strict: false, times: [60, 60, 15], known: vec![], png: false, timer: 0, grid: false, mirror: true, sound: true, camera: String::new(), size: Size::default(), burst: 10, every: 2, owed: vec![], locked: true } } }
pub const TIMERS: [u8; 4] = [0, 3, 5, 10];
pub const BURSTS: [u8; 4] = [5, 10, 20, 50];
pub const EVERY: [u8; 6] = [1, 2, 5, 10, 30, 60];
impl Set {
    pub fn read(s: &str) -> Set {
        let mut o = Set::default();
        for l in s.lines() { let Some((k, v)) = l.split_once('=') else { continue }; match k {
            "look" => o.look = match v { "light" => Look::Light, "windows" => Look::Windows, _ => Look::Dark },
            "language" => o.lang = Lang::from_tag(v),
            "strict" => o.strict = v == "1",
            "times" => for (t, n) in o.times.iter_mut().zip(v.split(',')) { if let Some(n) = n.parse().ok().filter(|n| TIMES.contains(n)) { *t = n; } },
            "known" if v.contains('\\') && o.known.len() < 500 && !o.knows(v) => o.known.push(v.into()),
            "png" => o.png = v == "1", "grid" => o.grid = v == "1", "mirror" => o.mirror = v != "0", "sound" => o.sound = v != "0", "camera" => o.camera = v.into(),
            "locked" => o.locked = v != "0",
            "timer" => if let Some(n) = v.parse().ok().filter(|n| TIMERS.contains(n)) { o.timer = n; },
            "burst" => if let Some(n) = v.parse().ok().filter(|n| BURSTS.contains(n)) { o.burst = n; }, "every" => if let Some(n) = v.parse().ok().filter(|n| EVERY.contains(n)) { o.every = n; },
            "owed" => if let Some((w, n)) = v.split_once('|') { let w = hand::read(w); if !w.is_empty() && o.owed.len() < 50 { o.owed.push((n.into(), w)); } },
            "size" => if let [w, h, fps] = v.split(',').filter_map(|n| n.parse().ok()).collect::<Vec<u32>>()[..] { o.size = Size { w, h, fps }; },
            _ => {}
        } }
        o
    }
    pub fn write(&self) -> String { format!("look={}\nlanguage={}\nstrict={}\ntimes={}\npng={}\ntimer={}\ngrid={}\nmirror={}\nsound={}\ncamera={}\nsize={},{},{}\nburst={}\nevery={}\nlocked={}\n{}{}", match self.look { Look::Dark => "dark", Look::Light => "light", Look::Windows => "windows" }, self.lang.map_or("", |l| l.tag()), self.strict as u8, self.times.map(|t| t.to_string()).join(","), self.png as u8, self.timer, self.grid as u8, self.mirror as u8, self.sound as u8, self.camera.replace(['\r', '\n'], " "), self.size.w, self.size.h, self.size.fps, self.burst, self.every, self.locked as u8, self.owed.iter().map(|o| format!("owed={}|{}\n", hand::write(&o.1), o.0.replace(['\r', '\n'], " "))).collect::<String>(), self.known.iter().map(|k| format!("known={k}\n")).collect::<String>()) }
    pub fn knows(&self, path: &str) -> bool { self.known.iter().any(|k| k.to_lowercase() == path.to_lowercase()) }
}

/// One program that used one or both. Times in seconds since 1970; no end while it still does.
#[derive(Clone, PartialEq, Debug)]
pub struct Use { pub path: String, pub name: String, pub camera: bool, pub microphone: bool, pub from: u64, pub to: Option<u64> }
impl Use {
    /// One that is still there ends now, as far as the file knows: if Sekisho is ended by force, it was there at least.
    fn write(&self) -> Option<String> { let c = |s: &str| s.replace(['\t', '\r', '\n'], " "); Some(format!("{}\t{}\t{}{}\t{}\t{}\n", self.from, self.to.unwrap_or(self.from), if self.camera { "c" } else { "" }, if self.microphone { "m" } else { "" }, c(&self.name), c(&self.path))) }
    fn read(l: &str) -> Option<Use> { let v: Vec<&str> = l.split('\t').collect(); let [from, to, what, name, path] = v[..] else { return None }; Some(Use { path: path.into(), name: name.into(), camera: what.contains('c'), microphone: what.contains('m'), from: from.parse().ok()?, to: Some(to.parse().ok()?) }) }
}
/// One that is there at this moment.
#[derive(Clone, PartialEq, Debug)]
pub struct Here { pub path: String, pub name: String, pub camera: bool, pub microphone: bool }
/// Writes down who came and who went. Returns who is new, and whether somebody went.
pub fn join(all: &mut Vec<Use>, here: &[Here], now: u64) -> (Vec<Here>, bool) {
    // Two of the same program are one line.
    let mut v: Vec<Here> = vec![]; for h in here { match v.iter_mut().find(|o| o.path == h.path) { Some(o) => { o.camera |= h.camera; o.microphone |= h.microphone; } None => v.push(h.clone()) } }
    let mut went = false; for u in all.iter_mut().filter(|u| u.to.is_none()) { if !v.iter().any(|h| h.path == u.path) { u.to = Some(now.max(u.from)); went = true; } }
    let mut new = vec![];
    for h in v {
        // Gone for a few seconds only, as when a call changes its microphone: that goes on with the same line.
        match all.iter_mut().rev().find(|u| u.path == h.path && u.to.is_none_or(|t| now.saturating_sub(t) <= 5)) { Some(u) => { u.to = None; u.camera |= h.camera; u.microphone |= h.microphone; } None => { all.push(Use { path: h.path.clone(), name: h.name.clone(), camera: h.camera, microphone: h.microphone, from: now, to: None }); new.push(h); } }
    }
    (new, went)
}
/// Somebody there now who isn't known, when that closes the gate.
pub fn stranger(set: &Set, all: &[Use]) -> Option<String> { all.iter().find(|u| set.strict && u.to.is_none() && !set.knows(&u.path)).map(|u| u.name.clone()) }
/// The newest 400.
pub fn uses(s: &str) -> Vec<Use> { let v: Vec<Use> = s.lines().filter_map(Use::read).collect(); v[v.len().saturating_sub(400)..].to_vec() }
pub fn lines(v: &[Use]) -> String { v[v.len().saturating_sub(400)..].iter().filter_map(Use::write).collect() }

pub fn place(name: &str) -> Option<PathBuf> { Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Sekisho").join(name)) }
pub fn load(name: &str) -> String { place(name).and_then(|p| fs::read_to_string(p).ok()).unwrap_or_default() }
/// Beside it first, then in its place: never half a file.
pub fn save(name: &str, s: &str) { if let Some(p) = place(name) { let n = p.with_extension("new"); let _ = p.parent().map(fs::create_dir_all); if let Err(e) = fs::write(&n, s).and_then(|_| fs::rename(&n, &p)) { crate::problems::note(crate::problem_list::Problem::Settings, &e); } } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn comes_and_goes() {
        let h = |p: &str, camera, microphone| Here { path: p.into(), name: p.to_uppercase(), camera, microphone }; let mut v = vec![];
        assert_eq!(join(&mut v, &[h("a", true, false), h("a", false, true), h("b", false, true)], 10), (vec![h("a", true, true), h("b", false, true)], false)); assert_eq!(v.len(), 2);
        assert_eq!(join(&mut v, &[h("a", true, true)], 20), (vec![], true)); assert_eq!((v[0].to, v[1].to), (None, Some(20)));
        assert_eq!(join(&mut v, &[h("a", true, true), h("b", true, false)], 24), (vec![], false)); assert_eq!((v.len(), v[1].to, v[1].from, v[1].camera), (2, None, 10, true), "only changed its microphone");
        assert_eq!(join(&mut v, &[], 30), (vec![], true)); assert_eq!(join(&mut v, &[h("b", true, false)], 36).0.len(), 1); assert_eq!((v.len(), v[1].to, v[2].from), (3, Some(30), 36));
        let mut s = Set { strict: true, known: vec!["A".into()], ..Set::default() }; let mut w = vec![]; join(&mut w, &[h("a", true, false), h("x", true, false)], 10); assert_eq!(stranger(&s, &w).as_deref(), Some("X")); join(&mut w, &[], 11); assert_eq!(stranger(&s, &w), None);
        assert!(join(&mut w, &[h("x", true, false)], 13).0.is_empty()); assert!(stranger(&s, &w).is_some(), "gone and back at once"); s.strict = false; assert_eq!(stranger(&s, &w), None);
        // A clock that was set back.
        join(&mut v, &[], 1); assert_eq!(v[2].to, Some(36));
    }
    #[test] fn comes_back_as_it_was() {
        let s = Set { look: Look::Light, lang: Some(Lang::Ko), strict: true, times: [5, 720, 60], known: vec![r"C:\Program Files\A b\c=d.exe".into()], png: true, timer: 10, grid: true, mirror: false, sound: false, camera: "A = b".into(), size: Size { w: 1920, h: 1080, fps: 30 }, burst: 50, every: 60, locked: false, owed: vec![("Cam | 2".into(), vec![(hand::Kind::Shutter, -6, true)])] }; assert_eq!(Set::read(&s.write()), s); assert_eq!(Set::read("rubbish\nlook=\ntimes=7,x\nknown=\ntimer=7\nsize=1,x\n"), Set::default());
        assert!(s.knows(r"c:\program files\a B\C=D.EXE"));
        let u = Use { path: r"C:\x.exe".into(), name: "An\te\nx".into(), camera: true, microphone: false, from: 5, to: Some(9) }; assert_eq!(uses(&lines(std::slice::from_ref(&u)))[0], Use { name: "An e x".into(), ..u.clone() });
        assert_eq!(uses(&lines(&[Use { to: None, ..u.clone() }]))[0].to, Some(5), "written down as soon as it begins"); assert!(uses("1\t2\n\nx\ty\tc\ta\tb").is_empty()); assert_eq!(uses(&lines(&vec![u; 450])).len(), 400);
    }
}
