// SPDX-License-Identifier: GPL-3.0-only

//! The window of Sekisho. It has no rights of its own: it asks the lock, which asks Windows who is asking, and Windows asks
//! the person. It never goes online and keeps two small text files.
#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn)]
#[allow(dead_code)] mod access; #[allow(dead_code)] mod cam; #[allow(dead_code)] mod hand; #[cfg(any(test, feature = "made-up"))] mod made; #[allow(dead_code)] mod gfx; #[allow(dead_code)] mod path; mod page; #[allow(dead_code)] mod seal; mod store; mod stream; mod theme; mod who;
use cam::Cam; use gfx::{Canvas, R}; use page::{Act, Item, Menu, Mode, Page, View}; use sekisho::win::{pipe, record, service, setup, wide}; use std::{cell::RefCell, ptr::{null, null_mut}, sync::{atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst}, Mutex}, time::{Duration, Instant}}; use store::Look;
use windows_sys::Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::{Com::CoInitializeEx, LibraryLoader::GetModuleHandleW, Registry::*, Threading::*, Time::*}, UI::{Controls::{MARGINS, WM_MOUSELEAVE}, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}};

const CLASS: &str = "SekishoWindow";
/// The lock said something new, somebody began or stopped, the icon in the corner, an opening came to its end, a second start.
const WM_LOCK: u32 = WM_APP + 1; const WM_WHO: u32 = WM_APP + 2; const WM_TRAY: u32 = WM_APP + 3; const WM_ASKED: u32 = WM_APP + 4; const WM_SHOW: u32 = WM_APP + 6; /** The camera has something new. */ const WM_FRAME: u32 = WM_APP + 7;
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static SAID: Mutex<Option<String>> = Mutex::new(None); static ASKED: Mutex<String> = Mutex::new(String::new()); static SOON: AtomicBool = AtomicBool::new(false); /** A picture waits already: a slow screen gets fewer, and never a queue of old ones. */ static FRAME: AtomicBool = AtomicBool::new(false);
fn post(m: u32) { unsafe { PostMessageW(WINDOW.load(SeqCst) as HWND, m, 0, 0); } }
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

struct App { c: Canvas, v: View, items: Vec<Item>, h: HWND, tray: bool, icon: HICON, warned: bool, /** Who is there: their number, path and name. */ now: Vec<(u32, String, String)>, inside: bool, /** Answers that didn't come, in a row. */ missed: u32, /** The minute last drawn. */ minute: u64, cam: Option<Cam>, /** It was told to let go. */ ending: bool, /** Where the live picture stands. */ pic: Option<R>, /** When the timer takes the picture, and how long the screen flashes. */ due: Option<Instant>, flash: Option<Instant>, /** The slider the mouse holds. */ drag: Option<(hand::Kind, R)> }
thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }
fn with<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> { APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f))) }

fn unix() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
/// The clock on the wall, summer time of that day included.
fn here(at: u64) -> [u32; 5] { unsafe { let t = (at + 11_644_473_600) * 10_000_000; let f = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }; let (mut a, mut b) = (std::mem::zeroed(), std::mem::zeroed()); FileTimeToSystemTime(&f, &mut a); if SystemTimeToTzSpecificLocalTime(null(), &a, &mut b) == 0 { b = a; } [b.wYear, b.wMonth, b.wDay, b.wHour, b.wMinute].map(|x| x as u32) } }
fn windows_dark() -> bool { let (k, n, mut v, mut l) = (wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), wide("AppsUseLightTheme"), 1u32, 4); unsafe { RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr(), RRF_RT_REG_DWORD, null_mut(), &mut v as *mut u32 as _, &mut l) == ERROR_SUCCESS && v == 0 } }

/// Asks the lock every second, and at once after something was done.
fn keep_asking() { std::thread::spawn(|| loop {
    // Without the service nobody answers, and asking would only wait.
    let s = service::number().and_then(|_| pipe::ask("status")); *lock(&SAID) = s; post(WM_LOCK); let t = Instant::now(); while t.elapsed() < Duration::from_secs(1) && !SOON.swap(false, SeqCst) { std::thread::sleep(Duration::from_millis(50)); }
}); }
fn close(camera: bool, microphone: bool) { std::thread::spawn(move || { pipe::ask(match (camera, microphone) { (true, true) => "close", (true, _) => "close camera", _ => "close microphone" }); SOON.store(true, SeqCst); }); }
/// Starts the lock's own program in Program Files with Windows' question. This program can't say yes for anybody.
fn open(h: HWND, what: String) { let h = h as isize; std::thread::spawn(move || unsafe {
    CoInitializeEx(null(), 2 | 4); let Some(exe) = setup::exe() else { return }; let (v, e, p) = (wide("runas"), wide(&exe.to_string_lossy()), wide(&what));
    let mut i: SHELLEXECUTEINFOW = std::mem::zeroed(); i.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32; i.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI; i.hwnd = h as HWND; i.lpVerb = v.as_ptr(); i.lpFile = e.as_ptr(); i.lpParameters = p.as_ptr(); i.nShow = SW_HIDE;
    *lock(&ASKED) = if ShellExecuteExW(&mut i) == 0 { if GetLastError() == ERROR_CANCELLED { "You said no, so it stays as it was." } else { "Windows couldn't ask you, so it stays as it was." } } else {
        let mut code = 1; WaitForSingleObject(i.hProcess, 30_000); GetExitCodeProcess(i.hProcess, &mut code); CloseHandle(i.hProcess); if code == 0 { "" } else { "The gate refused, so it stays as it was." }
    }.into();
    SOON.store(true, SeqCst); post(WM_ASKED);
}); }

