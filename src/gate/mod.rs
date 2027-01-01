// SPDX-License-Identifier: GPL-3.0-only

//! What may be asked of the gate, when it closes, and how stubborn it is. Times are milliseconds since the PC started.

/// The two things behind the gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Camera, Microphone }
pub const KINDS: [Kind; 2] = [Kind::Camera, Kind::Microphone];
impl Kind {
    pub fn name(self) -> &'static str { match self { Kind::Camera => "camera", Kind::Microphone => "microphone" } }
    pub fn read(s: &str) -> Option<Kind> { KINDS.into_iter().find(|k| k.name() == s) }
}

/// The longest the gate stays open at one go: 12 hours.
pub const LONGEST: u16 = 720;

/// Everything the service can be asked. There is nothing else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order { Status, Close { camera: bool, microphone: bool }, Open { camera: bool, microphone: bool, minutes: u16 } }

impl Order {
    /// Exactly these words and nothing around them, or it is no order.
    pub fn read(b: &[u8]) -> Option<Order> {
        let s = std::str::from_utf8(b).ok()?;
        match s { "status" => return Some(Order::Status), "close" => return Some(Order::Close { camera: true, microphone: true }), "close camera" => return Some(Order::Close { camera: true, microphone: false }), "close microphone" => return Some(Order::Close { camera: false, microphone: true }), _ => {} }
        let (what, n) = s.strip_prefix("open ")?.split_once(' ')?;
        let (camera, microphone) = match what { "camera" => (true, false), "microphone" => (false, true), "both" => (true, true), _ => return None };
        if n.is_empty() || n.len() > 3 || !n.bytes().all(|c| c.is_ascii_digit()) { return None; }
        let minutes = n.parse().ok().filter(|m| (1..=LONGEST).contains(m))?;
        Some(Order::Open { camera, microphone, minutes })
    }
    /// Closing and looking are free. Opening takes somebody who said yes on Windows' protected screen.
    pub fn needs_yes(self) -> bool { matches!(self, Order::Open { .. }) }
}

/// Until when each of the two is open. Starts closed, always.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gate { until: [Option<u64>; 2] }
impl Gate {
    /// Opening one leaves the other as it is.
    pub fn open(&mut self, camera: bool, microphone: bool, minutes: u16, now: u64) {
        let t = Some(now + minutes.min(LONGEST) as u64 * 60_000);
        if camera { self.until[0] = t; }
        if microphone { self.until[1] = t; }
    }
    pub fn close(&mut self, camera: bool, microphone: bool) { if camera { self.until[0] = None; } if microphone { self.until[1] = None; } }
    /// Milliseconds left, or nothing when it is closed.
    pub fn left(&self, k: Kind, now: u64) -> Option<u64> { self.until[k as usize].and_then(|t| t.checked_sub(now)).filter(|&l| l > 0) }
    /// When the next of them closes, from now.
    pub fn next(&self, now: u64) -> Option<u64> { KINDS.into_iter().filter_map(|k| self.left(k, now)).min() }
}

/// Somebody else switched a device on again while the gate is closed. It is switched off again, but never in an endless
/// quarrel: at most once in 2 seconds and 5 times in a minute for each device.
#[derive(Default)]
pub struct Quarrel { tries: Vec<(String, u64)> }
impl Quarrel {
    pub fn may(&mut self, id: &str, now: u64) -> bool {
        self.tries.retain(|(_, t)| now.saturating_sub(*t) < 60_000);
        let mine: Vec<u64> = self.tries.iter().filter(|(i, _)| i == id).map(|(_, t)| *t).collect();
        if mine.len() >= 5 || mine.iter().any(|t| now.saturating_sub(*t) < 2_000) { return false; }
        self.tries.push((id.into(), now)); true
    }
    /// Whether something is waiting for its next try.
    pub fn busy(&self, now: u64) -> bool { self.tries.iter().any(|(_, t)| now.saturating_sub(*t) < 60_000) }
}

/// Cutting off a listener silences the whole PC for a moment. When even that didn't help, or somebody makes it necessary
/// again and again, it waits longer before it does it again.
#[derive(Default)]
pub struct Calm { failed: u32, after: u64, well: Vec<u64>, /** Something went off without the sound having stopped, though it should have. */ pub owes: bool }
impl Calm {
    pub fn may(&self, now: u64) -> bool { now >= self.after }
    pub fn went(&mut self, well: bool, now: u64) { if well { self.failed = 0; self.owes = false; self.well.retain(|t| now.saturating_sub(*t) < 600_000); self.well.push(now); if self.well.len() > 3 { self.after = now + 300_000; } } else { self.failed += 1; self.after = now + match self.failed { 1 => 30_000, 2 => 300_000, _ => 1_800_000 }; } }
}

/// What happened at the gate, for the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What { /** For so many minutes. */ Opened(u16), /** Somebody asked. */ Closed, /** The time was over. */ Over, /** The PC or the service started anew while it was open. */ Began, /** Somebody else had switched it on while it was closed. */ Meddled, /** It won't go off. */ Stuck }
/// One line of the history. `at`: seconds since 1970.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Past { pub at: u64, pub kind: Kind, pub what: What }
impl Past {
    pub fn write(&self) -> String { let (w, n) = match self.what { What::Opened(m) => ("opened", m), What::Closed => ("closed", 0), What::Over => ("over", 0), What::Began => ("began", 0), What::Meddled => ("meddled", 0), What::Stuck => ("stuck", 0) }; format!("{} {} {w} {n}", self.at, self.kind.name()) }
    pub fn read(s: &str) -> Option<Past> {
        let v: Vec<&str> = s.split(' ').collect(); let [at, kind, what, n] = v[..] else { return None };
        let what = match what { "opened" => What::Opened(n.parse().ok()?), "closed" => What::Closed, "over" => What::Over, "began" => What::Began, "meddled" => What::Meddled, "stuck" => What::Stuck, _ => return None };
        Some(Past { at: at.parse().ok()?, kind: Kind::read(kind)?, what })
    }
}

