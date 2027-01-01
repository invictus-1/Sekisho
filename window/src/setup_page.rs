// SPDX-License-Identifier: GPL-3.0-only

//! The pages of the setup and of the uninstaller, drawn from what is known.
use super::*; use crate::install::{Way, VERSION};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Do { Go, Open, Desktop, Forget }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum At { Asks, /** So many steps are done. */ Works(usize), Done, Failed }
pub struct Setup { pub way: Way, /** The version that is there already. */ pub had: Option<String>, pub at: At, pub desktop: bool, pub forget: bool, pub said: &'static str }
/// How large the window is, at a screen that enlarges nothing.
pub const SIZE: (i32, i32) = (600, 590);
impl Setup {
    fn verb(&self) -> &'static str { match (self.way, &self.had) { (Way::Remove, _) => tr("Uninstall"), (_, None) => tr("Install"), (_, Some(v)) if v == VERSION => tr("Install again"), _ => tr("Update") } }
    fn head(&self) -> &'static str { match (self.way, self.at, self.had.is_some()) {
        (Way::Install, At::Asks, false) => tr("Install Sekisho"), (Way::Install, At::Asks, _) => tr("Update Sekisho"), (Way::Install, At::Works(_), false) => tr("Installing Sekisho"), (Way::Install, At::Works(_), _) => tr("Updating Sekisho"), (Way::Install, At::Done, _) => tr("Sekisho is ready"),
        (Way::Remove, At::Asks, _) => tr("Uninstall Sekisho"), (Way::Remove, At::Works(_), _) => tr("Uninstalling Sekisho"), (Way::Remove, At::Done, _) => tr("Sekisho is gone"), (_, At::Failed, _) => tr("That didn't work") } }
    fn points(&self) -> Vec<(&'static str, &'static str, &'static str)> { match (self.way, self.had.is_some()) {
        (Way::Install, false) => vec![(GATE, tr("Camera and microphone go off"), tr("No program can use them until you open them in Sekisho.")), (path::LOCK, tr("Signing in with your face stops"), tr("It needs the camera too. Make sure that you know your PIN or password.")), (path::UNDO, tr("You can always go back"), tr("Uninstalling switches everything on again."))],
        (Way::Install, true) => vec![(GATE, tr("Camera and microphone are closed"), tr("A call that is running loses them. You can open them again right after.")), (path::PICTURE, tr("Your pictures and settings stay"), tr("Your password stays the same too."))],
        (Way::Remove, _) => vec![(GATE, tr("Camera and microphone come back"), tr("Every program can use them again, as before Sekisho.")), (path::LOCK, tr("Your pictures stay where they are"), tr("The locked ones open only in Sekisho, with your password. To keep them as ordinary pictures, use \"Copy out\" there first. Or install Sekisho again later."))],
    } }
    fn steps(&self) -> [&'static str; 3] { match self.way { Way::Install => [tr("Putting Sekisho into Program Files"), tr("Starting the gate"), tr("Adding it to the Start menu")], Way::Remove => [tr("Closing Sekisho"), tr("Switching camera and microphone on"), tr("Taking Sekisho away")] } }
    fn end(&self) -> &'static str { match self.way { Way::Install => tr("Camera and microphone are off now. When you need them, open them in Sekisho. You find it in the Start menu."), Way::Remove => tr("Your camera and microphone work as before. Your pictures are still in the folder Pictures, under Sekisho.") } }
}
pub fn setup(c: &mut Canvas, v: &View, s: &Setup) -> Vec<Item> {
    let full = c.full(); let t = v.t(); c.fill(full, t.bg); let mut p = Pen { c, v, t, items: vec![] }; let (bar, b) = (p.p(60.0), p.p(46.0)); let x = p.p(20.0);
    let told = p.c.told.take(); let w = p.c.text(SIGN, R::new(x, 0, p.p(60.0), bar), t.ink, "関"); p.c.text(SIGN, R::new(x + w, 0, p.p(60.0), bar), t.acc, "所"); p.c.told = told;
    for (i, (d, a, n)) in [(path::SMALL, Act::Min, tr("Minimize")), (path::CLOSE, Act::Quit, tr("Close"))].into_iter().enumerate() {
        let dead = a == Act::Quit && matches!(s.at, At::Works(_)); let r = R::new(full.w - (2 - i as i32) * b, 0, b, p.p(40.0)); let hot = !dead && p.hot(&a); if hot { p.c.fill(r, if a == Act::Quit { 0xc42b1c } else { t.raise }); }
        let q = p.p(15.0); let c = if dead { t.line } else if hot && a == Act::Quit { 0xffffff } else if hot { t.ink } else { t.mut_ }; p.c.icon(d, r.x + (r.w - q) / 2, r.y + (r.h - q) / 2, q, c); let k = p.p(6.0); p.ring(r.inset(k), &a); p.add(r, a, Role::Button, n).dead = dead;
    }
    let m = p.p(36.0); let r = R::new(m, p.p(58.0), full.w - 2 * m, 0); let open = s.way == Way::Remove && matches!(s.at, At::Done | At::Works(2..)); let wide = p.p(120.0); p.gate(r.x + (r.w - wide) / 2, r.y, open, s.at == At::Failed);
    let mut y = r.y + p.p(116.0); p.c.text_c(HEAD, R::new(r.x, y, r.w, p.p(34.0)), t.ink, s.head()); y += p.p(34.0); let n = match &s.had { Some(h) if h != VERSION && s.way == Way::Install => fill!("Version {a} becomes {b}", a = h, b = VERSION), Some(h) if s.way == Way::Remove => fill!("Version {a}", a = h), _ => fill!("Version {a}", a = VERSION) }; p.c.text_c(SMALL, R::new(r.x, y, r.w, p.p(20.0)), t.mut_, &n); y += p.p(34.0);
    let (d, foot) = (p.p(20.0), full.h - p.p(35.0) - p.p(28.0)); match s.at {
        At::Asks => {
            // The card is as high as what stands in it.
            let (i, tw) = (p.p(34.0), r.w - 2 * d - p.p(34.0)); let all = s.points(); let hs: Vec<i32> = all.iter().map(|a| p.c.words_h(SMALL, tw, 19.0, a.2)).collect(); let (line, gap) = (p.p(23.0), p.p(14.0)); let h = hs.iter().map(|h| h + line + gap).sum::<i32>() - gap + 2 * p.p(16.0);
            let b = R::new(r.x, y, r.w, h); p.c.boxed(b, 14.0, t.card, t.line, 1.0); let mut q = b.y + p.p(16.0);
            for (a, h) in all.iter().zip(hs) { let z = p.p(21.0); p.c.icon(a.0, b.x + d, q + p.p(2.0), z, t.gold); p.c.text(STRONG, R::new(b.x + d + i, q, tw, line), t.ink, a.1); p.c.words(SMALL, R::new(b.x + d + i, q + line, tw, 0), t.mut_, 19.0, a.2); q += line + h + gap; }
            y = b.bottom() + p.p(8.0); let (name, on, a) = if s.way == Way::Install { (tr("Also put it on the desktop"), s.desktop, Do::Desktop) } else { (tr("Also forget my settings and the history"), s.forget, Do::Forget) }; let h = p.p(46.0); switch(&mut p, R::new(r.x + d, y, r.w - 2 * d, h), name, on, Act::Set(a), false);
            let e = p.button(r.right(), foot, s.verb(), "", true, false, Act::Set(Do::Go)); let g = p.p(10.0); p.button(e - g, foot, tr("Cancel"), "", false, false, Act::Quit);
            p.c.words(SMALL, R::new(r.x, foot + p.p(8.0), p.p(250.0), 0), t.mut_, 19.0, tr("Windows asks for your yes next."));
        }
        At::Works(n) => { let h = p.p(44.0); let b = R::new(r.x, y, r.w, 3 * h + p.p(20.0)); p.c.boxed(b, 14.0, t.card, t.line, 1.0); for (i, name) in s.steps().into_iter().enumerate() {
            let q = R::new(b.x + d, b.y + p.p(10.0) + i as i32 * h, b.w - 2 * d, h); let z = p.p(18.0); if i < n { p.c.icon(path::CHECK, q.x, q.y + (h - z) / 2, z, t.ok); } else { let z = p.p(10.0); p.c.round(R::new(q.x + p.p(4.0), q.y + (h - z) / 2, z, z), 5.0, if i == n { t.acc } else { t.line }); }
            p.c.text(if i == n { STRONG } else { BODY }, R::new(q.x + p.p(34.0), q.y, q.w - p.p(34.0), h), if i > n { t.mut_ } else { t.ink }, name); } }
        At::Done | At::Failed => {
            let bad = s.at == At::Failed; p.c.words(BODY, R::new(r.x + d, y, r.w - 2 * d, 0), if bad { t.ink } else { t.mut_ }, 23.0, if s.said.is_empty() { s.end() } else { s.said }); let g = p.p(10.0);
            if bad { let e = p.button(r.right(), foot, tr("Try again"), "", true, false, Act::Set(Do::Go)); p.button(e - g, foot, tr("Close"), "", false, false, Act::Quit); } else if s.way == Way::Install { let e = p.button(r.right(), foot, tr("Open Sekisho"), "", true, false, Act::Set(Do::Open)); p.button(e - g, foot, tr("Close"), "", false, false, Act::Quit); } else { p.button(r.right(), foot, tr("Close"), "", true, false, Act::Quit); }
        }
    }
    // Close stands twice, as Cancel too: a screen reader and the keyboard need one of each.
    if let Some(i) = p.items.iter().rposition(|i| i.act == Act::Quit).filter(|i| *i > 1) { p.items[i].act = Act::Away; } p.items
}
/// The same in words.
pub fn setup_tree(c: &mut Canvas, v: &View, s: &Setup, items: &[Item]) -> Tree {
    let mut t = Tree::new("Sekisho Setup", c.full()); let told = c.told.take().unwrap_or_default(); let step = c.px(12.0).max(1);
    let mut all: Vec<(R, Option<&Item>, String)> = items.iter().map(|i| (i.r, Some(i), i.name.clone())).chain(told.into_iter().filter(|(r, n)| !items.iter().any(|i| i.name == *n && i.r.has(r.x, r.y))).map(|(r, n)| (r, None, n))).collect(); all.sort_by_key(|(r, _, _)| (r.y / step, r.x));
    for (r, i, n) in all { match i { None => t.text(0, if n == s.head() { Role::Heading } else { Role::Text }, n, r), Some(i) => { let mut o = Node::new(access::id(&i.act), i.role, n, r); o.press = true; o.dead = i.dead; o.on = i.on; let at = t.add(0, o); if v.focus.as_ref() == Some(&i.act) { t.focus = at; } } } }
    t.news = match s.at { At::Asks => String::new(), At::Works(n) => s.steps()[n.min(2)].into(), At::Done => format!("{}. {}", s.head(), if s.said.is_empty() { s.end() } else { s.said }), At::Failed => format!("{}. {}", s.head(), s.said) }; t
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn every_page_fits() { std::thread::scope(|s| for l in crate::words::Lang::ALL { s.spawn(move || fits(l)); }); }
    fn fits(l: crate::words::Lang) {
        crate::words::set(l); let tag = if l == crate::words::Lang::En { String::new() } else { format!("{}/", l.tag()) };
        let out = std::env::var_os("SEKISHO_PICTURES").map(std::path::PathBuf::from); let mut v = View::new(|_| [2027, 1, 1, 12, 0]); let older = || Some("0.0.9".to_string());
        for dark in [true, false] { for (way, had) in [(Way::Install, None), (Way::Install, older()), (Way::Remove, older())] { let mut ats = vec![(At::Asks, ""), (At::Works(1), ""), (At::Done, "")]; for c in [None, Some(crate::install::OPEN), Some(crate::install::FOLDER), Some(crate::install::COPY), Some(crate::install::GONE), Some(crate::install::BACK), Some(crate::install::LEFT)] { ats.push((At::Failed, crate::install::explain(c, way))); }
            for (k, (at, said)) in ats.into_iter().enumerate() { for scale in [1.0, 1.5] {
                v.dark = dark; v.keys = true; v.focus = Some(Act::Set(Do::Go)); let s = Setup { way, had: had.clone(), at, desktop: true, forget: false, said }; let mut c = Canvas::new(scale); c.resize((SIZE.0 as f32 * scale) as i32, (SIZE.1 as f32 * scale) as i32); c.told = Some(vec![]); let items = setup(&mut c, &v, &s);
                assert!(c.cut.is_empty(), "{tag} {at:?} {way:?}: {:?}", c.cut); let told = c.told.clone().unwrap(); let foot = items.iter().filter(|i| i.r.y > c.h * 3 / 4 && i.role == Role::Button).map(|i| i.r.y).min().unwrap_or(c.h);
                // Nothing runs into the buttons or out of the window.
                for (r, n) in &told { assert!(r.right() <= c.w && r.bottom() <= c.h && (r.y >= foot || r.bottom() <= foot), "{tag} {at:?} {way:?}: {n}"); } for i in &items { assert!(i.r == i.whole && !i.name.is_empty()); assert_eq!(items.iter().filter(|o| o.act == i.act).count(), 1, "{:?}", i.act); }
                if let Some(d) = &out { let _ = std::fs::create_dir_all(d.join(&tag)); } if let (Some(d), true) = (&out, k < 4 && scale == 1.5) { c.png(&d.join(format!("{tag}setup {way:?}{} {k}{}.png", if had.is_some() { " had" } else { "" }, if dark { "" } else { ", light" }))); } let t = setup_tree(&mut c, &v, &s, &items); assert!(t.nodes.len() > items.len());
            } } } }
    }
}
