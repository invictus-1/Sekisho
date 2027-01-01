// SPDX-License-Identifier: GPL-3.0-only

//! The window of Sekisho. It has no rights of its own: it asks the lock, which asks Windows who is asking, and Windows asks
//! the person. It never goes online and keeps two small text files.
#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn)]
#[allow(dead_code)] mod access; #[allow(dead_code)] mod cam; mod code; mod paper; #[allow(dead_code)] mod hand; #[cfg(any(test, feature = "made-up"))] mod made; #[allow(dead_code)] mod gfx; #[allow(dead_code)] mod path; #[allow(dead_code)] mod folders; mod install; mod page; mod setup_window; #[allow(dead_code)] mod play; #[allow(dead_code)] mod seal; #[allow(dead_code)] mod shelf; mod store; mod stream; #[rustfmt::skip] mod problem_list; #[allow(dead_code)] mod problems; mod theme; mod who; mod words; #[cfg(test)] mod words_list;
use words::{choose, tr}; use problem_list::Problem; use problems::{note, Detail}; use cam::Cam; use gfx::{Canvas, R}; use page::{Act, Field, Form, Item, Menu, Mode, Page, Stage, View}; use play::Player; use seal::{Keep, KeyFile, Secret}; use shelf::Shot; use folders::Folders; use zeroize::Zeroizing; use sekisho::win::{pipe, record, service, setup, wide}; use std::{cell::RefCell, ptr::{null, null_mut}, rc::Rc, sync::{atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst}, Arc, Mutex}, time::{Duration, Instant}}; use store::Look;
use windows_sys::Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::{Com::CoInitializeEx, LibraryLoader::*, Registry::*, Threading::*, Time::*}, UI::{Controls::{MARGINS, WM_MOUSELEAVE}, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}};

const CLASS: &str = "SekishoWindow";
/// The lock said something new, somebody began or stopped, the icon in the corner, an opening came to its end, a second start.
const WM_LOCK: u32 = WM_APP + 1; const WM_WHO: u32 = WM_APP + 2; const WM_TRAY: u32 = WM_APP + 3; const WM_ASKED: u32 = WM_APP + 4; const WM_SHOW: u32 = WM_APP + 6; /** The camera has something new. */ const WM_FRAME: u32 = WM_APP + 7; /** Something about the locked pictures is done, or the video that plays has something new. */ const WM_PICS: u32 = WM_APP + 8; const WM_PLAY: u32 = WM_APP + 9; /** Lock the pictures, as soon as the window can. */ const WM_SHUT: u32 = WM_APP + 10;
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static SAID: Mutex<Option<String>> = Mutex::new(None); static ASKED: Mutex<String> = Mutex::new(String::new()); static SOON: AtomicBool = AtomicBool::new(false); /** A picture waits already: a slow screen gets fewer, and never a queue of old ones. */ static FRAME: AtomicBool = AtomicBool::new(false);
/// What a thread worked out about the locked pictures, and for which opening: what comes after it was locked again counts no more.
enum Done { Fresh(seal::Res<(KeyFile, Arc<Secret>, Zeroizing<String>)>), In(seal::Res<Option<(KeyFile, Arc<Secret>, bool)>>), List(Vec<Shot>, usize, Result<Folders, String>), Out(Result<std::path::PathBuf, String>), /** So many should go, these went, and with them these folders. */ Bin(usize, Vec<std::path::PathBuf>, std::collections::HashSet<u32>) }
static DONE: Mutex<Vec<(u32, Done)>> = Mutex::new(vec![]);
fn work(turn: u32, f: impl FnOnce() -> Done + Send + 'static) { std::thread::spawn(move || { let d = f(); lock(&DONE).push((turn, d)); post(WM_PICS); }); }
/// So long without anybody, and the pictures lock again.
#[cfg(not(feature = "made-up"))] const AWAY: Duration = Duration::from_secs(300);
#[cfg(feature = "made-up")] const AWAY: Duration = Duration::from_secs(25);
fn post(m: u32) { unsafe { PostMessageW(WINDOW.load(SeqCst) as HWND, m, 0, 0); } }
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

struct App { c: Canvas, v: View, items: Vec<Item>, h: HWND, tray: bool, icon: HICON, warned: bool, /** Who is there: their number, path and name. */ now: Vec<(u32, String, String)>, inside: bool, /** Answers that didn't come, in a row. */ missed: u32, /** Who made it close, until it is closed. */ out: Option<String>, /** When a sheet or a code was looked for. */ sought: Instant, /** The minute last drawn. */ minute: u64, cam: Option<Cam>, /** It was told to let go. */ ending: bool, /** Where the live picture stands. */ pic: Option<R>, /** When the timer takes the picture, and how long the screen flashes. */ due: Option<Instant>, flash: Option<Instant>, /** The slider the mouse holds. */ drag: Option<(Act, R)>, rolls: Option<Roll>, /** It came to a stop: look what is under the mouse. */ under: bool, shelf: Shelf }
/// The locked pictures, as far as the page doesn't show it.
struct Shelf { keep: Option<Keep>, file: Option<KeyFile>, /** New ones may be locked with it: nobody changed it, as far as is known. */ sure: bool, /** Only while it is open. */ secret: Option<Arc<Secret>>, /** Made, and not written down yet. */ fresh: Option<(KeyFile, Arc<Secret>)>, film: Option<Player>, turn: u32, /** When somebody last did something here. */ last: Instant, /** How far down the page was before one was shown large. */ back: i32, /** The first half of a sign that comes in two. */ half: u16, /** Enter came while the word before it was still being tried. */ enter: bool, /** The button went down on the pictures: where on the whole page, whether a frame is drawn by now, and what was chosen before. */ band: Option<Band>, /** A folder was opened here just now: the second half of a double click counts for nothing. */ entered: Option<(Instant, i32, i32)>, /** The list of folders couldn't be read: it is put aside before another one is written. */ torn: bool, /** Japanese and other input by several keys is on: only for the name of a folder. */ ime: bool }
/// The page on its way: where it is, where it goes, when it moved last.
/// Sekisho's own licence with its terms, and those of what it is built with. The last part is made by licenses/make.py.
const LICENCES: &str = concat!(include_str!("../../LICENSE"), "\n\n", include_str!("../../ADDITIONAL-TERMS.md"), "\n\n", include_str!("../licenses/THIRD-PARTY.txt"));
type Sought = (Mode, Option<[(f64, f64); 4]>, Option<String>);
/// What was found in the last picture, and whether somebody is looking.
static FOUND: Mutex<Option<Sought>> = Mutex::new(None); static SEEKS: AtomicBool = AtomicBool::new(false);
struct Roll { at: f32, to: i32, when: Instant }
struct Band { x: i32, y: i32, on: bool, before: (std::collections::HashSet<std::path::PathBuf>, std::collections::HashSet<u32>), /** It began on a chosen one: they are carried to a folder. */ carry: bool, /** Many were being chosen before, and what lay under the mouse. */ was: bool, tile: Option<Act> }
thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }
fn with<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> { APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f))) }

fn unix() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
/// The clock on the wall, summer time of that day included.
fn here(at: u64) -> [u32; 5] { unsafe { let t = (at + 11_644_473_600) * 10_000_000; let f = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }; let (mut a, mut b) = (std::mem::zeroed(), std::mem::zeroed()); FileTimeToSystemTime(&f, &mut a); if SystemTimeToTzSpecificLocalTime(null(), &a, &mut b) == 0 { b = a; } [b.wYear, b.wMonth, b.wDay, b.wHour, b.wMinute].map(|x| x as u32) } }
fn windows_dark() -> bool { let (k, n, mut v, mut l) = (wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), wide("AppsUseLightTheme"), 1u32, 4); unsafe { RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr(), RRF_RT_REG_DWORD, null_mut(), &mut v as *mut u32 as _, &mut l) == ERROR_SUCCESS && v == 0 } }

/// When the gate answered last, in thousandths of a second since the PC started. An older answer is no answer: others can keep us waiting for it.
static HEARD: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0); const OLD: u64 = 5_000;
/// Asks the lock every second, and at once after something was done.
fn keep_asking() {
    std::thread::spawn(|| loop { std::thread::sleep(Duration::from_secs(1)); if sekisho::win::now().saturating_sub(HEARD.load(SeqCst)) > OLD && lock(&SAID).take().is_some() { post(WM_LOCK); } });
    std::thread::spawn(|| loop {
    // Without the service nobody answers, and asking would only wait.
    let s = service::number().and_then(|_| pipe::ask("status")); if s.is_some() { HEARD.store(sekisho::win::now(), SeqCst); } *lock(&SAID) = s; post(WM_LOCK); let t = Instant::now(); while t.elapsed() < Duration::from_secs(1) && !SOON.swap(false, SeqCst) { std::thread::sleep(Duration::from_millis(50)); }
}); }
/// Windows' own way first: no other program can stand in front of it. Whether it worked shows in the gate's next answer.
fn close(camera: bool, microphone: bool) { std::thread::spawn(move || { if !service::close(camera, microphone) { pipe::ask(match (camera, microphone) { (true, true) => "close", (true, _) => "close camera", _ => "close microphone" }); } SOON.store(true, SeqCst); }); }
/// Starts the lock's own program in Program Files with Windows' question. This program can't say yes for anybody.
fn open(h: HWND, what: String) { let h = h as isize; std::thread::spawn(move || unsafe {
    CoInitializeEx(null(), 2 | 4); let Some(exe) = setup::exe() else { return }; let (v, e, p) = (wide("runas"), wide(&exe.to_string_lossy()), wide(&what));
    let mut i: SHELLEXECUTEINFOW = std::mem::zeroed(); i.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32; i.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI; i.hwnd = h as HWND; i.lpVerb = v.as_ptr(); i.lpFile = e.as_ptr(); i.lpParameters = p.as_ptr(); i.nShow = SW_HIDE;
    *lock(&ASKED) = if ShellExecuteExW(&mut i) == 0 { let e = GetLastError(); if e == ERROR_CANCELLED { tr("You said no, so it stays as it was.") } else { note(Problem::Ask, Detail::System(e as i32)); tr("Windows couldn't ask you, so it stays as it was.") } } else {
        let mut code = 1; let over = WaitForSingleObject(i.hProcess, 60_000) == WAIT_OBJECT_0; GetExitCodeProcess(i.hProcess, &mut code); CloseHandle(i.hProcess); if !over { tr("The gate hasn't answered yet. As soon as it opens, it shows here.") } else if code == 0 { "" } else { note(Problem::Refused, Detail::None); tr("The gate refused, so it stays as it was.") }
    }.into();
    SOON.store(true, SeqCst); post(WM_ASKED);
}); }