/// How a device stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands { On, Off, Away }

/// What has to be done with one device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Nothing,
    /// Write down that it was on, then switch it off.
    NoteAndOff,
    /// It is written down, and yet it is on: somebody else did that, or the last try failed.
    OffAgain,
    /// Switch it on, and strike it out once it really is on.
    Back,
}

/// `ours`: it is written down as switched off by us. What somebody had switched off before us is never touched.
pub fn step(open: bool, stands: Stands, ours: bool) -> Step {
    match (open, stands, ours) {
        (false, Stands::On, false) => Step::NoteAndOff,
        (false, Stands::On, true) => Step::OffAgain,
        (true, _, true) => Step::Back,
        _ => Step::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn only_these_orders() {
        assert_eq!(Order::read(b"status"), Some(Order::Status)); assert_eq!(Order::read(b"close"), Some(Order::Close { camera: true, microphone: true })); assert_eq!(Order::read(b"close camera"), Some(Order::Close { camera: true, microphone: false }));
        assert_eq!(Order::read(b"open camera 60"), Some(Order::Open { camera: true, microphone: false, minutes: 60 }));
        assert_eq!(Order::read(b"open both 720"), Some(Order::Open { camera: true, microphone: true, minutes: 720 }));
        for bad in ["", "STATUS", "status\n", " status", "close x", "open", "open camera", "open camera 0", "open camera 721", "open camera 9999", "open camera -1", "open camera +5", "open camera 5 ", "open  camera 5", "open speaker 5", "open camera 5\0", "restore", "open camera ٥"] { assert_eq!(Order::read(bad.as_bytes()), None, "{bad:?}"); }
        assert_eq!(Order::read(&[0xff, 0xfe]), None);
    }
    #[test] fn only_opening_needs_a_yes() { assert!(!Order::Status.needs_yes()); assert!(!Order::read(b"close microphone").unwrap().needs_yes()); assert!(Order::read(b"open both 1").unwrap().needs_yes()); }
    #[test] fn starts_closed_and_closes_by_itself() {
        let mut g = Gate::default(); for k in KINDS { assert_eq!(g.left(k, 0), None); }
        g.open(true, false, 1, 1000); assert_eq!(g.left(Kind::Camera, 1000), Some(60_000)); assert_eq!(g.left(Kind::Microphone, 1000), None); assert_eq!(g.next(2000), Some(59_000));
        assert_eq!(g.left(Kind::Camera, 61_000), None); assert_eq!(g.left(Kind::Camera, 900_000), None); assert_eq!(g.next(61_000), None);
        g.open(true, true, 720, 0); g.close(true, false); assert_eq!((g.left(Kind::Camera, 0), g.left(Kind::Microphone, 0).is_some()), (None, true)); g.close(true, true); assert_eq!(g, Gate::default());
        g.open(true, false, u16::MAX, 0); assert_eq!(g.left(Kind::Camera, 0), Some(720 * 60_000));
    }
    #[test] fn no_endless_quarrel() {
        let mut q = Quarrel::default(); let mut n = 0;
        for t in (0..60_000).step_by(100) { if q.may("a", t) { n += 1; } } assert_eq!(n, 5); assert!(q.may("b", 100)); assert!(q.busy(60_050) && !q.busy(130_000));
        assert!(q.may("a", 200_000)); assert!(!q.may("a", 200_100));
    }
    #[test] fn history_reads_what_it_wrote() {
        for what in [What::Opened(60), What::Closed, What::Over, What::Began, What::Meddled, What::Stuck] { let p = Past { at: 1_798_000_000, kind: Kind::Microphone, what }; assert_eq!(Past::read(&p.write()), Some(p)); }
        for bad in ["", "1 camera opened", "x camera closed 0", "1 speaker closed 0", "1 camera danced 0", "1 camera opened 99999", "1 camera closed 0 0"] { assert_eq!(Past::read(bad), None, "{bad}"); }
    }
    #[test] fn silence_stays_rare() {
        let (mut c, mut n) = (Calm::default(), 0); for t in (0..3_600_000).step_by(3_000) { if c.may(t) { n += 1; c.went(false, t); } } assert_eq!(n, 4);
        c.owes = true; c.went(false, 3_599_000); assert!(c.owes); let mut c = Calm::default(); c.owes = true; c.went(true, 3_600_000); assert!(c.may(3_600_000) && !c.owes);
        // Somebody who switches it on again all the time: three times at once, then mostly every five minutes.
        let (mut c, mut n) = (Calm::default(), 0); for t in (0..3_600_000).step_by(12_000) { if c.may(t) { n += 1; c.went(true, t); } } assert!((10..=30).contains(&n), "{n}");
    }
    #[test] fn what_others_switched_off_stays_off() {
        for open in [false, true] { for s in [Stands::Off, Stands::Away] { assert_eq!(step(open, s, false), Step::Nothing); } }
        assert_eq!(step(true, Stands::On, false), Step::Nothing); assert_eq!(step(false, Stands::On, false), Step::NoteAndOff); assert_eq!(step(false, Stands::On, true), Step::OffAgain);
        for s in [Stands::Off, Stands::Away, Stands::On] { assert_eq!(step(true, s, true), Step::Back); } assert_eq!(step(false, Stands::Off, true), Step::Nothing); assert_eq!(step(false, Stands::Away, true), Step::Nothing);
    }
}
