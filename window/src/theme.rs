// SPDX-License-Identifier: GPL-3.0-only

//! The colours, dark first.
pub struct Theme { pub bg: u32, pub card: u32, pub raise: u32, pub line: u32, pub ink: u32, pub mut_: u32, pub acc: u32, pub gold: u32, pub ok: u32, pub on: u32 }
pub static DARK: Theme = Theme { bg: 0x14110f, card: 0x1d1916, raise: 0x2a241f, line: 0x3a322b, ink: 0xf6efe6, mut_: 0xa89c8e, acc: 0xe0563b, gold: 0xe3b04b, ok: 0x7cc4a0, on: 0xffffff };
pub static LIGHT: Theme = Theme { bg: 0xefe8dc, card: 0xfaf6ee, raise: 0xe6dccb, line: 0xd3c6b0, ink: 0x2a221b, mut_: 0x665b4e, acc: 0xb93a22, gold: 0x96690f, ok: 0x2c7a57, on: 0xffffff };
#[cfg(test)]
mod tests {
    use super::*;
    fn light(c: u32) -> f64 { [(16, 0.2126), (8, 0.7152), (0, 0.0722)].iter().map(|(s, k)| { let v = (c >> s & 255) as f64 / 255.0; k * if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }).sum() }
    fn apart(a: u32, b: u32) -> f64 { let (a, b) = (light(a), light(b)); (a.max(b) + 0.05) / (a.min(b) + 0.05) }
    /// Words can be read by people with weaker eyes: 4.5 to 1. On the red button the words are bold.
    #[test] fn readable() { for t in [&DARK, &LIGHT] { for (a, b) in [(t.ink, t.bg), (t.ink, t.card), (t.ink, t.raise), (t.mut_, t.bg), (t.mut_, t.card), (t.acc, t.bg), (t.acc, t.card)] { assert!(apart(a, b) >= 4.5, "{a:06x} on {b:06x}: {:.2}", apart(a, b)); } assert!(apart(t.on, t.acc) >= 3.0); } }
}
