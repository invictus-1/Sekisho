// SPDX-License-Identifier: GPL-3.0-only

//! What the window shows, drawn from what is known. Asks nobody anything, so the tests can draw every state.
use crate::{access::{self, Node, Role, Tree}, cam::{Size, Told}, gfx::*, hand::{Kind as Hand, Knob}, path, store::{Look, Set, Use}, theme::{self, Theme}};
use sekisho::gate::{Kind, Past, What}; use crate::{count, fill, words::{key, lang, tr, Lang}};
#[path = "setup_page.rs"] pub mod setup_page;
#[path = "pics.rs"] mod pics; #[path = "trouble.rs"] pub mod trouble; pub use pics::{Field, Form, Need, Pics, Stage};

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
pub enum Page { Cam, Pics, Gate, Past, Set, /** What went wrong, behind the settings. */ Trouble }
/// The lists that open below what they belong to.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Menu { /** How long one of the three ways in opens. */ Times(usize), Camera, Size, Kind, Timer, Burst, Every, /** The program's own. */ Lang, /** With the right button: what can be done with the chosen ones. */ Pics }
/// What the round button does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Default)]
pub enum Mode { #[default] Photo, Video, Burst, Lapse, /** A sheet of paper, made straight. */ Sheet, /** What a QR code says. Nothing is taken. */ Code }
#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub enum Act { Min, Max, Quit, Page(Page), /** From the problems to the settings. Not the same as the one on the left: two alike can't be told apart by a screen reader. */ Home, /** One of the three ways in. */ Open(usize), Menu(Menu), Time(usize, u16), Away, Close(bool, bool), Know(String), Forget(String), Look(Look), /** Nothing: as Windows. */ Lang(Option<Lang>), Strict, ForgetUses, /** Sekisho's own licence and those of its parts. */ Licences, /** The list of problems: kept or not, copied, emptied. */ Keeps, Report, Wipe,
    /** The live picture on and off. */ Live, Dark, Mode(Mode), Shoot, /** Moved by hand, by itself again, or back to where it was. */ Hand(Hand), Auto(Hand), Burst(u8), Every(u8), Camera(String), Size(Size), Png(bool), Timer(u8), Grid, Mirror, Sound, Folder, /** What the code said, into the clipboard. */ Copy,
    /** The locked pictures: a field to type into, going on from there, and back. */ Field(Field), /** What is typed is shown, or not. */ Bare, Go, Cancel, Change, LockNow, See(usize), /** Choosing many begins or ends, and all of them at once. */ Pick, Many, /** A folder: clicked, opened from elsewhere, made, called something else. */ Dir(u32), /** Chosen or not, while many are being chosen: the folder itself always opens. */ Tick(u32), Enter(u32), NewDir, Call, /** The chosen ones should go elsewhere, and there. */ Move, Put(u32), /** To the one before or after it. */ Step(bool), All, Out, Bin, /** Only the folders go, not what is in them. */ Melt, Play, Seek, /** New ones are locked. */ Locked, /** In the setup. */ Set(setup_page::Do) }
pub struct Item { /** What of it is seen, and all of it. */ pub r: R, pub whole: R, pub act: Act, pub role: Role, pub name: String, pub dead: bool, pub chosen: Option<bool>, pub on: Option<bool>, /** Of a slider: what it says, and where it stands from 0 to 1. */ pub value: Option<(String, f32)> }