impl App {
    fn paint(&mut self) {
        let mut r = RECT::default(); unsafe { GetClientRect(self.h, &mut r); } if r.right <= 0 || r.bottom <= 0 { return; } self.c.resize(r.right, r.bottom); self.v.now = unix(); self.v.big = unsafe { IsZoomed(self.h) != 0 };
        self.c.told = access::listening().then(Vec::new); let page::Drawn { items, high, pic } = page::draw(&mut self.c, &self.v); self.pic = pic; let most = (high - (r.bottom - self.c.px(60.0))).max(0);
        self.v.most = most; self.items = items; if self.v.scroll > most { self.v.scroll = most; return self.paint(); }
        unsafe { let dc = GetDC(self.h); BitBlt(dc, 0, 0, self.c.w, self.c.h, self.c.dc, 0, 0, SRCCOPY); ReleaseDC(self.h, dc); let (c, v, i) = (&mut self.c, &self.v, &self.items); access::drawn(|| Some(page::tree(c, v, i))); }
    }
    fn again(&self) { unsafe { InvalidateRect(self.h, null(), 0); } }
    fn at(&self, x: i32, y: i32) -> Option<&Item> { self.items.iter().rev().find(|i| !i.dead && i.r.has(x, y)) }
    fn look(&mut self) { self.v.dark = match self.v.set.look { Look::Dark => true, Look::Light => false, Look::Windows => windows_dark() }; let on = self.v.dark as i32; unsafe { DwmSetWindowAttribute(self.h, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, &on as *const i32 as _, 4); } }
    fn keep(&mut self) { store::save("settings.txt", &self.v.set.write()); }
    fn act(&mut self, a: Act) -> Option<u32> {
        if !matches!(a, Act::Min | Act::Max | Act::Quit) { self.v.say.clear(); }
        match a {
            Act::Min => return Some(SC_MINIMIZE), Act::Max => return Some(if self.v.big { SC_RESTORE } else { SC_MAXIMIZE }), Act::Quit => return Some(SC_CLOSE),
            Act::Page(p) => { self.v.page = p; self.v.scroll = 0; if p == Page::Past { self.v.past = record::past(); } if p != Page::Cam { self.due = None; self.v.live.count = None; } self.tend(); }
            Act::Open(i) => if !self.v.asking && self.v.lock.is_some() { let (_, c, m) = page::WAYS[i]; self.v.asking = true; if self.v.page == Page::Cam && c { self.v.live.armed = true; self.v.live.fault = None; } self.v.say = "Say yes in Windows' question to open it.".into(); open(self.h, format!("open {} {}", match (c, m) { (true, true) => "both", (true, _) => "camera", _ => "microphone" }, self.v.set.times[i])); },
            Act::Menu(m) => { self.v.menu = Some(m); self.v.focus = page::chosen(&self.v, m).or(Some(Act::Menu(m))); }
            Act::Time(i, m) => { self.v.set.times[i] = m; self.picked(Menu::Times(i)); }
            Act::Away => if let Some(m) = self.v.menu.take() { self.v.focus = Some(Act::Menu(m)); },
            Act::Camera(n) => { if n != self.v.live.told.name { self.v.set.camera = n; self.v.set.size = Default::default(); self.other(); } self.picked(Menu::Camera); }
            Act::Size(s) => { if s != self.v.live.told.size { self.v.set.size = s; self.other(); } self.picked(Menu::Size); }
            Act::Png(p) => { self.v.set.png = p; self.picked(Menu::Kind); } Act::Timer(t) => { self.v.set.timer = t; self.picked(Menu::Timer); } Act::Burst(n) => { self.v.set.burst = n; self.picked(Menu::Burst); } Act::Every(n) => { self.v.set.every = n; self.picked(Menu::Every); }
            // A slider is moved, not pressed.
            Act::Hand(_) => {} Act::Auto(k) => if let Some(o) = self.knob(k) { self.hand(k, if o.can_auto && !o.auto { None } else if o.can_auto { Some(o.now) } else { Some(o.first) }); },
            Act::Grid => { self.v.set.grid ^= true; self.keep(); } Act::Mirror => { self.v.set.mirror ^= true; self.keep(); } Act::Sound => { self.v.set.sound ^= true; self.keep(); }
            Act::Mode(v) => if self.v.live.told.since.is_none() { self.v.live.mode = v; self.due = None; self.v.live.count = None; },
            Act::Live => { self.v.live.armed = true; self.v.live.fault = None; self.tend(); } Act::Dark => self.dark(),
            Act::Shoot => self.shoot(),
            Act::Folder => if let Some(d) = cam::folder() { let _ = std::fs::create_dir_all(&d); let (v, d) = (wide("open"), wide(&d.to_string_lossy())); unsafe { ShellExecuteW(self.h, v.as_ptr(), d.as_ptr(), null(), null(), SW_SHOWNORMAL); } },
            Act::Close(c, m) => close(c, m),
            Act::Know(p) => { if !self.v.set.knows(&p) { self.v.set.known.push(p); } self.keep(); }
            Act::Forget(p) => { self.v.set.known.retain(|k| *k != p); self.keep(); }
            Act::Look(l) => { self.v.set.look = l; self.look(); self.keep(); }
            Act::Strict => { self.v.set.strict = !self.v.set.strict; self.keep(); }
            Act::ForgetUses => { self.v.uses.retain(|u| u.to.is_none()); store::save("used.txt", ""); }
        }
        self.again(); None
    }
    /// Something was chosen from a list.
    fn picked(&mut self, m: Menu) { self.v.menu = None; self.v.focus = Some(Act::Menu(m)); self.keep(); }