impl App {
    fn paint(&mut self) {
        let mut r = RECT::default(); unsafe { GetClientRect(self.h, &mut r); } if r.right <= 0 || r.bottom <= 0 { return; } self.c.resize(r.right, r.bottom); self.v.now = unix(); self.v.big = unsafe { IsZoomed(self.h) != 0 };
        self.c.told = access::listening().then(Vec::new); let page::Drawn { items, high, pic, need } = page::draw(&mut self.c, &self.v); self.pic = pic; if !need.is_empty() && self.ready(&need) { return self.paint(); } let most = (high - (r.bottom - self.c.px(60.0))).max(0);
        self.v.most = most; self.items = items; if self.v.scroll > most { self.v.scroll = most; return self.paint(); }
        unsafe { let dc = GetDC(self.h); BitBlt(dc, 0, 0, self.c.w, self.c.h, self.c.dc, 0, 0, SRCCOPY); ReleaseDC(self.h, dc); let (c, v, i) = (&mut self.c, &self.v, &self.items); access::drawn(|| Some(page::tree(c, v, i))); }
        // The page stands again: something else lies under the mouse now.
        if std::mem::take(&mut self.under) && self.inside { let mut p = POINT::default(); unsafe { GetCursorPos(&mut p); ScreenToClient(self.h, &mut p); } if self.shelf.band.is_some() { self.draw_band(p.x, p.y); } else { let n = self.at(p.x, p.y).map(|i| i.act.clone()); if n != self.v.hover { self.v.hover = n; self.again(); } } }
        let on = self.v.focus == Some(Act::Field(Field::Name)) && self.v.pics.form.is_some(); if on != self.shelf.ime { self.shelf.ime = on; ime(self.h, on); }
        if on { if let Some(r) = self.items.iter().find(|i| i.act == Act::Field(Field::Name)).map(|i| i.r) { use windows_sys::Win32::UI::Input::Ime::*; unsafe { let c = ImmGetContext(self.h); if !c.is_null() { ImmSetCompositionWindow(c, &COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: POINT { x: r.x + self.c.px(12.0), y: r.y + self.c.px(8.0) }, rcArea: std::mem::zeroed() }); ImmReleaseContext(self.h, c); } } } }
        if let Some(f) = &mut self.shelf.film { match self.pic.filter(|_| self.v.page == Page::Pics && self.v.pics.view.is_some()) { Some(q) => { f.place(q.x, q.y, q.w, q.h); f.show(true); } None => f.show(false) } }
    }
    /// The page glides there, unless Windows is told to leave out such movements.
    fn roll(&mut self, d: i32) {
        let on = self.rolls.take().filter(|r| r.at.round() as i32 == self.v.scroll); let to = (on.as_ref().map_or(self.v.scroll, |r| r.to) + d).clamp(0, self.v.most); let mut moves = 1i32; unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut moves as *mut i32 as _, 0); }
        if moves == 0 { self.v.scroll = to; } else if to != self.v.scroll { self.rolls = Some(Roll { at: on.as_ref().map_or(self.v.scroll as f32, |r| r.at), to, when: on.map_or_else(Instant::now, |r| r.when) }); } self.again();
    }
    /// Before each drawing one step of it, in time with the screen. Whatever else moved the page ends it.
    fn rolling(&mut self) {
        let Some(mut r) = self.rolls.take() else { return }; if r.at.round() as i32 != self.v.scroll { return; } unsafe { DwmFlush(); } r.to = r.to.clamp(0, self.v.most); let t = r.when.elapsed().as_secs_f32().min(0.05); r.when = Instant::now(); r.at += (r.to as f32 - r.at) * (1.0 - (-t / 0.045).exp());
        if (r.to as f32 - r.at).abs() < 0.6 { self.v.scroll = r.to; self.under = true; } else { self.v.scroll = r.at.round() as i32; self.rolls = Some(r); }
    }
    fn again(&self) { unsafe { InvalidateRect(self.h, null(), 0); } }
    fn at(&self, x: i32, y: i32) -> Option<&Item> { self.items.iter().rev().find(|i| !i.dead && i.r.has(x, y)) }
    fn look(&mut self) { self.v.dark = match self.v.set.look { Look::Dark => true, Look::Light => false, Look::Windows => windows_dark() }; let on = self.v.dark as i32; unsafe { DwmSetWindowAttribute(self.h, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, &on as *const i32 as _, 4); } }
    fn keep(&mut self) { store::save("settings.txt", &self.v.set.write()); }
    fn act(&mut self, a: Act) -> Option<u32> {
        if !matches!(a, Act::Min | Act::Max | Act::Quit) { self.v.say.clear(); } if self.v.menu == Some(Menu::Pics) && a != Act::Away { self.v.menu = None; }
        match a {
            Act::Set(_) => {} Act::Min => return Some(SC_MINIMIZE), Act::Max => return Some(if self.v.big { SC_RESTORE } else { SC_MAXIMIZE }), Act::Quit => return Some(SC_CLOSE),
            // Pictures always shows the list. Pressed once more there, it goes up to the first one.
            Act::Page(p) => { if p == Page::Pics { if self.v.pics.view.is_some() { self.act(Act::All); } if self.v.pics.asks() { self.act(Act::Cancel); } else if self.v.page == p && self.v.pics.stage == Stage::Open && self.v.pics.here != folders::TOP { self.act(Act::Enter(folders::TOP)); } } self.v.page = p; self.v.scroll = 0; if p == Page::Past { self.v.past = record::past(); } if matches!(p, Page::Set | Page::Trouble) { self.v.trouble = page::trouble::ask(); } self.v.pics.leave(); if p != Page::Cam { self.due = None; self.v.live.count = None; } if p == Page::Pics { if let Some(Stage::New | Stage::Shut) = Some(&self.v.pics.stage) { self.v.focus = Some(Act::Field(Field::Word)); } self.fill(); } else if let Some(f) = self.shelf.film.as_ref().filter(|f| f.plays()) { f.turn(); } self.tend(); }
            Act::Open(i) => if !self.v.asking && self.v.lock.is_some() { let (_, c, m) = page::WAYS[i]; self.v.asking = true; if self.v.page == Page::Cam && c { self.v.live.armed = true; self.v.live.fault = None; } self.v.say = tr("Say yes in Windows' question to open it.").into(); open(self.h, format!("open {} {}", match (c, m) { (true, true) => "both", (true, _) => "camera", _ => "microphone" }, self.v.set.times[i])); },
            Act::Menu(m) => { self.v.menu = Some(m); self.v.focus = page::chosen(&self.v, m).or(Some(Act::Menu(m))); }
            Act::Time(i, m) => { self.v.set.times[i] = m; self.picked(Menu::Times(i)); }
            Act::Away if self.v.menu == Some(Menu::Pics) => { self.v.menu = None; let p = &mut self.v.pics; self.v.focus = p.spot.take().map(|s| s.2); if !p.picking { p.leave(); } }
            Act::Away => if let Some(m) = self.v.menu.take() { self.v.focus = Some(Act::Menu(m)); },
            Act::Camera(n) => { if n != self.v.live.told.name { self.v.set.camera = n; self.v.set.size = Default::default(); self.other(); } self.picked(Menu::Camera); }
            Act::Size(s) => { if s != self.v.live.told.size { self.v.set.size = s; self.other(); } self.picked(Menu::Size); }
            Act::Png(p) => { self.v.set.png = p; self.picked(Menu::Kind); } Act::Timer(t) => { self.v.set.timer = t; self.picked(Menu::Timer); } Act::Burst(n) => { self.v.set.burst = n; self.picked(Menu::Burst); } Act::Every(n) => { self.v.set.every = n; self.picked(Menu::Every); }
            // A slider is moved, not pressed.
            Act::Hand(_) | Act::Seek | Act::Field(_) => {} Act::Auto(k) => if let Some(o) = self.knob(k) { self.hand(k, if o.can_auto && !o.auto { None } else if o.can_auto { Some(o.now) } else { Some(o.first) }); },
            Act::Grid => { self.v.set.grid ^= true; self.keep(); } Act::Mirror => { self.v.set.mirror ^= true; self.keep(); } Act::Sound => { self.v.set.sound ^= true; self.keep(); }
            Act::Mode(v) => if self.v.live.told.since.is_none() { self.v.live.mode = v; self.due = None; self.v.live.count = None; self.v.live.frame = None; self.v.live.code.clear(); if self.v.live.told.since.is_none() { self.v.live.told.fault = None; } },
            Act::Copy => { let ok = unsafe { copied(self.h, &self.v.live.code) }; self.v.say = if ok { tr("Copied.") } else { tr("Couldn't copy it. Another program may be using the clipboard. Try again.") }.into(); }
            Act::Live => { self.v.live.armed = true; self.v.live.fault = None; self.tend(); } Act::Dark => self.dark(),
            Act::Shoot => self.shoot(),
            Act::Folder if self.v.locks() => return self.act(Act::Page(Page::Pics)),
            Act::Folder => if let Some(d) = cam::folder() { let _ = std::fs::create_dir_all(&d); let (v, d) = (wide("open"), wide(&d.to_string_lossy())); unsafe { ShellExecuteW(self.h, v.as_ptr(), d.as_ptr(), null(), null(), SW_SHOWNORMAL); } },
            Act::Close(c, m) => close(c, m),
            Act::Know(p) => { if p.contains('\\') && !self.v.set.knows(&p) { self.v.set.known.push(p); } self.keep(); }
            Act::Forget(p) => { self.v.set.known.retain(|k| *k != p); self.keep(); }
            Act::Keeps => { let on = !problems::is_on(); let ok = problems::set_on(on); self.v.trouble = page::trouble::ask(); if !ok { self.v.say = tr("That didn't work, so it stays as it was. Is there room on the drive?").into(); } }
            Act::Home => { self.act(Act::Page(Page::Set)); }
            Act::Licences => if let Some(f) = store::place("licences.txt") { let _ = f.parent().map(std::fs::create_dir_all); if std::fs::write(&f, LICENCES.replace('\r', "").replace('\n', "\r\n")).is_ok() { unsafe {
                // Windows' own editor by its full path: what opens text files otherwise is anybody's to choose.
                let mut s = [0u16; 300]; let n = windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(s.as_mut_ptr(), 300) as usize; if n > 0 && n < 280 { let e = wide(&format!("{}\\notepad.exe", String::from_utf16_lossy(&s[..n]))); let a = wide(&format!("\"{}\"", f.to_string_lossy())); let open = wide("open");
                    // Some have taken that editor away. Then whatever they open such files with, and if there is nothing, the folder.
                    if ShellExecuteW(self.h, open.as_ptr(), e.as_ptr(), a.as_ptr(), null(), SW_SHOWNORMAL) as usize <= 32 { let d = |p: &std::path::Path| ShellExecuteW(self.h, open.as_ptr(), wide(&p.to_string_lossy()).as_ptr(), null(), null(), SW_SHOWNORMAL) as usize > 32; if !d(&f) { if let Some(p) = f.parent() { d(p); } } } }
            } } },
            Act::Wipe => { let ok = problems::clear(); self.v.trouble = page::trouble::ask(); self.v.say = if ok { tr("The list is empty.") } else { tr("The list couldn't be deleted. Another program may have the file open. Try again.") }.into(); }
            Act::Report => { let ok = unsafe { copied(self.h, &problems::report()) }; if !ok { note(Problem::Clipboard, Detail::None); self.v.trouble = page::trouble::ask(); } self.v.say = if ok { tr("The report is copied.") } else { tr("Couldn't copy it. Another program may be using the clipboard. Try again.") }.into(); }
            Act::Lang(l) => { self.v.set.lang = l; choose(l); self.v.pics.note.clear(); self.picked(Menu::Lang); self.tip(); }
            Act::Look(l) => { self.v.set.look = l; self.look(); self.keep(); }
            Act::Locked => { self.v.set.locked ^= true; self.keep(); }
            Act::Go => self.go(), Act::Bare => { self.v.pics.bare ^= true; if matches!(self.v.pics.stage, Stage::New | Stage::Shut | Stage::Change) { self.v.focus = Some(Act::Field(Field::Word)); } } Act::Cancel if self.v.pics.asks() => { let p = &mut self.v.pics; p.forget(); p.note.clear(); p.form = None; (p.to, p.sure) = (false, false); if !p.picking { p.leave(); } self.v.focus = None; }
            Act::Cancel => { self.shelf.fresh = None; self.shelf.turn += 1; let p = &mut self.v.pics; p.forget(); p.busy = false; p.note.clear(); p.stage = if self.shelf.secret.is_some() { Stage::Open } else { Stage::New }; }
            Act::Change => { self.v.pics.note.clear(); self.v.pics.stage = Stage::Change; self.v.scroll = 0; self.v.focus = Some(Act::Field(Field::Word)); }
            Act::LockNow => self.shut(), Act::See(_) if self.v.pics.picking || held(VK_CONTROL) || held(VK_SHIFT) => self.v.pics.pick(a, held(VK_SHIFT)),
            Act::Tick(i) => self.v.pics.pick(Act::Dir(i), held(VK_SHIFT)),
            Act::Dir(_) if held(VK_CONTROL) || held(VK_SHIFT) => self.v.pics.pick(a, held(VK_SHIFT)),
            Act::Dir(i) | Act::Enter(i) => { let p = &mut self.v.pics; p.leave(); p.note.clear(); p.here = i; p.arrange(vec![]); self.v.scroll = 0; }
            Act::NewDir => { let p = &mut self.v.pics; p.note.clear(); p.forget(); p.form = Some(Form::New); self.v.scroll = 0; self.v.focus = Some(Act::Field(Field::Name)); }
            Act::Call => { let p = &mut self.v.pics; p.note.clear(); p.forget(); let i = p.picked_dirs.iter().next().copied().filter(|_| p.chosen() == 1).unwrap_or(p.here); p.form = Some(Form::Call(i)); *p.typed[3] = p.dirs.name(i).into(); self.v.scroll = 0; self.v.focus = Some(Act::Field(Field::Name)); }
            Act::Move => { self.v.pics.to = true; self.v.pics.note.clear(); self.v.scroll = 0; } Act::Put(to) => self.put(to),
            Act::Pick => { let p = &mut self.v.pics; p.note.clear(); if p.picking { p.leave(); } else { p.picking = true; } } Act::Many => self.v.pics.every(),
            Act::See(i) => { if self.v.pics.view.is_none() { self.shelf.back = self.v.scroll; self.v.pics.leave(); } self.see(i); }
            Act::Step(back) => if let Some(i) = self.v.pics.beside(back) { self.see(i); },
            Act::All => { self.shelf.film = None; let p = &mut self.v.pics; (p.film, p.big) = (None, None); p.note.clear(); self.v.focus = p.view.take().map(Act::See); self.v.scroll = self.shelf.back; }
            Act::Out => if let (Some(i), Some(s), Some(d)) = (self.v.pics.view, self.shelf.secret.clone(), cam::folder()) { let o = &self.v.pics.list[i]; let o = Shot { path: o.path.clone(), front: o.front.clone() }; self.v.pics.busy = true; work(self.shelf.turn, move || Done::Out(shelf::out(&o, &s, &d))); },
            Act::Bin => { let p = &mut self.v.pics; let all: Vec<_> = match p.view { Some(i) => vec![p.list[i].path.clone()], None => p.files() }; let d = if p.view.is_none() { p.picked_dirs.clone() } else { Default::default() }; if !p.sure && !p.busy && d.iter().any(|i| p.holds.get(i).is_some_and(|n| *n > 0)) { p.sure = true; p.note.clear(); self.v.scroll = 0; self.v.focus = Some(Act::Cancel); } else if !(all.is_empty() && d.is_empty()) && !p.busy { p.sure = false; p.busy = true; p.note.clear(); self.shelf.film = None; p.film = None; work(self.shelf.turn, move || Done::Bin(all.len(), shelf::bin(all), d)); } },
            Act::Melt => {
                let p = &self.v.pics; let one = p.picked_dirs.len() == 1; let mut d = p.dirs.clone(); let r = d.melt(&p.picked_dirs, p.here).and_then(|_| self.save(d)); let p = &mut self.v.pics; let w = if p.here == folders::TOP { tr("the main list||after in") } else { p.dirs.name(p.here) };
                let w = match r { Ok(()) => if one { fill!("The folder is gone. What was in it is in {w} now.", w = w) } else { fill!("The folders are gone. What was in them is in {w} now.", w = w) }, Err(e) => e }; p.leave(); p.note = w; self.v.focus = None;
            }
            Act::Play => if let Some(f) = &self.shelf.film { let (at, long) = f.time(); if !f.plays() && long > 0.0 && at > long - 0.05 { f.go(0.0); } f.turn(); unsafe { SetTimer(self.h, 2, 200, None); } },
            Act::Strict => { self.v.set.strict = !self.v.set.strict; self.keep(); }
            Act::ForgetUses => { self.v.uses.retain(|u| u.to.is_none()); store::save("used.txt", ""); }
        }
        self.again(); None
    }
    /// Something was chosen from a list.
    fn picked(&mut self, m: Menu) { self.v.menu = None; self.v.focus = Some(Act::Menu(m)); self.keep(); }

    // ---- the locked pictures ----
    /// Which key there is. Asked once, at the beginning.
    fn find(&mut self) {
        let Some(d) = cam::folder() else { return }; self.shelf.keep = shelf::keep(&d); let Some(k) = &self.shelf.keep else { return }; let n = shelf::count(&shelf::dir(&d)); self.v.pics.count = n;
        self.shelf.sure = false; self.v.pics.stage = match k.read() { Err(e) => { note(Problem::KeyFile, Detail::None); Stage::Broken(e) } Ok(v) if v.is_empty() => if n > 0 { note(Problem::KeyFile, Detail::None); Stage::Broken(tr("The key file of your locked pictures is missing.").into()) } else { Stage::New }, Ok(mut v) => { self.shelf.sure = k.whole(); if v.iter().any(|k| k.public != v[0].public) { self.v.pics.note = tr("There are two different key files here. Each password opens its own pictures.").into(); } self.shelf.file = Some(v.swap_remove(0)); Stage::Shut } };
    }
    /// What there is, anew.
    fn fill(&mut self) { let Some(d) = cam::folder().map(|d| shelf::dir(&d)) else { return }; match self.shelf.secret.clone() { Some(s) => { self.v.pics.busy = !self.v.pics.known; work(self.shelf.turn, move || { let (v, bad) = shelf::list(&d, &s); Done::List(v, bad, Folders::read(&d, &s)) }); } None => self.v.pics.count = shelf::count(&d) } }
    /// The folders as they are now, on the drive and here. If that fails, nothing has changed.
    fn save(&mut self, d: Folders) -> Result<(), String> { let (Some(at), Some(s)) = (cam::folder(), &self.shelf.secret) else { return Err(tr("It is locked.").into()) }; let at = shelf::dir(&at); if self.shelf.torn { let _ = std::fs::rename(at.join(folders::FILE), at.join(format!("folders, damaged {}.locked", unix()))); self.shelf.torn = false; } d.write(&at, &s.public())?; self.v.pics.dirs = d; self.v.pics.arrange(vec![]); Ok(()) }
    /// The chosen ones go into this folder.
    fn put(&mut self, to: u32) {
        let p = &self.v.pics; let n = p.chosen(); let mut d = p.dirs.clone(); let f: Vec<_> = p.all().filter(|s| p.picked.contains(&s.path)).map(|s| s.file()).collect(); let r = d.put(f, &p.picked_dirs, to).and_then(|_| self.save(d)); let p = &mut self.v.pics; p.to = false;
        p.note = match r { Ok(()) => { p.leave(); let w = if to == folders::TOP { tr("the main list||after in") } else { p.dirs.name(to) }; if n == 1 { fill!("It is in {w} now.", w = w) } else { fill!("{n} are in {w} now.", n = n, w = w) } } Err(e) => e }; if !p.picking { p.leave(); } self.again();
    }
    /// The right button, or the key for it: what can be done with what lies there. What isn't chosen yet is chosen alone, as everywhere in Windows.
    fn offer(&mut self, l: LPARAM) -> bool {
        if self.v.menu == Some(Menu::Pics) { self.act(Act::Away); self.paint(); } let p = &self.v.pics; if self.v.page != Page::Pics || p.stage != Stage::Open || p.view.is_some() || p.asks() || p.busy || !p.known || self.v.menu.is_some() || self.shelf.band.is_some() || self.drag.is_some() { return false; }
        let key = l == -1; let hit = if key { self.items.iter().find(|i| Some(&i.act) == self.v.focus.as_ref()).map(|i| (i.r.x + self.c.px(40.0), i.r.y + i.r.h / 2, i.act.clone())) } else { let mut o = POINT { x: lo(l), y: hi(l) }; unsafe { ScreenToClient(self.h, &mut o); } self.at(o.x, o.y).map(|i| (o.x, o.y, i.act.clone())) };
        let Some((x, y, a)) = hit else { return false }; let a = match a { Act::Dir(d) | Act::Tick(d) => Act::Dir(d), Act::See(i) => Act::See(i), _ => return false }; let p = &mut self.v.pics; p.note.clear();
        if !p.took(&a) { let on = p.picking; p.leave(); p.picking = on; p.take(&[a.clone()], true); p.from = Some(a.clone()); } p.spot = Some((x, y, a)); self.v.menu = Some(Menu::Pics); self.v.hover = None; self.v.keys = key; self.v.focus = self.v.pics.offers().into_iter().next().filter(|_| key).map(|o| o.1); self.again(); true
    }
    /// The mouse goes on with the button down. A frame begins once it really moved, so a click stays a click.
    fn draw_band(&mut self, x: i32, y: i32) {
        let far = self.c.px(6.0); let s = self.v.scroll; let Some(b) = &mut self.shelf.band else { return }; let (my, y) = (y, y + s); if !b.on { if (x - b.x).abs() < far && (y - b.y).abs() < far { return; } b.on = true; self.v.pics.picking = true; self.v.pics.note.clear(); self.v.focus = None; self.v.hover = None; unsafe { SetTimer(self.h, 3, 40, None); } }
        if b.carry { let over = self.items.iter().rev().find(|i| !i.dead && i.r.has(x, my)).and_then(|i| match i.act { Act::Dir(d) | Act::Tick(d) if !self.v.pics.picked_dirs.contains(&d) => Some(d), Act::Enter(d) | Act::Put(d) => Some(d), _ => None }); self.v.pics.carry = Some((x, my, over)); return self.again(); }
        self.v.pics.band = Some([b.x, b.y, x, y]); (self.v.pics.picked, self.v.pics.picked_dirs) = b.before.clone(); let q = R::new(b.x.min(x), b.y.min(y) - s, (x - b.x).abs().max(1), (y - b.y).abs().max(1)); let t: Vec<_> = self.items.iter().filter(|i| { let o = i.whole.and(q); matches!(i.act, Act::See(_) | Act::Dir(_)) && o.w > 0 && o.h > 0 }).map(|i| i.act.clone()).collect(); self.v.pics.take(&t, true); self.again();
    }
    /// At the upper or lower edge the page moves along, faster the further out the mouse is.
    fn glide(&mut self) {
        if !self.shelf.band.as_ref().is_some_and(|b| b.on) { unsafe { KillTimer(self.h, 3); } return; } let mut p = POINT::default(); unsafe { GetCursorPos(&mut p); windows_sys::Win32::Graphics::Gdi::ScreenToClient(self.h, &mut p); } let (top, low, e) = (self.c.px(60.0), self.c.h - self.v.pics.bar(&self.c), self.c.px(30.0));
        let by = if p.y < top + e { p.y - top - e } else if p.y > low - e { p.y - low + e } else { 0 }; let to = (self.v.scroll + by.clamp(-e * 2, e * 2) / 2).clamp(0, self.v.most); if to != self.v.scroll { let d = to - self.v.scroll; self.v.scroll = to; for i in &mut self.items { if matches!(i.act, Act::See(_) | Act::Dir(_)) { i.whole.y -= d; } } self.draw_band(p.x, p.y); }
    }
    /// The button is up. Whether that was all, or it is a click on what lies there; nothing if it didn't begin on the pictures.
    fn released(&mut self, x: i32, y: i32) -> Option<bool> {
        let (on, was, tile) = self.shelf.band.as_ref().map(|b| (b.on, b.was, b.tile.clone()))?; let carry = self.v.pics.carry.is_some(); let to = self.v.pics.carry.and_then(|c| c.2); let here = self.at(x, y).filter(|i| !i.dead).map(|i| i.act.clone()); self.end_band(); if let Some(to) = to { self.put(to); return Some(true); } if carry && here == Some(Act::Move) { self.act(Act::Move); return Some(true); } let here = self.at(x, y).map(|i| i.act.clone());
        // A hand that shakes while it clicks draws no frame.
        if on && !was && here.is_some() && here == tile { self.v.pics.leave(); return Some(false); }
        // A frame around nothing, or a click beside everything: nothing is chosen any more.
        if on && !was && self.v.pics.chosen() == 0 || !on && here.is_none() && !held(VK_CONTROL) && !held(VK_SHIFT) { self.v.pics.leave(); self.v.pics.note.clear(); self.again(); } Some(on || here.is_none())
    }
    /// The button is up or taken away. Returns whether there was a frame.
    fn end_band(&mut self) -> bool { self.v.pics.band = None; self.v.pics.carry = None; let on = self.shelf.band.take().is_some_and(|b| b.on); if on { unsafe { KillTimer(self.h, 3); } self.again(); } on }
    /// Everything that was open is forgotten.
    fn shut(&mut self) { if self.shelf.secret.is_none() && self.shelf.fresh.is_none() && !self.v.pics.busy && self.v.pics.typed.iter().all(|t| t.is_empty()) { return; } self.c.unsay(); self.end_band(); if self.v.menu == Some(Menu::Pics) { self.v.menu = None; } self.shelf.film = None; self.shelf.secret = None; self.shelf.fresh = None; self.shelf.enter = false; self.shelf.turn += 1; self.v.pics.shut(); if self.shelf.file.is_none() && self.v.pics.stage == Stage::Shut { self.v.pics.stage = Stage::New; } if self.v.page == Page::Pics { self.c.pixels().fill(0); self.v.scroll = 0; self.v.focus = Some(Act::Field(Field::Word)); } self.fill(); self.again(); }
    fn go(&mut self) {
        if let (Some(f), Stage::Open) = (self.v.pics.form, &self.v.pics.stage) {
            let p = &mut self.v.pics; let mut d = p.dirs.clone(); let r = match f { Form::New => d.add(p.here, &p.typed[3]).map(Some), Form::Call(i) => d.call(i, &p.typed[3]).map(|_| None) };
            match r.and_then(|i| self.save(d).map(|_| i)) { Ok(i) => { let p = &mut self.v.pics; p.note.clear(); p.forget(); p.form = None; if p.chosen() == 0 || !p.picking { p.leave(); } self.v.focus = i.map(Act::Dir); } Err(e) => self.v.pics.note = e } return;
        }
        if self.v.pics.busy { self.shelf.enter = self.v.pics.stage == Stage::Shut; return; } self.v.pics.note.clear();
        // While one is being tried the next one can be typed: nothing of it gets lost.
        let word = if self.v.pics.stage == Stage::Shut { std::mem::take(&mut self.v.pics.typed[0]) } else { self.v.pics.typed[0].clone() };
        match &self.v.pics.stage {
            Stage::New | Stage::Change => {
                if word.chars().count() < seal::SHORTEST { self.v.pics.note = fill!("It needs at least {n} characters. A few words in a row are good, and easy to keep in mind.", n = seal::SHORTEST); return; } if word != self.v.pics.typed[1] { self.v.pics.note = tr("The two are not the same.").into(); return; }
                let old = self.shelf.file.clone().zip(self.shelf.secret.clone()); self.v.pics.busy = true; work(self.shelf.turn, move || Done::Fresh(shelf::fresh(old.as_ref().map(|o| (&o.0, &o.1)), &word)));
            }
            Stage::Show(key) => {
                if *seal::plain(key) != *seal::plain(&self.v.pics.typed[2]) { self.v.pics.note = tr("That isn't the key above. Compare it letter by letter.").into(); return; } let (Some((f, s)), Some(k)) = (self.shelf.fresh.take(), &self.shelf.keep) else { return };
                // A drive that wasn't there at the start may have brought pictures with a key of their own.
                if self.shelf.file.is_none() && !matches!(k.read(), Ok(v) if v.is_empty()) { self.find(); self.v.pics.forget(); self.v.pics.note = tr("There are locked pictures here after all. Open them with their own password.").into(); return; }
                // Only now is anything written: whoever stops before this has lost nothing.
                if let Err(e) = k.write(&f) { self.v.pics.note = e; self.shelf.fresh = Some((f, s)); return; } let first = self.shelf.file.is_none(); self.shelf.file = Some(f); self.shelf.secret = Some(s); self.shelf.sure = true; if first { self.v.set.locked = true; self.keep(); } self.v.pics.forget(); self.v.pics.stage = Stage::Open; self.v.focus = None; self.fill();
            }
            Stage::Shut => if let (false, Some(k)) = (word.is_empty(), self.shelf.keep.clone()) { self.v.pics.busy = true; work(self.shelf.turn, move || Done::In(k.open(&word).map(|o| o.map(|(k, s, bad)| (k, Arc::new(s), bad))))); },
            _ => {}
        }
    }
    /// A thread is done with something.
    fn done(&mut self) {
        let all = std::mem::take(&mut *lock(&DONE)); for (turn, d) in all { if turn != self.shelf.turn { continue; } self.v.pics.busy = false; match d {
            Done::Fresh(Ok((k, s, r))) => { self.shelf.fresh = Some((k, s)); self.v.pics.forget(); self.v.pics.stage = Stage::Show(r); self.v.focus = Some(Act::Field(Field::Back)); }
            Done::Fresh(Err(e)) | Done::In(Err(e)) => self.v.pics.note = e,
            Done::In(Ok(None)) => { self.v.pics.note = tr("That opens nothing. Capital and small letters count.").into(); if std::mem::take(&mut self.shelf.enter) && !self.v.pics.typed[0].is_empty() { self.go(); } }
            Done::In(Ok(Some((k, s, bad)))) => {
                self.v.pics.forget(); self.shelf.enter = false; self.shelf.secret = Some(s); self.shelf.last = Instant::now();
                // Both copies as they should be. If none is, only a new password makes a whole one again.
                if bad { self.shelf.sure = false; self.v.pics.stage = Stage::Change; self.v.pics.note = tr("Something changed the key file. The pictures from before are still there, but some taken since then may not open. Choose a password anew, so that the file is whole again.").into(); self.v.focus = Some(Act::Field(Field::Word)); } else { if let Some(o) = self.shelf.keep.as_ref().filter(|o| o.at.iter().any(|p| std::fs::read_to_string(p).ok().and_then(|s| KeyFile::read(&s).ok()).as_ref() != Some(&k))) { if let Err(e) = o.write(&k) { self.v.pics.note = e; } } self.shelf.sure = true; self.v.pics.stage = Stage::Open; self.v.focus = None; self.v.keys = false; }
                self.shelf.file = Some(k); self.fill();
            }
            Done::List(v, bad, d) => {
                let p = &mut self.v.pics; let at = p.view.and_then(|i| p.list.get(i)).map(|s| s.path.clone()); let first = !p.known;
                // Read once: from then on what is known here is newer than what a thread read.
                if first { p.known = true; match d { Ok(d) => p.dirs = d, Err(e) => { p.note = e; self.shelf.torn = true; } } }
                p.bad = bad; p.list.clear(); p.rest.clear(); p.arrange(v); let there: std::collections::HashSet<_> = p.list.iter().map(|s| s.path.clone()).collect(); p.picked.retain(|f| there.contains(f));
                p.view = at.and_then(|a| p.list.iter().position(|s| s.path == a)); if p.view.is_none() { p.film = None; self.shelf.film = None; }
            }
            Done::Out(r) => self.v.pics.note = match r { Ok(p) => fill!("An ordinary copy that everybody can read is now in {folder}.", folder = p.parent().unwrap_or(&p).display()), Err(e) => e },
            Done::Bin(n, gone, d) => {
                let gone: std::collections::HashSet<_> = gone.into_iter().collect(); let v = &mut self.v.pics; v.list.retain(|s| !gone.contains(&s.path)); v.rest.retain(|s| !gone.contains(&s.path)); v.picked.retain(|f| !gone.contains(f)); let full = gone.len() == n;
                // A folder goes only when everything in it went.
                let mut no = None; if full && !d.is_empty() { v.picked_dirs.clear(); let mut f = v.dirs.clone(); f.drop(&d); no = self.save(f).err(); } else { v.arrange(vec![]); } let v = &mut self.v.pics; if v.chosen() == 0 || !v.picking { v.leave(); } let left = v.list.len();
                if let Some(i) = v.view { if left == 0 { self.act(Act::All); } else { self.see(i.min(left - 1)); } }
                self.v.pics.note = no.unwrap_or_else(|| match (n, gone.len()) { (0, _) => tr("Gone. There was nothing in it.").into(), (1, 1) => tr("It is in Windows' Recycle Bin, still locked.").into(), (1, _) => tr("It couldn't be put into the bin.").into(), (n, g) if n == g => fill!("{n} are in Windows' Recycle Bin, still locked.", n = g), (n, g) => fill!("{n} are in the bin, {m} couldn't be put there.", n = g, m = n - g) });
            }
        } } self.again();
    }
    fn see(&mut self, i: usize) {
        self.shelf.film = None; let p = &mut self.v.pics; (p.film, p.big) = (None, None); p.note.clear(); if i >= p.list.len() { p.view = None; return; } p.view = Some(i); self.v.scroll = 0; if !p.list[i].front.video { self.v.focus = None; return; } self.v.focus = Some(Act::Play);
        let f = self.shelf.secret.as_ref().and_then(|s| shelf::stream(&p.list[i].path, s).ok()).and_then(|f| Player::new(self.h, &f, false, || post(WM_PLAY)).ok()); if f.is_none() { p.note = tr("This video can't be played.").into(); } self.shelf.film = f;
    }
    /// The video moved on.
    fn film(&mut self) { let Some(f) = &self.shelf.film else { unsafe { KillTimer(self.h, 2); } return; }; f.rest(); let (at, long) = f.time(); let on = f.plays(); if on { self.shelf.last = Instant::now(); unsafe { SetTimer(self.h, 2, 200, None); } } else { unsafe { KillTimer(self.h, 2); } } if f.bad() { let s = tr("This video can't be played."); if self.v.pics.note != s { self.v.pics.note = s.into(); } } self.v.pics.film = Some((on, at, long, f.ready() && !f.bad())); self.again(); }
    /// Small and large pictures, as large as they are needed now. One that can't be read stays empty. Returns whether to draw again.
    fn ready(&mut self, need: &page::Need) -> bool {
        let none = || shelf::Pic { w: 0, h: 0, px: vec![] }; let p = &mut self.v.pics; // Those far away from here are let go of.
        if let Some(n) = need.first().filter(|_| p.small.len() > 400) { let n = n.0; p.small.retain(|i, _| i.abs_diff(n) < 200); }
        let todo: Vec<_> = need.iter().filter_map(|(i, w, h)| Some((*i, *w, (*h)?, &p.list.get(*i)?.front.thumb))).collect();
        for (i, w, o) in shelf::side_by_side(todo, |(i, w, h, b)| (i, w, shelf::decode(b, w, h).ok())) { p.small.insert(i, (w, Rc::new(o.unwrap_or_else(none)))); }
        if let [(i, w, None), (_, h, None)] = need[..] { let Some(s) = p.list.get(i) else { return false }; let o = if s.front.video { shelf::decode(&s.front.thumb, w, h).ok() } else { self.shelf.secret.as_ref().and_then(|k| shelf::bytes(&s.path, k).ok()).and_then(|b| shelf::decode(&b, w, h).ok()) }; if o.is_none() && !s.front.video { p.note = tr("It was damaged or changed, and can't be shown.").into(); } p.big = Some((i, w, h, Rc::new(o.unwrap_or_else(none)))); } true
    }
    /// Asked at every key and whenever the window comes to the front: it can be switched on anywhere.
    fn caps(&mut self) { let on = unsafe { GetKeyState(VK_CAPITAL as i32) } & 1 != 0; if on != self.v.pics.caps { self.v.pics.caps = on; self.again(); } }
    /// Nothing can be typed now.
    fn held(&self) -> bool { self.v.pics.busy && self.v.pics.stage != Stage::Shut }
    /// One more letter into the field that the keyboard stands in.
    fn letter(&mut self, c: u16) {
        let Some(Act::Field(f)) = self.v.focus else { return }; if self.held() || !self.items.iter().any(|i| i.act == Act::Field(f)) { return; } let s = &mut self.v.pics.typed[f as usize]; if s.capacity() < 800 { let mut n = Zeroizing::new(String::with_capacity(800)); n.push_str(s); *s = n; } let half = std::mem::take(&mut self.shelf.half);
        match c { 8 => { s.pop(); } 0x7f => s.clear(), 22 => { let t = unsafe { pasted(self.h) }; s.extend(t.trim_matches(['\r', '\n']).chars().filter(|c| !c.is_control())); } c if c < 32 => return, c if (0xd800..0xdc00).contains(&c) => { self.shelf.half = c; return; } c => for o in char::decode_utf16([half, c].into_iter().filter(|c| *c != 0)).flatten() { s.push(o); } }
        // Long enough for every sentence, and never endless.
        while s.chars().count() > 200 { s.pop(); } self.again();
    }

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
    fn slide(&mut self, x: i32) { if let Some((a, r)) = self.drag.clone() { let p = page::part(&self.c, r, x); let Act::Hand(k) = a else { if let Some(f) = &self.shelf.film { f.go(f.time().1 * p.clamp(0.0, 1.0) as f64); self.film(); } return; }; if let Some(o) = self.knob(k) { let v = o.at(p); if o.auto || v != o.now { self.hand(k, Some(v)); } } } }
    fn shoot(&mut self) {
        let Some(c) = &self.cam else { return }; if self.ending || self.v.live.told.frame.is_none() || self.v.live.mode == Mode::Code { return; }
        if self.v.live.told.since.is_some() { c.stop(); } else if self.due.take().is_some() { self.v.live.count = None; }
        else if self.v.set.timer > 0 { self.due = Some(Instant::now() + Duration::from_secs(self.v.set.timer as u64)); self.v.live.count = Some(self.v.set.timer as u32); unsafe { SetTimer(self.h, 1, 100, None); } } else { self.take(); }
    }
    fn take(&mut self) {
        let (Some(c), Some(d)) = (&self.cam, cam::folder()) else { return };
        // Locked, or not at all: never open by mistake.
        let key = if !self.v.locks() { None } else if let Some(f) = self.shelf.file.as_ref().filter(|_| self.shelf.sure) { Some(f.public) } else { c.refuse(tr("Nothing was saved, because the key file can't be trusted. Look at the Pictures page.")); return; }; let d = if key.is_some() { shelf::dir(&d) } else { d }; let to = |path| cam::To { path, key };
        match self.v.live.mode { Mode::Video => c.record(to(cam::free(&d, "mp4")), self.v.set.sound && self.v.can(1)), Mode::Burst => c.burst(to(cam::burst(&d)), self.v.set.burst as u32, self.v.set.png), Mode::Lapse => c.lapse(to(cam::free(&d, "mp4")), Duration::from_secs(self.v.set.every as u64)), Mode::Code => {} m => { let png = self.v.set.png; let f = to(cam::free(&d, if png { "png" } else { "jpg" })); if m == Mode::Sheet { c.sheet(f, png); } else { c.photo(f, png); } self.v.live.flash = true; self.flash = Some(Instant::now()); unsafe { SetTimer(self.h, 1, 100, None); } } }
    }
    fn tick(&mut self) {
        let now = Instant::now(); if self.flash.is_some_and(|f| now - f > Duration::from_millis(120)) { self.flash = None; self.v.live.flash = false; }
        if let Some(d) = self.due { if now >= d { self.due = None; self.v.live.count = None; self.take(); self.again(); } else { self.v.live.count = Some((d - now).as_millis().div_ceil(1000) as u32); } }
        if self.due.is_none() && self.flash.is_none() { unsafe { KillTimer(self.h, 1); } }
    }
    /// Looks for a sheet or a code in the picture, one after the other and a few times a second, on a thread of its own.
    fn seek(&mut self) {
        let m = self.v.live.mode; if !matches!(m, Mode::Sheet | Mode::Code) || self.v.live.told.frame.is_none() { self.v.live.frame = None; return; }
        if let Some((of, f, s)) = lock(&FOUND).take() { if of == m { if m == Mode::Sheet && f.is_some() != self.v.live.frame.is_some() { self.again(); } self.v.live.frame = f; if let Some(s) = s.filter(|s| *s != self.v.live.code) { self.v.live.code = s; self.again(); } } }
        if SEEKS.load(SeqCst) || self.sought.elapsed() < Duration::from_millis(120) { return; } let Some(f) = self.v.live.told.frame.clone() else { return }; SEEKS.store(true, SeqCst); self.sought = Instant::now();
        std::thread::spawn(move || { let r = std::panic::catch_unwind(|| if m == Mode::Sheet { (m, paper::find(&f), None) } else { match code::read(&f.b, f.w, f.h) { Some((s, q)) => (m, Some(q), Some(code::clean(&s)).filter(|s| !s.is_empty())), None => (m, None, None) } }); *lock(&FOUND) = r.ok(); SEEKS.store(false, SeqCst); });
    }
    /// The camera said something.
    fn frame(&mut self) {
        FRAME.store(false, SeqCst); let Some(c) = &self.cam else { return }; let mut t = c.told(); let over = t.over; if self.ending { t.frame = None; } t.saved = t.saved.or(self.v.live.told.saved.take());
        let l = &mut self.v.live; let what = |t: &cam::Told| (t.frame.is_some(), t.sizes.len(), t.size, t.since.is_some(), t.fault, t.saved.clone(), t.knobs.clone()); let old = (what(&l.told), l.fault); let first = old.0.5.is_none() && t.saved.is_some(); l.long = t.since.map(|s| s.elapsed().as_secs()); l.told = t; let more = old.0.5 != self.v.live.told.saved; if more && self.v.locks() { self.fill(); }
        // Written down at once: after a crash the next start puts it back. Before the camera has said its name nothing is known.
        if !self.v.live.told.name.is_empty() { let (n, w) = (self.v.live.told.name.clone(), self.v.live.told.owed.clone()); let was = self.v.set.owed.iter().find(|o| o.0 == n).map(|o| &o.1); if was.map_or(!w.is_empty(), |o| *o != w) && (over || self.v.live.told.frame.is_some()) { self.v.set.owed.retain(|o| o.0 != n); if !w.is_empty() { self.v.set.owed.push((n, w)); } self.keep(); } }
        let l = &mut self.v.live; if over { l.long = None; self.cam = None; if !std::mem::take(&mut self.ending) { self.v.live.armed = false; self.due = None; self.v.live.count = None; if self.v.can(0) { self.v.live.fault = self.v.live.told.fault; } } self.tend(); return self.again(); }
        self.seek();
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
        let at = self.v.focus.as_ref().and_then(|f| order.iter().position(|i| i.act == *f)); let to = match at { None => if back { n - 1 } else { 0 }, Some(i) => (i + if back { n - 1 } else { 1 }) % n }; let i = order[to]; self.v.focus = Some(i.act.clone());
        // What lies further up or down comes into sight.
        let (top, r) = (self.c.px(60.0), i.whole); if self.v.menu.is_none() && r.x >= self.c.px(170.0) && !matches!(i.act, Act::Min | Act::Max | Act::Quit) { let d = self.c.px(12.0); if r.y < top { self.v.scroll += r.y - top - d; } else if r.bottom() > self.c.h - self.v.pics.bar(&self.c) { self.v.scroll += (r.bottom() - self.c.h + self.v.pics.bar(&self.c) + d).min(r.y - top); } self.v.scroll = self.v.scroll.clamp(0, self.v.most); } self.again();
    }
    /// What the lock's answer can change on the page. The same again isn't drawn again.
    fn seen(&self) -> (String, [(bool, u32, u32); 2], usize, Option<sekisho::gate::Past>, String) { (page::state(&self.v).1, self.v.lock.unwrap_or_default().map(|s| (s.open, s.held, s.on)), self.v.past.len(), self.v.past.last().copied(), self.v.say.clone()) }
    fn heard(&mut self) {
        let seen = self.seen(); let was = self.v.open(); let could = self.v.can(0); let before = self.v.lock; let new = lock(&SAID).as_deref().and_then(page::stands);
        // One answer that is late says nothing: it may just be switching. Three in a row do.
        let runs = service::number().is_some(); self.missed = if new.is_some() { 0 } else { self.missed + 1 }; if new.is_some() || self.missed >= 3 || !runs || sekisho::win::now().saturating_sub(HEARD.load(SeqCst)) > OLD { if new.is_none() && (self.v.lock.is_some() || self.v.early) { note(Problem::GateSilent, Detail::None); } if new != self.v.lock { self.v.part = record::all().iter().any(|(i, k)| *k == sekisho::gate::Kind::Microphone && sekisho::win::devices::part(i)); } self.v.lock = new; self.v.early = new.is_none() && runs; } let l = self.v.lock.unwrap_or_default();
        // Closed again: nothing starts by itself when somebody opens it the next time.
        let can = self.v.can(0); if could && !can { self.v.live.armed = false; } if !can { self.v.live.fault = None; } self.tend();
        who::LISTEN.store(self.v.lock.is_none() || l[1].open, SeqCst); let open = self.v.open();
        // Only at the moment it goes off: whoever comes later counts again.
        if before.is_none_or(|b| b[0].on > 0) && self.v.lock.is_some_and(|l| l[0].on == 0) && who::cut() { self.who(); }
        let how = |l: Option<[page::Stand; 2]>| l.map(|l| l.map(|s| (s.open, s.held, s.on))); if how(before) != how(self.v.lock) || self.v.page == Page::Past { let stuck = |v: &[sekisho::gate::Past]| v.iter().filter(|e| e.what == sekisho::gate::What::Stuck).map(|e| e.at).max(); let old = stuck(&self.v.past); self.v.past = record::past(); if stuck(&self.v.past) > old { note(Problem::GateStuck, Detail::None); } }
        if open && !was { self.warned = false; } if open != self.tray { self.sign(open); }
        if open {
            self.tip(); let left = l.iter().filter(|s| s.open).map(|s| s.left).min().unwrap_or(0); if left > 180 { self.warned = false; }
            if left <= 120 && !self.warned && (self.cam.is_some() || self.v.uses.iter().any(|u| u.to.is_none())) { self.warned = true; self.balloon(tr("The gate closes in 2 minutes"), tr("To go on, open it again in Sekisho. Nothing is cut off until then.")); }
        }
        if open { self.strict(); } else if let Some(n) = self.out.take_if(|_| self.v.lock.is_some()) { self.v.say = fill!("Closed, because a program joined that you don't know: {name}", name = n); }
        if self.shelf.last.elapsed() > AWAY { if self.shelf.secret.is_some() { self.shut(); } else if self.v.pics.stage == Stage::Shut && !self.v.pics.typed[0].is_empty() { self.v.pics.forget(); self.again(); } }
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
            let what = match (h.camera, h.microphone) { (true, true) => fill!("{name} uses the camera and microphone now.", name = h.name), (true, _) => fill!("{name} uses the camera now.", name = h.name), _ => fill!("{name} uses the microphone now.", name = h.name) };
            if !self.v.set.strict { self.balloon(tr("A program you don't know"), &format!("{what}\n{}", page::shown(&h.path))); }
        }
        self.strict();
        self.v.blind = who::blind(); if went || !new.is_empty() { let n = self.v.uses.len().saturating_sub(400); self.v.uses.drain(..n); store::save("used.txt", &store::lines(&self.v.uses)); } self.again();
    }

    /// Asked at every look and not only when somebody comes: nobody gets in by going and coming back.
    /// That it is closed is only said once the gate says so.
    fn strict(&mut self) { if let Some(n) = store::stranger(&self.v.set, &self.v.uses) { close(true, true); if self.out.as_ref() != Some(&n) { self.balloon(tr("The gate is closing"), &fill!("{name} used it, and you don't know it.", name = n)); self.v.say = fill!("Closing, because a program joined that you don't know: {name}", name = n); self.out = Some(n); } } }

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

