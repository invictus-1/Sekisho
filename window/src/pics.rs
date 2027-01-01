// SPDX-License-Identifier: GPL-3.0-only

//! The page with the locked pictures, drawn from what is known. Like the other pages it asks nobody anything.
use super::*; use crate::shelf::{Pic, Shot}; use std::{collections::{HashMap, HashSet}, path::PathBuf, rc::Rc}; use zeroize::Zeroizing;

/// How it stands with the key.
#[derive(Clone, Default, PartialEq)]
pub enum Stage { /** There was never one. */ #[default] New, /** The recovery key, to be written down. */ Show(Zeroizing<String>), Shut, Open, /** Another password. */ Change, /** The key file can't be read, or is gone. */ Broken(String) }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Field { Word, Again, Back }
#[derive(Default)]
pub struct Pics {
    pub stage: Stage, /** What is being typed, of each field. */ pub typed: [Zeroizing<String>; 3], /** What is typed can be read. */ pub bare: bool, /** Caps Lock is on. */ pub caps: bool, /** It works on it. */ pub busy: bool, /** What went wrong, or what was done. */ pub note: String,
    /** So many locked files there are. */ pub count: usize, pub list: Vec<Shot>, /** So many it can't open. */ pub bad: usize, /** The one that is shown large. */ pub view: Option<usize>, pub big: Option<(usize, i32, i32, Rc<Pic>)>, pub small: HashMap<usize, (i32, Rc<Pic>)>,
    /** Many are being chosen, and these are. */ pub picking: bool, pub picked: HashSet<PathBuf>, /** The one clicked last: with Shift everything from there on. */ pub from: Option<usize>, /** The frame drawn with the mouse, from corner to corner, as on the whole page. */ pub band: Option<[i32; 4]>,
    /** Of the video: whether it plays, where it is, how long it is, and whether there is a picture of it. */ pub film: Option<(bool, f64, f64, bool)>,
}
impl Pics {
    /// Nothing that was open stays in memory.
    pub fn shut(&mut self) { self.leave(); self.stage = if matches!(self.stage, Stage::New | Stage::Broken(_)) { self.stage.clone() } else { Stage::Shut }; self.forget(); self.list.clear(); self.small.clear(); self.big = None; self.view = None; self.film = None; self.bad = 0; self.busy = false; self.note.clear(); }
    pub fn forget(&mut self) { self.typed = Default::default(); self.bare = false; }
    /// Nothing is chosen any more.
    pub fn leave(&mut self) { self.picking = false; self.picked.clear(); self.from = None; self.band = None; }
    /// One is clicked while many are being chosen. Of a burst all of them.
    pub fn pick(&mut self, i: usize, on_to: bool) {
        self.picking = true; self.note.clear(); let t = self.tiles(); let Some(n) = t.iter().position(|t| t.0 == i) else { return };
        if let Some(m) = self.from.filter(|_| on_to).and_then(|f| t.iter().position(|t| t.0 == f)) { for t in &t[n.min(m)..=n.max(m)] { self.take(*t, true); } } else { let on = !self.has(i); self.take(t[n], on); } self.from = Some(i);
    }
    pub fn has(&self, i: usize) -> bool { self.picked.contains(&self.list[i].path) }
    pub fn take(&mut self, (i, k): (usize, usize), on: bool) { for s in &self.list[i..i + k] { if on { self.picked.insert(s.path.clone()); } else { self.picked.remove(&s.path); } } }
    /// All, or none when all are chosen already.
    pub fn every(&mut self) { self.picking = true; self.note.clear(); if self.picked.len() == self.list.len() { self.picked.clear(); } else { self.picked = self.list.iter().map(|s| s.path.clone()).collect(); } }
    /// So high is the bar at the bottom while many are being chosen.
    pub fn bar(&self, c: &Canvas) -> i32 { if self.picking && self.view.is_none() && self.stage == Stage::Open { c.px(64.0) } else { 0 } }
    /// The next one to look at.
    pub fn beside(&self, back: bool) -> Option<usize> { let i = self.view?; if back { i.checked_sub(1) } else { Some(i + 1).filter(|n| *n < self.list.len()) } }
    /// Those that have a place of their own on the page: of a burst only its first one, and how many it has.
    pub fn tiles(&self) -> Vec<(usize, usize)> { let mut v: Vec<(usize, usize)> = vec![]; for (i, s) in self.list.iter().enumerate() { match v.last_mut() { Some(l) if !s.front.group.is_empty() && self.list[l.0].front.group == s.front.group => { l.1 += 1; } _ => v.push((i, 1)) } } v }
}
pub fn many(n: usize) -> String { match n { 1 => "1 picture or video".into(), n => format!("{n} pictures and videos") } }
fn time(s: f64) -> String { let s = s.max(0.0) as u64; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }

fn field(p: &mut Pen, x: i32, y: i32, w: i32, name: &str, f: Field) -> i32 {
    let (t, a) = (p.t, Act::Field(f)); let s = &p.v.pics.typed[f as usize]; let told = p.c.told.take(); p.c.text(SMALL, R::new(x, y, w, p.p(20.0)), t.mut_, name); let b = R::new(x, y + p.p(23.0), w, p.p(38.0)); let on = p.v.focus.as_ref() == Some(&a); p.c.boxed(b, 8.0, t.bg, if on { t.gold } else { t.line }, if on { 2.0 } else { 1.0 });
    // A password shows only how much was typed. Of a long one the end.
    let show: String = if f == Field::Back || p.v.pics.bare { s.to_string() } else { "•".repeat(s.chars().count()) }; let room = w - p.p(28.0); let mut at = show.char_indices().map(|c| c.0).collect::<Vec<_>>().into_iter(); let mut cut = show.as_str(); while p.c.width(BODY, cut) > room { match at.next() { Some(i) => cut = &show[i..], None => break } }
    let end = b.x + p.p(12.0) + if cut.is_empty() { 0 } else { p.c.text(BODY, R::new(b.x + p.p(12.0), b.y, room + p.p(4.0), b.h), t.ink, cut) }; if on { let k = p.p(1.5).max(1); p.c.fill(R::new(end + k, b.y + p.p(10.0), k, b.h - p.p(20.0)), t.ink); } p.c.told = told; p.add(b, a, Role::Edit, name); b.bottom() + p.p(14.0)
}
/// A box in the middle with a few words, fields and buttons.
fn panel(p: &mut Pen, r: R, y: i32, rows: impl Fn(&mut Pen, i32, i32, i32, bool) -> i32) -> i32 {
    let w = r.w.min(p.p(560.0)); let d = p.p(26.0);
    // Once without drawing, to know how high it is.
    let old = p.c.clip(R::new(0, 0, 0, 0)); let (told, n) = (p.c.told.take(), p.items.len()); let end = rows(p, r.x + d, y + d, w - 2 * d, false); p.items.truncate(n); p.c.told = told; p.c.unclip(old);
    let b = R::new(r.x, y, w, end - y + d); p.c.boxed(b, 14.0, p.t.card, p.t.line, 1.0); rows(p, r.x + d, y + d, w - 2 * d, true); b.bottom()
}
fn say(p: &mut Pen, x: i32, y: i32, w: i32, s: &str, c: u32) -> i32 { if s.is_empty() { return y; } y + p.c.words(BODY, R::new(x, y, w, 0), c, 21.0, s) + p.p(14.0) }
/// Buttons side by side, the first one is the one that is meant.
fn buttons(p: &mut Pen, x: i32, y: i32, all: &[(&str, Act, bool)]) -> i32 { let mut x = x; for (i, (n, a, dead)) in all.iter().enumerate() { let w = p.c.width(if i == 0 { STRONG } else { BODY }, n) + p.p(30.0); p.button(x + w, y, n, "", i == 0, *dead, a.clone()); x += w + p.p(10.0); } y + p.p(35.0) }

/// What has still to be made ready: which one, and how large. The one that is shown large has no second number.
pub type Need = Vec<(usize, i32, Option<i32>)>;
pub fn draw(p: &mut Pen, r: R, need: &mut Need, pic: &mut Option<R>) -> i32 {
    let (v, t) = (p.v, p.t); let s = &v.pics; let note = s.note.clone(); let caps = if s.caps { "Caps Lock is on." } else { "" }; let bare = if s.bare { "Hide it" } else { "Show what I type" };
    match &s.stage {
        Stage::New | Stage::Change => {
            let new = s.stage == Stage::New; let y = head(p, r, if new { "Lock your pictures" } else { "Another password" }, if new { "From then on every new picture and video is locked before it reaches the drive." } else { "You get a new recovery key too. The old password and the old recovery key stop working here." });
            panel(p, r, y, |p, x, y, w, _| {
                let mut y = y; if new { y = say(p, x, y, w, "Taking one never asks for the password. Only looking at them does.", t.mut_); } y = field(p, x, y, w, &format!("Password, at least {} characters", crate::seal::SHORTEST), Field::Word); y = field(p, x, y, w, "The same again", Field::Again) + p.p(4.0); y = say(p, x, y, w, caps, t.ink); y = say(p, x, y, w, &note, t.acc);
                let word = if s.busy { "One moment" } else { "Go on" }; let b: Vec<_> = [(word, Act::Go, s.busy)].into_iter().chain((!new).then_some(("Cancel", Act::Cancel, s.busy))).chain([(bare, Act::Bare, false)]).collect(); y = buttons(p, x, y, &b); if new { y += p.p(16.0); y += p.c.words(SMALL, R::new(x, y, w, 0), t.mut_, 19.0, "Pictures you took before stay in the ordinary folder, as they are."); } y
            })
        }
        Stage::Show(key) => {
            let y = head(p, r, "Your recovery key", "Write it down on paper and keep it away from this PC.");
            panel(p, r, y, |p, x, y, w, _| {
                let y0 = y; let b = R::new(x, y0, w, p.p(62.0)); p.c.boxed(b, 10.0, t.bg, t.gold, 1.0); let f = if p.c.width(CARD, key) < w - p.p(12.0) { CARD } else { STRONG }; p.c.text_c(f, b, t.ink, key); let mut y = b.bottom() + p.p(16.0);
                y = say(p, x, y, w, "It opens your pictures when you forget the password. Without both of them nobody can, and nobody can make you a new one.", t.mut_); y = field(p, x, y, w, "Type it here, from your paper", Field::Back) + p.p(4.0); y = say(p, x, y, w, &note, t.acc); buttons(p, x, y, &[("Lock from now on", Act::Go, s.busy), ("Cancel", Act::Cancel, s.busy)])
            })
        }
        Stage::Shut => { let y = head(p, r, "Pictures", &if s.count == 0 { "Locked. There is nothing in it yet.".to_string() } else { format!("{}, locked.", many(s.count)) }); panel(p, r, y, |p, x, y, w, _| { let mut y = field(p, x, y, w, "Password or recovery key", Field::Word) + p.p(4.0); y = say(p, x, y, w, caps, t.ink); y = say(p, x, y, w, &note, t.acc); buttons(p, x, y, &[(if s.busy { "Opening" } else { "Open" }, Act::Go, s.busy), (bare, Act::Bare, false)]) }) }
        Stage::Broken(why) => { let y = head(p, r, "Pictures", "They can't be opened now."); panel(p, r, y, |p, x, y, w, _| say(p, x, y, w, &format!("{why} It is called key.txt and lies beside your locked pictures. Put it back from a copy of that folder, then start Sekisho again. Until then nothing new is saved, so that nothing lies there unlocked."), t.ink)) }
        Stage::Open => match s.view.filter(|i| *i < s.list.len()) { Some(i) => one(p, r, i, need, pic), None => grid(p, r, need) },
    }
}
fn grid(p: &mut Pen, r: R, need: &mut Need) -> i32 {
    let (v, t) = (p.v, p.t); let s = &v.pics; let tiles = s.tiles(); let gap = p.p(14.0); let top = r.y;
    let low = s.bar(p.c); let about = if !s.note.is_empty() && !s.picking { s.note.clone() } else if s.busy { "Opening".into() } else if s.list.is_empty() { "Nothing yet. What you take is locked and lands here.".into() } else { format!("{}. They lock again when you are away for 5 minutes.", many(s.list.len())) };
    let end = p.button(r.right(), top, "Lock now", "", true, false, Act::LockNow); let end = p.button(end - p.p(10.0), top, "Change password", "", false, false, Act::Change); let end = if s.picking || s.list.is_empty() { end } else { p.button(end - p.p(10.0), top, "Select", "", false, false, Act::Pick) }; let mut y = head(p, R::new(r.x, r.y, end - r.x - p.p(12.0), 0), "Pictures", &about);
    if s.bad > 0 { let w = if s.bad == 1 { "1 file can't be opened with your key. It may be damaged, or come from another PC.".to_string() } else { format!("{} files can't be opened with your key. They may be damaged, or come from another PC.", s.bad) }; y += p.c.words(SMALL, R::new(r.x, y, r.w, 0), t.acc, 19.0, &w) + p.p(10.0); }
    let cols = ((r.w + gap) / (p.p(210.0) + gap)).max(1); let w = (r.w - gap * (cols - 1)) / cols; let (ph, h) = (w * 9 / 16, w * 9 / 16 + p.p(34.0)); let seen = R::new(0, p.p(60.0), p.c.w, p.c.h - p.p(60.0) - low); let whole = p.c.clip(R::new(0, 0, p.c.w, p.c.h - low));
    for (n, (i, k)) in tiles.iter().enumerate() {
        let b = R::new(r.x + (n as i32 % cols) * (w + gap), y + (n as i32 / cols) * (h + gap), w, h); let (f, a) = (&s.list[*i].front, Act::See(*i)); let when = format!("{}, {}", day(v, f.at), clock(v, f.at)); let what = if *k > 1 { format!("Burst of {k}") } else if f.video { "Video".into() } else { "Photo".into() };
        if b.and(seen).h > 0 {
            let q = R::new(b.x, b.y, w, ph); p.c.round(q, 10.0, t.card);
            match s.small.get(i).filter(|o| o.0 == w) { Some((_, o)) => { p.c.picture(q.x + (w - o.w) / 2, q.y + (ph - o.h) / 2, o.w, o.h, &o.px); corners(p.c, q, t.bg); } None => need.push((*i, w, Some(ph))) }
            let word = if f.video { time(f.long as f64 / 1000.0) } else if *k > 1 { format!("{k}") } else { String::new() }; let told = p.c.told.take();
            if !word.is_empty() { let (ww, g) = (p.c.width(BADGE, &word), p.p(12.0)); let d = R::new(q.right() - ww - g - p.p(26.0), q.bottom() - p.p(31.0), ww + g + p.p(18.0), p.p(23.0)); p.c.round(d, 11.0, 0x1a1613); p.c.icon(if f.video { PLAY } else { MANY }, d.x + p.p(7.0), d.y + (d.h - g) / 2, g, 0xffffff); p.c.text(BADGE, R::new(d.x + g + p.p(10.0), d.y, ww + p.p(4.0), d.h), 0xffffff, &word); }
            fit_(p, SMALL, R::new(b.x + p.p(2.0), q.bottom(), w - p.p(4.0), p.p(30.0)), if p.hot(&a) { t.ink } else { t.mut_ }, &when); p.c.told = told; if p.hot(&a) { p.c.ring(q, 10.0, t.gold, 2.0); }
            if s.picking { let on = s.has(*i); let d = R::new(q.x + p.p(9.0), q.y + p.p(9.0), p.p(24.0), p.p(24.0)); if on { p.c.ring(q, 10.0, t.gold, 3.0); } p.c.round(d, 12.0, if on { t.gold } else { 0x1a1613 }); if on { p.c.icon(TICK, d.x + p.p(4.0), d.y + p.p(4.0), p.p(16.0), 0x1a1613); } else { p.c.ring(d, 12.0, 0xffffff, 1.5); } }
            p.ring(q, &a);
        }
        let it = p.add(b, a, if s.picking { Role::Switch } else { Role::Button }, format!("{what}, {when}")); if s.picking { it.on = Some(s.has(*i)); }
    }
    if let Some([x0, y0, x1, y1]) = s.band { let q = R::new(x0.min(x1), y0.min(y1) - v.scroll, (x1 - x0).abs().max(1), (y1 - y0).abs().max(1)); p.c.tint(q, t.gold, 40); p.c.ring(q, 0.0, t.gold, 1.0); }
    p.c.unclip(whole); if low > 0 {
        let b = R::new(r.x, p.c.h - low, r.w, low); p.c.fill(R::new(b.x, b.y, b.w, 1), t.line); let n = s.picked.len(); let top = b.y + p.p(15.0);
        let x = p.button(b.right(), top, "Done", "", false, false, Act::Pick) - p.p(8.0); let x = p.button(x, top, if n == s.list.len() && n > 0 { "Select none" } else { "Select all" }, "", false, s.list.is_empty(), Act::Many) - p.p(8.0); let x = p.button(x, top, if s.busy { "One moment" } else { "To the bin" }, "", true, n == 0 || s.busy, Act::Bin) - p.p(12.0);
        let word = if !s.note.is_empty() { s.note.clone() } else if n == 0 { "Click them, or draw a frame over them.".into() } else { format!("{n} selected") }; let w = (x - b.x).max(1); let th = p.c.words_h(BODY, w, 21.0, &word); p.c.words(BODY, R::new(b.x, b.y + (b.h - th) / 2, w, 0), t.ink, 21.0, &word);
    }
    y + (tiles.len() as i32 + cols - 1) / cols * (h + gap) + low
}
fn corners(c: &mut Canvas, q: R, out: u32) { let rad = c.px(10.0).min(q.w / 2).min(q.h / 2); for y in 0..rad { for x in 0..rad { let d = (((rad - x) as f32 - 0.5).powi(2) + ((rad - y) as f32 - 0.5).powi(2)).sqrt() - rad as f32 + 0.5; if d > 0.0 { let a = (d.min(1.0) * 255.0) as u32; for (px, py) in [(q.x + x, q.y + y), (q.right() - 1 - x, q.y + y), (q.x + x, q.bottom() - 1 - y), (q.right() - 1 - x, q.bottom() - 1 - y)] { c.tint(R::new(px, py, 1, 1), out, a); } } } } }
const TICK: &str = "M5 12.5l4.5 4.5L19 7.5"; const PLAY: &str = "M7 4.5l12 7.5-12 7.5z"; const MANY: &str = "M8 8h12v12H8zM4 16V4h12";
/// One of them as large as it fits. Where a video stands, the player lays its own window over it.
fn one(p: &mut Pen, r: R, i: usize, need: &mut Need, pic: &mut Option<R>) -> i32 {
    let (v, t) = (p.v, p.t); let s = &v.pics; let f = &s.list[i].front; let nh = if s.note.is_empty() { 0 } else { p.c.words_h(BODY, r.w, 21.0, &s.note) + p.p(10.0) }; let bar = nh + if f.video { p.p(118.0) } else { p.p(70.0) }; let b = R::new(r.x, r.y, r.w, (p.c.h - r.y - bar).max(p.p(180.0))); let (fw, fh) = (f.w.max(1) as i64, f.h.max(1) as i64);
    let (w, h) = if b.w as i64 * fh <= b.h as i64 * fw { (b.w, (b.w as i64 * fh / fw) as i32) } else { ((b.h as i64 * fw / fh) as i32, b.h) }; let q = b.mid(w.max(1), h.max(1));
    match &s.big { Some((n, a, c, o)) if (*n, *a, *c) == (i, q.w, q.h) => p.c.picture(q.x + (q.w - o.w) / 2, q.y + (q.h - o.h) / 2, o.w, o.h, &o.px), _ => { p.c.fill(q, t.card); need.push((i, q.w, None)); need.push((i, q.h, None)); } }
    if let Some(o) = &mut p.c.told { o.push((q, if f.video { "Video" } else { "Photo" }.into())); } *pic = Some(q); let mut y = b.bottom() + p.p(14.0); if nh > 0 { p.c.words(BODY, R::new(r.x, y, r.w, 0), t.ink, 21.0, &s.note); y += nh; }
    if f.video {
        let (on, at, long, ready) = s.film.unwrap_or((false, 0.0, f.long as f64 / 1000.0, false)); let long = if long > 0.0 { long } else { f.long as f64 / 1000.0 }; let name = if on { "Pause" } else { "Play" }; let w = p.c.width(STRONG, "Pause").max(p.c.width(STRONG, "Play")) + p.p(30.0); let own = p.c.width(STRONG, name) + p.p(30.0); p.button(r.x + own, y, name, "", true, !ready, Act::Play); let told = p.c.told.take(); let words = format!("{} of {}", time(at), time(long)); let ww = p.c.width(BODY, &format!("{0} of {0}", time(long))) + p.p(6.0); p.c.text_r(BODY, R::new(r.right() - ww, y, ww, p.p(35.0)), t.mut_, &words); p.c.told = told;
        // The same measures as the sliders of the camera, so that the mouse lands right.
        let d = p.p(6.0); let k = R::new(r.x + w + p.p(16.0), y + p.p(3.0), r.w - w - ww - p.p(32.0), p.p(29.0)); let g = p.p(8.0); let (x0, wide) = (k.x + d + g, k.w - 2 * d - 2 * g); let part = if long > 0.0 { (at / long).clamp(0.0, 1.0) as f32 } else { 0.0 }; let x = x0 + (wide as f32 * part) as i32; let m = k.y + k.h / 2; let th = p.p(4.0);
        p.c.round(R::new(k.x + d, m - th / 2, k.w - 2 * d, th), 2.0, t.line); p.c.round(R::new(k.x + d, m - th / 2, x - k.x - d, th), 2.0, t.gold); p.c.round(R::new(x - g, m - g, 2 * g, 2 * g), 8.0, t.ink); p.ring(k, &Act::Seek); let it = p.add(k, Act::Seek, Role::Slider, "Where it is"); it.value = Some((words, part)); it.dead = !ready; y += p.p(48.0);
    }
    let mut x = r.right(); for (n, a, dead) in [("To the bin", Act::Bin, false), ("Copy out", Act::Out, s.busy), ("Next", Act::Step(false), s.beside(false).is_none()), ("Previous", Act::Step(true), s.beside(true).is_none()), ("All", Act::All, false)] { x = p.button(x, y, n, "", false, dead, a) - p.p(8.0); }
    let w = x - r.x - p.p(8.0); if w > p.p(90.0) { let a = format!("{}, {}", day(v, f.at), clock(v, f.at)); fit_(p, BODY, R::new(r.x, y - p.p(3.0), w, p.p(21.0)), t.ink, &a); fit_(p, SMALL, R::new(r.x, y + p.p(18.0), w, p.p(20.0)), t.mut_, &f.name); } y + p.p(35.0)
}