    // ---- the camera ----
    /// Starts it or lets go of it, whichever fits now. It runs only while somebody looks at it here, or while it records.
    fn tend(&mut self) {
        let seen = self.v.page == Page::Cam && unsafe { IsWindowVisible(self.h) != 0 && IsIconic(self.h) == 0 }; let want = self.v.live.armed && self.v.can(0) && (seen || self.v.live.told.since.is_some()); self.v.live.on = want;
        match &self.cam {
            None if want => { let w = cam::Want { name: self.v.set.camera.clone(), size: self.v.set.size, owed: self.v.set.owed.clone() }; FRAME.store(false, SeqCst); self.ending = false; self.v.live.told.fault = None; self.cam = Some(Cam::start(w, || if !FRAME.swap(true, SeqCst) { post(WM_FRAME); })); }
            Some(c) if !want && !self.ending => { c.end(); self.ending = true; self.v.live.told.frame = None; self.due = None; self.v.live.count = None; }
            _ => {}
        }
    }
    /// Another camera or size: this one lets go first, and then it begins again.
    fn other(&mut self) { if let Some(c) = &self.cam { c.end(); self.ending = true; self.v.live.told.frame = None; self.due = None; self.v.live.count = None; } }
    fn dark(&mut self) { self.v.live.armed = false; self.v.live.told.since = None; self.tend(); }
    fn knob(&self, k: hand::Kind) -> Option<hand::Knob> { self.v.live.told.knobs.iter().find(|o| o.kind == k).cloned() }
    /// No value: by itself.
    fn hand(&mut self, k: hand::Kind, v: Option<i32>) { if let (Some(c), false) = (&self.cam, self.ending) { c.set(k, v); self.v.live.told.knobs = c.told().knobs; self.again(); } }
    fn slide(&mut self, x: i32) { if let Some((k, r)) = self.drag { let p = page::part(&self.c, r, x); if let Some(o) = self.knob(k) { let v = o.at(p); if o.auto || v != o.now { self.hand(k, Some(v)); } } } }
    fn shoot(&mut self) {
        let Some(c) = &self.cam else { return }; if self.ending || self.v.live.told.frame.is_none() { return; }
        if self.v.live.told.since.is_some() { c.stop(); } else if self.due.take().is_some() { self.v.live.count = None; }
        else if self.v.set.timer > 0 { self.due = Some(Instant::now() + Duration::from_secs(self.v.set.timer as u64)); self.v.live.count = Some(self.v.set.timer as u32); unsafe { SetTimer(self.h, 1, 100, None); } } else { self.take(); }
    }
    fn take(&mut self) {
        let (Some(c), Some(d)) = (&self.cam, cam::folder()) else { return };
        match self.v.live.mode { Mode::Video => c.record(cam::free(&d, "mp4"), self.v.set.sound && self.v.can(1)), Mode::Burst => c.burst(cam::burst(&d), self.v.set.burst as u32, self.v.set.png), Mode::Lapse => c.lapse(cam::free(&d, "mp4"), Duration::from_secs(self.v.set.every as u64)), Mode::Photo => { let png = self.v.set.png; c.photo(cam::free(&d, if png { "png" } else { "jpg" }), png); self.v.live.flash = true; self.flash = Some(Instant::now()); unsafe { SetTimer(self.h, 1, 100, None); } } }
    }
    fn tick(&mut self) {
        let now = Instant::now(); if self.flash.is_some_and(|f| now - f > Duration::from_millis(120)) { self.flash = None; self.v.live.flash = false; }
        if let Some(d) = self.due { if now >= d { self.due = None; self.v.live.count = None; self.take(); self.again(); } else { self.v.live.count = Some((d - now).as_millis().div_ceil(1000) as u32); } }
        if self.due.is_none() && self.flash.is_none() { unsafe { KillTimer(self.h, 1); } }
    }
    /// The camera said something.
    fn frame(&mut self) {
        FRAME.store(false, SeqCst); let Some(c) = &self.cam else { return }; let mut t = c.told(); let over = t.over; if self.ending { t.frame = None; } t.saved = t.saved.or(self.v.live.told.saved.take());
        let l = &mut self.v.live; let what = |t: &cam::Told| (t.frame.is_some(), t.sizes.len(), t.size, t.since.is_some(), t.fault, t.saved.clone(), t.knobs.clone()); let old = (what(&l.told), l.fault); let first = old.0.5.is_none() && t.saved.is_some(); l.long = t.since.map(|s| s.elapsed().as_secs()); l.told = t;
        // Written down at once: after a crash the next start puts it back. Before the camera has said its name nothing is known.
        if !self.v.live.told.name.is_empty() { let (n, w) = (self.v.live.told.name.clone(), self.v.live.told.owed.clone()); let was = self.v.set.owed.iter().find(|o| o.0 == n).map(|o| &o.1); if was.map_or(!w.is_empty(), |o| *o != w) && (over || self.v.live.told.frame.is_some()) { self.v.set.owed.retain(|o| o.0 != n); if !w.is_empty() { self.v.set.owed.push((n, w)); } self.keep(); } }
        let l = &mut self.v.live; if over { l.long = None; self.cam = None; if !std::mem::take(&mut self.ending) { self.v.live.armed = false; self.due = None; self.v.live.count = None; if self.v.can(0) { self.v.live.fault = self.v.live.told.fault; } } self.tend(); return self.again(); }
        // Recorded while another page was open: it lets go as soon as that is over.
        if old.0.3 && self.v.live.told.since.is_none() { self.tend(); }
        // A picture alone is drawn alone: the rest of the page stays as it is.
        let l = &self.v.live; if first || old != (what(&l.told), l.fault) || self.v.menu.is_some() { return self.again(); } let (Some(q), true) = (self.pic, l.told.frame.is_some() && self.v.page == Page::Cam) else { return };
        let top = self.c.px(60.0); let was = self.c.clip(R::new(0, top, self.c.w, self.c.h - top)); page::picture(&mut self.c, &self.v, q); self.c.unclip(was); let b = q.and(R::new(0, top, self.c.w, self.c.h - top));
        if b.w > 0 && b.h > 0 { unsafe { let dc = GetDC(self.h); BitBlt(dc, b.x, b.y, b.w, b.h, self.c.dc, b.x, b.y, SRCCOPY); ReleaseDC(self.h, dc); } }
    }
    /// The program ends, or Windows does: a recording is finished first.
    fn let_go(&mut self) { if let Some(c) = self.cam.take() { c.end(); let t = Instant::now(); while !c.told().over && t.elapsed() < Duration::from_secs(8) { std::thread::sleep(Duration::from_millis(20)); } } }

