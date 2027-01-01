// SPDX-License-Identifier: GPL-3.0-only

//! What the window shows, drawn from what is known. Asks nobody anything, so the tests can draw every state.
use crate::{access::{self, Node, Role, Tree}, gfx::*, path, store::{Look, Set, Use}, theme::{self, Theme}};
use sekisho::gate::{Kind, Past, What};

/// One of the two gates, by the lock's own word.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Stand { pub open: bool, /** Seconds. */ pub left: u64, /** Held switched off. */ pub held: u32, pub on: u32 }
/// The lock's answer to "status".
pub fn stands(s: &str) -> Option<[Stand; 2]> {
    let mut o = [Stand::default(); 2];
    for (l, k) in s.lines().zip([Kind::Camera, Kind::Microphone]) { let v: Vec<&str> = l.split(' ').collect(); let [n, how, left, held, on] = v[..] else { return None }; if n != k.name() { return None; } o[k as usize] = Stand { open: how == "open", left: left.parse().ok()?, held: held.parse().ok()?, on: on.parse().ok()? }; }
    (s.lines().count() >= 2).then_some(o)
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Page { Gate, Past, Set }
#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub enum Act { Min, Max, Quit, Page(Page), /** One of the three ways in. */ Open(usize), /** Its list of times. */ Times(usize), Time(usize, u16), Away, Close(bool, bool), Know(String), Forget(String), Look(Look), Strict, ForgetUses }
pub struct Item { pub r: R, pub act: Act, pub role: Role, pub name: String, pub dead: bool, pub chosen: Option<bool>, pub on: Option<bool> }

pub struct View {
    /** Nothing: the lock doesn't answer. */ pub lock: Option<[Stand; 2]>, /** Not asked yet. */ pub early: bool,
    /** Oldest first, those that go on last. */ pub uses: Vec<Use>, pub past: Vec<Past>, pub set: Set, pub dark: bool,
    pub page: Page, pub scroll: i32, pub most: i32, pub menu: Option<usize>, /** Windows' question is on. */ pub asking: bool, pub say: String,
    pub hover: Option<Act>, pub focus: Option<Act>, pub keys: bool, pub big: bool, pub now: u64, /** Year, month, day, hour, minute here. */ pub here: fn(u64) -> [u32; 5],
}
impl View {
    pub fn new(here: fn(u64) -> [u32; 5]) -> View { View { lock: None, early: true, uses: vec![], past: vec![], set: Set::default(), dark: true, page: Page::Gate, scroll: 0, most: 0, menu: None, asking: false, say: String::new(), hover: None, focus: None, keys: false, big: false, now: 0, here } }
    fn t(&self) -> &'static Theme { if self.dark { &theme::DARK } else { &theme::LIGHT } }
    pub fn open(&self) -> bool { self.lock.is_some_and(|l| l.iter().any(|s| s.open)) }
}

/// The three ways in: what they are called, camera, microphone.
pub const WAYS: [(&str, bool, bool); 3] = [("Video call", true, true), ("Voice only", false, true), ("Camera only", true, false)];
pub fn minutes(m: u16) -> String { match m { 1 => "1 minute".into(), 60 => "1 hour".into(), m if m % 60 == 0 => format!("{} hours", m / 60), m => format!("{m} minutes") } }
fn long(s: u64) -> String { match s { 0 | 1 => "1 second".into(), s if s < 60 => format!("{s} seconds"), s if s < 3600 => minutes((s / 60) as u16), s => { let (h, m) = (s / 3600, s / 60 % 60); if m == 0 { minutes((h * 60).min(60_000) as u16) } else { format!("{h} h {m} min") } } } }
fn both(c: bool, m: bool) -> &'static str { match (c, m) { (true, true) => "Camera and microphone", (true, _) => "Camera", _ => "Microphone" } }
fn clock(v: &View, at: u64) -> String { let d = (v.here)(at); format!("{}:{:02}", d[3], d[4]) }
fn day(v: &View, at: u64) -> String {
    let d = (v.here)(at); if d[..3] == (v.here)(v.now)[..3] { return "Today".into(); } if d[..3] == (v.here)(v.now.saturating_sub(86_400))[..3] { return "Yesterday".into(); }
    format!("{} {} {}", d[2], ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][(d[1].clamp(1, 12) - 1) as usize], d[0])
}

const CAMERA: &str = "M4 8h3l1.5-2.5h7L17 8h3v11H4zM12 9.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7z";
const GATE: &str = "M3 6h18M5 9h14M7 6v14M17 6v14M12 9v11";
const PAST: &str = "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 7.5V12l3 2";
const MIC: &str = "M12 4a3 3 0 0 0-3 3v4a3 3 0 0 0 6 0V7a3 3 0 0 0-3-3zM6 11a6 6 0 0 0 12 0M12 17v3";
/// The sign in the corner of the screen and on the taskbar.
pub const MARK: &str = GATE;

