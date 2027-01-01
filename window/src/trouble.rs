// SPDX-License-Identifier: GPL-3.0-only

//! The page of the problem log, and the way to it in the settings.
use super::*; use crate::problems::{self, Shown};
/// What the page shows. Asked anew whenever somebody opens it.
#[derive(Default)]
pub struct Trouble { pub on: bool, pub list: Vec<Shown>, /** Exactly what is copied. */ pub report: String }
pub fn ask() -> Trouble { Trouble { on: problems::is_on(), list: problems::list(), report: problems::report() } }

/// In the settings.
pub(super) fn door(p: &mut Pen, r: R, y: i32) -> i32 {
    let (v, t) = (p.v, p.t); let d = p.p(22.0); let b = R::new(r.x, y, r.w, p.p(74.0)); p.c.boxed(b, 14.0, t.card, t.line, 1.0); let end = p.button(b.right() - d, b.y + p.p(19.0), tr("Show"), tr("Problems"), false, false, Act::Page(Page::Trouble)) - p.p(14.0);
    let w = end - b.x - d; p.c.text(STRONG, R::new(b.x + d, b.y + p.p(14.0), w, p.p(24.0)), t.ink, tr("Problems")); let n = v.trouble.list.len(); let s = if !v.trouble.on { tr("Nothing is written down.").into() } else if n == 0 { tr("Nothing went wrong so far.").to_string() } else { count!("{n} written down, without names.", n) };
    p.c.text(SMALL, R::new(b.x + d, b.y + p.p(38.0), w, p.p(20.0)), t.mut_, &s); b.bottom()
}
pub(super) fn draw(p: &mut Pen, r: R) -> i32 {
    let (v, t) = (p.v, p.t); let s = &v.trouble; let (gap, d) = (p.p(16.0), p.p(22.0));
    let mut y = head(p, r, tr("Problems"), tr("What went wrong in Sekisho, in fixed sentences. No names, no passwords, nothing about your pictures. It stays on this PC, unless you copy it for somebody."));
    let w = p.c.width(BODY, tr("Back")) + p.p(30.0); p.button(r.x + w, y, tr("Back"), tr("Settings"), false, false, Act::Home); let none = s.list.is_empty();
    let x = p.button(r.right(), y, tr("Copy report"), "", true, !s.on, Act::Report) - p.p(8.0); p.button(x, y, tr("Delete all"), "", false, none, Act::Wipe); y += p.p(49.0);
    let (name, about) = (tr("Keep a list of problems"), tr("Switched off, the list is deleted too.")); let tw = r.w - 2 * d - p.p(70.0); let sh = p.c.words_h(SMALL, tw, 19.0, about); let b = R::new(r.x, y, r.w, p.p(46.0) + sh + p.p(14.0)); p.c.boxed(b, 14.0, t.card, t.line, 1.0);
    p.c.text(STRONG, R::new(b.x + d, b.y + p.p(14.0), tw, p.p(28.0)), t.ink, name); p.c.words(SMALL, R::new(b.x + d, b.y + p.p(44.0), tw, sh), t.mut_, 19.0, about);
    let k = R::new(b.right() - d - p.p(44.0), b.y + (b.h - p.p(24.0)) / 2, p.p(44.0), p.p(24.0)); knob(p, k, s.on); p.ring(k, &Act::Keeps); p.add(b, Act::Keeps, Role::Switch, name).on = Some(s.on); y = b.bottom() + gap;
    if none { let s = if s.on { tr("Nothing went wrong so far.") } else { tr("Nothing is written down.") }; p.c.text(BODY, R::new(r.x, y, r.w, p.p(30.0)), t.mut_, s); y += p.p(30.0) + gap; }
    // One card for each, the newest first.
    let tw = r.w - 2 * d; for e in &s.list {
        let when = if e.times > 1 { format!("{}, {}", e.when, count!("{n} times", e.times)) } else { e.when.clone() }; let (what, fix) = (tr(e.what), tr(e.fix)); let (a, f) = (p.c.words_h(BODY, tw, 21.0, what), p.c.words_h(SMALL, tw, 19.0, fix)); let b = R::new(r.x, y, r.w, p.p(44.0) + a + p.p(4.0) + f + p.p(16.0)); p.c.boxed(b, 14.0, t.card, t.line, 1.0);
        let ww = p.c.width(SMALL, &when) + 2; p.c.text(SMALL, R::new(b.right() - d - ww, b.y + p.p(14.0), ww, p.p(26.0)), t.mut_, &when); p.c.text(STRONG, R::new(b.x + d, b.y + p.p(14.0), tw - ww - p.p(12.0), p.p(26.0)), t.ink, tr(e.place));
        p.c.words(BODY, R::new(b.x + d, b.y + p.p(44.0), tw, 0), t.ink, 21.0, what); p.c.words(SMALL, R::new(b.x + d, b.y + p.p(48.0) + a, tw, 0), t.mut_, 19.0, fix); y = b.bottom() + p.p(10.0);
    }
    if !none {
        y += p.p(8.0); let about = tr("Exactly this is copied, always in English."); let h = p.c.words_h(SMALL, tw, 19.0, &s.report); let b = R::new(r.x, y, r.w, p.p(70.0) + h + p.p(18.0)); p.c.boxed(b, 14.0, t.card, t.line, 1.0);
        p.c.text(STRONG, R::new(b.x + d, b.y + p.p(12.0), tw, p.p(26.0)), t.ink, tr("The whole report")); p.c.text(SMALL, R::new(b.x + d, b.y + p.p(38.0), tw, p.p(20.0)), t.mut_, about); p.c.words(SMALL, R::new(b.x + d, b.y + p.p(68.0), tw, 0), t.ink, 19.0, &s.report); y = b.bottom();
    } y
}