    /// The next one for the keyboard.
    fn step(&mut self, back: bool) {
        self.v.keys = true; let all: Vec<&Item> = self.items.iter().filter(|i| !i.dead && i.act != Act::Away).collect(); if all.is_empty() { return; }
        // The page's own things first, the window's three buttons last.
        let mut order: Vec<&Item> = all[all.len().min(3)..].to_vec(); if self.v.menu.is_some() { order = all.clone(); } else { order.extend(&all[..all.len().min(3)]); } let n = order.len();
        let at = self.v.focus.as_ref().and_then(|f| order.iter().position(|i| i.act == *f)); let to = match at { None => if back { n - 1 } else { 0 }, Some(i) => (i + if back { n - 1 } else { 1 }) % n }; self.v.focus = Some(order[to].act.clone()); self.again();
    }
    /// What the lock's answer can change on the page. The same again isn't drawn again.
    fn seen(&self) -> (String, [(bool, u32, u32); 2], usize, Option<sekisho::gate::Past>, String) { (page::state(&self.v).1, self.v.lock.unwrap_or_default().map(|s| (s.open, s.held, s.on)), self.v.past.len(), self.v.past.last().copied(), self.v.say.clone()) }
    fn heard(&mut self) {
        let seen = self.seen(); let was = self.v.open(); let could = self.v.can(0); let before = self.v.lock; let new = lock(&SAID).as_deref().and_then(page::stands);
        // One answer that is late says nothing: it may just be switching. Three in a row do.
        self.missed = if new.is_some() { 0 } else { self.missed + 1 }; if new.is_some() || self.missed >= 3 || service::number().is_none() { self.v.lock = new; self.v.early = false; } let l = self.v.lock.unwrap_or_default();
        // Closed again: nothing starts by itself when somebody opens it the next time.
        let can = self.v.can(0); if could && !can { self.v.live.armed = false; } if !can { self.v.live.fault = None; } self.tend();
        who::LISTEN.store(self.v.lock.is_none() || l[1].open, SeqCst); let open = self.v.open();
        // Only at the moment it goes off: whoever comes later counts again.
        if before.is_none_or(|b| b[0].on > 0) && self.v.lock.is_some_and(|l| l[0].on == 0) && who::cut() { self.who(); }
        let how = |l: Option<[page::Stand; 2]>| l.map(|l| l.map(|s| (s.open, s.held, s.on))); if how(before) != how(self.v.lock) || self.v.page == Page::Past { self.v.past = record::past(); }
        if open && !was { self.warned = false; } if open != self.tray { self.sign(open); }
        if open {
            self.tip(); let left = l.iter().filter(|s| s.open).map(|s| s.left).min().unwrap_or(0); if left > 180 { self.warned = false; }
            if left <= 120 && !self.warned && (self.cam.is_some() || self.v.uses.iter().any(|u| u.to.is_none())) { self.warned = true; self.balloon("The gate closes in 2 minutes", "To go on, open it again in Sekisho. Nothing is cut off until then."); }
        }
        if open { self.strict(); }
        // Only the corner was left of it, and that isn't needed any more.
        if !open && unsafe { IsWindowVisible(self.h) } == 0 { unsafe { PostMessageW(self.h, WM_CLOSE, 1, 0); } }
        if self.seen() != seen || self.minute != unix() / 60 { self.minute = unix() / 60; self.again(); }
    }
    fn who(&mut self) {
        let (cam, mic) = (who::camera(), who::microphone()); let me = std::process::id(); let mut all: Vec<u32> = cam.iter().chain(&mic).copied().filter(|p| *p != me && *p != 0).collect(); all.sort(); all.dedup();
        // Asked once for each program: when it has ended, nobody could say its name any more.
        self.now = all.iter().map(|p| self.now.iter().find(|n| n.0 == *p).cloned().unwrap_or_else(|| { let (path, name) = who::program(*p); (*p, path, name) })).collect();
        let here: Vec<store::Here> = self.now.iter().map(|(p, path, name)| store::Here { path: path.clone(), name: name.clone(), camera: cam.contains(p), microphone: mic.contains(p) }).collect();
        let (new, went) = store::join(&mut self.v.uses, &here, unix());
        for h in new.iter().filter(|h| !self.v.set.knows(&h.path)) {
            let what = match (h.camera, h.microphone) { (true, true) => "camera and microphone", (true, _) => "camera", _ => "microphone" };
            if !self.v.set.strict { self.balloon("A program you don't know", &format!("{} uses the {what} now.", h.name)); }
        }
        self.strict();
        if went { let n = self.v.uses.len().saturating_sub(400); self.v.uses.drain(..n); store::save("used.txt", &store::lines(&self.v.uses)); } self.again();
    }