struct Pen<'a> { c: &'a mut Canvas, v: &'a View, t: &'static Theme, items: Vec<Item> }
impl Pen<'_> {
    fn p(&self, v: f32) -> i32 { self.c.px(v) }
    fn hot(&self, a: &Act) -> bool { self.v.hover.as_ref() == Some(a) }
    fn add(&mut self, r: R, act: Act, role: Role, name: impl Into<String>) -> &mut Item {
        let seen = r.and(self.c.clip); self.items.push(Item { r: seen, act, role, name: name.into(), dead: false, chosen: None, on: None }); self.items.last_mut().unwrap()
    }
    /// Around what the keyboard stands on, once the keyboard was used.
    fn ring(&mut self, r: R, a: &Act) { if self.v.keys && self.v.focus.as_ref() == Some(a) { let d = self.p(3.0); self.c.ring(r.inset(-d), 11.0, self.t.gold, 2.0); } }
    /// A button as wide as its words, its right edge at `x`. Returns its left edge.
    fn button(&mut self, x: i32, y: i32, name: &str, more: &str, main: bool, dead: bool, act: Act) -> i32 {
        let (w, h) = (self.c.width(if main { STRONG } else { BODY }, name) + self.p(30.0), self.p(35.0)); let r = R::new(x - w, y, w, h);
        let (t, hot) = (self.t, !dead && self.hot(&act)); let (bg, ink) = if main && !dead { (t.acc, t.on) } else { (t.raise, if dead { t.mut_ } else { t.ink }) };
        let bg = if hot { blend(t.ink, bg, 26) } else { bg }; let edge = if main && !dead { bg } else { t.line };
        self.c.boxed(r, 8.0, bg, edge, 1.0); let told = self.c.told.take(); self.c.text_c(if main { STRONG } else { BODY }, r, ink, name); self.c.told = told; self.ring(r, &act);
        self.add(r, act, Role::Button, if more.is_empty() { name.to_string() } else { format!("{name}, {more}") }).dead = dead; r.x
    }
    /// The red gate: its doors shut, open, or gone.
    fn gate(&mut self, x: i32, y: i32, open: bool, lost: bool) {
        let (w, h) = (self.p(120.0), self.p(104.0)); let k = w as f32 / 120.0; let t = self.t;
        let mut put = |d: &str, col: u32, a: u32| { let m = path::fill(&path::map(&path::parse(d), |x, y| (x * k, y * k)), w as usize, h as usize); self.c.mask(&m, R::new(x, y, w, h), col, a); };
        let red = if lost { t.mut_ } else { t.acc };
        if open { put("M27 43L44 52V98L27 102zM93 43L76 52V98L93 102z", t.gold, 190); } else if !lost { put("M29 45h30v57H29zM61 45h30v57H61z", t.gold, 204); put("M46 68h28v8H46z", t.ink, 255); }
        put("M4 20Q60 6 116 20L112 29H8zM14 36h92v7H14zM18 29h9v73h-9zM93 29h9v73h-9z", red, 255);
    }
    fn badge(&mut self, x: i32, y: i32, name: &str, known: bool) {
        let r = R::new(x, y, self.p(26.0), self.p(26.0)); const COL: [u32; 6] = [0x5865c9, 0x24795a, 0x9a5a26, 0x85508f, 0x3b7391, 0x6a5c4e];
        let n = name.bytes().fold(7usize, |a, b| a * 31 % 9973 + b as usize); self.c.round(r, 7.0, if known { COL[n % 6] } else { 0x9c3526 });
        let s = if known { name.chars().next().unwrap_or('?').to_uppercase().to_string() } else { "?".into() }; let told = self.c.told.take(); self.c.text_c(BADGE, r, 0xffffff, &s); self.c.told = told;
    }
}

