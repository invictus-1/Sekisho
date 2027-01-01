// SPDX-License-Identifier: GPL-3.0-only

//! The setup's own small window, and the setup without one (`--quiet`, how the hub runs it).
use crate::{access, gfx::Canvas, install::{self, Way}, page::{self, setup_page::{At, Do, Setup, SIZE}, Act, Item, View}, store::{self, Look}}; use sekisho::win::wide; use std::{cell::RefCell, ptr::{null, null_mut}, sync::Mutex};
use windows_sys::Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW}, UI::{Controls::{MARGINS, WM_MOUSELEAVE}, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

const WM_NEWS: u32 = WM_APP + 1;
/// What the thread that installs says: how far it is, or how it ended.
enum News { Step(usize), End(Option<u32>, /** Something is still on though its gate is closed. */ bool) }
static NEWS: Mutex<Vec<News>> = Mutex::new(vec![]);
struct App { c: Canvas, v: View, s: Setup, items: Vec<Item>, h: HWND, inside: bool }
thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }
fn with<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> { APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f))) }
fn news(h: isize, n: News) { NEWS.lock().unwrap_or_else(|e| e.into_inner()).push(n); unsafe { PostMessageW(h as HWND, WM_NEWS, 0, 0); } }

impl App {
    fn again(&self) { unsafe { InvalidateRect(self.h, null(), 0); } }
    fn at(&self, x: i32, y: i32) -> Option<Act> { self.items.iter().rev().find(|i| !i.dead && i.r.has(x, y)).map(|i| i.act.clone()) }
    fn works(&self) -> bool { matches!(self.s.at, At::Works(_)) }
    fn paint(&mut self) {
        let mut r = RECT::default(); unsafe { GetClientRect(self.h, &mut r); } if r.right <= 0 || r.bottom <= 0 { return; } self.c.resize(r.right, r.bottom); self.c.told = access::listening().then(Vec::new); self.items = page::setup_page::setup(&mut self.c, &self.v, &self.s);
        unsafe { let dc = GetDC(self.h); BitBlt(dc, 0, 0, self.c.w, self.c.h, self.c.dc, 0, 0, SRCCOPY); ReleaseDC(self.h, dc); let (c, v, s, i) = (&mut self.c, &self.v, &self.s, &self.items); access::drawn(|| Some(page::setup_page::setup_tree(c, v, s, i))); }
    }
    fn scale(&mut self, dpi: u32) -> (i32, i32) {
        // A small screen gets a smaller window rather than one without its buttons.
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..unsafe { std::mem::zeroed() } }; unsafe { GetMonitorInfoW(MonitorFromWindow(self.h, MONITOR_DEFAULTTONEAREST), &mut m); } let room = (m.rcWork.bottom - m.rcWork.top) as f32 / SIZE.1 as f32; let k = if room > 0.5 { (dpi as f32 / 96.0).min(room) } else { dpi as f32 / 96.0 };
        self.c.set_scale(k); ((SIZE.0 as f32 * k) as i32, (SIZE.1 as f32 * k) as i32)
    }
    fn act(&mut self, a: Act) {
        if self.works() && a != Act::Min { return; } match a {
            Act::Min => unsafe { PostMessageW(self.h, WM_SYSCOMMAND, SC_MINIMIZE as usize, 0); }, Act::Quit | Act::Away => unsafe { PostMessageW(self.h, WM_CLOSE, 0, 0); },
            Act::Set(Do::Desktop) => self.s.desktop = !self.s.desktop, Act::Set(Do::Forget) => self.s.forget = !self.s.forget, Act::Set(Do::Open) => { install::start(); unsafe { PostMessageW(self.h, WM_CLOSE, 0, 0); } }
            Act::Set(Do::Go) => { self.s.at = At::Works(0); self.v.focus = None; let (h, way, desktop, forget) = (self.h as isize, self.s.way, self.s.desktop, self.s.forget); std::thread::spawn(move || { let c = install::work(way, desktop, forget, false, |n| news(h, News::Step(n))); // Devices need a moment to go off: the last page says how it really is.
                let t = std::time::Instant::now(); let mut still = c == Some(install::DONE) && way == Way::Install; while still && install::on_still() && t.elapsed().as_secs() < 10 { std::thread::sleep(std::time::Duration::from_millis(150)); } still = still && install::on_still(); news(h, News::End(c, still)); }); } _ => {}
        } self.again();
    }
    fn heard(&mut self) { for n in std::mem::take(&mut *NEWS.lock().unwrap_or_else(|e| e.into_inner())) { match n { News::Step(n) => self.s.at = At::Works(n), News::End(c, still) => { self.s.said = install::explain(c, self.s.way); if still { self.s.said = crate::words::tr(install::STILL); } self.s.at = if c == Some(install::DONE) { At::Done } else { At::Failed }; self.v.focus = Some(Act::Set(if c == Some(install::DONE) { Do::Open } else { Do::Go })); unsafe { FlashWindow(self.h, 1); } } } } self.again(); }
    fn step(&mut self, back: bool) {
        self.v.keys = true; let all: Vec<Act> = self.items.iter().skip(2).chain(self.items.iter().take(2)).filter(|i| !i.dead).map(|i| i.act.clone()).collect(); let n = all.len(); if n == 0 { return; }
        let i = match self.v.focus.as_ref().and_then(|f| all.iter().position(|a| a == f)) { None => if back { n - 1 } else { 0 }, Some(i) => (i + if back { n - 1 } else { 1 }) % n }; self.v.focus = Some(all[i].clone()); self.again();
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let (x, y) = (l as i16 as i32, (l >> 16) as i16 as i32);
    match m {
        WM_GETOBJECT => if let Some(r) = access::ask(h, w, l) { return r; }, WM_NCCALCSIZE if w != 0 => return 0,
        WM_NCHITTEST => { let mut p = POINT { x, y }; ScreenToClient(h, &mut p); return with(|a| if a.at(p.x, p.y).is_none() && p.y < a.c.px(60.0) { HTCAPTION } else { HTCLIENT }).unwrap_or(HTCLIENT) as isize; }
        WM_MOUSEMOVE => { with(|a| { let n = a.at(x, y); if a.v.hover != n { a.v.hover = n; a.again(); } if !a.inside { a.inside = true; let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }; TrackMouseEvent(&mut t); } }); return 0; }
        WM_MOUSELEAVE => { with(|a| { a.inside = false; a.v.hover = None; a.again(); }); return 0; }
        WM_LBUTTONUP => { with(|a| { a.v.keys = false; if let Some(x) = a.at(x, y) { a.v.focus = Some(x.clone()); a.act(x); } }); return 0; }
        WM_KEYDOWN => { with(|a| match w as u16 { VK_TAB => a.step(GetKeyState(VK_SHIFT as i32) < 0), VK_RETURN | VK_SPACE => if let Some(f) = a.v.focus.clone().filter(|f| a.items.iter().any(|i| i.act == *f && !i.dead)) { a.v.keys = true; a.act(f); }, VK_ESCAPE => a.act(Act::Quit), _ => {} }); return 0; }
        access::WM_ACCESS => { with(|a| match w {
            access::LOOK => { a.c.told = Some(vec![]); a.items = page::setup_page::setup(&mut a.c, &a.v, &a.s); let t = page::setup_page::setup_tree(&mut a.c, &a.v, &a.s, &a.items); access::looked(Some(t)); }
            access::PRESS | access::MORE | access::FOCUS => if let Some(x) = a.items.iter().find(|i| access::id(&i.act) == l as u64 && !i.dead).map(|i| i.act.clone()) { a.v.focus = Some(x.clone()); if w == access::FOCUS { a.again(); } else { a.act(x); } }, _ => {} }); return 0; }
        WM_NEWS => { with(App::heard); return 0; } WM_ACTIVATE => access::front(), WM_ERASEBKGND => return 1,
        WM_PAINT => { let mut p = std::mem::zeroed(); BeginPaint(h, &mut p); with(App::paint); EndPaint(h, &p); return 0; }
        WM_DPICHANGED => { let r = &*(l as *const RECT); if let Some((w, t)) = with(|a| a.scale((w & 0xffff) as u32)) { SetWindowPos(h, null_mut(), r.left, r.top, w, t, SWP_NOZORDER | SWP_NOACTIVATE); } return 0; }
        // Not while files are being changed, also not at the end of the day.
        WM_QUERYENDSESSION => return !with(|a| a.works()).unwrap_or(false) as isize,
        WM_CLOSE => { if !with(|a| a.works()).unwrap_or(false) { DestroyWindow(h); } return 0; } WM_DESTROY => { access::close(h); PostQuitMessage(0); return 0; } _ => {}
    }
    DefWindowProcW(h, m, w, l)
}
/// Returns how the program ends.
pub fn run(way: Way, quiet: bool) -> u32 {
    if quiet { return install::work(way, install::on_desktop(), false, true, |_| {}).unwrap_or(1); }
    unsafe {
        let (n, c, title) = (wide("Local\\SekishoSetup"), wide("SekishoSetup"), wide("Sekisho Setup")); let one = CreateMutexW(null(), 0, n.as_ptr()); if !one.is_null() && GetLastError() == ERROR_ALREADY_EXISTS { let h = FindWindowW(c.as_ptr(), null()); if !h.is_null() { ShowWindow(h, SW_RESTORE); SetForegroundWindow(h); } return 0; }
        let me = GetModuleHandleW(null()); let d = GetDpiForSystem() as i32; let (big, small) = (crate::icon(32 * d / 96), crate::icon(16 * d / 96));
        let k = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, style: 0, lpfnWndProc: Some(proc), cbClsExtra: 0, cbWndExtra: 0, hInstance: me, hIcon: big, hCursor: LoadCursorW(null_mut(), IDC_ARROW), hbrBackground: null_mut(), lpszMenuName: null(), lpszClassName: c.as_ptr(), hIconSm: small }; RegisterClassExW(&k);
        let h = CreateWindowExW(0, c.as_ptr(), title.as_ptr(), WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX, CW_USEDEFAULT, CW_USEDEFAULT, 100, 100, null_mut(), null_mut(), me, null()); if h.is_null() { return 1; }
        let mut v = View::new(|_| [0; 5]); let set = store::Set::read(&store::load("settings.txt")); crate::words::choose(set.lang); v.dark = match set.look { Look::Dark => true, Look::Light => false, Look::Windows => crate::windows_dark() }; v.focus = Some(Act::Set(Do::Go)); let on = v.dark as i32; DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, &on as *const i32 as _, 4);
        let s = Setup { way, had: install::older().filter(|_| way == Way::Remove || sekisho::win::service::there()), at: At::Asks, desktop: install::on_desktop(), forget: false, said: "" }; let mut a = App { c: Canvas::new(1.0), v, s, items: vec![], h, inside: false }; let (w, t) = a.scale(GetDpiForWindow(h)); APP.with(|x| *x.borrow_mut() = Some(a));
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() }; GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m); let r = m.rcWork; let e = MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 1, cyBottomHeight: 0 }; DwmExtendFrameIntoClientArea(h, &e);
        SetWindowPos(h, null_mut(), r.left + (r.right - r.left - w) / 2, r.top + (r.bottom - r.top - t) / 2, w, t, SWP_FRAMECHANGED | SWP_NOZORDER); ShowWindow(h, SW_SHOW); SetForegroundWindow(h);
        let mut m = std::mem::zeroed(); while GetMessageW(&mut m, null_mut(), 0, 0) > 0 { TranslateMessage(&m); DispatchMessageW(&m); } APP.with(|x| *x.borrow_mut() = None); 0
    }
}