    /// Asked at every look and not only when somebody comes: nobody gets in by going and coming back.
    fn strict(&mut self) { if let Some(n) = store::stranger(&self.v.set, &self.v.uses) { close(true, true); let s = format!("Closed, because a program joined that you don't know: {n}"); if self.v.say != s { self.balloon("The gate was closed", &format!("{n} used it, and you don't know it.")); self.v.say = s; } } }

    // ---- the corner of the screen ----
    fn note(&self, flags: u32) -> NOTIFYICONDATAW { unsafe { let mut n: NOTIFYICONDATAW = std::mem::zeroed(); n.cbSize = size_of::<NOTIFYICONDATAW>() as u32; n.hWnd = self.h; n.uID = 1; n.uFlags = flags; n.uCallbackMessage = WM_TRAY; n.hIcon = self.icon; n } }
    fn sign(&mut self, on: bool) { self.tray = on; unsafe { if on { Shell_NotifyIconW(NIM_ADD, &self.note(NIF_ICON | NIF_MESSAGE)); self.tip(); } else { Shell_NotifyIconW(NIM_DELETE, &self.note(0)); } } }
    fn tip(&self) { let mut n = self.note(NIF_TIP | NIF_SHOWTIP); put(&mut n.szTip, &format!("Sekisho: {}", page::state(&self.v).1)); unsafe { Shell_NotifyIconW(NIM_MODIFY, &n); } }
    /// Without a sound.
    fn balloon(&self, head: &str, s: &str) { if self.tray { let mut n = self.note(NIF_INFO); put(&mut n.szInfoTitle, head); put(&mut n.szInfo, s); n.dwInfoFlags = NIIF_USER | NIIF_NOSOUND; unsafe { Shell_NotifyIconW(NIM_MODIFY, &n); } } }
}
fn put(to: &mut [u16], s: &str) { let n = to.len() - 1; for (t, c) in to[..n].iter_mut().zip(s.encode_utf16()) { *t = c; } }
/// The gate as a picture for the taskbar and the corner.
unsafe fn icon(size: i32) -> HICON {
    let k = size as f32 / 24.0; let m = path::stroke(&path::map(&path::parse(page::MARK), |x, y| (x * k, y * k)), (2.4 * k).max(1.4), size as usize, size as usize);
    let mut b: BITMAPINFO = std::mem::zeroed(); b.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: size, biHeight: -size, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() }; let mut p = null_mut(); let col = CreateDIBSection(null_mut(), &b, DIB_RGB_COLORS, &mut p, null_mut(), 0); if col.is_null() { return null_mut(); }
    for (o, a) in std::slice::from_raw_parts_mut(p as *mut u32, m.len()).iter_mut().zip(&m) { *o = (*a as u32) << 24 | 0xe0563b; } let none = vec![0u8; ((size + 15) / 16 * 2 * size) as usize]; let mask = CreateBitmap(size, size, 1, 1, none.as_ptr() as _); let i = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: col }; let r = CreateIconIndirect(&i); DeleteObject(col); DeleteObject(mask); r
}