/// Draws everything, and says what can be pressed and how high the page is.
pub fn draw(c: &mut Canvas, v: &View) -> (Vec<Item>, i32) {
    let full = c.full(); let t = v.t(); c.fill(full, t.bg); let mut p = Pen { c, v, t, items: vec![] };
    top(&mut p); rail(&mut p);
    let (x, y) = (p.p(176.0), p.p(60.0)); let area = R::new(x, y, full.w - x, full.h - y); let old = p.c.clip(area);
    let r = R::new(x, y + p.p(4.0) - v.scroll, full.w - x - p.p(16.0), 0);
    let end = match v.page { Page::Gate => gates(&mut p, r), Page::Past => past(&mut p, r), Page::Set => settings(&mut p, r) };
    let high = end + v.scroll - y + p.p(16.0); p.c.unclip(old);
    // Where one is, when it is longer than the window.
    if high > area.h { let (h, w) = ((area.h * area.h / high).max(p.p(30.0)), p.p(4.0)); let at = y + (area.h - h) * v.scroll / (high - area.h).max(1); p.c.round(R::new(full.w - w - p.p(4.0), at, w, h), 2.0, t.line); }
    // What lies under the open list can't be pressed.
    if let Some(i) = v.menu { menu(&mut p, i); }
    (p.items, high)
}
fn top(p: &mut Pen) {
    let (t, v, h) = (p.t, p.v, p.p(60.0)); let x = p.p(20.0); let told = p.c.told.take(); let w = p.c.text(SIGN, R::new(x, 0, p.p(60.0), h), t.ink, "関"); p.c.text(SIGN, R::new(x + w, 0, p.p(60.0), h), t.acc, "所"); p.c.told = told;
    let (col, s) = state(v); let col = match col { 0 => t.ok, 1 => t.acc, _ => t.mut_ }; let d = p.p(10.0); p.c.round(R::new(x + p.p(86.0), (h - d) / 2, d, d), 5.0, col);
    let b = p.p(46.0); let r = R::new(x + p.p(105.0), 0, p.c.w - x - p.p(105.0) - 3 * b - p.p(8.0), h); p.c.text(BODY, r, t.mut_, &s);
    for (i, (d, a, n)) in [(path::SMALL, Act::Min, "Minimize"), (if v.big { path::BACK_TO } else { path::LARGE }, Act::Max, if v.big { "Restore" } else { "Maximize" }), (path::CLOSE, Act::Quit, "Close")].into_iter().enumerate() {
        let r = R::new(p.c.w - (3 - i as i32) * b, 0, b, p.p(40.0)); let hot = p.hot(&a); if hot { p.c.fill(r, if a == Act::Quit { 0xc42b1c } else { t.raise }); }
        let s = p.p(15.0); let c = if hot && a == Act::Quit { 0xffffff } else if hot { t.ink } else { t.mut_ }; p.c.icon(d, r.x + (r.w - s) / 2, r.y + (r.h - s) / 2, s, c); let k = p.p(6.0); p.ring(r.inset(k), &a); p.add(r, a, Role::Button, n);
    }
}
/// 0 fine, 1 look here, 2 not known yet. And in words, also for the sign in the corner.
pub fn state(v: &View) -> (u8, String) {
    let Some(l) = v.lock else { return if v.early { (2, "Asking the gate".into()) } else { (1, "The gate isn't running. Nothing is protected".into()) } };
    if let Some(k) = (0..2).find(|k| !l[*k].open && l[*k].on > 0) { return (1, format!("The {} won't go off", ["camera", "microphone"][k])); }
    let left = |k: usize| long(l[k].left.max(1).div_ceil(60) * 60);
    match (l[0].open, l[1].open) { (false, false) => (0, "Both gates are closed".into()), (true, true) => (1, format!("Camera and microphone are open, {} left", long(l[0].left.max(l[1].left).max(1).div_ceil(60) * 60))), (true, _) => (1, format!("Camera is open, {} left", left(0))), _ => (1, format!("Microphone is open, {} left", left(1))) }
}
fn rail(p: &mut Pen) {
    let t = p.t;
    for (i, (pg, d, n)) in [(Page::Gate, GATE, "Gate"), (Page::Past, PAST, "History"), (Page::Set, path::SETTINGS, "Settings")].into_iter().enumerate() {
        let h = p.p(44.0); let y = if pg == Page::Set { p.c.h - h - p.p(14.0) } else { p.p(68.0) + i as i32 * (h + p.p(4.0)) }; let r = R::new(p.p(12.0), y, p.p(148.0), h);
        let (on, a) = (p.v.page == pg, Act::Page(pg)); if on || p.hot(&a) { p.c.round(r, 9.0, if on { t.raise } else { t.card }); }
        let s = p.p(20.0); p.c.icon(d, r.x + p.p(12.0), y + (h - s) / 2, s, if on { t.acc } else { t.mut_ }); let told = p.c.told.take(); let x = r.x + p.p(44.0); p.c.text(BODY, R::new(x, y, r.right() - x, h), if on { t.ink } else { t.mut_ }, n); p.c.told = told; p.ring(r, &a);
        p.add(r, a, Role::Tab, n).chosen = Some(on);
    }
}
fn head(p: &mut Pen, r: R, name: &str, about: &str) -> i32 {
    let t = p.t; p.c.text(HEAD, R::new(r.x, r.y, r.w, p.p(32.0)), t.ink, name); let about = if p.v.say.is_empty() { about } else { &p.v.say }; let c = if p.v.say.is_empty() { t.mut_ } else { t.acc };
    r.y + p.p(36.0) + p.c.words(BODY, R::new(r.x, r.y + p.p(36.0), r.w, 0), c, 22.0, about) + p.p(18.0)
}

