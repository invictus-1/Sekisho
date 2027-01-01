// SPDX-License-Identifier: GPL-3.0-only

//! What can be set by hand: light, shutter, focus, white balance, zoom, as far as the camera has them. A camera keeps
//! what it was told, for other programs too, so all of it is put back to what was there before.
use windows::{core::*, Win32::Media::{DirectShow::*, MediaFoundation::IMFMediaSource}};
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind { Light, Shutter, Focus, White, Zoom }
pub const ALL: [Kind; 5] = [Kind::Light, Kind::Shutter, Kind::Focus, Kind::White, Kind::Zoom];
impl Kind { pub fn name(self) -> &'static str { match self { Kind::Light => crate::words::tr("Light||how bright, set by hand"), Kind::Shutter => crate::words::tr("Shutter"), Kind::Focus => crate::words::tr("Focus"), Kind::White => crate::words::tr("White balance"), Kind::Zoom => crate::words::tr("Zoom") } } }
#[derive(Clone, PartialEq, Debug)]
pub struct Knob { pub kind: Kind, pub min: i32, pub max: i32, pub step: i32, /** What the maker thinks is right. */ pub first: i32, pub now: i32, pub auto: bool, pub can_auto: bool, /** Cut out of the picture, because the camera can't. */ pub ours: bool }
impl Knob {
    /// Where it stands, from 0 to 1.
    pub fn part(&self) -> f32 { ((self.now - self.min) as f32 / (self.max - self.min).max(1) as f32).clamp(0.0, 1.0) }
    fn fit(&self, v: i64) -> i32 { let (a, b, s) = (self.min as i64, self.max as i64, self.step.max(1) as i64); (a + (v.clamp(a, b) - a + s / 2) / s * s).min(b) as i32 }
    pub fn at(&self, part: f32) -> i32 { self.fit(self.min as i64 + ((self.max as i64 - self.min as i64) as f64 * part.clamp(0.0, 1.0) as f64).round() as i64) }
    /// One press of an arrow: a fiftieth of the way, and at least as much as it takes to change anything.
    pub fn next(&self, up: bool) -> i32 { let s = self.step.max(1) as i64; let by = ((self.max as i64 - self.min as i64) / 50 / s * s).max(s); self.fit(self.now as i64 + if up { by } else { -by }) }
    pub fn text(&self) -> String { match self.kind {
        // Windows counts the shutter in halvings of a second.
        Kind::Shutter if (-20..=6).contains(&self.now) => if self.now < 0 { format!("1/{} s", 1u32 << -self.now) } else { format!("{} s", 1u32 << self.now) },
        Kind::White if self.min >= 1000 => format!("{} K", self.now),
        Kind::Zoom if self.min > 0 => { let t = (self.now as f32 / self.min as f32 * 10.0).round() as i32; format!("{}.{} ×", t / 10, t % 10) }
        _ => format!("{} %", (self.part() * 100.0).round() as i32),
    } }
}
/// What one was before we touched it: its value, and whether it went by itself.
pub type Was = (Kind, i32, bool);
pub fn write(v: &[Was]) -> String { v.iter().map(|(k, n, a)| format!("{}:{n}:{}", *k as u8, *a as u8)).collect::<Vec<_>>().join(",") }
pub fn read(s: &str) -> Vec<Was> { s.split(',').filter_map(|p| { let v: Vec<&str> = p.split(':').collect(); let [k, n, a] = v[..] else { return None }; Some((*ALL.get(k.parse::<usize>().ok()?)?, n.parse().ok()?, a == "1")) }).collect() }

pub struct Hand { cam: Option<IAMCameraControl>, pic: Option<IAMVideoProcAmp> }
const AUTO: i32 = 1; const MANUAL: i32 = 2;
impl Hand {
    pub fn of(s: &IMFMediaSource) -> Hand { Hand { cam: s.cast().ok(), pic: s.cast().ok() } }
    /// Value, and whether it goes by itself.
    pub unsafe fn get(&self, k: Kind) -> Result<(i32, bool)> { let (mut v, mut f) = (0, 0); match k { Kind::Light => self.pic()?.Get(VideoProcAmp_Brightness.0, &mut v, &mut f)?, Kind::White => self.pic()?.Get(VideoProcAmp_WhiteBalance.0, &mut v, &mut f)?, k => self.cam()?.Get(prop(k), &mut v, &mut f)? } Ok((v, f & AUTO != 0)) }
    pub unsafe fn set(&self, k: Kind, v: i32, auto: bool) -> Result<()> { let f = if auto { AUTO } else { MANUAL }; match k { Kind::Light => self.pic()?.Set(VideoProcAmp_Brightness.0, v, f), Kind::White => self.pic()?.Set(VideoProcAmp_WhiteBalance.0, v, f), k => self.cam()?.Set(prop(k), v, f) } }
    fn cam(&self) -> Result<&IAMCameraControl> { self.cam.as_ref().ok_or(Error::empty()) } fn pic(&self) -> Result<&IAMVideoProcAmp> { self.pic.as_ref().ok_or(Error::empty()) }
    /// Only what this camera really lets somebody set. Zoom is always there.
    pub unsafe fn knobs(&self) -> Vec<Knob> { ALL.iter().filter_map(|k| self.knob(*k).or_else(|| (*k == Kind::Zoom).then_some(Knob { kind: Kind::Zoom, min: 100, max: 400, step: 5, first: 100, now: 100, auto: false, can_auto: false, ours: true }))).collect() }
    unsafe fn knob(&self, k: Kind) -> Option<Knob> {
        let (mut min, mut max, mut step, mut first, mut can) = (0, 0, 0, 0, 0); match k { Kind::Light => self.pic().ok()?.GetRange(VideoProcAmp_Brightness.0, &mut min, &mut max, &mut step, &mut first, &mut can), Kind::White => self.pic().ok()?.GetRange(VideoProcAmp_WhiteBalance.0, &mut min, &mut max, &mut step, &mut first, &mut can), k => self.cam().ok()?.GetRange(prop(k), &mut min, &mut max, &mut step, &mut first, &mut can) }.ok()?;
        if max <= min || can & MANUAL == 0 { return None; } let (now, auto) = self.get(k).ok()?; Some(Knob { kind: k, min, max, step: step.max(1), first, now, auto, can_auto: can & AUTO != 0, ours: false })
    }
}
fn prop(k: Kind) -> i32 { match k { Kind::Shutter => CameraControl_Exposure.0, Kind::Focus => CameraControl_Focus.0, _ => CameraControl_Zoom.0 } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn counts_and_says() {
        let k = |kind, min, max, step, now| Knob { kind, min, max, step, first: min, now, auto: false, can_auto: true, ours: false };
        let s = k(Kind::Shutter, -11, -2, 1, -5); assert_eq!((s.text().as_str(), s.next(true), s.next(false), s.at(0.0), s.at(1.0), s.at(9.0)), ("1/32 s", -4, -6, -11, -2, -2)); assert_eq!(k(Kind::Shutter, -11, 2, 1, 1).text(), "2 s");
        let w = k(Kind::White, 2800, 6500, 10, 4600); assert_eq!((w.text().as_str(), w.next(true), w.at(0.5)), ("4600 K", 4670, 4650)); assert_eq!(k(Kind::White, 0, 200, 1, 50).text(), "25 %");
        let z = k(Kind::Zoom, 100, 400, 5, 150); assert_eq!((z.text().as_str(), z.next(true), k(Kind::Zoom, 100, 400, 5, 400).next(true)), ("1.5 ×", 155, 400)); let f = k(Kind::Focus, 0, 250, 50, 100); assert_eq!((f.at(0.49), f.next(false)), (100, 50));
        // Ranges that are as wide as they can be, as some cameras claim.
        let x = k(Kind::Light, i32::MIN, i32::MAX, 1, 0); let _ = (x.at(0.7), x.next(true), x.next(false));
        let v = vec![(Kind::Light, 128, false), (Kind::Shutter, -6, true), (Kind::Zoom, 100, false)]; assert_eq!(read(&write(&v)), v); assert!(read("").is_empty() && read("9:1:1,x,1:2").is_empty());
    }
}