pub struct View {
    /** Nothing: the lock doesn't answer. */ pub lock: Option<[Stand; 2]>, /** A microphone on one device with a speaker: only its part is off. */ pub part: bool, /** Not asked yet, or it doesn't answer. */ pub early: bool, /** Windows doesn't say who uses them. */ pub blind: [bool; 2],
    /** Oldest first, those that go on last. */ pub uses: Vec<Use>, pub past: Vec<Past>, pub set: Set, pub dark: bool,
    pub page: Page, pub scroll: i32, pub most: i32, pub menu: Option<Menu>, /** Windows' question is on. */ pub asking: bool, pub say: String,
    pub hover: Option<Act>, pub focus: Option<Act>, pub keys: bool, pub big: bool, pub now: u64, /** Year, month, day, hour, minute here. */ pub here: fn(u64) -> [u32; 5],
    pub live: Live, pub pics: Pics, pub trouble: trouble::Trouble,
}
/// The camera's own page, as far as it isn't kept.
#[derive(Default)]
pub struct Live { /** Wanted by hand: it never starts by itself. */ pub armed: bool, pub on: bool, pub told: Told, pub mode: Mode, /** Seconds until it takes the picture. */ pub count: Option<u32>, /** Recording for so many seconds. */ pub long: Option<u64>, pub flash: bool, pub fault: Option<&'static str>, /** The corners of the sheet or the code in the picture, from 0 to 1. */ pub frame: Option<[(f64, f64); 4]>, /** What the last code said. */ pub code: String }
impl View {
    pub fn new(here: fn(u64) -> [u32; 5]) -> View { View { lock: None, part: false, early: true, blind: [false; 2], uses: vec![], past: vec![], set: Set::default(), dark: true, page: Page::Cam, scroll: 0, most: 0, menu: None, asking: false, say: String::new(), hover: None, focus: None, keys: false, big: false, now: 0, here, live: Live::default(), pics: Pics::default(), trouble: Default::default() } }
    fn t(&self) -> &'static Theme { if self.dark { &theme::DARK } else { &theme::LIGHT } }
    /// A camera is there and may be used. Without the lock nothing keeps it closed.
    pub fn can(&self, k: usize) -> bool { self.lock.map_or(!self.early, |l| l[k].open && l[k].on > 0) }
    /// New pictures are locked. Also while the key can't be read: then nothing is saved at all.
    pub fn locks(&self) -> bool { self.set.locked && self.pics.stage != Stage::New }
    pub fn open(&self) -> bool { self.lock.is_some_and(|l| l.iter().any(|s| s.open)) }
}

/// The three ways in: what they are called, camera, microphone.
pub const WAYS: [(&str, bool, bool); 3] = [(key("Video call"), true, true), (key("Voice only"), false, true), (key("Camera only"), true, false)];
pub fn minutes(m: u16) -> String { if m % 60 == 0 { count!("{n} hours", m / 60) } else { count!("{n} minutes", m) } }
fn long(s: u64) -> String { match s { s if s < 60 => count!("{n} seconds", s.max(1)), s if s < 3600 => minutes((s / 60) as u16), s => { let (h, m) = (s / 3600, s / 60 % 60); if m == 0 { minutes((h * 60).min(60_000) as u16) } else { fill!("{h} h {m} min", h = h, m = m) } } } }
/// As wide as the widest of these three, and at least as the design has it.
fn both_wide(p: &mut Pen) -> i32 { [(true, true), (true, false), (false, true)].map(|(c, m)| p.c.width(BODY, both(c, m))).into_iter().max().unwrap_or(0).max(p.p(170.0)) + p.p(20.0) }
/// A heading that gets smaller before it loses its end.
fn shrunk(c: &mut Canvas, f: Font, s: &str, w: i32) -> Font { let n = c.width(f, s); if n > w { Font { px: (f.px * w as f32 / n as f32 * 0.98).max(12.0), ..f } } else { f } }
fn both(c: bool, m: bool) -> &'static str { match (c, m) { (true, true) => tr("Camera and microphone"), (true, _) => tr("Camera"), _ => tr("Microphone") } }
fn clock(v: &View, at: u64) -> String { let d = (v.here)(at); format!("{}:{:02}", d[3], d[4]) }
fn day(v: &View, at: u64) -> String {
    let d = (v.here)(at); if d[..3] == (v.here)(v.now)[..3] { return tr("Today").into(); } if d[..3] == (v.here)(v.now.saturating_sub(86_400))[..3] { return tr("Yesterday").into(); }
    let m = [key("January||in a date"), key("February||in a date"), key("March||in a date"), key("April||in a date"), key("May||in a date"), key("June||in a date"), key("July||in a date"), key("August||in a date"), key("September||in a date"), key("October||in a date"), key("November||in a date"), key("December||in a date")][(d[1].clamp(1, 12) - 1) as usize]; fill!("{day} {month} {year}", day = d[2], month = tr(m), year = d[0])
}

const CAMERA: &str = "M4 8h3l1.5-2.5h7L17 8h3v11H4zM12 9.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7z";
const PICS: &str = "M4 5h16v14H4zM4 16l5-5 4 4 2.5-2.5L20 17M15.5 8.5h.01";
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
        let seen = r.and(self.c.clip); self.items.push(Item { r: seen, whole: r, act, role, name: name.into(), dead: false, chosen: None, on: None, value: None }); self.items.last_mut().unwrap()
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

/// What can be pressed, how high the page is, and where the live picture stands.
pub struct Drawn { pub items: Vec<Item>, pub high: i32, pub pic: Option<R>, pub need: Need }
/// Draws everything, and says what can be pressed and how high the page is.
pub fn draw(c: &mut Canvas, v: &View) -> Drawn {
    let full = c.full(); let t = v.t(); c.fill(full, t.bg); let mut p = Pen { c, v, t, items: vec![] };
    top(&mut p); rail(&mut p);
    let (x, y) = (p.p(176.0), p.p(60.0)); let area = R::new(x, y, full.w - x, full.h - y); let old = p.c.clip(R::new(x - p.p(6.0), y, full.w - x + p.p(6.0), full.h - y));
    let r = R::new(x, y + p.p(4.0) - v.scroll, full.w - x - p.p(16.0), 0);
    let (mut pic, mut need) = (None, vec![]);
    let end = match v.page { Page::Cam => camera(&mut p, r, &mut pic), Page::Pics => pics::draw(&mut p, r, &mut need, &mut pic), Page::Gate => gates(&mut p, r), Page::Past => past(&mut p, r), Page::Set => settings(&mut p, r), Page::Trouble => trouble::draw(&mut p, r) };
    let high = end + v.scroll - y + p.p(16.0); p.c.unclip(old);
    // Where one is, when it is longer than the window.
    if high > area.h { let (h, w) = ((area.h * area.h / high).max(p.p(30.0)), p.p(4.0)); let at = y + (area.h - h) * v.scroll / (high - area.h).max(1); p.c.round(R::new(full.w - w - p.p(4.0), at, w, h), 2.0, t.line); }
    // What lies under the open list can't be pressed.
    if let Some(i) = v.menu { menu(&mut p, i); }
    Drawn { items: p.items, high, pic, need }
}
fn top(p: &mut Pen) {
    let (t, v, h) = (p.t, p.v, p.p(60.0)); let x = p.p(20.0); let told = p.c.told.take(); let w = p.c.text(SIGN, R::new(x, 0, p.p(60.0), h), t.ink, "関"); p.c.text(SIGN, R::new(x + w, 0, p.p(60.0), h), t.acc, "所"); p.c.told = told;
    let (col, s) = state(v); let col = match col { 0 => t.ok, 1 => t.acc, _ => t.mut_ }; let d = p.p(10.0); p.c.round(R::new(x + p.p(86.0), (h - d) / 2, d, d), 5.0, col);
    let b = p.p(46.0); let r = R::new(x + p.p(105.0), 0, p.c.w - x - p.p(105.0) - 3 * b - p.p(8.0), h); let f = if p.c.width(BODY, &s) > r.w { SMALL } else { BODY }; fit_(p, f, r, t.mut_, &s);
    for (i, (d, a, n)) in [(path::SMALL, Act::Min, tr("Minimize")), (if v.big { path::BACK_TO } else { path::LARGE }, Act::Max, if v.big { tr("Restore") } else { tr("Maximize") }), (path::CLOSE, Act::Quit, tr("Close"))].into_iter().enumerate() {
        let r = R::new(p.c.w - (3 - i as i32) * b, 0, b, p.p(40.0)); let hot = p.hot(&a); if hot { p.c.fill(r, if a == Act::Quit { 0xc42b1c } else { t.raise }); }
        let s = p.p(15.0); let c = if hot && a == Act::Quit { 0xffffff } else if hot { t.ink } else { t.mut_ }; p.c.icon(d, r.x + (r.w - s) / 2, r.y + (r.h - s) / 2, s, c); let k = p.p(6.0); p.ring(r.inset(k), &a); p.add(r, a, Role::Button, n);
    }
}
/// 0 fine, 1 look here, 2 not known yet. And in words, also for the sign in the corner.
pub fn state(v: &View) -> (u8, String) {
    let Some(l) = v.lock else { if v.live.on && v.live.told.frame.is_some() { return (1, fill!("{what}. The gate isn't running", what = if v.live.long.is_some() { doing(v) } else { tr("The camera is on for you") })); } return if v.early { (2, tr("Asking the gate").into()) } else { (1, tr("The gate isn't running. Nothing is protected").into()) } };
    if let Some(k) = (0..2).find(|k| !l[*k].open && l[*k].on > 0) { return (1, [tr("The camera won't go off"), tr("The microphone won't go off")][k].into()); }
    let live = v.live.on && v.live.told.frame.is_some(); if live {
        let other = v.uses.iter().find(|u| u.to.is_none() && u.camera); if let Some(u) = other { return (1, fill!("The camera is on for you, and {name} uses it too", name = u.name)); }
        return if v.live.long.is_some() { (1, doing(v).into()) } else if v.can(1) { (0, if v.blind[0] { tr("The camera is on for you") } else { tr("Only you use the camera. The microphone is open too") }.into()) } else if v.blind[0] { (0, tr("The camera is on for you").into()) } else { (0, tr("The camera is on for you. Nobody else uses it").into()) };
    }
    let left = |k: usize| long(l[k].left.max(1).div_ceil(60) * 60);
    match (l[0].open, l[1].open) { (false, false) => (0, tr("Both gates are closed").into()), (true, true) => (1, fill!("Camera and microphone are open, {t} left", t = long(l[0].left.max(l[1].left).max(1).div_ceil(60) * 60))), (true, _) => (1, fill!("Camera is open, {t} left", t = left(0))), _ => (1, fill!("Microphone is open, {t} left", t = left(1))) }
}
fn rail(p: &mut Pen) {
    let t = p.t;
    for (i, (pg, d, n)) in [(Page::Cam, CAMERA, tr("Camera")), (Page::Pics, PICS, tr("Pictures")), (Page::Gate, GATE, tr("Gate")), (Page::Past, PAST, tr("History")), (Page::Set, path::SETTINGS, tr("Settings"))].into_iter().enumerate() {
        let h = p.p(44.0); let y = if pg == Page::Set { p.c.h - h - p.p(14.0) } else { p.p(68.0) + i as i32 * (h + p.p(4.0)) }; let r = R::new(p.p(12.0), y, p.p(148.0), h);
        let (on, a) = (p.v.page == pg || pg == Page::Set && p.v.page == Page::Trouble, Act::Page(pg)); if on || p.hot(&a) { p.c.round(r, 9.0, if on { t.raise } else { t.card }); }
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
        None => tr("Camera and microphone are not protected now. Restart the PC, or install Sekisho again.").into(),
        Some(_) if !v.open() => tr("Closed until you open it, and it closes again by itself.").into(),
        Some(_) => { let at = |k: usize| clock(v, v.now + l[k].left); if l[0].open && l[1].open && at(0) != at(1) { fill!("The camera closes at {a}, the microphone at {b}.", a = at(0), b = at(1)) } else { fill!("Closes by itself at {t}. Until then any program may use it, and you see which.", t = at(if l[0].open { 0 } else { 1 })) } }
    };
    let mut y = head(p, r, tr("Gate"), &about); let gap = p.p(16.0); let wide = r.w > p.p(700.0); let w = if wide { (r.w - gap) / 2 } else { r.w }; let h = p.p(146.0);
    for k in 0..2 {
        let b = if wide { R::new(r.x + k as i32 * (w + gap), y, w, h) } else { R::new(r.x, y + k as i32 * (h + gap), w, h) }; p.c.boxed(b, 14.0, t.card, t.line, 1.0);
        let (s, name, lost) = (l[k], [tr("Camera"), tr("Microphone")][k], v.lock.is_none()); p.gate(b.x + p.p(22.0), b.y + p.p(21.0), s.open, lost);
        let using: Vec<&Use> = v.uses.iter().filter(|u| u.to.is_none() && [u.camera, u.microphone][k]).collect(); let stuck = !lost && !s.open && s.on > 0;
        let (head, sub) = if lost { (if v.early { name.to_string() } else { [tr("Camera is not protected"), tr("Microphone is not protected")][k].into() }, String::new()) } else if stuck { ([tr("Camera is still on"), tr("Microphone is still on")][k].to_string(), tr("Windows won't switch it off. Sekisho keeps trying.").into()) }
            else if s.open { ([tr("Camera is open"), tr("Microphone is open")][k].to_string(), match &using[..] { [] if s.on == 0 => tr("There is none at this PC.").into(), [] if v.blind[k] => tr("Windows doesn't say who uses it.").into(), [] => tr("Nobody is using it.").into(), [u] => fill!("{name} is using it now.", name = u.name), v => count!("{n} programs are using it now.", v.len()) }) }
            else { ([tr("Camera is off"), tr("Microphone is off")][k].to_string(), if s.held == 0 { tr("There is none at this PC.").into() } else { [tr("Switched off in Windows. Programs find no camera."), if v.part { tr("Only the microphone is switched off in Windows. Your speakers stay on.") } else { tr("Switched off in Windows. Programs hear nothing.") }][k].into() }) };
        let x = b.x + p.p(162.0); let room = b.right() - x - p.p(18.0); let sh = if sub.is_empty() { 0 } else { p.c.words_h(BODY, room, 21.0, &sub) }; let bh = if s.open { p.p(45.0) } else { 0 }; let mut yy = b.y + (h - p.p(29.0) - sh - bh) / 2;
        let f = shrunk(p.c, CARD, &head, room); p.c.text(f, R::new(x, yy, room, p.p(27.0)), if stuck { t.acc } else { t.ink }, &head); yy += p.p(29.0); if sh > 0 { p.c.words(BODY, R::new(x, yy, room, sh), t.mut_, 21.0, &sub); yy += sh; }
        if s.open { let bw = p.c.width(BODY, tr("Close")) + p.p(30.0); p.button(x + bw, yy + p.p(10.0), tr("Close"), name, false, false, Act::Close(k == 0, k == 1)); }
    }
    y += if wide { h } else { 2 * h + gap } + gap;
    // Who is there, as long as it is open, and who was since it opened.
    if v.open() {
        let since = began(v); let mut who: Vec<&Use> = v.uses.iter().filter(|u| u.to.is_none() || u.from >= since).collect(); who.sort_by_key(|u| (u.to.is_some(), std::cmp::Reverse(u.from))); who.truncate(6);
        let b = card(p, r, y, who.len().max(1) as i32); let bx = b.right() - p.p(22.0); p.c.text(STRONG, R::new(b.x + p.p(22.0), b.y + p.p(12.0), p.p(300.0), p.p(30.0)), t.ink, tr("Who uses it"));
        p.button(bx, b.y + p.p(12.0), tr("Close now"), "", true, false, Act::Close(true, true)); let mut yy = b.y + p.p(54.0);
        if who.is_empty() { p.c.text(BODY, R::new(b.x + p.p(22.0), yy, b.w - p.p(44.0), p.p(58.0)), t.mut_, tr("Nobody so far.")); }
        // The columns stand in one line, also where there is no button.
        let side = if who.iter().any(|u| !v.set.knows(&u.path)) { p.c.width(BODY, tr("I know it")) + p.p(44.0) } else { 0 };
        for (i, u) in who.iter().enumerate() {
            let q = row(p, b, yy, i); let known = v.set.knows(&u.path); p.badge(q.x, q.y + p.p(16.0), &u.name, known); let mut end = q.right();
            if !known && u.path.contains('\\') { p.button(end, q.y + p.p(12.0), tr("I know it"), &u.name, false, false, Act::Know(u.path.clone())); } end -= side;
            let col = both_wide(p); let when = match u.to { None => fill!("Since {t}", t = clock(v, u.from)), Some(e) => format!("{}, {}", clock(v, u.from), long(e - u.from)) }; let tw = p.p(150.0).max(p.c.width(BODY, &when) + p.p(8.0));
            if q.w > p.p(760.0) { end -= tw; p.c.text(BODY, R::new(end, q.y, tw, q.h), t.mut_, &when); end -= col; p.c.text(BODY, R::new(end, q.y, col, q.h), t.mut_, both(u.camera, u.microphone)); }
            let x = q.x + p.p(40.0); let name = if known { u.name.clone() } else { fill!("{name}, not on your list", name = u.name) }; fit_(p, STRONG, R::new(x, q.y + p.p(8.0), end - x - p.p(10.0), p.p(22.0)), if known { t.ink } else { t.acc }, &name); let s = shorter(p, &u.path, end - x - p.p(10.0)); p.c.text(SMALL, R::new(x, q.y + p.p(30.0), end - x - p.p(10.0), p.p(20.0)), t.mut_, &s); yy += q.h;
        }
        y = b.bottom() + gap;
    }
    let b = card(p, r, y, 3); p.c.text(STRONG, R::new(b.x + p.p(22.0), b.y + p.p(12.0), p.p(300.0), p.p(30.0)), t.ink, if v.open() { tr("Open for longer") } else { tr("Let in") });
    let mut yy = b.y + p.p(54.0);
    for (i, (name, cam, mic)) in WAYS.into_iter().enumerate() {
        let name = tr(name);
        let q = row(p, b, yy, i); let s = p.p(22.0); p.c.icon(if cam { CAMERA } else { MIC }, q.x + p.p(2.0), q.y + (q.h - s) / 2, s, t.mut_); let dead = v.lock.is_none() || v.asking;
        let word = if v.asking { tr("Waiting") } else { tr("Open") }; let mut end = p.button(q.right(), q.y + p.p(12.0), word, name, i == 0, dead, Act::Open(i)) - p.p(14.0);
        // The time is a button too: the list with the others opens below it.
        let (tw, a) = (crate::store::TIMES.map(|m| p.c.width(BODY, &fill!("For {t}", t = minutes(m)))).into_iter().max().unwrap_or(0).max(p.p(106.0)) + p.p(46.0), Act::Menu(Menu::Times(i))); let k = R::new(end - tw, q.y + p.p(12.0), tw, p.p(35.0)); let hot = p.hot(&a) || v.menu == Some(Menu::Times(i)); p.c.boxed(k, 8.0, if hot { t.raise } else { t.card }, t.line, 1.0);
        let told = p.c.told.take(); let m = fill!("For {t}", t = minutes(v.set.times[i])); p.c.text(BODY, R::new(k.x + p.p(12.0), k.y, tw - p.p(34.0), k.h), t.ink, &m); p.c.told = told; let s = p.p(14.0); p.c.icon(path::DOWN, k.right() - p.p(24.0), k.y + (k.h - s) / 2, s, t.mut_); p.ring(k, &a); p.add(k, a, Role::Button, format!("{m}, {name}")); end = k.x - p.p(14.0);
        let x = q.x + p.p(40.0); if q.w > p.p(600.0) { let col = both_wide(p); end -= col; p.c.text(BODY, R::new(end, q.y, col, q.h), t.mut_, both(cam, mic)); } p.c.text(BODY, R::new(x, q.y, end - x, q.h), t.ink, name); yy += q.h;
    }
    let y = b.bottom() + p.p(12.0); let s = tr("Windows asks for your yes each time. It can't let in only one program: while it is open, every program may use it. Sekisho shows you which ones do."); y + p.c.words(SMALL, R::new(r.x, y, r.w, 0), t.mut_, 19.0, s)
}
/// A box for so many rows with a heading.
fn card(p: &mut Pen, r: R, y: i32, rows: i32) -> R { let b = R::new(r.x, y, r.w, p.p(54.0) + rows * p.p(58.0) + p.p(8.0)); p.c.boxed(b, 14.0, p.t.card, p.t.line, 1.0); b }
fn row(p: &mut Pen, b: R, y: i32, i: i32_) -> R { let d = p.p(22.0); let q = R::new(b.x + d, y, b.w - 2 * d, p.p(58.0)); if i > 0 { let h = p.p(1.0).max(1); p.c.fill(R::new(q.x, y, q.w, h), p.t.line); } q }
#[allow(non_camel_case_types)] type i32_ = usize;
/// A program's own name for itself may be as long as it likes: shortened here on purpose.
fn fit_(p: &mut Pen, f: Font, r: R, c: u32, s: &str) { let mut s = s.to_string(); if p.c.width(f, &s) > r.w { while !s.is_empty() && p.c.width(f, &format!("{s}…")) > r.w { s.pop(); } s = format!("{}…", s.trim_end()); } p.c.text(f, r, c, &s); }
/// Folders in the middle go first: a path's ends say the most.
fn shorter(p: &mut Pen, s: &str, w: i32) -> String { let s = &shown(s);
    if p.c.width(SMALL, s) <= w { return s.into(); } let Some((head, mut rest)) = s.split_once('\\') else { return s.into() };
    while let Some((_, r)) = rest.split_once('\\') { rest = r; let n = format!("{head}\\…\\{rest}"); if p.c.width(SMALL, &n) <= w { return n; } } let mut s: String = rest.into(); while !s.is_empty() && p.c.width(SMALL, &format!("{s}…")) > w { s.pop(); } format!("{s}…")
}
/// A path as it really is: a sign that can't be seen, or that turns the words around it, shows as a question mark.
pub fn shown(path: &str) -> String { path.chars().map(|c| if crate::who::odd(c) { '?' } else { c }).collect() }
/// What a list offers: its words, what it does, whether that holds now.
fn choices(v: &View, m: Menu) -> Vec<(String, Act, bool)> { let s = &v.set; match m {
    Menu::Times(i) => crate::store::TIMES.map(|t| (minutes(t), Act::Time(i, t), s.times[i] == t)).to_vec(),
    Menu::Camera => v.live.told.names.iter().map(|n| (n.clone(), Act::Camera(n.clone()), *n == v.live.told.name)).collect(),
    Menu::Size => v.live.told.sizes.iter().map(|z| (size(*z), Act::Size(*z), *z == v.live.told.size)).collect(),
    Menu::Kind => [(false, tr("JPEG, smaller")), (true, tr("PNG, exact"))].map(|(p, n)| (n.into(), Act::Png(p), s.png == p)).to_vec(),
    Menu::Burst => crate::store::BURSTS.map(|n| (count!("{n} pictures", n), Act::Burst(n), s.burst == n)).to_vec(),
    Menu::Every => crate::store::EVERY.map(|n| (long(n as u64), Act::Every(n), s.every == n)).to_vec(),
    Menu::Lang => tongues().into_iter().map(|(n, l)| (n, Act::Lang(l), s.lang == l)).collect(),
    Menu::Pics => v.pics.offers().into_iter().map(|(n, a)| (n.into(), a, false)).collect(),
    Menu::Timer => crate::store::TIMERS.map(|t| (timer(t), Act::Timer(t), s.timer == t)).to_vec(),
} }
/// The one that holds now: the keyboard begins there.
pub fn chosen(v: &View, m: Menu) -> Option<Act> { choices(v, m).into_iter().find(|c| c.2).map(|c| c.1) }
/// What the program can speak, and as Windows first.
fn tongues() -> Vec<(String, Option<Lang>)> { std::iter::once((tr("As Windows").into(), None)).chain(Lang::ALL.map(|l| (l.name().into(), Some(l)))).collect() }
fn size(z: Size) -> String { fill!("{w} × {h}, {f} a second", w = z.w, h = z.h, f = z.fps) }
fn timer(t: u8) -> String { if t == 0 { tr("Off").into() } else { long(t as u64) } }
fn menu(p: &mut Pen, m: Menu) {
    let Some(at) = (match &p.v.pics.spot { Some(s) if m == Menu::Pics => Some(R::new(s.0, s.1 - p.p(6.0), p.p(150.0), 0)), _ => p.items.iter().find(|x| x.act == Act::Menu(m)).map(|x| x.r) }) else { return }; let (t, v) = (p.t, p.v); let all = p.c.full(); p.items.clear(); p.add(all, Act::Away, Role::Panel, "");
    let list = choices(v, m); if list.is_empty() { return; } let (h, d) = (p.p(36.0), p.p(6.0));
    // Cameras can offer dozens of sizes: those stand side by side then.
    let fit = ((p.c.h - 4 * d) / h).max(1) as usize; let cols = list.len().div_ceil(fit); let rows = list.len().div_ceil(cols) as i32; let words = list.iter().map(|l| p.c.width(STRONG, &l.0)).max().unwrap_or(0) + p.p(24.0);
    let cw = if cols == 1 { words.max(at.w - 2 * d).min(p.c.w - 4 * d) } else { words.min((p.c.w - 4 * d) / cols as i32) }; let (wide, high) = (cw * cols as i32 + 2 * d, rows * h + 2 * d);
    let y = if at.bottom() + d + high <= p.c.h - d { at.bottom() + d } else if at.y - d - high >= d { at.y - d - high } else { (p.c.h - high) / 2 }; let b = R::new(at.x.min(p.c.w - wide - d).max(d), y, wide, high); p.c.shadow(b); p.c.boxed(b, 10.0, t.raise, t.line, 1.0);
    for (k, (name, a, on)) in list.into_iter().enumerate() {
        let r = R::new(b.x + d + (k as i32 / rows) * cw, b.y + d + (k as i32 % rows) * h, cw, h); if p.hot(&a) || (v.keys && v.focus.as_ref() == Some(&a)) { p.c.round(r, 7.0, blend(t.ink, t.raise, 30)); }
        let told = p.c.told.take(); fit_(p, if on { STRONG } else { BODY }, R::new(r.x + p.p(10.0), r.y, r.w - p.p(12.0), h), t.ink, &name); p.c.told = told; if m == Menu::Pics { p.add(r, a, Role::Button, name); } else { p.add(r, a, Role::Choice, name).chosen = Some(on); }
    }
}

/// Sentences one below the other, each one cut into rows that fit.
fn rows(c: &mut Canvas, s: &str, w: i32) -> Vec<String> {
    let mut o = vec![]; for s in s.replace(". ", ".\n").replace('。', "。\n").lines().map(str::trim).filter(|s| !s.is_empty()) {
        let mut row = String::new(); let cjk = !s.contains(' ') || matches!(lang(), Lang::Ja | Lang::Zh); let parts: Vec<String> = if cjk { s.chars().map(String::from).collect() } else { s.split_inclusive(' ').map(String::from).collect() };
        for w_ in parts { if !row.is_empty() && !"。、，".contains(w_.as_str()) && c.width(BODY, &format!("{row}{}", w_.trim_end())) > w { o.push(std::mem::take(&mut row).trim().to_string()); } row += &w_; } o.push(row.trim().to_string());
    } o
}
fn doing(v: &View) -> &'static str { match v.live.mode { Mode::Burst => tr("Taking a burst"), Mode::Lapse => tr("Recording a time-lapse"), _ if v.live.told.sound => tr("Recording with sound"), _ => tr("Recording without sound") } }
fn camera(p: &mut Pen, r: R, pic: &mut Option<R>) -> i32 {
    let (v, t) = (p.v, p.t); let l = &v.live; let gap = p.p(16.0); let wide = r.w >= p.p(720.0); let side = p.p(268.0); let bar = p.p(112.0);
    let bw = if wide { r.w - side - gap } else { r.w }; let box_ = R::new(r.x, r.y, bw, (p.c.h - p.p(64.0) - bar).min(bw * 9 / 16).max(p.p(290.0))); let frame = l.told.frame.as_ref().filter(|_| l.on);
    let foot = box_.bottom();
    if let Some(f) = frame {
        // As large as fits, all of it: what is at the edge belongs to the picture too.
        let (w, h) = if box_.w as i64 * f.h as i64 <= box_.h as i64 * f.w as i64 { (box_.w, (box_.w as i64 * f.h as i64 / f.w as i64) as i32) } else { ((box_.h as i64 * f.w as i64 / f.h as i64) as i32, box_.h) };
        let q = box_.mid(w, h); *pic = Some(q); picture(p.c, v, q); if let Some(told) = &mut p.c.told { told.push((q, tr("Live picture").into())); }
    } else {
        p.c.boxed(box_, 14.0, t.card, t.line, 1.0);
        let on = v.lock.map(|l| l[0]); let none = on.is_some_and(|s| s.held + s.on == 0); let both = l.mode == Mode::Video && v.set.sound; let way = if both { 0 } else { 2 }; let time = minutes(v.set.times[way]);
        let (head, sub, name, act): (&str, String, &str, Option<Act>) = if v.asking { (tr("Waiting for your yes"), tr("Say yes in Windows' question to open it.").into(), "", None) } else if l.on { (tr("Starting"), String::new(), "", None) }
            else if let Some(f) = l.fault { (tr("No picture"), f.into(), tr("Try again"), v.can(0).then_some(Act::Live)) } else if v.early { (tr("Asking the gate"), String::new(), "", None) } else if none { (tr("No camera"), tr("There is none at this PC.").into(), "", None) }
            else if v.can(0) { (if v.lock.is_some() { tr("The camera is open") } else { tr("The camera isn't protected") }, if v.lock.is_some() { tr("Its picture stays dark until you turn it on.") } else { tr("The gate isn't running, so every program can use it. The picture stays dark until you turn it on.") }.into(), tr("Turn on"), Some(Act::Live)) }
            else { (tr("The camera is off"), fill!("Windows asks for your yes. It closes again by itself after {t}.", t = time), if both { tr("Open camera and microphone") } else { tr("Open the camera") }, Some(Act::Open(way))) };
        let (gw, gh) = (p.p(120.0), p.p(104.0)); let lines = rows(p.c, &sub, box_.w - p.p(40.0)); let sh = lines.len() as i32 * p.p(22.0); let bh = if act.is_some() { p.p(53.0) } else { 0 }; let high = gh + p.p(52.0) + sh + bh; let mut y = box_.y + (box_.h - high) / 2;
        p.gate(box_.x + (box_.w - gw) / 2, y, v.can(0) && v.lock.is_some(), v.lock.is_none()); y += gh + p.p(18.0); let told = p.c.told.take(); p.c.text_c(CARD, R::new(box_.x, y, box_.w, p.p(28.0)), t.ink, head); p.c.told = told; let line = R::new(box_.x, y, box_.w, p.p(28.0)); if let Some(o) = &mut p.c.told { o.push((line, head.into())); } y += p.p(34.0);
        for s in &lines { let h = p.p(22.0); p.c.text_c(BODY, R::new(box_.x, y, box_.w, h), t.mut_, s); y += h; }
        if let Some(a) = act { let w = p.c.width(STRONG, name) + p.p(30.0); p.button(box_.x + (box_.w + w) / 2, y + p.p(18.0), name, "", true, false, a); }
    }
    // Below it: two ways to take something, the round button, and two more.
    let (cx, cy) = (box_.x + box_.w / 2, foot + bar / 2); let big = p.p(74.0); let ready = frame.is_some() && l.mode != Mode::Code; let running = l.long.is_some();
    let (mut left, mut right) = (cx - big / 2 - p.p(30.0), cx + big / 2 + p.p(30.0));
    let ways = [(Mode::Photo, tr("Photo"), true), (Mode::Video, tr("Video"), true), (Mode::Sheet, tr("Document"), true), (Mode::Burst, tr("Burst"), false), (Mode::Lapse, tr("Time-lapse"), false), (Mode::Code, tr("Code"), false)];
    // Smaller and closer together where there is little room.
    let tight = [true, false].iter().any(|b| ways.iter().filter(|w| w.2 == *b).map(|w| p.c.width(STRONG, w.1) + p.p(24.0)).sum::<i32>() - p.p(16.0) > box_.w / 2 - big / 2 - p.p(30.0)); let (body, strong, far) = if tight { (SMALL, Font { px: SMALL.px, ..STRONG }, 14.0) } else { (BODY, STRONG, 24.0) };
    for (mode, name, before) in ways {
        // As wide as in bold: then nothing moves when another one is chosen.
        let on = l.mode == mode; let w = p.c.width(strong, name); let x = if before { left - w } else { right }; let g = p.p(far); if before { left = x - g; } else { right = x + w + g; }
        let e = p.p(8.0).min(g / 2); let k = R::new(x - e, cy - p.p(18.0), w + 2 * e, p.p(36.0)); let a = Act::Mode(mode); let c = if on || (p.hot(&a) && !running) { t.ink } else { t.mut_ };
        let told = p.c.told.take(); p.c.text_c(if on { strong } else { body }, R::new(x - p.p(2.0), k.y, w + p.p(4.0), k.h), c, name); p.c.told = told; if on { let u = p.p(2.0).max(2); p.c.fill(R::new(x, cy + p.p(15.0), w, u), t.acc); } p.ring(k, &a); let i = p.add(k, a, Role::Choice, name); i.chosen = Some(on); i.dead = running;
    }
    let b = R::new(cx - big / 2, cy - big / 2, big, big); let hot = ready && p.hot(&Act::Shoot); p.c.round(b, 37.0, if ready { t.ink } else { t.line }); let e = p.p(4.0); p.c.round(b.inset(e), 33.0, t.bg); let red = if !ready { t.raise } else if hot { blend(t.ink, t.acc, 30) } else { t.acc };
    if running { let q = p.p(23.0); p.c.round(b.inset(q), 6.0, red); } else { let q = p.p(9.0); p.c.round(b.inset(q), 28.0, red); } p.ring(b, &Act::Shoot);
    let name = match (running, l.count.is_some(), l.mode) { (true, _, Mode::Burst) => tr("Stop the burst"), (true, _, Mode::Lapse) => tr("Stop the time-lapse"), (true, ..) => tr("Stop recording"), (_, true, _) => tr("Stop the timer"), (_, _, Mode::Video) => tr("Record"), (_, _, Mode::Burst) => tr("Take a burst"), (_, _, Mode::Lapse) => tr("Start the time-lapse"), (_, _, Mode::Sheet) => tr("Save the sheet"), (_, _, Mode::Code) => tr("Nothing to take here"), _ => tr("Take a photo") }; p.add(b, Act::Shoot, Role::Button, name).dead = !ready;
    let mut off = l.on && !running; if off { let w = p.c.width(BODY, tr("Turn off")) + p.p(30.0); if box_.right() - w > right { off = false; p.button(box_.right(), cy - p.p(17.0), tr("Turn off"), "", false, false, Act::Dark); if let Some(i) = p.items.last_mut() { i.name = tr("Turn off the camera").into(); } } }
    // How it is taken.
    let s = if wide { R::new(box_.right() + gap + p.p(4.0), r.y, side - p.p(4.0), 0) } else { R::new(r.x, foot + bar + p.p(4.0), r.w, 0) }; let mut y = s.y; let h = p.p(46.0);
    if !v.say.is_empty() && !v.asking { y += p.c.words(BODY, R::new(s.x, y, s.w, 0), t.acc, 21.0, &v.say) + p.p(14.0); }
    let told = |v: &View| !v.live.told.sizes.is_empty() && v.live.on;
    if l.mode == Mode::Code {
        if l.code.is_empty() { y += p.c.words(BODY, R::new(s.x, y, s.w, 0), t.mut_, 21.0, tr("Hold a QR code in front of the camera. Sekisho only shows what it says.")) + p.p(14.0); } else {
            let h = p.p(24.0); p.c.text(STRONG, R::new(s.x, y, s.w, h), t.ink, tr("The code says")); y += h + p.p(8.0); let (d, long) = (p.p(14.0), l.code.chars().count() > 700); let words: String = if long { l.code.chars().take(700).chain(['…']).collect() } else { l.code.clone() };
            let h = p.c.words_h(BODY, s.w - 2 * d, 21.0, &words); let b = R::new(s.x, y, s.w, h + 2 * d); p.c.boxed(b, 10.0, t.card, t.line, 1.0); p.c.words(BODY, R::new(b.x + d, b.y + d, b.w - 2 * d, 0), t.ink, 21.0, &words); y = b.bottom() + p.p(10.0);
            y += p.c.words(SMALL, R::new(s.x, y, s.w, 0), t.mut_, 19.0, tr("Sekisho never opens it and doesn't keep it. Look closely at an address before you use it: anybody can make a code.")) + p.p(10.0); let w = p.c.width(BODY, tr("Copy")) + p.p(30.0); p.button(s.x + w, y, tr("Copy"), "", false, false, Act::Copy); y += p.p(49.0);
        }
    }
    if l.mode == Mode::Sheet && ready { y += p.c.words(BODY, R::new(s.x, y, s.w, 0), t.mut_, 21.0, if l.frame.is_some() { tr("What lies inside the frame is saved, made straight.") } else { tr("No sheet so far. Lay it on something darker, with all four corners in the picture.") }) + p.p(14.0); }
    if told(v) && !l.told.knobs.is_empty() { let h = p.p(24.0); p.c.text(STRONG, R::new(s.x, y, s.w, h), t.ink, tr("By hand")); y += h + p.p(4.0); let h = p.p(46.0); for k in &l.told.knobs { y = slider(p, R::new(s.x, y, s.w, h), k); } y += p.p(8.0); }
    if told(v) && l.told.names.len() > 1 { y = setting(p, R::new(s.x, y, s.w, h), tr("Camera"), &l.told.name, Menu::Camera, running); }
    if told(v) { y = setting(p, R::new(s.x, y, s.w, h), tr("Size"), &size(l.told.size), Menu::Size, running); }
    if l.mode == Mode::Burst { y = setting(p, R::new(s.x, y, s.w, h), tr("At once"), &count!("{n} pictures", v.set.burst), Menu::Burst, running); }
    if l.mode == Mode::Lapse {
        y = setting(p, R::new(s.x, y, s.w, h), tr("One picture every"), &long(v.set.every as u64), Menu::Every, running);
        if let (Some(g), true) = (v.lock.map(|l| l[0]).filter(|g| g.open), ready) { let s_ = fill!("The gate closes in {t}, and the time-lapse ends with it. Played, that is {v} of video.", t = long(g.left.max(60)), v = long(g.left / v.set.every.max(1) as u64 / 30)); y += p.c.words(SMALL, R::new(s.x, y, s.w, 0), t.mut_, 19.0, &s_) + p.p(8.0); }
    } else if l.mode == Mode::Video { y = switch(p, R::new(s.x, y, s.w, h), tr("Sound"), v.set.sound, Act::Sound, running); if v.set.sound && ready && !v.can(1) && !running {
        if v.lock.is_some_and(|l| l[1].held + l[1].on == 0) { y += p.c.words(SMALL, R::new(s.x, y, s.w, 0), t.mut_, 19.0, tr("There is no microphone, so the video will have no sound.")) + p.p(10.0); } else {
        y += p.c.words(SMALL, R::new(s.x, y, s.w, 0), t.acc, 19.0, tr("The microphone is closed, so the video will have no sound.")) + p.p(10.0); let w = p.c.width(BODY, tr("Open microphone")) + p.p(30.0); let dead = v.asking; p.button(s.x + w, y, tr("Open microphone"), "", false, dead, Act::Open(1)); y += p.p(47.0); } } }
    else if l.mode != Mode::Code { y = setting(p, R::new(s.x, y, s.w, h), tr("Saved as"), if v.set.png { "PNG" } else { "JPEG" }, Menu::Kind, false); }
    if l.mode != Mode::Code { y = setting(p, R::new(s.x, y, s.w, h), tr("Timer"), &timer(v.set.timer), Menu::Timer, running); } y = switch(p, R::new(s.x, y, s.w, h), tr("Grid"), v.set.grid, Act::Grid, false); y = switch(p, R::new(s.x, y, s.w, h), tr("Mirror, only on screen"), v.set.mirror, Act::Mirror, false); y += p.p(14.0);
    if let Some(f) = l.told.fault.filter(|_| l.on) { y += p.c.words(BODY, R::new(s.x, y, s.w, 0), t.acc, 21.0, f) + p.p(10.0); }
    else if let Some((_, f)) = &l.told.saved { p.c.text(SMALL, R::new(s.x, y, s.w, p.p(20.0)), t.mut_, if v.locks() { tr("Saved and locked") } else { tr("Saved") }); let n = f.file_name().unwrap_or_default().to_string_lossy().to_string(); fit_(p, BODY, R::new(s.x, y + p.p(20.0), s.w, p.p(24.0)), t.ink, &n); y += p.p(56.0); }
    let word = if v.locks() { tr("Show pictures") } else { tr("Show folder") }; let w = p.c.width(BODY, word) + p.p(30.0);
    // No room for it below the picture: then it stands here.
    if off { let n = p.c.width(BODY, tr("Turn off")) + p.p(30.0); let side = w + n + p.p(10.0) <= s.w; p.button(if side { s.x + w + n + p.p(10.0) } else { s.x + n }, if side { y } else { y + p.p(45.0) }, tr("Turn off"), "", false, false, Act::Dark); if let Some(i) = p.items.last_mut() { i.name = tr("Turn off the camera").into(); } if !side { y += p.p(45.0); } }
    let y_ = if off && w + p.c.width(BODY, tr("Turn off")) + p.p(40.0) > s.w { y - p.p(45.0) } else { y }; p.button(s.x + w, y_, word, "", false, false, Act::Folder); if let (Some(i), false) = (p.items.last_mut(), v.locks()) { i.name = tr("Show folder with the pictures").into(); } y += p.p(35.0);
    if !v.locks() { y += p.p(10.0); y += p.c.words(SMALL, R::new(s.x, y, s.w, 0), t.mut_, 19.0, if v.pics.stage == Stage::New { tr("New pictures are not locked. You can lock them on the Pictures page.") } else { tr("New pictures are not locked. You switched that off in Settings.") }); } y.max(foot + bar - p.p(16.0))
}
/// The picture and what lies on it. Drawn alone, too, thirty times a second.
pub fn picture(c: &mut Canvas, v: &View, q: R) {
    let (t, l) = (v.t(), &v.live); let Some(f) = &l.told.frame else { return }; if q.w < 8 || q.h < 8 { return; } c.picture(q.x, q.y, q.w, q.h, &f.shown(q.w as usize, q.h as usize, v.set.mirror)); let one = c.px(1.0).max(1);
    if v.set.grid { for i in 1..3 { c.tint(R::new(q.x + q.w * i / 3, q.y, one, q.h), 0xffffff, 80); c.tint(R::new(q.x, q.y + q.h * i / 3, q.w, one), 0xffffff, 80); } }
    // The sheet or the code that was found, as a frame with its corners.
    if let Some(o) = l.frame.filter(|_| matches!(l.mode, Mode::Sheet | Mode::Code)) {
        let o = o.map(|(x, y)| (q.x as f64 + if v.set.mirror { 1.0 - x } else { x } * q.w as f64, q.y as f64 + y * q.h as f64)); let b = c.px(3.0).max(2);
        for i in 0..4 { let (m, n) = (o[i], o[(i + 1) % 4]); let k = (n.0 - m.0).abs().max((n.1 - m.1).abs()).ceil().max(1.0); let side = (n.0 - m.0).abs() > (n.1 - m.1).abs(); for j in 0..=k as i32 { let s = j as f64 / k; let (x, y) = ((m.0 + (n.0 - m.0) * s) as i32, (m.1 + (n.1 - m.1) * s) as i32); c.fill(if side { R::new(x, y - b / 2, 1, b) } else { R::new(x - b / 2, y, b, 1) }.and(q), 0xe0563b); } }
        for (x, y) in o { let e = c.px(9.0); c.round(R::new(x as i32 - e / 2, y as i32 - e / 2, e, e).and(q), 5.0, 0xe0563b); }
    }
    if l.flash { c.tint(q, 0xffffff, 150); }
    if let Some(n) = l.count { let s = n.to_string(); let big = Font { px: 120.0, ..SIGN }; let told = c.told.take(); let w = c.width(big, &s); let (b, d) = (q.mid(w + c.px(12.0), c.px(170.0)), c.px(3.0)); c.text_c(big, R::new(b.x + d, b.y + d, b.w, b.h), 0, &s); c.text_c(big, b, 0xffffff, &s); c.told = told; }
    if let Some(n) = l.long { let time = if n >= 3600 { format!("{}:{:02}:{:02}", n / 3600, n / 60 % 60, n % 60) } else { format!("{}:{:02}", n / 60, n % 60) }; let s = match l.mode { Mode::Burst => fill!("{a} of {b}", a = l.told.taken, b = v.set.burst), Mode::Lapse => format!("{time}, {}", count!("{n} pictures", l.told.taken)), _ => time }; let told = c.told.take(); let w = c.width(STRONG, &s) + c.px(38.0); let b = R::new(q.x + c.px(14.0), q.y + c.px(14.0), w, c.px(30.0)); c.round(b, 15.0, 0x1a1613); let d = c.px(10.0); c.round(R::new(b.x + c.px(11.0), b.y + (b.h - d) / 2, d, d), 5.0, 0xe0563b); c.text(STRONG, R::new(b.x + c.px(28.0), b.y, w, b.h), 0xffffff, &s); c.told = told; }
    // Round corners: what is outside of them is the page again.
    let rad = c.px(14.0).min(q.w / 2).min(q.h / 2); for y in 0..rad { for x in 0..rad { let d = (((rad - x) as f32 - 0.5).powi(2) + ((rad - y) as f32 - 0.5).powi(2)).sqrt() - rad as f32 + 0.5; if d > 0.0 { let a = (d.min(1.0) * 255.0) as u32; for (px, py) in [(q.x + x, q.y + y), (q.right() - 1 - x, q.y + y), (q.x + x, q.bottom() - 1 - y), (q.right() - 1 - x, q.bottom() - 1 - y)] { c.tint(R::new(px, py, 1, 1), t.bg, a); } } } }
}
/// Where on a slider the mouse is, from 0 to 1.
pub fn part(c: &Canvas, r: R, x: i32) -> f32 { let (d, g) = (c.px(6.0), c.px(8.0)); (x - r.x - d - g) as f32 / (r.w - 2 * d - 2 * g).max(1) as f32 }
fn slider(p: &mut Pen, r: R, k: &Knob) -> i32 {
    let t = p.t; let (a, by) = (Act::Hand(k.kind), Act::Auto(k.kind)); let name = k.kind.name(); let h = p.p(24.0); let told = p.c.told.take(); p.c.text(BODY, R::new(r.x, r.y, r.w, h), t.ink, name);
    // By itself, or back to what the maker thinks is right.
    let word = if k.can_auto { tr("Auto") } else { tr("Reset") }; let mut right = r.right();
    if k.can_auto || k.now != k.first { let w = p.c.width(SMALL, word) + p.p(16.0); let b = R::new(r.right() - w, r.y + p.p(1.0), w, p.p(22.0)); let hot = p.hot(&by); let (bg, ink) = if k.auto { (t.gold, t.bg) } else { (if hot { blend(t.ink, t.raise, 26) } else { t.raise }, t.ink) }; p.c.boxed(b, 11.0, bg, if k.auto { t.gold } else { t.line }, 1.0); p.c.text_c(SMALL, b, ink, word); p.ring(b, &by); let i = p.add(b, by, if k.can_auto { Role::Switch } else { Role::Button }, if k.can_auto { fill!("{name} by itself", name = name) } else { fill!("Reset {name}", name = if lang() == Lang::En { name.to_lowercase() } else { name.into() }) }); if k.can_auto { i.on = Some(k.auto); } right = b.x - p.p(10.0); }
    let value = k.text(); if !k.auto { p.c.text_r(BODY, R::new(r.x, r.y, right - r.x, h), t.mut_, &value); } p.c.told = told;
    let d = p.p(6.0); let b = R::new(r.x - d, r.y + h, r.w + 2 * d, r.h - h - p.p(2.0)); let g = p.p(8.0); let (x0, wide) = (r.x + g, r.w - 2 * g); let x = x0 + (wide as f32 * k.part()) as i32; let y = b.y + b.h / 2; let th = p.p(4.0);
    p.c.round(R::new(r.x, y - th / 2, r.w, th), 2.0, t.line); if !k.auto { p.c.round(R::new(r.x, y - th / 2, x - r.x, th), 2.0, t.gold); } let g = if p.hot(&a) { p.p(9.0) } else { g }; p.c.round(R::new(x - g, y - g, 2 * g, 2 * g), 9.0, if k.auto { t.mut_ } else { t.ink }); p.ring(b, &a);
    p.add(b, a, Role::Slider, name).value = Some((if k.auto { tr("by itself").into() } else { value }, k.part())); r.bottom()
}
/// A row with a list behind it.
fn setting(p: &mut Pen, r: R, name: &str, value: &str, m: Menu, dead: bool) -> i32 {
    let (t, a) = (p.t, Act::Menu(m)); let hot = !dead && (p.hot(&a) || p.v.menu == Some(m)); let d = p.p(6.0); let k = R::new(r.x - d, r.y + p.p(4.0), r.w + d, r.h - p.p(8.0)); if hot { p.c.round(k, 8.0, t.raise); }
    let told = p.c.told.take(); let w = p.c.text(BODY, R::new(r.x, r.y, r.w, r.h), if dead { t.mut_ } else { t.ink }, name); let s = p.p(14.0); p.c.icon(path::DOWN, r.right() - s - p.p(4.0), r.y + (r.h - s) / 2, s, t.mut_); let room = r.w - w - s - p.p(22.0); let vw = p.c.width(BODY, value).min(room); fit_(p, BODY, R::new(r.right() - s - p.p(10.0) - vw, r.y, vw + 1, r.h), t.mut_, value); p.c.told = told; p.ring(k, &a); p.add(k, a, Role::Button, format!("{name}, {value}")).dead = dead; r.bottom()
}
fn switch(p: &mut Pen, r: R, name: &str, on: bool, a: Act, dead: bool) -> i32 {
    let t = p.t; let told = p.c.told.take(); p.c.text(BODY, R::new(r.x, r.y, r.w - p.p(50.0), r.h), if dead { t.mut_ } else { t.ink }, name); p.c.told = told; let d = p.p(6.0); let k = R::new(r.x - d, r.y + p.p(4.0), r.w + d, r.h - p.p(8.0)); let s = R::new(r.right() - p.p(44.0), r.y + (r.h - p.p(24.0)) / 2, p.p(40.0), p.p(24.0)); knob(p, s, on); p.ring(k, &a); let i = p.add(k, a, Role::Switch, name); i.on = Some(on); i.dead = dead; r.bottom()
}
fn knob(p: &mut Pen, k: R, on: bool) { let t = p.t; p.c.boxed(k, 12.0, if on { t.acc } else { t.raise }, if on { t.acc } else { t.mut_ }, 1.0); let g = p.p(16.0); p.c.round(R::new(if on { k.right() - g - p.p(4.0) } else { k.x + p.p(4.0) }, k.y + p.p(4.0), g, g), 8.0, if on { t.on } else { t.mut_ }); }

enum Line<'a> { Gate(&'a Past), Use(&'a Use) }
/// The newest first, also within one second.
fn lines(v: &View) -> Vec<(u64, Line<'_>)> {
    let mut all: Vec<(u64, Line)> = v.past.iter().map(|e| (e.at, Line::Gate(e))).chain(v.uses.iter().map(|u| (u.from, Line::Use(u)))).rev().collect(); all.sort_by_key(|l| std::cmp::Reverse(l.0)); all.truncate(300); all
}
fn past(p: &mut Pen, r: R) -> i32 {
    let (v, t) = (p.v, p.t); let mut y = head(p, r, tr("History"), tr("When the gate was open, and who used it."));
    let all = lines(v);
    if all.is_empty() { p.c.text(BODY, R::new(r.x, y, r.w, p.p(40.0)), t.mut_, tr("Nothing yet.")); return y + p.p(40.0); }
    let mut i = 0;
    while i < all.len() {
        let d = day(v, all[i].0); let n = all[i..].iter().take_while(|l| day(v, l.0) == d).count(); let b = card(p, r, y, n as i32); p.c.text(STRONG, R::new(b.x + p.p(22.0), b.y + p.p(12.0), p.p(300.0), p.p(30.0)), t.ink, &d);
        for (k, (at, l)) in all[i..i + n].iter().enumerate() {
            let yy = b.y + p.p(54.0) + k as i32 * p.p(58.0); if yy > p.c.h || yy + p.p(58.0) < 0 { continue; }
            let q = row(p, b, yy, k); p.c.text(BODY, R::new(q.x, q.y, p.p(54.0), q.h), t.mut_, &clock(v, *at)); let x = q.x + p.p(60.0);
            match l {
                Line::Use(u) => {
                    let known = v.set.knows(&u.path); p.badge(x, q.y + p.p(16.0), &u.name, known); let x = x + p.p(40.0); let mut end = q.right(); let s = match u.to { None => tr("now").into(), Some(e) => long(e - u.from) };
                    if q.w > p.p(700.0) { let w = p.p(110.0).max(p.c.width(BODY, &s) + p.p(8.0)); end -= w; p.c.text_r(BODY, R::new(end, q.y, w, q.h), t.mut_, &s); let w = both_wide(p); end -= w; p.c.text(BODY, R::new(end, q.y, w, q.h), t.mut_, both(u.camera, u.microphone)); }
                    fit_(p, BODY, R::new(x, q.y + p.p(8.0), end - x - p.p(10.0), p.p(22.0)), if known { t.ink } else { t.acc }, &u.name); let s = shorter(p, &u.path, end - x - p.p(10.0)); p.c.text(SMALL, R::new(x, q.y + p.p(30.0), end - x - p.p(10.0), p.p(20.0)), t.mut_, &s);
                }
                Line::Gate(e) => {
                    let k = e.kind as usize; let (s, bad) = match e.what { What::Opened(m) => (if k == 0 { fill!("Camera opened for {t}", t = minutes(m)) } else { fill!("Microphone opened for {t}", t = minutes(m)) }, false), What::Closed => ([tr("Camera closed before the time was over"), tr("Microphone closed before the time was over")][k].into(), false), What::Over => ([tr("Camera closed, the time was over"), tr("Microphone closed, the time was over")][k].into(), false), What::Began => ([tr("Camera closed, because the PC or the gate started anew"), tr("Microphone closed, because the PC or the gate started anew")][k].into(), false), What::Meddled => ([tr("Camera was switched on by something else, and off again"), tr("Microphone was switched on by something else, and off again")][k].into(), true), What::Stuck => ([tr("Camera didn't go off"), tr("Microphone didn't go off")][k].into(), true) };
                    let g = p.p(22.0); p.c.icon(if e.kind == Kind::Camera { CAMERA } else { MIC }, x + p.p(2.0), q.y + (q.h - g) / 2, g, if bad { t.acc } else { t.mut_ }); let x = x + p.p(40.0); p.c.text_or_two(BODY, R::new(x, q.y, q.right() - x, q.h), q.h, if bad { t.acc } else { t.ink }, 21.0, &s);
                }
            }
        }
        y = b.bottom() + p.p(16.0); i += n;
    }
    y
}

fn settings(p: &mut Pen, r: R) -> i32 {
    let (v, t) = (p.v, p.t); let mut y = head(p, r, tr("Settings"), tr("Kept on this PC only.")); let gap = p.p(16.0); let d = p.p(22.0);
    let b = R::new(r.x, y, r.w, p.p(74.0)); p.c.boxed(b, 14.0, t.card, t.line, 1.0); p.c.text(STRONG, R::new(b.x + d, b.y, p.p(200.0), b.h), t.ink, tr("Look")); let mut x = b.right() - d;
    for (l, n) in [(Look::Windows, tr("As Windows")), (Look::Light, tr("Light||look of the window")), (Look::Dark, tr("Dark"))] {
        let (a, on) = (Act::Look(l), v.set.look == l); let w = p.c.width(BODY, n) + p.p(28.0); let k = R::new(x - w, b.y + p.p(19.0), w, p.p(36.0)); let hot = p.hot(&a); p.c.boxed(k, 8.0, if on || hot { t.raise } else { t.card }, if on { t.gold } else { t.line }, if on { 2.0 } else { 1.0 });
        let told = p.c.told.take(); p.c.text_c(BODY, k, if on { t.ink } else { t.mut_ }, n); p.c.told = told; p.ring(k, &a); p.add(k, a, Role::Choice, n).chosen = Some(on); x = k.x - p.p(8.0);
    }
    y = b.bottom() + gap;
    let b = R::new(r.x, y, r.w, p.p(74.0)); p.c.boxed(b, 14.0, t.card, t.line, 1.0); p.c.text(STRONG, R::new(b.x + d, b.y, p.p(200.0), b.h), t.ink, tr("Language")); let now = v.set.lang.map_or(tr("As Windows"), |l| l.name());
    let a = Act::Menu(Menu::Lang); let w = p.p(190.0); let k = R::new(b.right() - d - w, b.y + p.p(19.0), w, p.p(36.0)); let hot = p.hot(&a) || v.menu == Some(Menu::Lang); p.c.boxed(k, 8.0, if hot { t.raise } else { t.card }, t.line, 1.0); let told = p.c.told.take(); p.c.text(BODY, R::new(k.x + p.p(12.0), k.y, w - p.p(36.0), k.h), t.ink, now); p.c.told = told; let s = p.p(14.0); p.c.icon(path::DOWN, k.right() - p.p(24.0), k.y + (k.h - s) / 2, s, t.mut_); p.ring(k, &a); p.add(k, a, Role::Button, format!("{}, {now}", tr("Language")));
    y = b.bottom() + gap;
    let new = v.pics.stage == Stage::New; let (name, s) = (tr("Lock new pictures and videos"), if new { tr("First choose a password on the Pictures page.") } else { tr("Nothing readable reaches the drive, and taking one never asks for the password.") }); let w = r.w - 2 * d - p.p(70.0); let sh = p.c.words_h(SMALL, w, 19.0, s); let b = R::new(r.x, y, r.w, p.p(46.0) + sh + p.p(14.0)); p.c.boxed(b, 14.0, t.card, t.line, 1.0);
    p.c.text(STRONG, R::new(b.x + d, b.y + p.p(14.0), w, p.p(28.0)), if new { t.mut_ } else { t.ink }, name); p.c.words(SMALL, R::new(b.x + d, b.y + p.p(44.0), w, sh), t.mut_, 19.0, s);
    let k = R::new(b.right() - d - p.p(44.0), b.y + (b.h - p.p(24.0)) / 2, p.p(44.0), p.p(24.0)); knob(p, k, v.locks()); p.ring(k, &Act::Locked); let i = p.add(b, Act::Locked, Role::Switch, name); i.on = Some(v.locks()); i.dead = new;
    y = b.bottom() + gap;
    // A switch.
    let s = tr("Ends the whole opening, not only for that program. A program you never used before counts as unknown, so your first call with it ends too. It works as long as Sekisho runs, also from the corner of the screen."); let w = r.w - 2 * d - p.p(70.0); let sh = p.c.words_h(SMALL, w, 19.0, s); let b = R::new(r.x, y, r.w, p.p(46.0) + sh + p.p(14.0)); p.c.boxed(b, 14.0, t.card, t.line, 1.0);
    p.c.text_or_two(STRONG, R::new(b.x + d, b.y + p.p(14.0), w, p.p(28.0)), p.p(28.0), t.ink, 21.0, tr("Close at once when a program joins that I don't know")); p.c.words(SMALL, R::new(b.x + d, b.y + p.p(44.0), w, sh), t.mut_, 19.0, s);
    let k = R::new(b.right() - d - p.p(44.0), b.y + (b.h - p.p(24.0)) / 2, p.p(44.0), p.p(24.0)); let on = v.set.strict; knob(p, k, on); p.ring(k, &Act::Strict); p.add(b, Act::Strict, Role::Switch, tr("Close at once when a program joins that I don't know")).on = Some(on);
    y = b.bottom() + gap;
    let b = card(p, r, y, v.set.known.len().max(1) as i32); p.c.text(STRONG, R::new(b.x + d, b.y + p.p(12.0), b.w - 2 * d, p.p(30.0)), t.ink, tr("Programs I know")); let mut yy = b.y + p.p(54.0);
    if v.set.known.is_empty() { p.c.words(BODY, R::new(b.x + d, yy + p.p(8.0), b.w - 2 * d, 0), t.mut_, 21.0, tr("None yet. When a program uses the camera or the microphone, you can say that you know it.")); }
    for (i, k) in v.set.known.iter().enumerate() {
        let q = row(p, b, yy, i); let file = k.rsplit('\\').next().unwrap_or(k); let name = v.uses.iter().rev().find(|u| u.path == *k).map_or(file, |u| &u.name); p.badge(q.x, q.y + p.p(16.0), name, true); let end = p.button(q.right(), q.y + p.p(12.0), tr("Forget"), name, false, false, Act::Forget(k.clone())) - p.p(14.0);
        let x = q.x + p.p(40.0); fit_(p, BODY, R::new(x, q.y + p.p(8.0), end - x, p.p(22.0)), t.ink, name); let s = shorter(p, k, end - x); p.c.text(SMALL, R::new(x, q.y + p.p(30.0), end - x, p.p(20.0)), t.mut_, &s); yy += q.h;
    }
    y = b.bottom() + gap;
    let s = tr("When the gate was open stays: only an administrator can change that."); let dead = !v.uses.iter().any(|u| u.to.is_some()); let bw = p.c.width(BODY, tr("Clear")) + p.p(30.0); let w = r.w - 2 * d - bw - p.p(14.0); let sh = p.c.words_h(SMALL, w, 19.0, s);
    let b = R::new(r.x, y, r.w, p.p(40.0) + sh + p.p(15.0)); p.c.boxed(b, 14.0, t.card, t.line, 1.0); p.button(b.right() - d, b.y + (b.h - p.p(35.0)) / 2, tr("Clear"), tr("who used it"), false, dead, Act::ForgetUses);
    p.c.text(STRONG, R::new(b.x + d, b.y + p.p(14.0), w, p.p(24.0)), t.ink, tr("The list of who used it")); p.c.words(SMALL, R::new(b.x + d, b.y + p.p(40.0), w, sh), t.mut_, 19.0, s);
    y = trouble::door(p, r, b.bottom() + gap) + gap;
    let s = tr("Sekisho is free software under the GNU General Public License, version 3. The parts of others keep their own."); let bw = p.c.width(BODY, tr("Show")) + p.p(30.0); let w = r.w - 2 * d - bw - p.p(14.0); let sh = p.c.words_h(SMALL, w, 19.0, s); let b = R::new(r.x, y, r.w, p.p(40.0) + sh + p.p(15.0)); p.c.boxed(b, 14.0, t.card, t.line, 1.0); p.button(b.right() - d, b.y + (b.h - p.p(35.0)) / 2, tr("Show"), tr("Licences"), false, false, Act::Licences);
    p.c.text(STRONG, R::new(b.x + d, b.y + p.p(14.0), w, p.p(24.0)), t.ink, tr("Licences")); p.c.words(SMALL, R::new(b.x + d, b.y + p.p(40.0), w, sh), t.mut_, 19.0, s); b.bottom()
}

/// The window in words, for screen readers.
pub fn tree(c: &mut Canvas, v: &View, items: &[Item]) -> Tree {
    let all = c.full(); let mut t = Tree::new("Sekisho", all); let told = c.told.take().unwrap_or_default();
    let tabs = t.add(0, Node::new(access::id("tabs"), Role::Tabs, tr("Pages"), R::new(0, c.px(60.0), c.px(172.0), all.h - c.px(60.0)))); let hold = if v.menu.is_some() { Some(t.add(0, Node::new(access::id("times"), Role::Group, match v.menu { Some(Menu::Pics) => tr("What to do"), Some(Menu::Lang) => tr("Language"), _ => tr("How long") }, all))) } else { None };
    enum One<'a> { Item(&'a Item), Text(R, String) }
    let mut v_: Vec<(R, One)> = items.iter().filter(|i| i.act != Act::Away).map(|i| (i.r, One::Item(i))).chain(told.into_iter().filter(|_| v.menu.is_none()).filter(|(r, s)| !items.iter().any(|i| i.name == *s && i.r.has(r.x, r.y))).map(|(r, s)| (r, One::Text(r, s)))).collect();
    // As one reads: down, and from left to right in a row.
    let step = c.px(24.0).max(1); v_.sort_by_key(|(r, _)| (r.y / step, r.x));
    for (_, o) in v_ { match o {
        One::Text(r, s) => { let head = [tr("Gate"), tr("History"), tr("Settings"), tr("Let in"), tr("Open for longer"), tr("Who uses it"), tr("Programs I know"), tr("Look"), tr("By hand"), tr("Pictures"), tr("Lock your pictures"), tr("Another password"), tr("Your recovery key"), tr("Language"), tr("Problems"), tr("The whole report")].contains(&s.as_str()); t.text(0, if head { Role::Heading } else { Role::Text }, s, r); }
        One::Item(i) => { let mut n = Node::new(access::id(&i.act), i.role, i.name.clone(), i.r); n.press = true; n.dead = i.dead; n.chosen = i.chosen; n.on = i.on; if let Some((s, p)) = &i.value { n.value = Some(s.clone()); n.part = Some((*p * 100.0) as f64); } if let Act::Field(f) = i.act { n.secret = !matches!(f, Field::Back | Field::Name); n.value = Some(if n.secret { "•".repeat(v.pics.typed[f as usize].chars().count()) } else { v.pics.typed[f as usize].to_string() }); } if i.role == Role::Choice { n.of = Some(7); } let at = t.add(if i.role == Role::Tab { tabs } else { hold.unwrap_or(0) }, n); if v.focus.as_ref() == Some(&i.act) { t.focus = at; } }
    } }
    t.news = if v.page == Page::Pics && !v.pics.note.is_empty() { v.pics.note.clone() } else if v.say.is_empty() { state(v).1.split([',', '，', '、']).next().unwrap_or("").to_string() } else { v.say.clone() }; t
}