/// When this opening began, by what is open now. Opening for longer goes on with the same one.
fn began(v: &View) -> u64 {
    let l = v.lock.unwrap_or_default();
    [Kind::Camera, Kind::Microphone].into_iter().filter(|k| l[*k as usize].open).filter_map(|k| v.past.iter().rev().filter(|e| e.kind == k && !matches!(e.what, What::Meddled | What::Stuck)).take_while(|e| matches!(e.what, What::Opened(_))).last().map(|e| e.at)).min().unwrap_or(v.now)
}
fn gates(p: &mut Pen, r: R) -> i32 {
    let (v, t) = (p.v, p.t); let l = v.lock.unwrap_or_default();
    let about = match v.lock {
        None if v.early => String::new(),
        None => "Camera and microphone are not protected now. Restart the PC, or install Sekisho again.".into(),
        Some(_) if !v.open() => "Closed until you open it, and it closes again by itself.".into(),
        Some(_) => { let at = |k: usize| clock(v, v.now + l[k].left); if l[0].open && l[1].open && at(0) != at(1) { format!("The camera closes at {}, the microphone at {}.", at(0), at(1)) } else { format!("Closes by itself at {}. Until then any program may use it, and you see which.", at(if l[0].open { 0 } else { 1 })) } }
    };
    let mut y = head(p, r, "Gate", &about); let gap = p.p(16.0); let wide = r.w > p.p(700.0); let w = if wide { (r.w - gap) / 2 } else { r.w }; let h = p.p(146.0);
    for k in 0..2 {
        let b = if wide { R::new(r.x + k as i32 * (w + gap), y, w, h) } else { R::new(r.x, y + k as i32 * (h + gap), w, h) }; p.c.boxed(b, 14.0, t.card, t.line, 1.0);
        let (s, name, lost) = (l[k], ["Camera", "Microphone"][k], v.lock.is_none()); p.gate(b.x + p.p(22.0), b.y + p.p(21.0), s.open, lost);
        let using: Vec<&Use> = v.uses.iter().filter(|u| u.to.is_none() && [u.camera, u.microphone][k]).collect(); let stuck = !lost && !s.open && s.on > 0;
        let (head, sub) = if lost { (if v.early { name.to_string() } else { format!("{name} is not protected") }, String::new()) } else if stuck { (format!("{name} is still on"), "Windows won't switch it off. Sekisho keeps trying.".into()) }
            else if s.open { (format!("{name} is open"), match &using[..] { [] if s.on == 0 => "There is none at this PC.".into(), [] => "Nobody is using it.".into(), [u] => format!("{} is using it now.", u.name), v => format!("{} programs are using it now.", v.len()) }) }
            else { (format!("{name} is off"), if s.held == 0 { "There is none at this PC.".into() } else { ["Switched off in Windows. Programs find no camera.", "Switched off in Windows. Programs hear nothing."][k].into() }) };
        let x = b.x + p.p(162.0); let room = b.right() - x - p.p(18.0); let sh = if sub.is_empty() { 0 } else { p.c.words_h(BODY, room, 21.0, &sub) }; let bh = if s.open { p.p(45.0) } else { 0 }; let mut yy = b.y + (h - p.p(29.0) - sh - bh) / 2;
        p.c.text(CARD, R::new(x, yy, room, p.p(27.0)), if stuck { t.acc } else { t.ink }, &head); yy += p.p(29.0); if sh > 0 { p.c.words(BODY, R::new(x, yy, room, sh), t.mut_, 21.0, &sub); yy += sh; }
        if s.open { let bw = p.c.width(BODY, "Close") + p.p(30.0); p.button(x + bw, yy + p.p(10.0), "Close", name, false, false, Act::Close(k == 0, k == 1)); }
    }
    y += if wide { h } else { 2 * h + gap } + gap;
    // Who is there, as long as it is open, and who was since it opened.
    if v.open() {
        let since = began(v); let mut who: Vec<&Use> = v.uses.iter().filter(|u| u.to.is_none() || u.from >= since).collect(); who.sort_by_key(|u| (u.to.is_some(), std::cmp::Reverse(u.from))); who.truncate(6);
        let b = card(p, r, y, who.len().max(1) as i32); let bx = b.right() - p.p(22.0); p.c.text(STRONG, R::new(b.x + p.p(22.0), b.y + p.p(12.0), p.p(300.0), p.p(30.0)), t.ink, "Who uses it");
        p.button(bx, b.y + p.p(12.0), "Close now", "", true, false, Act::Close(true, true)); let mut yy = b.y + p.p(54.0);
        if who.is_empty() { p.c.text(BODY, R::new(b.x + p.p(22.0), yy, b.w - p.p(44.0), p.p(58.0)), t.mut_, "Nobody so far."); }
        // The columns stand in one line, also where there is no button.
        let side = if who.iter().any(|u| !v.set.knows(&u.path)) { p.c.width(BODY, "I know it") + p.p(44.0) } else { 0 };
        for (i, u) in who.iter().enumerate() {
            let q = row(p, b, yy, i); let known = v.set.knows(&u.path); p.badge(q.x, q.y + p.p(16.0), &u.name, known); let mut end = q.right();
            if !known { p.button(end, q.y + p.p(12.0), "I know it", &u.name, false, false, Act::Know(u.path.clone())); } end -= side;
            let col = p.p(190.0); let tw = p.p(150.0); let when = match u.to { None => format!("Since {}", clock(v, u.from)), Some(e) => format!("{}, {}", clock(v, u.from), long(e - u.from)) };
            if q.w > p.p(760.0) { end -= tw; p.c.text(BODY, R::new(end, q.y, tw, q.h), t.mut_, &when); end -= col; p.c.text(BODY, R::new(end, q.y, col, q.h), t.mut_, both(u.camera, u.microphone)); }
            let x = q.x + p.p(40.0); let name = if known { u.name.clone() } else { format!("{}, not on your list", u.name) }; fit(p, STRONG, R::new(x, q.y + p.p(8.0), end - x - p.p(10.0), p.p(22.0)), if known { t.ink } else { t.acc }, &name); let s = shorter(p, &u.path, end - x - p.p(10.0)); p.c.text(SMALL, R::new(x, q.y + p.p(30.0), end - x - p.p(10.0), p.p(20.0)), t.mut_, &s); yy += q.h;
        }
        y = b.bottom() + gap;
    }
    let b = card(p, r, y, 3); p.c.text(STRONG, R::new(b.x + p.p(22.0), b.y + p.p(12.0), p.p(300.0), p.p(30.0)), t.ink, if v.open() { "Open for longer" } else { "Let in" });
    let mut yy = b.y + p.p(54.0);
    for (i, (name, cam, mic)) in WAYS.into_iter().enumerate() {
        let q = row(p, b, yy, i); let s = p.p(22.0); p.c.icon(if cam { CAMERA } else { MIC }, q.x + p.p(2.0), q.y + (q.h - s) / 2, s, t.mut_); let dead = v.lock.is_none() || v.asking;
        let word = if v.asking { "Waiting" } else { "Open" }; let mut end = p.button(q.right(), q.y + p.p(12.0), word, name, i == 0, dead, Act::Open(i)) - p.p(14.0);
        // The time is a button too: the list with the others opens below it.
        let (tw, a) = (p.p(152.0), Act::Times(i)); let k = R::new(end - tw, q.y + p.p(12.0), tw, p.p(35.0)); let hot = p.hot(&a) || v.menu == Some(i); p.c.boxed(k, 8.0, if hot { t.raise } else { t.card }, t.line, 1.0);
        let told = p.c.told.take(); let m = format!("For {}", minutes(v.set.times[i])); p.c.text(BODY, R::new(k.x + p.p(12.0), k.y, tw - p.p(34.0), k.h), t.ink, &m); p.c.told = told; let s = p.p(14.0); p.c.icon(path::DOWN, k.right() - p.p(24.0), k.y + (k.h - s) / 2, s, t.mut_); p.ring(k, &a); p.add(k, a, Role::Button, format!("{m}, {name}")); end = k.x - p.p(14.0);
        let x = q.x + p.p(40.0); if q.w > p.p(600.0) { let col = p.p(190.0); end -= col; p.c.text(BODY, R::new(end, q.y, col, q.h), t.mut_, both(cam, mic)); } p.c.text(BODY, R::new(x, q.y, end - x, q.h), t.ink, name); yy += q.h;
    }
    let y = b.bottom() + p.p(12.0); let s = "Windows asks for your yes each time. It can't let in only one program: while it is open, every program may use it. Sekisho shows you which ones do."; y + p.c.words(SMALL, R::new(r.x, y, r.w, 0), t.mut_, 19.0, s)
}
/// A box for so many rows with a heading.
fn card(p: &mut Pen, r: R, y: i32, rows: i32) -> R { let b = R::new(r.x, y, r.w, p.p(54.0) + rows * p.p(58.0) + p.p(8.0)); p.c.boxed(b, 14.0, p.t.card, p.t.line, 1.0); b }
fn row(p: &mut Pen, b: R, y: i32, i: i32_) -> R { let d = p.p(22.0); let q = R::new(b.x + d, y, b.w - 2 * d, p.p(58.0)); if i > 0 { let h = p.p(1.0).max(1); p.c.fill(R::new(q.x, y, q.w, h), p.t.line); } q }
#[allow(non_camel_case_types)] type i32_ = usize;
/// A program's own name for itself may be as long as it likes: shortened here on purpose.
fn fit(p: &mut Pen, f: Font, r: R, c: u32, s: &str) { let mut s = s.to_string(); if p.c.width(f, &s) > r.w { while !s.is_empty() && p.c.width(f, &format!("{s}…")) > r.w { s.pop(); } s = format!("{}…", s.trim_end()); } p.c.text(f, r, c, &s); }
/// Folders in the middle go first: a path's ends say the most.
fn shorter(p: &mut Pen, s: &str, w: i32) -> String {
    if p.c.width(SMALL, s) <= w { return s.into(); } let Some((head, mut rest)) = s.split_once('\\') else { return s.into() };
    while let Some((_, r)) = rest.split_once('\\') { rest = r; let n = format!("{head}\\…\\{rest}"); if p.c.width(SMALL, &n) <= w { return n; } } let mut s: String = rest.into(); while !s.is_empty() && p.c.width(SMALL, &format!("{s}…")) > w { s.pop(); } format!("{s}…")
}
fn menu(p: &mut Pen, i: usize) {
    let Some(at) = p.items.iter().find(|x| x.act == Act::Times(i)).map(|x| x.r) else { return }; let t = p.t; let all = p.c.full(); p.items.clear(); p.add(all, Act::Away, Role::Panel, "");
    let (h, d) = (p.p(36.0), p.p(6.0)); let n = crate::store::TIMES.len() as i32; let high = n * h + 2 * d; let y = if at.bottom() + d + high > p.c.h { (at.y - d - high).max(0) } else { at.bottom() + d }; let b = R::new(at.x, y, at.w, high); p.c.shadow(b); p.c.boxed(b, 10.0, t.raise, t.line, 1.0);
    for (k, m) in crate::store::TIMES.into_iter().enumerate() {
        let (r, a, on) = (R::new(b.x + d, b.y + d + k as i32 * h, b.w - 2 * d, h), Act::Time(i, m), p.v.set.times[i] == m); if p.hot(&a) || (p.v.keys && p.v.focus.as_ref() == Some(&a)) { p.c.round(r, 7.0, blend(t.ink, t.raise, 30)); }
        let told = p.c.told.take(); p.c.text(if on { STRONG } else { BODY }, R::new(r.x + p.p(10.0), r.y, r.w - p.p(12.0), h), t.ink, &minutes(m)); p.c.told = told; p.add(r, a, Role::Choice, minutes(m)).chosen = Some(on);
    }
}