fn lo(l: LPARAM) -> i32 { l as i16 as i32 } fn hi(l: LPARAM) -> i32 { (l >> 16) as i16 as i32 }
unsafe fn show(h: HWND) { if IsIconic(h) != 0 { ShowWindow(h, SW_RESTORE); } else { ShowWindow(h, SW_SHOW); } SetForegroundWindow(h); }
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_GETOBJECT => if let Some(r) = access::ask(h, w, l) { return r; },
        // The whole window is ours to draw. Maximized, Windows lets it hang over the edges of the screen.
        WM_NCCALCSIZE if w != 0 => { let r = &mut *(l as *mut RECT); let d = GetDpiForWindow(h); let b = GetSystemMetricsForDpi(SM_CXSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d); if IsZoomed(h) != 0 { r.top += b; } r.left += b; r.right -= b; r.bottom -= b; return 0; }
        WM_NCHITTEST => {
            let mut p = POINT { x: lo(l), y: hi(l) }; ScreenToClient(h, &mut p); let r = DefWindowProcW(h, m, w, l); if r != HTCLIENT as isize { return r; }
            return with(|a| { if p.y < a.c.px(6.0) && !a.v.big && a.at(p.x, p.y).is_none_or(|i| !matches!(i.act, Act::Quit)) { return HTTOP as isize; } match a.at(p.x, p.y) { Some(i) if i.act == Act::Max => HTMAXBUTTON as isize, Some(_) => HTCLIENT as isize, None if p.y < a.c.px(60.0) => HTCAPTION as isize, None => HTCLIENT as isize } }).unwrap_or(r);
        }
        WM_NCMOUSEMOVE => { with(|a| { let n = (w == HTMAXBUTTON as usize).then_some(Act::Max); if a.v.hover != n { a.v.hover = n; a.again(); } if !a.inside { a.inside = true; let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 }; TrackMouseEvent(&mut t); } }); }
        WM_NCLBUTTONDOWN if w == HTMAXBUTTON as usize => return 0,
        WM_NCLBUTTONUP if w == HTMAXBUTTON as usize => { let c = if IsZoomed(h) != 0 { SC_RESTORE } else { SC_MAXIMIZE }; SendMessageW(h, WM_SYSCOMMAND, c as usize, 0); return 0; }
        WM_MOUSEMOVE => { with(|a| { if a.drag.is_some() { return a.slide(lo(l)); } let n = a.at(lo(l), hi(l)).map(|i| i.act.clone()); if a.v.hover != n { a.v.hover = n; a.again(); } if !a.inside { a.inside = true; let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }; TrackMouseEvent(&mut t); } }); return 0; }
        WM_MOUSELEAVE | WM_NCMOUSELEAVE => { with(|a| { a.inside = false; a.v.hover = None; a.again(); }); }
        WM_LBUTTONDOWN => { with(|a| { if let Some((Act::Hand(k), r)) = a.at(lo(l), hi(l)).map(|i| (i.act.clone(), i.r)) { a.drag = Some((k, r)); a.v.keys = false; a.v.focus = Some(Act::Hand(k)); SetCapture(h); a.slide(lo(l)); } }); return 0; }
        WM_CAPTURECHANGED => { with(|a| a.drag = None); return 0; }
        WM_LBUTTONUP => { if with(|a| a.drag.take().is_some()).unwrap_or(false) { ReleaseCapture(); return 0; } let c = with(|a| { a.v.keys = false; let x = a.at(lo(l), hi(l)).map(|i| i.act.clone()); x.and_then(|x| { a.v.focus = Some(x.clone()); a.act(x) }) }).flatten(); if let Some(c) = c { PostMessageW(h, WM_SYSCOMMAND, c as usize, 0); } return 0; }
        WM_MOUSEWHEEL => { with(|a| { if a.v.menu.is_none() { let d = (w >> 16) as i16 as i32 * a.c.px(100.0) / 120; a.v.scroll = (a.v.scroll - d).clamp(0, a.v.most); a.again(); } }); return 0; }
        WM_KEYDOWN => { let c = with(|a| { let page = a.c.h - a.c.px(120.0); match w as u16 {
            VK_TAB => a.step(GetKeyState(VK_SHIFT as i32) < 0), VK_DOWN | VK_UP if a.v.menu.is_some() => a.step(w as u16 == VK_UP),
            VK_RETURN | VK_SPACE => if let Some(x) = a.v.focus.clone() { if a.items.iter().any(|i| i.act == x && !i.dead) { a.v.keys = true; return a.act(x); } },
            VK_LEFT | VK_RIGHT => if let Some(Act::Hand(k)) = a.v.focus { if let Some(o) = a.knob(k) { a.v.keys = true; a.hand(k, Some(o.next(w as u16 == VK_RIGHT))); } },
            VK_ESCAPE => { a.act(Act::Away); } k => { let d = match k { VK_DOWN => a.c.px(60.0), VK_UP => -a.c.px(60.0), VK_NEXT => page, VK_PRIOR => -page, VK_HOME => -a.v.scroll, VK_END => a.v.most, _ => 0 }; if d != 0 && a.v.menu.is_none() { a.v.scroll = (a.v.scroll + d).clamp(0, a.v.most); a.again(); } }
        } None }).flatten(); if let Some(c) = c { PostMessageW(h, WM_SYSCOMMAND, c as usize, 0); } return 0; }
        access::WM_ACCESS => { let c = with(|a| match w {
            access::LOOK => { a.c.told = Some(vec![]); let d = page::draw(&mut a.c, &a.v); (a.items, a.pic) = (d.items, d.pic); let t = page::tree(&mut a.c, &a.v, &a.items); access::looked(Some(t)); None }
            access::PRESS | access::MORE => { let x = a.items.iter().find(|i| access::id(&i.act) == l as u64 && !i.dead).map(|i| i.act.clone()); x.and_then(|x| { a.v.focus = Some(x.clone()); a.act(x) }) }
            access::FOCUS => { if let Some(x) = a.items.iter().find(|i| access::id(&i.act) == l as u64).map(|i| i.act.clone()) { a.v.focus = Some(x); a.again(); } None }
            access::WRITE => { if let (Some(Act::Hand(k)), Ok(n)) = (a.items.iter().find(|i| access::id(&i.act) == l as u64).map(|i| i.act.clone()), access::text().trim().parse::<f32>()) { if let Some(o) = a.knob(k) { a.hand(k, Some(o.at(n / 100.0))); } } None } _ => None
        }); if c.is_none() { access::looked(None); } if let Some(Some(c)) = c { PostMessageW(h, WM_SYSCOMMAND, c as usize, 0); } return 0; }
        WM_LOCK => { with(App::heard); return 0; } WM_WHO => { with(App::who); return 0; } WM_FRAME => { if with(App::frame).is_none() { FRAME.store(false, SeqCst); } return 0; } WM_TIMER => { with(App::tick); return 0; }
        WM_ASKED => { with(|a| { a.v.asking = false; a.v.say = std::mem::take(&mut *lock(&ASKED)); if !a.v.say.is_empty() && !a.v.can(0) { a.v.live.armed = false; } a.again(); }); return 0; }
        WM_SHOW => { show(h); return 0; }
        WM_ENDSESSION if w != 0 => { with(App::let_go); }
        WM_TRAY => { if matches!(l as u32 & 0xffff, WM_LBUTTONUP | WM_RBUTTONUP | NIN_BALLOONUSERCLICK) { show(h); } return 0; }
        WM_ACTIVATE => { access::front(); }
        WM_SETTINGCHANGE => { with(|a| { a.look(); a.again(); }); }
        WM_ERASEBKGND => return 1,
        WM_PAINT => { let mut p = std::mem::zeroed(); BeginPaint(h, &mut p); with(App::paint); EndPaint(h, &p); return 0; }
        WM_SIZE => { with(|a| { a.tend(); a.paint(); }); return 0; }
        WM_DPICHANGED => { with(|a| a.c.set_scale((w & 0xffff) as f32 / 96.0)); let r = &*(l as *const RECT); SetWindowPos(h, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); return 0; }
        WM_GETMINMAXINFO => { let d = GetDpiForWindow(h) as i32; (*(l as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 760 * d / 96, y: 560 * d / 96 }; return 0; }
        // While it is open somebody has to keep an eye on it: then only the window goes, and the sign in the corner stays.
        WM_CLOSE => { if w == 0 && with(|a| a.v.open()).unwrap_or(false) { ShowWindow(h, SW_HIDE); with(App::dark); return 0; } DestroyWindow(h); return 0; }
        WM_DESTROY => { access::close(h); with(|a| { a.let_go(); if a.tray { a.sign(false); } let t = unix(); for u in &mut a.v.uses { u.to.get_or_insert(t); } store::save("used.txt", &store::lines(&a.v.uses)); }); PostQuitMessage(0); return 0; }
        _ => {}
    }
    DefWindowProcW(h, m, w, l)
}