#[cfg(test)]
pub mod tests {
    use super::*;
    fn utc(at: u64) -> [u32; 5] { [2027, 1, (at / 86_400 % 28 + 1) as u32, (at / 3600 % 24) as u32, (at / 60 % 60) as u32] }
    const NOW: u64 = 10 * 86_400 + 14 * 3600 + 28 * 60;
    pub fn made_up(open: bool) -> View {
        let u = |name: &str, path: &str, camera, microphone, from, to| Use { path: path.into(), name: name.into(), camera, microphone, from, to }; let e = |at, kind, what| Past { at, kind, what }; let mut v = View::new(utc); v.early = false; v.now = NOW; v.keys = false; v.page = Page::Gate;
        v.set.known = vec![r"C:\Program Files\Video call\call.exe".into(), r"C:\Program Files\Recorder\recorder.exe".into()];
        v.uses = vec![u("Recorder", r"C:\Program Files\Recorder\recorder.exe", false, true, NOW - 90_000, Some(NOW - 89_000)), u("Helper", r"C:\Made up\A folder with quite a long name\And another one inside of it\helper.exe", true, false, NOW - 300, Some(NOW - 299)), u("Video call", r"C:\Program Files\Video call\call.exe", true, true, NOW - 1000, if open { None } else { Some(NOW - 200) })];
        v.past = vec![e(NOW - 90_060, Kind::Microphone, What::Opened(60)), e(NOW - 86_460, Kind::Microphone, What::Over), e(NOW - 86_000, Kind::Camera, What::Meddled), e(NOW - 80_000, Kind::Camera, What::Began), e(NOW - 1080, Kind::Camera, What::Opened(60)), e(NOW - 1080, Kind::Microphone, What::Opened(60))]; if !open { v.past.push(e(NOW - 190, Kind::Camera, What::Closed)); v.past.push(e(NOW - 190, Kind::Microphone, What::Stuck)); }
        v.lock = Some([Stand { open, left: if open { 2520 } else { 0 }, held: !open as u32, on: open as u32 }; 2]); v
    }
    fn knobs() -> Vec<Knob> { let k = |kind, min, max, step, first, now, auto, can_auto| Knob { kind, min, max, step, first, now, auto, can_auto, ours: kind == Hand::Zoom }; vec![k(Hand::Light, 0, 255, 1, 128, 160, false, false), k(Hand::Shutter, -11, -2, 1, -5, -6, false, true), k(Hand::Focus, 0, 250, 5, 30, 30, true, true), k(Hand::White, 2800, 6500, 10, 4600, 4600, true, true), k(Hand::Zoom, 100, 400, 5, 100, 150, false, false)] }
    fn live(v: &mut View, video: bool) {
        v.page = Page::Cam; v.lock = Some([Stand { open: true, left: 840, held: 0, on: 1 }; 2]); v.uses.truncate(2); v.set.grid = true; v.set.mirror = false; let s = Size { w: 1920, h: 1080, fps: 30 };
        v.live = Live { on: true, armed: true, mode: if video { Mode::Video } else { Mode::Photo }, told: Told { frame: Some(std::sync::Arc::new(crate::cam::Frame { w: 1280, h: 720, b: crate::made::scene(1280, 720), hd: true, full: false })), names: vec!["Webcam".into(), "A second camera with quite a long name".into()], name: "Webcam".into(), sizes: vec![s, Size { w: 1280, h: 720, fps: 30 }], size: s, saved: Some((1, r"C:\Made up\2026-12-31 21.48.03.jpg".into())), knobs: knobs(), ..Told::default() }, ..Live::default() };
    }
    fn shelf(v: &mut View, n: usize) {
        use crate::{seal::Front, shelf::Shot};
        v.page = Page::Pics; v.pics.stage = Stage::Open; v.pics.list = (0..n).map(|i| Shot { path: format!("{i}").into(), front: Front { name: format!("2027-01-11 {:02}.05.07.jpg", 23 - i % 24), at: NOW - i as u64 * 9000, video: i % 4 == 1 && i != 5, w: 1280, h: 720, long: 83_000, group: if (5..9).contains(&i) { "A burst".into() } else { String::new() }, thumb: vec![] } }).collect();
    }
    fn folders(v: &mut View) { let p = &mut v.pics; p.known = true; let a = p.dirs.add(0, "Trips").unwrap(); p.dirs.add(0, "A folder with a name that is much too long for its tile").unwrap(); p.dirs.add(0, "夏祭り").unwrap(); let d = p.dirs.add(a, "By the sea").unwrap(); let f: Vec<_> = p.list[3..12].iter().map(|s| s.file()).collect(); p.dirs.put(f, &Default::default(), d).unwrap(); p.arrange(vec![]); }
    /// Says how long things take with very many pictures: `cargo test --release smooth -- --ignored --nocapture`
    #[test] #[ignore] fn smooth() {
        use std::{rc::Rc, time::Instant}; fn t(name: &str, n: u32, mut f: impl FnMut()) { let t = Instant::now(); for _ in 0..n { f(); } eprintln!("{name:<44} {:>9.2} ms", t.elapsed().as_secs_f64() * 1000.0 / n as f64); }
        let mut v = made_up(true); shelf(&mut v, 5000); v.pics.known = true; let mut c = Canvas::new(1.5); c.resize(2560, 1440); let b = crate::made::scene(1280, 720); let bgr: Vec<u8> = crate::cam::Frame { w: 1280, h: 720, b, hd: true, full: false }.bgr(); let jpg = crate::cam::encode(1280, 720, &bgr, false, 0.9).unwrap();
        t("first drawing, nothing ready", 1, || { draw(&mut c, &v); }); let d = draw(&mut c, &v); t("one small picture out of a jpeg", 20, || { crate::shelf::decode(&jpg, 400, 225).unwrap(); }); t("30 of them", 5, || { crate::shelf::side_by_side(vec![0; 30], |_| crate::shelf::decode(&jpg, 400, 225).unwrap()); }); t("6 of them, a new row", 10, || { crate::shelf::side_by_side(vec![0; 6], |_| crate::shelf::decode(&jpg, 400, 225).unwrap()); }); for (w, h) in [(1920, 1080), (3840, 2160)] { let b = crate::cam::encode(w, h, &vec![90; (w * h * 3) as usize], false, 0.94).unwrap(); t(&format!("a large one, {w} x {h}"), 3, || { crate::shelf::decode(&b, 1600, 900).unwrap(); }); }
        let (w, h) = (d.need[0].1, d.need[0].2.unwrap()); let pic = Rc::new(crate::shelf::Pic { w, h, px: vec![0xff336699; (w * h) as usize] }); eprintln!("{} small ones on the page, {w} x {h}", d.need.len()); for i in 0..5000 { v.pics.small.insert(i, (w, pic.clone())); }
        t("drawn again", 30, || { draw(&mut c, &v); }); t("scrolled", 30, || { v.scroll += 90; draw(&mut c, &v); }); t("far down", 10, || { v.scroll += 9000; draw(&mut c, &v); }); let d = draw(&mut c, &v); t("for a screen reader", 5, || { tree(&mut c, &v, &d.items); });
        v.pics.every(); t("all chosen, scrolled", 30, || { v.scroll -= 90; draw(&mut c, &v); }); t("all chosen, one more in the frame", 20, || { let b = v.pics.picked.clone(); v.pics.picked = b; v.pics.take(&[Act::See(900), Act::See(901)], true); }); t("choosing with Shift over all", 5, || { v.pics.from = Some(Act::See(0)); v.pics.pick(Act::See(4999), true); }); v.pics.leave(); v.scroll = 0;
        t("into its folders", 5, || v.pics.arrange(vec![])); let mut v = made_up(true); live(&mut v, false); t("camera page", 20, || { draw(&mut c, &v); });
    }
    /// What the window does after drawing: makes ready what is missing, and draws again.
    fn whole(c: &mut Canvas, v: &mut View) -> Drawn { let d = draw(c, v); if d.need.is_empty() { return d; } use std::rc::Rc; let f = crate::cam::Frame { w: 1280, h: 720, b: crate::made::scene(1280, 720), hd: true, full: false }; let pic = |w: i32, h: i32| Rc::new(crate::shelf::Pic { w, h, px: f.shown(w as usize, h as usize, false) });
        if let [(i, w, None), (_, h, None)] = d.need[..] { v.pics.big = Some((i, w, h, pic(w, h))); } else { for (i, w, h) in &d.need { let h = h.unwrap(); let w2 = (h * 16 / 9).min(*w); v.pics.small.insert(*i, (*w, pic(w2, h))); } } c.told = c.told.is_some().then(Vec::new); draw(c, v) }
    /// The pictures of README.md, all made up: `SEKISHO_PICTURES=folder cargo test for_the_page -- --ignored`
    #[test] #[ignore] fn for_the_page() {
        use crate::{cam::Frame, made::{scene, table}, shelf::Pic}; use std::{rc::Rc, sync::Arc}; let out = std::path::PathBuf::from(std::env::var_os("SEKISHO_PICTURES").unwrap()); let small = |v: &mut View, c: &mut Canvas| { let d = draw(c, v); for (n, (i, w, h)) in d.need.iter().enumerate() {
            // The same hills at other hours, and now and then a letter or a code.
            let mut f = if n % 7 == 3 { table(1280, 720, n % 2 == 0) } else { Frame { w: 1280, h: 720, b: scene(1280, 720), hd: true, full: false } }; if n % 7 != 3 { let (day, u) = ([0, -46, 24, -18, 38, -30][n % 6], [0, 22, -14, 10, -22, 30][n % 6]); for (k, y) in f.b.iter_mut().enumerate() { let d = if k < 1280 * 720 { day } else if k % 2 == 0 { u } else { -u / 2 }; *y = (*y as i32 + d).clamp(16, 235) as u8; } }
            let h = h.unwrap(); let w2 = (h * 16 / 9).min(*w); v.pics.small.insert(*i, (*w, Rc::new(Pic { w: w2, h, px: f.shown(w2 as usize, h as usize, false) }))); } };
        let calm = |v: &mut View| { v.lock = Some([Stand { open: true, left: 840, held: 0, on: 1 }, Stand { open: false, left: 0, held: 1, on: 0 }]); v.uses.clear(); v.live.told.saved = None; };
        for (name, n) in [("camera", 0), ("code", 1), ("gate", 2), ("pictures", 3)] {
            let mut v = made_up(n != 3); match n { 0 | 1 => { live(&mut v, false); calm(&mut v); v.set.grid = false; v.live.told.names.truncate(1); let f = table(1280, 720, n == 1); if n == 0 { v.live.mode = Mode::Sheet; v.live.frame = crate::paper::find(&f); } else { v.live.mode = Mode::Code; let (s, q) = crate::code::read(&f.b, 1280, 720).unwrap(); (v.live.code, v.live.frame) = (s, Some(q)); } v.live.told.frame = Some(Arc::new(f)); } 2 => v.page = Page::Gate, _ => { shelf(&mut v, 23); let p = &mut v.pics; p.known = true; for (k, n) in ["Trips", "Letters", "夏祭り"].into_iter().enumerate() { let d = p.dirs.add(0, n).unwrap(); let f: Vec<_> = p.list[12 + k * 3..14 + k * 3].iter().map(|s| s.file()).collect(); p.dirs.put(f, &Default::default(), d).unwrap(); } p.arrange(vec![]); } }
            v.dark = true; let mut c = Canvas::new(1.5); c.resize(1920, 1200); small(&mut v, &mut c); whole(&mut c, &mut v); c.png(&out.join(format!("{name}.png")));
        }
    }
    /// The colours on the page are the camera's own, whatever lies under them, and what is drawn alone is the same as with all the rest.
    #[test] fn the_picture_is_the_cameras() { for dark in [true, false] {
        let mut v = made_up(true); live(&mut v, false); v.dark = dark; let mut c = Canvas::new(1.0); c.resize(1280, 800); let q = draw(&mut c, &v).pic.unwrap(); assert!(q.w > 700 && q.w * 9 / 16 - q.h < 3, "{q:?}"); let all = c.grab(c.full()).1; let want = v.live.told.frame.as_ref().unwrap().shown(q.w as usize, q.h as usize, false);
        for (x, y) in [(q.w / 2, q.h / 2), (100, 40), (q.w - 60, q.h - 30)] { assert_eq!(all[((q.y + y) * 1280 + q.x + x) as usize] & 0xffffff, want[(y * q.w + x) as usize] & 0xffffff); } picture(&mut c, &v, q); assert!(c.grab(c.full()).1 == all, "drawn alone it looks different");
    } }
    /// The top and the side say the same about the microphone, also where there is none.
    #[test] fn one_word_about_the_microphone() {
        let mut v = made_up(true); live(&mut v, true); let say = |v: &View| { let mut c = Canvas::new(1.0); c.resize(1280, 800); c.told = Some(vec![]); let d = draw(&mut c, v); (state(v).1.contains("microphone is open"), c.told.unwrap().iter().any(|t| t.1.contains("no sound")), d.items.iter().any(|i| i.act == Act::Open(1))) };
        for (open, held, on, want) in [(true, 0, 1, (true, false, false)), (false, 1, 0, (false, true, true)), (true, 0, 0, (false, true, false)), (false, 0, 0, (false, true, false))] { v.lock.as_mut().unwrap()[1] = Stand { open, left: 9, held, on }; assert_eq!(say(&v), want, "{open} {held} {on}"); }
    }
    /// The mouse on a slider lands where the knob is drawn.
    #[test] fn slides() { let mut v = made_up(true); live(&mut v, false); for k in [1.0, 1.5] { let mut c = Canvas::new(k); c.resize((1280.0 * k) as i32, (800.0 * k) as i32); let d = draw(&mut c, &v); for o in &v.live.told.knobs { let i = d.items.iter().find(|i| i.act == Act::Hand(o.kind)).unwrap(); let (r, g) = (i.r, c.px(14.0)); for want in [0.0, 0.25, 1.0] { let x = r.x + g + ((r.w - 2 * g) as f32 * want) as i32; assert!((part(&c, r, x) - want).abs() < 0.01); } assert_eq!(i.value.as_ref().unwrap().1, o.part()); } } }
    fn states() -> Vec<(&'static str, View)> {
        let mut states: Vec<(&'static str, View)> = vec![("closed", made_up(false)), ("headset", { let mut v = made_up(false); v.part = true; v }), ("open", made_up(true))];
        for (n, f) in [("history", (|v| v.page = Page::Past) as fn(&mut View)), ("settings", |v| { v.page = Page::Set; v.set.strict = true; }), ("times", |v| v.menu = Some(Menu::Times(0))), ("asking", |v| { v.asking = true; v.say = "Say yes in Windows' question to open it.".into(); }), ("no lock", |v| v.lock = None), ("early", |v| { v.lock = None; v.early = true; }), ("still on", |v| v.lock.as_mut().unwrap()[1] = Stand { open: false, left: 0, held: 1, on: 1 }), ("empty", |v| { v.uses.clear(); v.past.clear(); v.set.known.clear(); v.page = Page::Set; }), ("keys", |v| { v.keys = true; v.focus = Some(Act::Open(0)); }), ("only the camera", |v| { v.lock = Some([Stand { open: true, left: 65, held: 0, on: 1 }, Stand { open: false, left: 0, held: 0, on: 0 }]); v.uses.truncate(1); }), ("camera off", |v| v.page = Page::Cam), ("camera, crashed before", |v| { v.page = Page::Cam; v.say = tr("Sekisho ended without closing the last time. Settings, Problems shows what is known about it.").into(); }), ("camera open", |v| { v.page = Page::Cam; v.lock = Some([Stand { open: true, left: 900, held: 0, on: 1 }; 2]); }), ("camera unprotected", |v| { v.page = Page::Cam; v.lock = None; v.live.mode = Mode::Video; }), ("camera", |v| live(v, false)), ("video", |v| { live(v, true); v.live.long = Some(83); v.live.told.sound = true; }),
            ("sheet", |v| { live(v, false); v.live.mode = Mode::Sheet; v.live.told.frame = Some(std::sync::Arc::new(crate::made::table(1280, 720, false))); v.live.frame = crate::paper::find(v.live.told.frame.as_ref().unwrap()); assert!(v.live.frame.is_some()); }), ("no sheet", |v| { live(v, false); v.live.mode = Mode::Sheet; }),
            ("code", |v| { live(v, false); v.live.mode = Mode::Code; let f = crate::made::table(1280, 720, true); let (s, q) = crate::code::read(&f.b, 1280, 720).unwrap(); v.live.told.frame = Some(std::sync::Arc::new(f)); (v.live.code, v.live.frame) = (s, Some(q)); }), ("no code", |v| { live(v, false); v.live.mode = Mode::Code; }), ("long code", |v| { live(v, false); v.live.mode = Mode::Code; v.live.code = format!("https://example.org/{}", "a-very-long-address/".repeat(60)); }),
            ("video without sound", |v| { live(v, true); v.lock.as_mut().unwrap()[1] = Stand { open: false, left: 0, held: 1, on: 0 }; }), ("video, no microphone", |v| { live(v, true); v.lock.as_mut().unwrap()[1] = Stand { open: true, left: 900, held: 0, on: 0 }; }), ("burst", |v| { live(v, false); v.live.mode = Mode::Burst; v.live.long = Some(0); v.live.told.taken = 7; }), ("time-lapse", |v| { live(v, false); v.live.mode = Mode::Lapse; v.set.every = 5; }), ("time-lapse runs", |v| { live(v, false); v.live.mode = Mode::Lapse; v.live.long = Some(754); v.live.told.taken = 377; }), ("every", |v| { live(v, false); v.live.mode = Mode::Lapse; v.menu = Some(Menu::Every); }), ("countdown", |v| { live(v, false); v.live.count = Some(3); v.live.told.fault = Some("There is no room left on the drive."); }), ("sizes", |v| { live(v, false); v.live.told.sizes = (0..40).map(|i| Size { w: 3840 - i * 80, h: 2160 - i * 46, fps: 30 }).collect(); v.menu = Some(Menu::Size); }), ("pictures, new", |v| { v.page = Page::Pics; v.focus = Some(Act::Field(Field::Again)); v.pics.typed[0] = "made up words".to_string().into(); v.pics.typed[1] = "x".repeat(150).into(); v.pics.note = "The two are not the same.".into(); }), ("pictures, recovery key", |v| { v.page = Page::Pics; v.pics.stage = Stage::Show("MADE-0P7X-TEST-K3Y9-W0RD-QZ42".to_string().into()); v.focus = Some(Act::Field(Field::Back)); v.pics.typed[2] = "MADE-0P7X".to_string().into(); }), ("pictures, locked", |v| { v.page = Page::Pics; v.pics.stage = Stage::Shut; v.pics.count = 23; v.focus = Some(Act::Field(Field::Word)); v.pics.typed[0] = "made up".to_string().into(); }), ("pictures, shown", |v| { v.page = Page::Pics; v.pics.stage = Stage::Shut; v.pics.count = 23; v.focus = Some(Act::Field(Field::Word)); v.pics.typed[0] = "MADE UP, and long enough".to_string().into(); v.pics.bare = true; v.pics.caps = true; v.pics.note = "That opens nothing. Capital and small letters count.".into(); }), ("pictures, key gone", |v| { v.page = Page::Pics; v.pics.stage = Stage::Broken("The key file of the locked pictures is damaged.".into()); }), ("pictures", |v| shelf(v, 23)), ("pictures, selecting", |v| { shelf(v, 23); v.pics.pick(Act::See(1), false); v.pics.pick(Act::See(9), true); v.pics.band = Some([300, 200, 620, 420]); }), ("folders", |v| { shelf(v, 23); folders(v); }), ("folders, selecting", |v| { shelf(v, 23); folders(v); v.pics.pick(Act::Dir(2), false); v.pics.pick(Act::See(2), true); v.pics.carry = Some((400, 400, Some(3))); }), ("folders, choosing", |v| { shelf(v, 23); folders(v); v.pics.pick(Act::See(1), false); }), ("folders, further down", |v| { shelf(v, 60); folders(v); v.pics.pick(Act::See(9), false); v.scroll = 300; }), ("folders, nothing chosen", |v| { shelf(v, 23); folders(v); v.pics.picking = true; }), ("folders, in one", |v| { shelf(v, 23); folders(v); v.pics.here = 4; v.pics.arrange(vec![]); }), ("folders, out of one", |v| { shelf(v, 23); folders(v); v.pics.here = 4; v.pics.arrange(vec![]); v.pics.pick(Act::See(1), false); v.pics.carry = Some((900, 260, Some(0))); }), ("folders, where to", |v| { shelf(v, 23); folders(v); v.pics.pick(Act::Dir(2), false); v.pics.pick(Act::See(2), false); v.pics.to = true; }), ("folders, right click", |v| { shelf(v, 23); folders(v); v.pics.take(&[Act::Dir(1)], true); v.pics.spot = Some((320, 190, Act::Dir(1))); v.menu = Some(Menu::Pics); }), ("folders, right click in the corner", |v| { shelf(v, 23); folders(v); v.pics.here = 4; v.pics.arrange(vec![]); v.pics.pick(Act::See(1), false); v.pics.pick(Act::See(2), false); v.pics.spot = Some((750, 550, Act::See(1))); v.menu = Some(Menu::Pics); }), ("folders, one picture", |v| { shelf(v, 23); folders(v); v.pics.take(&[Act::See(0)], true); v.pics.spot = Some((320, 330, Act::See(0))); v.menu = Some(Menu::Pics); }),
            ("folders, delete one", |v| { shelf(v, 23); folders(v); v.pics.take(&[Act::Dir(1)], true); v.pics.sure = true; v.focus = Some(Act::Cancel); v.keys = true; }), ("folders, delete long one", |v| { shelf(v, 23); folders(v); v.pics.take(&[Act::Dir(2)], true); v.pics.sure = true; }), ("folders, delete some", |v| { shelf(v, 23); folders(v); v.pics.every(); v.pics.sure = true; }), ("folders, new", |v| { shelf(v, 23); v.pics.form = Some(Form::New); v.pics.typed[3] = "Summer, 夏".to_string().into(); v.focus = Some(Act::Field(Field::Name)); v.pics.note = "There is one with this name already.".into(); }), ("pictures, selecting none", |v| { shelf(v, 23); v.pics.picking = true; }), ("pictures, selected gone", |v| { shelf(v, 23); v.pics.picking = true; v.pics.note = "12 are in Windows' Recycle Bin, still locked.".into(); }), ("pictures, none", |v| shelf(v, 0)), ("pictures, one", |v| { shelf(v, 3); v.pics.view = Some(0); }), ("pictures, one video", |v| { shelf(v, 9); v.pics.view = Some(1); v.pics.film = Some((true, 31.0, 83.0, true)); v.pics.note = "An ordinary copy that everybody can read is now in C:\\Users\\made up\\Pictures\\Sekisho.".into(); }), ("pictures, some can't", |v| { shelf(v, 4); v.pics.bad = 2; }), ("settings, locked", |v| { v.page = Page::Set; v.pics.stage = Stage::Shut; }), ("camera, locked", |v| { live(v, false); v.pics.stage = Stage::Shut; }),
            ("camera gone", |v| { v.page = Page::Cam; v.lock = Some([Stand { open: true, left: 900, held: 0, on: 1 }; 2]); v.live.fault = Some("Windows' own privacy settings keep the camera from Sekisho."); }),
            ("problems", |v| troubles(v, 16)), ("problems, one", |v| troubles(v, 1)), ("problems, none", |v| { troubles(v, 0); v.say = tr("The list is empty.").into(); }), ("problems, off", |v| { troubles(v, 0); v.trouble.on = false; }), ("language", |v| { v.page = Page::Set; v.menu = Some(Menu::Lang); }), ("settings, trouble", |v| { troubles(v, 3); v.page = Page::Set; v.scroll = 400; })] { let mut v = made_up(false); f(&mut v); states.push((n, v)); }
        states
    }
    /// Every state in every language, and in one that is 40 % longer: nothing loses its end, nothing lies on something else.
    #[test] fn every_language() {
        let out = std::env::var_os("SEKISHO_PICTURES").map(std::path::PathBuf::from); let wrong: Vec<String> = std::thread::scope(|s| { let all: Vec<_> = Lang::ALL.into_iter().skip(1).chain([Lang::Long]).map(|l| { let out = out.as_ref().map(|o| o.join(l.tag())); s.spawn(move || {
            crate::words::set(l); let mut wrong = vec![]; if let Some(o) = &out { let _ = std::fs::create_dir_all(o); }
            for (name, mut v) in states() { for (w, h, k) in [(1280, 800, 1.0), (760, 560, 1.0), (1600, 1000, 1.5)] {
                let mut c = Canvas::new(k); c.resize(w, h); c.told = Some(vec![]); v.pics.big = None; v.pics.small.clear(); let items = whole(&mut c, &mut v).items; for t in &c.cut { wrong.push(format!("{} {name} {w}x{h}: {t:?}", l.tag())); }
                for (i, a) in items.iter().enumerate() { for b in &items[i + 1..] { if a.act != Act::Away { let o = a.r.and(b.r); if o.w > 0 && o.h > 0 { wrong.push(format!("{} {name} {w}x{h}: {:?} on {:?}", l.tag(), a.act, b.act)); } } } }
                if let (Some(d), true) = (&out, w < 1600) { c.png(&d.join(format!("{name}{}.png", if w == 760 { ", small" } else { "" }))); }
            } } wrong }) }).collect(); all.into_iter().flat_map(|t| t.join().unwrap()).collect() });
        assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
    }
    /// Every state, both looks, four sizes: nothing loses its end, nothing that can be pressed lies on another, and every one has a name.
    fn troubles(v: &mut View, n: usize) {
        use crate::{problem_list::Problem, problems::Shown}; v.page = Page::Trouble; v.trouble.on = true; v.trouble.list = Problem::ALL.iter().cycle().take(n).enumerate().map(|(i, p)| { let (place, what, fix) = p.words(); Shown { when: format!("2027-01-{:02} 16:40", 28 - i), version: "1.0.0".into(), place, what, fix, code: *p as u16, detail: if i % 2 == 0 { "Windows error 5".into() } else { String::new() }, spot: "main.rs 120".into(), times: i as u32 % 3 + 1 } }).collect();
        v.trouble.report = format!("Sekisho 1.0.0, Windows 10.0.26300\n{}", v.trouble.list.iter().map(|e| format!("\n{}  Sekisho {}\n{}: {}\ncode {}, {}\n", e.when, e.version, e.place, e.what, e.code, e.spot)).collect::<String>());
    }
    #[test] fn every_page() {
        let out = std::env::var_os("SEKISHO_PICTURES").map(std::path::PathBuf::from); let mut states = states();
        for (name, v) in &mut states { for dark in [true, false] { for (w, h, k) in [(1280, 800, 1.0), (760, 560, 1.0), (1600, 1000, 1.5), (2560, 1600, 2.0)] {
            v.dark = dark; let mut c = Canvas::new(k); c.resize(w, h); c.told = Some(vec![]); v.pics.big = None; v.pics.small.clear(); let d = whole(&mut c, v); assert!(d.need.is_empty()); let items = d.items; assert!(d.high > 80, "{name}"); assert!(c.cut.is_empty(), "{name} {w}x{h}: {:?}", c.cut);
            for (i, a) in items.iter().enumerate() { assert!(!a.name.is_empty() || a.act == Act::Away, "{:?}", a.act); assert!(!items[i + 1..].iter().any(|b| b.act == a.act), "{name}: {:?} twice", a.act); for b in &items[i + 1..] { if a.act != Act::Away { let o = a.r.and(b.r); assert!(o.w == 0 || o.h == 0, "{name} {w}x{h}: {:?} on {:?}", a.act, b.act); } } }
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