enum Line<'a> { Gate(&'a Past), Use(&'a Use) }
/// The newest first, also within one second.
fn lines(v: &View) -> Vec<(u64, Line<'_>)> {
    let mut all: Vec<(u64, Line)> = v.past.iter().map(|e| (e.at, Line::Gate(e))).chain(v.uses.iter().map(|u| (u.from, Line::Use(u)))).rev().collect(); all.sort_by_key(|l| std::cmp::Reverse(l.0)); all.truncate(300); all
}
fn past(p: &mut Pen, r: R) -> i32 {
    let (v, t) = (p.v, p.t); let mut y = head(p, r, "History", "When the gate was open, and who used it.");
    let all = lines(v);
    if all.is_empty() { p.c.text(BODY, R::new(r.x, y, r.w, p.p(40.0)), t.mut_, "Nothing yet."); return y + p.p(40.0); }
    let mut i = 0;
    while i < all.len() {
        let d = day(v, all[i].0); let n = all[i..].iter().take_while(|l| day(v, l.0) == d).count(); let b = card(p, r, y, n as i32); p.c.text(STRONG, R::new(b.x + p.p(22.0), b.y + p.p(12.0), p.p(300.0), p.p(30.0)), t.ink, &d);
        for (k, (at, l)) in all[i..i + n].iter().enumerate() {
            let yy = b.y + p.p(54.0) + k as i32 * p.p(58.0); if yy > p.c.h || yy + p.p(58.0) < 0 { continue; }
            let q = row(p, b, yy, k); p.c.text(BODY, R::new(q.x, q.y, p.p(54.0), q.h), t.mut_, &clock(v, *at)); let x = q.x + p.p(60.0);
            match l {
                Line::Use(u) => {
                    let known = v.set.knows(&u.path); p.badge(x, q.y + p.p(16.0), &u.name, known); let x = x + p.p(40.0); let mut end = q.right(); let s = match u.to { None => "now".into(), Some(e) => long(e - u.from) };
                    if q.w > p.p(700.0) { let w = p.p(110.0); end -= w; p.c.text_r(BODY, R::new(end, q.y, w, q.h), t.mut_, &s); let w = p.p(190.0); end -= w; p.c.text(BODY, R::new(end, q.y, w, q.h), t.mut_, both(u.camera, u.microphone)); }
                    fit(p, BODY, R::new(x, q.y + p.p(8.0), end - x - p.p(10.0), p.p(22.0)), if known { t.ink } else { t.acc }, &u.name); let s = shorter(p, &u.path, end - x - p.p(10.0)); p.c.text(SMALL, R::new(x, q.y + p.p(30.0), end - x - p.p(10.0), p.p(20.0)), t.mut_, &s);
                }
                Line::Gate(e) => {
                    let name = ["Camera", "Microphone"][e.kind as usize]; let (s, bad) = match e.what { What::Opened(m) => (format!("{name} opened for {}", minutes(m)), false), What::Closed => (format!("{name} closed before the time was over"), false), What::Over => (format!("{name} closed, the time was over"), false), What::Began => (format!("{name} closed, because the PC or the gate started anew"), false), What::Meddled => (format!("{name} was switched on by something else, and off again"), true), What::Stuck => (format!("{name} didn't go off"), true) };
                    let g = p.p(22.0); p.c.icon(if e.kind == Kind::Camera { CAMERA } else { MIC }, x + p.p(2.0), q.y + (q.h - g) / 2, g, if bad { t.acc } else { t.mut_ }); let x = x + p.p(40.0); p.c.text_or_two(BODY, R::new(x, q.y, q.right() - x, q.h), q.h, if bad { t.acc } else { t.ink }, 21.0, &s);
                }
            }
        }
        y = b.bottom() + p.p(16.0); i += n;
    }
    y
}

fn settings(p: &mut Pen, r: R) -> i32 {
    let (v, t) = (p.v, p.t); let mut y = head(p, r, "Settings", "Kept on this PC only."); let gap = p.p(16.0); let d = p.p(22.0);
    let b = R::new(r.x, y, r.w, p.p(74.0)); p.c.boxed(b, 14.0, t.card, t.line, 1.0); p.c.text(STRONG, R::new(b.x + d, b.y, p.p(200.0), b.h), t.ink, "Look"); let mut x = b.right() - d;
    for (l, n) in [(Look::Windows, "As Windows"), (Look::Light, "Light"), (Look::Dark, "Dark")] {
        let (a, on) = (Act::Look(l), v.set.look == l); let w = p.c.width(BODY, n) + p.p(28.0); let k = R::new(x - w, b.y + p.p(19.0), w, p.p(36.0)); let hot = p.hot(&a); p.c.boxed(k, 8.0, if on || hot { t.raise } else { t.card }, if on { t.gold } else { t.line }, if on { 2.0 } else { 1.0 });
        let told = p.c.told.take(); p.c.text_c(BODY, k, if on { t.ink } else { t.mut_ }, n); p.c.told = told; p.ring(k, &a); p.add(k, a, Role::Choice, n).chosen = Some(on); x = k.x - p.p(8.0);
    }
    y = b.bottom() + gap;
    // A switch.
    let s = "Ends the whole opening, not only for that program. A program you never used before counts as unknown, so your first call with it ends too."; let w = r.w - 2 * d - p.p(70.0); let sh = p.c.words_h(SMALL, w, 19.0, s); let b = R::new(r.x, y, r.w, p.p(46.0) + sh + p.p(14.0)); p.c.boxed(b, 14.0, t.card, t.line, 1.0);
    p.c.text_or_two(STRONG, R::new(b.x + d, b.y + p.p(14.0), w, p.p(28.0)), p.p(28.0), t.ink, 21.0, "Close at once when a program joins that I don't know"); p.c.words(SMALL, R::new(b.x + d, b.y + p.p(44.0), w, sh), t.mut_, 19.0, s);
    let k = R::new(b.right() - d - p.p(44.0), b.y + (b.h - p.p(24.0)) / 2, p.p(44.0), p.p(24.0)); let on = v.set.strict; p.c.boxed(k, 12.0, if on { t.acc } else { t.raise }, if on { t.acc } else { t.mut_ }, 1.0); let g = p.p(16.0); p.c.round(R::new(if on { k.right() - g - p.p(4.0) } else { k.x + p.p(4.0) }, k.y + p.p(4.0), g, g), 8.0, if on { t.on } else { t.mut_ }); p.ring(k, &Act::Strict); p.add(b, Act::Strict, Role::Switch, "Close at once when a program joins that I don't know").on = Some(on);
    y = b.bottom() + gap;
    let b = card(p, r, y, v.set.known.len().max(1) as i32); p.c.text(STRONG, R::new(b.x + d, b.y + p.p(12.0), b.w - 2 * d, p.p(30.0)), t.ink, "Programs I know"); let mut yy = b.y + p.p(54.0);
    if v.set.known.is_empty() { p.c.words(BODY, R::new(b.x + d, yy + p.p(8.0), b.w - 2 * d, 0), t.mut_, 21.0, "None yet. When a program uses the camera or the microphone, you can say that you know it."); }
    for (i, k) in v.set.known.iter().enumerate() {
        let q = row(p, b, yy, i); let file = k.rsplit('\\').next().unwrap_or(k); let name = v.uses.iter().rev().find(|u| u.path == *k).map_or(file, |u| &u.name); p.badge(q.x, q.y + p.p(16.0), name, true); let end = p.button(q.right(), q.y + p.p(12.0), "Forget", name, false, false, Act::Forget(k.clone())) - p.p(14.0);
        let x = q.x + p.p(40.0); fit(p, BODY, R::new(x, q.y + p.p(8.0), end - x, p.p(22.0)), t.ink, name); let s = shorter(p, k, end - x); p.c.text(SMALL, R::new(x, q.y + p.p(30.0), end - x, p.p(20.0)), t.mut_, &s); yy += q.h;
    }
    y = b.bottom() + gap;
    let s = "When the gate was open stays: only an administrator can change that."; let b = R::new(r.x, y, r.w, p.p(74.0)); p.c.boxed(b, 14.0, t.card, t.line, 1.0); let dead = !v.uses.iter().any(|u| u.to.is_some()); let end = p.button(b.right() - d, b.y + p.p(19.0), "Clear", "who used it", false, dead, Act::ForgetUses) - p.p(14.0);
    let w = end - b.x - d; p.c.text(STRONG, R::new(b.x + d, b.y + p.p(14.0), w, p.p(24.0)), t.ink, "The list of who used it"); p.c.text(SMALL, R::new(b.x + d, b.y + p.p(38.0), w, p.p(20.0)), t.mut_, s);
    b.bottom()
}

/// The window in words, for screen readers.
pub fn tree(c: &mut Canvas, v: &View, items: &[Item]) -> Tree {
    let all = c.full(); let mut t = Tree::new("Sekisho", all); let told = c.told.take().unwrap_or_default();
    let tabs = t.add(0, Node::new(access::id("tabs"), Role::Tabs, "Pages", R::new(0, c.px(60.0), c.px(172.0), all.h - c.px(60.0)))); let hold = if v.menu.is_some() { Some(t.add(0, Node::new(access::id("times"), Role::Group, "How long", all))) } else { None };
    enum One<'a> { Item(&'a Item), Text(R, String) }
    let mut v_: Vec<(R, One)> = items.iter().filter(|i| i.act != Act::Away).map(|i| (i.r, One::Item(i))).chain(told.into_iter().filter(|_| v.menu.is_none()).filter(|(r, s)| !items.iter().any(|i| i.name == *s && i.r.has(r.x, r.y))).map(|(r, s)| (r, One::Text(r, s)))).collect();
    // As one reads: down, and from left to right in a row.
    let step = c.px(24.0).max(1); v_.sort_by_key(|(r, _)| (r.y / step, r.x));
    for (_, o) in v_ { match o {
        One::Text(r, s) => { let head = ["Gate", "History", "Settings", "Let in", "Open for longer", "Who uses it", "Programs I know", "Look"].contains(&s.as_str()); t.text(0, if head { Role::Heading } else { Role::Text }, s, r); }
        One::Item(i) => { let mut n = Node::new(access::id(&i.act), i.role, i.name.clone(), i.r); n.press = true; n.dead = i.dead; n.chosen = i.chosen; n.on = i.on; if i.role == Role::Choice { n.of = Some(7); } let at = t.add(if i.role == Role::Tab { tabs } else { hold.unwrap_or(0) }, n); if v.focus.as_ref() == Some(&i.act) { t.focus = at; } }
    } }
    t.news = if v.say.is_empty() { state(v).1.split(',').next().unwrap_or("").to_string() } else { v.say.clone() }; t
}