/// The text that was copied last.
unsafe fn copied(h: HWND, s: &str) -> bool { use windows_sys::Win32::System::{DataExchange::*, Memory::*};
    let w = wide(&s.replace('\n', "\r\n")); if OpenClipboard(h) == 0 { return false; } EmptyClipboard(); let g = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2); let mut ok = false;
    if !g.is_null() { let p = GlobalLock(g) as *mut u16; if !p.is_null() { std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len()); GlobalUnlock(g); ok = !SetClipboardData(13, g).is_null(); } } CloseClipboard(); ok
}
unsafe fn pasted(h: HWND) -> Zeroizing<String> { use windows_sys::Win32::System::{DataExchange::*, Memory::*}; let mut o = Zeroizing::new(String::new()); if OpenClipboard(h) == 0 { return o; } let d = GetClipboardData(13); if !d.is_null() { let p = GlobalLock(d) as *const u16; if !p.is_null() { let most = GlobalSize(d) / 2; let n = (0..most.min(400)).take_while(|i| *p.add(*i) != 0).count(); *o = String::from_utf16_lossy(std::slice::from_raw_parts(p, n)); GlobalUnlock(d); } } CloseClipboard(); o }
/// As in every password field each key is the letter on it, also with Japanese or Chinese input. Only the name of a folder may be written with it.
fn ime(h: HWND, on: bool) { use windows_sys::Win32::UI::Input::Ime::*; unsafe { ImmAssociateContextEx(h, null_mut(), if on { IACE_DEFAULT } else { 0 }); } }
fn held(k: u16) -> bool { unsafe { GetKeyState(k as i32) < 0 } }
fn lo(l: LPARAM) -> i32 { l as i16 as i32 } fn hi(l: LPARAM) -> i32 { (l >> 16) as i16 as i32 }
unsafe fn show(h: HWND) { if IsIconic(h) != 0 { ShowWindow(h, SW_RESTORE); } else { ShowWindow(h, SW_SHOW); } SetForegroundWindow(h); }
/// Now, or as soon as the window is done with what it does.
fn shut() { if with(App::shut).is_none() { post(WM_SHUT); } }
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if matches!(m, WM_KEYDOWN | WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_MOUSEWHEEL | WM_CHAR) || (m == access::WM_ACCESS && w != access::LOOK) { with(|a| a.shelf.last = Instant::now()); }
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
        WM_MOUSEMOVE => { with(|a| { if a.drag.is_some() { return a.slide(lo(l)); } if a.shelf.band.is_some() { return a.draw_band(lo(l), hi(l)); } let n = a.at(lo(l), hi(l)).map(|i| i.act.clone()); if a.v.hover != n { a.v.hover = n; a.again(); } if !a.inside { a.inside = true; let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }; TrackMouseEvent(&mut t); } }); return 0; }
        WM_MOUSELEAVE | WM_NCMOUSELEAVE => { with(|a| { a.inside = false; a.v.hover = None; a.again(); }); }
        WM_LBUTTONDOWN => { with(|a| { if let Some((k @ (Act::Hand(_) | Act::Seek), r)) = a.at(lo(l), hi(l)).map(|i| (i.act.clone(), i.r)) { a.drag = Some((k.clone(), r)); a.v.keys = false; a.v.focus = Some(k); SetCapture(h); a.slide(lo(l)); }
            else if a.v.page == Page::Pics && a.v.menu.is_none() && a.v.pics.stage == Stage::Open && a.v.pics.view.is_none() && lo(l) >= a.c.px(170.0) && (a.c.px(60.0)..a.c.h - a.v.pics.bar(&a.c)).contains(&hi(l)) && !a.v.pics.asks() && a.at(lo(l), hi(l)).is_none_or(|i| matches!(i.act, Act::See(_) | Act::Dir(_))) { let carry = a.v.pics.picking && !held(VK_CONTROL) && !held(VK_SHIFT) && a.at(lo(l), hi(l)).is_some_and(|i| a.v.pics.took(&i.act)); a.shelf.band = Some(Band { x: lo(l), y: hi(l) + a.v.scroll, on: false, before: (a.v.pics.picked.clone(), a.v.pics.picked_dirs.clone()), carry, was: a.v.pics.picking, tile: a.at(lo(l), hi(l)).map(|i| i.act.clone()) }); SetCapture(h); } }); return 0; }
        WM_CAPTURECHANGED => { with(|a| { a.drag = None; a.end_band(); }); return 0; }
        WM_LBUTTONUP => { if let Some(done) = with(|a| a.released(lo(l), hi(l))).flatten() { ReleaseCapture(); if done { return 0; } }
            if with(|a| { let (x, y, n) = (lo(l), hi(l), a.c.px(8.0)); let twice = a.shelf.entered.take().is_some_and(|e| e.0.elapsed().as_millis() < GetDoubleClickTime() as u128 && (e.1 - x).abs() < n && (e.2 - y).abs() < n); if !twice && a.at(x, y).is_some_and(|i| matches!(i.act, Act::Dir(_) | Act::Enter(_))) { a.shelf.entered = Some((Instant::now(), x, y)); } twice }).unwrap_or(false) { return 0; } if with(|a| a.drag.take().is_some()).unwrap_or(false) { ReleaseCapture(); return 0; } let c = with(|a| { a.v.keys = false; let x = a.at(lo(l), hi(l)).map(|i| i.act.clone()); x.and_then(|x| { a.v.focus = Some(x.clone()); a.act(x) }) }).flatten(); if let Some(c) = c { PostMessageW(h, WM_SYSCOMMAND, c as usize, 0); } return 0; }
        WM_CONTEXTMENU => if with(|a| a.offer(l)).unwrap_or(false) { return 0; },
        // The mouse's own button for going back.
        WM_XBUTTONUP if w >> 16 & 1 != 0 => { if with(|a| a.v.page == Page::Pics && a.v.menu.is_none() && a.v.pics.stage == Stage::Open && (a.v.pics.view.is_some() || a.v.pics.asks() || a.v.pics.here != folders::TOP)).unwrap_or(false) { SendMessageW(h, WM_KEYDOWN, VK_ESCAPE as usize, 0); } return 1; }
        WM_MOUSEWHEEL => { with(|a| { if a.v.menu.is_none() { let d = (w >> 16) as i16 as i32 * a.c.px(100.0) / 120; a.roll(-d); } }); return 0; }
        WM_KEYDOWN => { let c = with(|a| { a.caps(); let page = a.c.h - a.c.px(120.0); match w as u16 {
            VK_TAB => a.step(GetKeyState(VK_SHIFT as i32) < 0), VK_DOWN | VK_UP if a.v.menu.is_some() => a.step(w as u16 == VK_UP),
            // A space belongs to what is typed.
            VK_SPACE if matches!(a.v.focus, Some(Act::Field(_))) => {} VK_RETURN if matches!(a.v.focus, Some(Act::Field(_))) => return a.act(Act::Go),
            VK_RETURN | VK_SPACE => if let Some(x) = a.v.focus.clone() { if a.items.iter().any(|i| i.act == x && !i.dead) { a.v.keys = true; return a.act(x); } },
            VK_LEFT | VK_RIGHT if matches!(a.v.focus, Some(Act::Hand(_))) => if let Some(Act::Hand(k)) = a.v.focus { if let Some(o) = a.knob(k) { a.v.keys = true; a.hand(k, Some(o.next(w as u16 == VK_RIGHT))); } },
            VK_LEFT | VK_RIGHT if a.v.page == Page::Pics && a.v.pics.view.is_some() => { let on = w as u16 == VK_RIGHT; if let (Some(Act::Seek), Some(f)) = (&a.v.focus, &a.shelf.film) { a.v.keys = true; f.go(f.time().0 + if on { 5.0 } else { -5.0 }); a.film(); } else { a.act(Act::Step(!on)); } }
            0x41 if GetKeyState(VK_CONTROL as i32) < 0 && a.v.page == Page::Pics && a.v.pics.stage == Stage::Open && a.v.pics.view.is_none() && a.v.menu.is_none() && !a.v.pics.asks() => { a.v.pics.picked.clear(); a.v.pics.picked_dirs.clear(); a.act(Act::Many); }
            VK_DELETE if a.v.page == Page::Pics && a.v.pics.stage == Stage::Open && !a.v.pics.asks() => { a.act(Act::Bin); }
            VK_ESCAPE if a.v.menu.is_none() && a.v.page == Page::Pics => { if a.v.pics.view.is_some() { a.act(Act::All); } else if a.v.pics.asks() { a.act(Act::Cancel); } else if a.v.pics.picking { if !a.end_band() { a.act(Act::Pick); } } else if a.v.pics.stage == Stage::Open && a.v.pics.here != folders::TOP { let up = a.v.pics.dirs.up(a.v.pics.here); a.act(Act::Enter(up)); } else if matches!(a.v.pics.stage, Stage::Change | Stage::Show(_)) && !a.v.pics.busy { a.act(Act::Cancel); } }
            VK_ESCAPE => { a.act(Act::Away); } k => { let d = match k { VK_DOWN => a.c.px(60.0), VK_UP => -a.c.px(60.0), VK_NEXT => page, VK_PRIOR => -page, VK_HOME => -1 << 24, VK_END => 1 << 24, _ => 0 }; if d != 0 && a.v.menu.is_none() { a.roll(d); } }
        } None }).flatten(); if let Some(c) = c { PostMessageW(h, WM_SYSCOMMAND, c as usize, 0); } return 0; }
        WM_CHAR => { with(|a| a.letter(w as u16)); return 0; }
        access::WM_ACCESS => { let c = with(|a| match w {
            access::LOOK => { a.c.told = Some(vec![]); let d = page::draw(&mut a.c, &a.v); (a.items, a.pic) = (d.items, d.pic); let t = page::tree(&mut a.c, &a.v, &a.items); access::looked(Some(t)); None }
            access::PRESS | access::MORE => { let x = a.items.iter().find(|i| access::id(&i.act) == l as u64 && !i.dead).map(|i| i.act.clone()); x.and_then(|x| { a.v.focus = Some(x.clone()); a.act(x) }) }
            access::FOCUS => { if let Some(x) = a.items.iter().find(|i| access::id(&i.act) == l as u64).map(|i| i.act.clone()) { a.v.focus = Some(x); a.again(); } None }
            access::WRITE => { let t = access::text(); let x = a.items.iter().find(|i| access::id(&i.act) == l as u64).map(|i| i.act.clone()); if let (Some(Act::Field(f)), false) = (&x, a.held()) { a.v.pics.typed[*f as usize] = t.chars().filter(|c| !c.is_control()).take(200).collect::<String>().into(); a.v.focus = x; a.again(); return None; } if let (Some(Act::Seek), Ok(n), Some(f)) = (&x, t.trim().parse::<f64>(), &a.shelf.film) { f.go(f.time().1 * n / 100.0); a.film(); return None; } if let (Some(Act::Hand(k)), Ok(n)) = (x, t.trim().parse::<f32>()) { if let Some(o) = a.knob(k) { a.hand(k, Some(o.at(n / 100.0))); } } None } _ => None
        }); if c.is_none() { access::looked(None); } if let Some(Some(c)) = c { PostMessageW(h, WM_SYSCOMMAND, c as usize, 0); } return 0; }
        WM_LOCK => { with(App::heard); return 0; } WM_WHO => { with(App::who); return 0; } WM_FRAME => { if with(App::frame).is_none() { FRAME.store(false, SeqCst); } return 0; } WM_TIMER => { with(match w { 2 => App::film, 3 => App::glide, _ => App::tick }); return 0; } WM_PICS => { if with(App::done).is_none() { post(WM_PICS); } return 0; } WM_PLAY => { with(App::film); return 0; }
        // Windows was locked, or the PC goes to sleep.
        0x2b1 if w == 7 => { shut(); return 0; } WM_POWERBROADCAST if w == 4 => shut(), WM_SHUT => { shut(); return 0; }
        WM_ASKED => { with(|a| { a.v.asking = false; a.v.say = std::mem::take(&mut *lock(&ASKED)); if !a.v.say.is_empty() && !a.v.can(0) { a.v.live.armed = false; } a.again(); }); return 0; }
        WM_SHOW => { show(h); return 0; }
        WM_ENDSESSION if w != 0 => { with(App::let_go); problems::finish(); }
        WM_TRAY => { if matches!(l as u32 & 0xffff, WM_LBUTTONUP | WM_RBUTTONUP | NIN_BALLOONUSERCLICK) { show(h); } return 0; }
        WM_ACTIVATE => { with(App::caps); access::front(); }
        WM_SETTINGCHANGE => { with(|a| { a.look(); a.again(); }); }
        WM_ERASEBKGND => return 1,
        WM_PAINT => { let mut p = std::mem::zeroed(); BeginPaint(h, &mut p); with(|a| { a.rolling(); a.paint(); if a.rolls.is_some() { a.again(); } }); EndPaint(h, &p); return 0; }
        WM_SIZE => { with(|a| { a.tend(); a.paint(); }); return 0; }
        WM_DPICHANGED => { with(|a| a.c.set_scale((w & 0xffff) as f32 / 96.0)); let r = &*(l as *const RECT); SetWindowPos(h, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); return 0; }
        WM_GETMINMAXINFO => { let d = GetDpiForWindow(h) as i32; (*(l as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 760 * d / 96, y: 560 * d / 96 }; return 0; }
        // While it is open somebody has to keep an eye on it: then only the window goes, and the sign in the corner stays.
        WM_CLOSE => { if w == 0 && with(|a| a.v.open()).unwrap_or(false) { ShowWindow(h, SW_HIDE); with(App::dark); shut(); return 0; } DestroyWindow(h); return 0; }
        WM_DESTROY => { access::close(h); with(|a| { a.shelf.film = None; a.shelf.secret = None; a.let_go(); if a.tray { a.sign(false); } if a.v.open() && a.v.set.strict { service::close(true, true); } let t = unix(); for u in &mut a.v.uses { u.to.get_or_insert(t); } store::save("used.txt", &store::lines(&a.v.uses)); }); PostQuitMessage(0); return 0; }
        _ => {}
    }
    DefWindowProcW(h, m, w, l)
}