fn main() { unsafe {
    // One is enough: a second start brings the first to the front.
    let (n, c) = (wide("Local\\SekishoWindow"), wide(CLASS)); let one = CreateMutexW(null(), 0, n.as_ptr()); if !one.is_null() && GetLastError() == ERROR_ALREADY_EXISTS { let h = FindWindowW(c.as_ptr(), null()); if !h.is_null() { let mut p = 0; GetWindowThreadProcessId(h, &mut p); AllowSetForegroundWindow(p); PostMessageW(h, WM_SHOW, 0, 0); } return; }
    let me = GetModuleHandleW(null()); let d = GetDpiForSystem() as i32; let big = icon(32 * d / 96); let small = icon(16 * d / 96);
    let k = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, style: 0, lpfnWndProc: Some(proc), cbClsExtra: 0, cbWndExtra: 0, hInstance: me, hIcon: big, hCursor: LoadCursorW(null_mut(), IDC_ARROW), hbrBackground: null_mut(), lpszMenuName: null(), lpszClassName: c.as_ptr(), hIconSm: small }; RegisterClassExW(&k);
    let mut s = RECT::default(); SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut s as *mut RECT as _, 0); let (sw, st) = (s.right - s.left, s.bottom - s.top);
    // In the middle, and never larger than the screen.
    let (title, w, t) = (wide("Sekisho"), (1280 * d / 96).min(sw), (800 * d / 96).min(st)); let h = CreateWindowExW(0, c.as_ptr(), title.as_ptr(), WS_OVERLAPPEDWINDOW, s.left + (sw - w) / 2, s.top + (st - t) / 2, w, t, null_mut(), null_mut(), me, null()); if h.is_null() { return; }
    WINDOW.store(h as isize, SeqCst); let mut v = View::new(here); v.set = store::Set::read(&store::load("settings.txt")); v.uses = store::uses(&store::load("used.txt")); v.past = record::past();
    let mut a = App { c: Canvas::new(GetDpiForWindow(h) as f32 / 96.0), v, items: vec![], h, tray: false, icon: small, warned: false, now: vec![], inside: false, missed: 0, minute: 0, cam: None, ending: false, pic: None, due: None, flash: None, drag: None }; a.look(); APP.with(|x| *x.borrow_mut() = Some(a));
    // The shadow and the round corners stay Windows' own.
    let e = MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 1, cyBottomHeight: 0 }; DwmExtendFrameIntoClientArea(h, &e); SetWindowPos(h, null_mut(), 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER); ShowWindow(h, SW_SHOW);
    keep_asking(); who::watch(|| post(WM_WHO));
    let mut m = std::mem::zeroed(); while GetMessageW(&mut m, null_mut(), 0, 0) > 0 { TranslateMessage(&m); DispatchMessageW(&m); }
    APP.with(|x| *x.borrow_mut() = None);
} }