#[cfg(test)]
mod tests {
    use super::*;
    fn utc(at: u64) -> [u32; 5] { [2027, 1, (at / 86_400 % 28 + 1) as u32, (at / 3600 % 24) as u32, (at / 60 % 60) as u32] }
    const NOW: u64 = 10 * 86_400 + 14 * 3600 + 28 * 60;
    pub fn made_up(open: bool) -> View {
        let u = |name: &str, path: &str, camera, microphone, from, to| Use { path: path.into(), name: name.into(), camera, microphone, from, to }; let e = |at, kind, what| Past { at, kind, what }; let mut v = View::new(utc); v.early = false; v.now = NOW; v.keys = false;
        v.set.known = vec![r"C:\Program Files\Video call\call.exe".into(), r"C:\Program Files\Recorder\recorder.exe".into()];
        v.uses = vec![u("Recorder", r"C:\Program Files\Recorder\recorder.exe", false, true, NOW - 90_000, Some(NOW - 89_000)), u("Helper", r"C:\Made up\A folder with quite a long name\And another one inside of it\helper.exe", true, false, NOW - 300, Some(NOW - 299)), u("Video call", r"C:\Program Files\Video call\call.exe", true, true, NOW - 1000, if open { None } else { Some(NOW - 200) })];
        v.past = vec![e(NOW - 90_060, Kind::Microphone, What::Opened(60)), e(NOW - 86_460, Kind::Microphone, What::Over), e(NOW - 86_000, Kind::Camera, What::Meddled), e(NOW - 80_000, Kind::Camera, What::Began), e(NOW - 1080, Kind::Camera, What::Opened(60)), e(NOW - 1080, Kind::Microphone, What::Opened(60))]; if !open { v.past.push(e(NOW - 190, Kind::Camera, What::Closed)); v.past.push(e(NOW - 190, Kind::Microphone, What::Stuck)); }
        v.lock = Some([Stand { open, left: if open { 2520 } else { 0 }, held: !open as u32, on: open as u32 }; 2]); v
    }
    /// Every state, both looks, four sizes: nothing loses its end, nothing that can be pressed lies on another, and every one has a name.
    #[test] fn every_page() {
        let out = std::env::var_os("SEKISHO_PICTURES").map(std::path::PathBuf::from);
        let mut states: Vec<(&str, View)> = vec![("closed", made_up(false)), ("open", made_up(true))];
        for (n, f) in [("history", (|v| v.page = Page::Past) as fn(&mut View)), ("settings", |v| { v.page = Page::Set; v.set.strict = true; }), ("times", |v| v.menu = Some(0)), ("asking", |v| { v.asking = true; v.say = "Say yes in Windows' question to open it.".into(); }), ("no lock", |v| v.lock = None), ("early", |v| { v.lock = None; v.early = true; }), ("still on", |v| v.lock.as_mut().unwrap()[1] = Stand { open: false, left: 0, held: 1, on: 1 }), ("empty", |v| { v.uses.clear(); v.past.clear(); v.set.known.clear(); v.page = Page::Set; }), ("keys", |v| { v.keys = true; v.focus = Some(Act::Open(0)); }), ("only the camera", |v| { v.lock = Some([Stand { open: true, left: 65, held: 0, on: 1 }, Stand { open: false, left: 0, held: 0, on: 0 }]); v.uses.truncate(1); })] { let mut v = made_up(false); f(&mut v); states.push((n, v)); }
        for (name, v) in &mut states { for dark in [true, false] { for (w, h, k) in [(1280, 800, 1.0), (760, 560, 1.0), (1600, 1000, 1.5), (2560, 1600, 2.0)] {
            v.dark = dark; let mut c = Canvas::new(k); c.resize(w, h); c.told = Some(vec![]); let (items, high) = draw(&mut c, v); assert!(high > 100); assert!(c.cut.is_empty(), "{name} {w}x{h}: {:?}", c.cut);
            for (i, a) in items.iter().enumerate() { assert!(!a.name.is_empty() || a.act == Act::Away, "{:?}", a.act); for b in &items[i + 1..] { if a.act != Act::Away { let o = a.r.and(b.r); assert!(o.w == 0 || o.h == 0, "{name} {w}x{h}: {:?} on {:?}", a.act, b.act); } } }
            let t = tree(&mut c, v, &items); assert!(t.nodes.len() > items.len()); if let (Some(d), true) = (&out, w == 1280 || (w == 760 && dark)) { c.png(&d.join(format!("{name}{}{}.png", if dark { "" } else { ", light" }, if w == 760 { ", small" } else { "" }))); }
        } } }
    }
    #[test] fn newest_first() {
        let mut v = made_up(false); let e = |what| Past { at: NOW, kind: Kind::Camera, what }; v.past = vec![e(What::Opened(5)), e(What::Closed), e(What::Opened(1))]; v.uses.truncate(1); v.uses[0].from = NOW;
        let l: Vec<Option<What>> = lines(&v).iter().map(|l| match l.1 { Line::Gate(e) => Some(e.what), Line::Use(_) => None }).collect(); assert_eq!(l, [None, Some(What::Opened(1)), Some(What::Closed), Some(What::Opened(5))]);
    }
    #[test] fn only_this_opening() {
        let mut v = made_up(true); assert_eq!(began(&v), NOW - 1080); v.past.push(Past { at: NOW - 60, kind: Kind::Camera, what: What::Opened(60) }); v.past.push(Past { at: NOW - 50, kind: Kind::Camera, what: What::Meddled }); assert_eq!(began(&v), NOW - 1080, "opened for longer");
        v.lock.as_mut().unwrap()[1].open = false; v.past.insert(5, Past { at: NOW - 1070, kind: Kind::Camera, what: What::Closed }); v.past.sort_by_key(|e| e.at); assert_eq!(began(&v), NOW - 60);
    }
    #[test] fn reads_the_lock() {
        let s = stands("camera open 59 0 1\nmicrophone closed 0 1 0\nothers 3").unwrap(); assert_eq!(s, [Stand { open: true, left: 59, held: 0, on: 1 }, Stand { open: false, left: 0, held: 1, on: 0 }]); for bad in ["", "late", "camera open 59 0 1", "microphone open 1 1 1\ncamera open 1 1 1", "camera open x 0 1\nmicrophone closed 0 1 0"] { assert_eq!(stands(bad), None, "{bad}"); }
        assert_eq!([1, 45, 60, 3600, 5400, 7200].map(long), ["1 second", "45 seconds", "1 minute", "1 hour", "1 h 30 min", "2 hours"]);
        let mut v = made_up(true); assert_eq!(state(&v), (1, "Camera and microphone are open, 42 minutes left".into())); v.lock = None; assert_eq!(state(&v).0, 1);
    }
}