fn main() { unsafe {
    // The setup and the uninstaller are this same program, and so is their part with Windows' yes.
    // It may lie among downloads, where anybody can put a file beside it: from now on Windows looks for its parts in System32 only.
    let args: Vec<String> = std::env::args().skip(1).collect(); SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32); if let Some(c) = install::from_args(&args) { std::process::exit(c as i32); }
    if let Some(w) = std::env::current_exe().ok().and_then(|e| install::way(&args, &e)) { std::process::exit(setup_window::run(w, args.iter().any(|a| a == "--quiet")) as i32); }
    // One is enough: a second start brings the first to the front.
    let (n, c) = (wide("Local\\SekishoWindow"), wide(CLASS)); let one = CreateMutexW(null(), 0, n.as_ptr()); if !one.is_null() && GetLastError() == ERROR_ALREADY_EXISTS { let h = FindWindowW(c.as_ptr(), null()); if !h.is_null() { let mut p = 0; GetWindowThreadProcessId(h, &mut p); AllowSetForegroundWindow(p); PostMessageW(h, WM_SHOW, 0, 0); } return; }
    let me = GetModuleHandleW(null()); let d = GetDpiForSystem() as i32; let big = icon(32 * d / 96); let small = icon(16 * d / 96);
    let k = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, style: 0, lpfnWndProc: Some(proc), cbClsExtra: 0, cbWndExtra: 0, hInstance: me, hIcon: big, hCursor: LoadCursorW(null_mut(), IDC_ARROW), hbrBackground: null_mut(), lpszMenuName: null(), lpszClassName: c.as_ptr(), hIconSm: small }; RegisterClassExW(&k);
    let mut s = RECT::default(); SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut s as *mut RECT as _, 0); let (sw, st) = (s.right - s.left, s.bottom - s.top);
    // In the middle, and never larger than the screen.
    let (title, w, t) = (wide("Sekisho"), (1280 * d / 96).min(sw), (800 * d / 96).min(st)); let h = CreateWindowExW(0, c.as_ptr(), title.as_ptr(), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, s.left + (sw - w) / 2, s.top + (st - t) / 2, w, t, null_mut(), null_mut(), me, null()); if h.is_null() { return; }
    WINDOW.store(h as isize, SeqCst); let mut v = View::new(here); v.set = store::Set::read(&store::load("settings.txt")); choose(v.set.lang); v.uses = store::uses(&store::load("used.txt")); v.past = record::past();
    // Never with an administrator's rights: then somebody else could lead the file elsewhere.
    if let Some(d) = std::env::var_os("LOCALAPPDATA").filter(|_| !sekisho::win::with_rights()) { if problems::start(&std::path::Path::new(&d).join("Sekisho").join("Problems")) { v.say = tr("Sekisho ended without closing the last time. Settings, Problems shows what is known about it.").into(); } } v.trouble = page::trouble::ask();
    let mut a = App { c: Canvas::new(GetDpiForWindow(h) as f32 / 96.0), v, items: vec![], h, tray: false, icon: small, warned: false, now: vec![], inside: false, missed: 0, out: None, sought: Instant::now(), minute: 0, cam: None, ending: false, pic: None, due: None, flash: None, drag: None, rolls: None, under: false, shelf: Shelf { keep: None, file: None, sure: false, secret: None, fresh: None, film: None, turn: 0, last: Instant::now(), back: 0, half: 0, enter: false, band: None, entered: None, torn: false, ime: false } }; a.look(); a.find(); APP.with(|x| *x.borrow_mut() = Some(a));
    // The shadow and the round corners stay Windows' own.
    let e = MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 1, cyBottomHeight: 0 }; DwmExtendFrameIntoClientArea(h, &e); SetWindowPos(h, null_mut(), 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER); ShowWindow(h, SW_SHOW);
    ime(h, false); windows_sys::Win32::System::RemoteDesktop::WTSRegisterSessionNotification(h, 0); keep_asking(); who::watch(|| post(WM_WHO));
    let mut m = std::mem::zeroed(); while GetMessageW(&mut m, null_mut(), 0, 0) > 0 { TranslateMessage(&m); DispatchMessageW(&m); }
    APP.with(|x| *x.borrow_mut() = None); problems::finish();
} }

