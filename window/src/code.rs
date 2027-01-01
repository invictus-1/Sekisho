// SPDX-License-Identifier: GPL-3.0-only

//! QR codes in the picture. What one says is only shown, never opened and never kept.
//! Everything in here comes from strangers: every length is checked, and what can't be right is nothing.
use crate::paper::{at, lay, Pt};

/// What it says, and where it is in the picture: four corners from 0 to 1.
pub type Found = (String, [Pt; 4]);

struct Bits<'a> { b: Vec<bool>, w: usize, h: usize, l: &'a [u8] }
impl Bits<'_> {
    fn on(&self, x: f64, y: f64) -> Option<bool> { (x >= 0.0 && y >= 0.0 && x < self.w as f64 && y < self.h as f64).then(|| self.b[y as usize * self.w + x as usize]) }
    /// Dark is where it is darker than around it.
    fn near(l: &[u8], w: usize, h: usize, flip: bool) -> Bits<'_> {
        let mut s = vec![0u32; (w + 1) * (h + 1)]; for y in 0..h { let mut row = 0u32; for x in 0..w { row += l[y * w + x] as u32; s[(y + 1) * (w + 1) + x + 1] = s[y * (w + 1) + x + 1].wrapping_add(row); } }
        let r = (w.min(h) / 10).max(8); let b = (0..w * h).map(|i| { let (x, y) = (i % w, i / w); let (x0, x1, y0, y1) = (x.saturating_sub(r), (x + r).min(w), y.saturating_sub(r), (y + r).min(h)); let at = |x: usize, y: usize| s[y * (w + 1) + x]; let sum = at(x1, y1).wrapping_sub(at(x0, y1)).wrapping_sub(at(x1, y0)).wrapping_add(at(x0, y0)) as u64; let (n, v) = (((x1 - x0) * (y1 - y0)) as u64, l[i] as u64); if flip { v * n * 100 > sum * 106 + 200 * n } else { v * n * 100 < sum * 94 } }).collect(); Bits { b, w, h, l }
    }
    /// One measure for all of it.
    fn one(l: &[u8], w: usize, h: usize) -> Bits<'_> {
        let mut n = [0u64; 256]; for &v in l { n[v as usize] += 1; } let (all, sum) = (l.len() as f64, n.iter().enumerate().map(|(i, c)| i as f64 * *c as f64).sum::<f64>()); let (mut c, mut s, mut best, mut t) = (0.0, 0.0, -1.0, 128u8);
        for (i, k) in n.iter().enumerate() { c += *k as f64; s += i as f64 * *k as f64; if c == 0.0 || c == all { continue; } let d = s / c - (sum - s) / (all - c); let v = c * (all - c) * d * d; if v > best { best = v; t = i as u8; } } Bits { b: l.iter().map(|&v| v <= t).collect(), w, h, l }
    }
}

// ---- finding it ----
#[derive(Clone, Copy, Debug)]
struct Eye { x: f64, y: f64, m: f64, n: u32 }
/// Dark, light, three dark, light, dark.
fn eye(r: &[usize; 5]) -> Option<f64> { let all: usize = r.iter().sum(); if all < 7 || r.contains(&0) { return None; } let m = all as f64 / 7.0; let ok = |v: usize, k: f64| (v as f64 - k * m).abs() < (m * 0.55 * k.sqrt()).max(0.9); (ok(r[0], 1.0) && ok(r[1], 1.0) && ok(r[2], 3.0) && ok(r[3], 1.0) && ok(r[4], 1.0)).then_some(m) }
/// The same again from a point in the middle, along a row or a column: where its middle is, and how wide.
fn again(b: &Bits, x: usize, y: usize, down: bool, most: usize) -> Option<(f64, f64)> {
    let (at, len) = if down { (y, b.h) } else { (x, b.w) }; let g = |i: usize| if down { b.b[i * b.w + x] } else { b.b[y * b.w + i] }; if !g(at) { return None; }
    let mut r = [0usize; 5]; let mut i = at as isize; for (k, want) in [(2, true), (1, false), (0, true)] { while i >= 0 && g(i as usize) == want && r[k] <= most { r[k] += 1; i -= 1; } } let mut j = at + 1; for (k, want) in [(2, true), (3, false), (4, true)] { while j < len && g(j) == want && r[k] <= most * 2 { r[k] += 1; j += 1; } }
    eye(&r).map(|m| ((j - r[4] - r[3]) as f64 - r[2] as f64 / 2.0, m))
}
fn eyes(b: &Bits) -> Vec<Eye> {
    let mut v: Vec<Eye> = vec![];
    for y in 0..b.h {
        let row = &b.b[y * b.w..][..b.w]; let (mut r, mut i) = ([0usize; 5], 0); let mut runs = 0;
        while i < b.w {
            let from = i; let dark = row[i]; while i < b.w && row[i] == dark { i += 1; } r.rotate_left(1); r[4] = i - from; runs += 1;
            if !dark || runs < 5 { continue; } let Some(m) = eye(&r) else { continue }; let x = (i - r[4] - r[3]) as f64 - r[2] as f64 / 2.0;
            let Some((yy, a)) = again(b, x as usize, y, true, (m * 7.0) as usize + 2) else { continue }; let Some((xx, c)) = again(b, x as usize, (yy as usize).min(b.h - 1), false, (m * 7.0) as usize + 2) else { continue }; let m = (a + c) / 2.0; if a > c * 1.8 || c > a * 1.8 { continue; }
            match v.iter_mut().find(|e| (e.x - xx).abs() < e.m * 1.5 && (e.y - yy).abs() < e.m * 1.5 && (e.m / m - 1.0).abs() < 0.5) { Some(e) => { let n = e.n as f64; e.x = (e.x * n + xx) / (n + 1.0); e.y = (e.y * n + yy) / (n + 1.0); e.m = (e.m * n + m) / (n + 1.0); e.n += 1; } None => if v.len() < 400 { v.push(Eye { x: xx, y: yy, m, n: 1 }); } }
        }
    }
    v.retain(|e| e.n >= 2); v.sort_by(|a, b| b.n.cmp(&a.n)); v.truncate(24); v
}
/// From the middle of one eye towards another: how far its dark edge is, which is three and a half parts.
fn out(b: &Bits, a: &Eye, c: &Eye) -> Option<f64> { let d = (c.x - a.x).hypot(c.y - a.y); let (dx, dy) = ((c.x - a.x) / d, (c.y - a.y) / d); let (mut s, mut turn, mut dark) = (0.0, 0, true); while s < d { if b.on(a.x + dx * s, a.y + dy * s)? != dark { dark = !dark; turn += 1; if turn == 3 { return Some(s / 3.5); } } s += 0.25; } None }

/// The first one that can be read.
pub fn read(l: &[u8], w: usize, h: usize) -> Option<Found> {
    if w < 21 || h < 21 || w > 16_384 || h > 16_384 || l.len() < w * h { return None; } let l = &l[..w * h];
    for way in 0..3 { let b = match way { 0 => Bits::near(l, w, h, false), 1 => Bits::one(l, w, h), _ => Bits::near(l, w, h, true) }; if let Some(f) = three(&b) { return Some(f); } } None
}
fn three(b: &Bits) -> Option<Found> {
    let e = eyes(b); let mut v = vec![];
    for i in 0..e.len() { for j in i + 1..e.len() { for k in j + 1..e.len() {
        let (lo, hi) = [e[i].m, e[j].m, e[k].m].iter().fold((f64::MAX, 0.0f64), |a, &m| (a.0.min(m), a.1.max(m))); if hi > lo * 1.7 { continue; }
        // The one in the corner is the one opposite of the longest side.
        let far = |a: &Eye, c: &Eye| (a.x - c.x).hypot(a.y - c.y); let s = [(far(&e[j], &e[k]), i, j, k), (far(&e[i], &e[k]), j, i, k), (far(&e[i], &e[j]), k, i, j)]; let &(c, t, p, q) = s.iter().max_by(|a, b| a.0.total_cmp(&b.0))?;
        let (a, d) = (far(&e[t], &e[p]), far(&e[t], &e[q])); if a.min(d) < lo * 9.0 { continue; } let bad = (a - d).abs() / a.max(d) + (c * c - a * a - d * d).abs() / (c * c); if bad > 0.8 { continue; }
        let turn = (e[p].x - e[t].x) * (e[q].y - e[t].y) - (e[p].y - e[t].y) * (e[q].x - e[t].x); let (r, u) = if turn > 0.0 { (p, q) } else { (q, p) }; v.push((bad, t, r, u));
    } } }
    v.sort_by(|a, b| a.0.total_cmp(&b.0)); v.iter().take(12).find_map(|&(_, t, r, u)| one(b, &e[t], &e[r], &e[u]))
}
fn one(b: &Bits, t: &Eye, r: &Eye, u: &Eye) -> Option<Found> {
    let far = |a: &Eye, c: &Eye| (a.x - c.x).hypot(a.y - c.y); let m = [(t, r), (r, t), (t, u), (u, t)].map(|(a, c)| out(b, a, c)); let (mr, mu) = ((m[0]? + m[1]?) / 2.0, (m[2]? + m[3]?) / 2.0); if mr < 0.8 || mu < 0.8 { return None; }
    let guess = ((far(t, r) / mr + far(t, u) / mu) / 2.0 + 7.0 - 17.0) / 4.0; let first = guess.round() as i32;
    for v in [first, if guess > first as f64 { first + 1 } else { first - 1 }, if guess > first as f64 { first - 1 } else { first + 1 }, first + 2, first - 2] {
        if !(1..=40).contains(&v) { continue; } let n = 17 + 4 * v as usize; let d = n as f64;
        let here = [(3.5, 3.5), (d - 3.5, 3.5), (3.5, d - 3.5)]; let (ax, ay) = (((r.x - t.x) / (d - 7.0), (r.y - t.y) / (d - 7.0)), ((u.x - t.x) / (d - 7.0), (u.y - t.y) / (d - 7.0)));
        let flat = |p: Pt| (t.x + ax.0 * (p.0 - 3.5) + ay.0 * (p.1 - 3.5), t.y + ax.1 * (p.0 - 3.5) + ay.1 * (p.1 - 3.5)); let mut last: Vec<(Pt, Pt)> = vec![];
        if v > 1 { last.extend(small(b, flat((d - 6.5, d - 6.5)), ax, ay, 3.0 + d / 9.0).into_iter().map(|p| ((d - 6.5, d - 6.5), p))); } last.push(((d - 3.5, d - 3.5), flat((d - 3.5, d - 3.5))));
        // The smallest has no small square: its fourth corner is looked for around where it should be.
        if v == 1 { let mut o: Vec<(i32, i32)> = (-12..=12).flat_map(|y| (-12..=12).map(move |x| (x, y))).filter(|p| *p != (0, 0)).collect(); o.sort_by_key(|p| p.0 * p.0 + p.1 * p.1); last.extend(o.into_iter().map(|(x, y)| ((d - 3.5, d - 3.5), flat((d - 3.5 + x as f64 / 2.0, d - 3.5 + y as f64 / 2.0))))); }
        for (f, p) in last {
            let Some(k) = lay(&[here[0], here[1], here[2], f], &[(t.x, t.y), (r.x, r.y), (u.x, u.y), p]) else { continue }; let Some(g) = grid(b, &k, n) else { continue }; if (8..n - 8).filter(|&i| g[6 * n + i] != (i % 2 == 0)).count() + (8..n - 8).filter(|&i| g[i * n + 6] != (i % 2 == 0)).count() > (n - 16) / 3 { continue; }
            if let Some(s) = say(&g, n) { let q = [(0.0, 0.0), (d, 0.0), (d, d), (0.0, d)].map(|p| { let p = at(&k, p); ((p.0 / b.w as f64).clamp(0.0, 1.0), (p.1 / b.h as f64).clamp(0.0, 1.0)) }); return Some((s, q)); }
        }
    }
    None
}
/// Where the small square near the fourth corner may be, the likeliest first.
fn small(b: &Bits, p: Pt, ax: Pt, ay: Pt, reach: f64) -> Vec<Pt> {
    let mut v: Vec<(u32, f64, Pt)> = vec![]; let n = (reach * 3.0) as i32;
    for i in -n..=n { for j in -n..=n { let (s, t) = (i as f64 / 3.0, j as f64 / 3.0); let c = (p.0 + ax.0 * s + ay.0 * t, p.1 + ax.1 * s + ay.1 * t); let mut hit = 0;
        for y in -2i32..=2 { for x in -2i32..=2 { let want = x.abs().max(y.abs()) != 1; if b.on(c.0 + ax.0 * x as f64 + ay.0 * y as f64, c.1 + ax.1 * x as f64 + ay.1 * y as f64) == Some(want) { hit += 1; } } } if hit >= 22 { v.push((hit, s.hypot(t), c)); } } }
    // Hits beside each other are one and the same: its middle counts.
    v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1))); let wide = ax.0.hypot(ax.1).max(ay.0.hypot(ay.1)) * 1.2; let mut o: Vec<(Pt, f64, u32)> = vec![];
    for (hit, _, c) in v { match o.iter_mut().find(|q| (q.0 .0 / q.1 - c.0).hypot(q.0 .1 / q.1 - c.1) < wide) { Some(q) => if hit == q.2 { q.0 .0 += c.0; q.0 .1 += c.1; q.1 += 1.0; }, None => if o.len() < 5 { o.push((c, 1.0, hit)); } } } o.into_iter().map(|(s, n, _)| (s.0 / n, s.1 / n)).collect()
}
/// Every part of it, dark or light: five looks at each, the most win.
fn grid(b: &Bits, k: &[f64; 8], n: usize) -> Option<Vec<bool>> {
    let _ = b.l; let mut g = vec![false; n * n]; for y in 0..n { for x in 0..n { let mut c = 0; for (dx, dy) in [(0.5, 0.5), (0.3, 0.5), (0.7, 0.5), (0.5, 0.3), (0.5, 0.7)] { let p = at(k, (x as f64 + dx, y as f64 + dy)); c += b.on(p.0, p.1)? as u32; } g[y * n + x] = c >= 3; } } Some(g)
}

// ---- what it says ----
/// For each size: how many bytes of repair in each block, and how many blocks. The four rows are L, M, Q, H.
const MEND: [[u8; 40]; 4] = [[7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28, 28, 28, 30, 30, 26, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30],
    [10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28],
    [13, 22, 18, 26, 18, 24, 18, 22, 20, 24, 28, 26, 24, 20, 30, 24, 28, 28, 26, 30, 28, 30, 30, 30, 30, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30],
    [17, 28, 22, 16, 22, 28, 26, 26, 24, 28, 24, 28, 22, 24, 24, 30, 28, 28, 26, 28, 30, 24, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30]];
const BLOCKS: [[u8; 40]; 4] = [[1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8, 8, 9, 9, 10, 12, 12, 12, 13, 14, 15, 16, 17, 18, 19, 19, 20, 21, 22, 24, 25],
    [1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21, 23, 25, 26, 28, 29, 31, 33, 35, 37, 38, 40, 43, 45, 47, 49],
    [1, 1, 2, 2, 4, 4, 6, 6, 8, 8, 8, 10, 12, 16, 12, 17, 16, 18, 21, 20, 23, 23, 25, 27, 29, 34, 34, 35, 38, 40, 43, 45, 48, 51, 53, 56, 59, 62, 65, 68],
    [1, 1, 2, 4, 4, 4, 5, 6, 8, 8, 11, 11, 16, 16, 18, 16, 19, 21, 25, 25, 25, 34, 30, 32, 35, 37, 40, 42, 45, 48, 51, 54, 57, 60, 63, 66, 70, 74, 77, 81]];
/// Where the small squares are.
fn squares(v: usize) -> Vec<usize> { if v == 1 { return vec![]; } let n = v / 7 + 2; let step = if v == 32 { 26 } else { (v * 4 + n * 2 + 1) / (2 * n - 2) * 2 }; let mut o: Vec<usize> = (0..n - 1).map(|i| 17 + v * 4 - 7 - i * step).collect(); o.push(6); o.reverse(); o }
/// Parts that say nothing: eyes, lines, small squares, how it was made.
fn fixed(v: usize, n: usize) -> Vec<bool> {
    let mut f = vec![false; n * n]; let mut set = |x0: usize, y0: usize, w: usize, h: usize| for y in y0..(y0 + h).min(n) { for x in x0..(x0 + w).min(n) { f[y * n + x] = true; } };
    set(0, 0, 9, 9); set(n - 8, 0, 8, 9); set(0, n - 8, 9, 8); set(6, 0, 1, n); set(0, 6, n, 1); if v >= 7 { set(n - 11, 0, 3, 6); set(0, n - 11, 6, 3); }
    let a = squares(v); let last = a.len().saturating_sub(1); for (i, &x) in a.iter().enumerate() { for (j, &y) in a.iter().enumerate() { if (i, j) != (0, 0) && (i, j) != (0, last) && (i, j) != (last, 0) { set(x - 2, y - 2, 5, 5); } } } f
}
/// How it was made: how much repair, and the pattern over it. Written twice, and three wrong bits don't matter.
fn form(g: &[bool], n: usize) -> Option<(usize, u8)> {
    let p = |x: usize, y: usize| g[y * n + x] as u32; let (mut a, mut b) = (0, 0);
    for (x, y) in [(8, 0), (8, 1), (8, 2), (8, 3), (8, 4), (8, 5), (8, 7), (8, 8), (7, 8), (5, 8), (4, 8), (3, 8), (2, 8), (1, 8), (0, 8)].into_iter().rev() { a = a << 1 | p(x, y); } for i in (0..15).rev() { b = b << 1 | if i < 8 { p(n - 1 - i, 8) } else { p(8, n - 15 + i) }; }
    let all = (0..32u32).map(|d| { let mut r = d; for _ in 0..10 { r = r << 1 ^ (r >> 9) * 0x537; } (d, (d << 10 | r) ^ 0x5412) }); let (off, d) = all.map(|(d, c)| ((a ^ c).count_ones().min((b ^ c).count_ones()), d)).min()?; (off <= 3).then_some(([1, 0, 3, 2][(d >> 3) as usize], (d & 7) as u8))
}
fn over(m: u8, x: usize, y: usize) -> bool { match m { 0 => (x + y) % 2 == 0, 1 => y % 2 == 0, 2 => x % 3 == 0, 3 => (x + y) % 3 == 0, 4 => (x / 3 + y / 2) % 2 == 0, 5 => x * y % 2 + x * y % 3 == 0, 6 => (x * y % 2 + x * y % 3) % 2 == 0, _ => ((x + y) % 2 + x * y % 3) % 2 == 0 } }
/// The text in a whole code of `n` parts a side.
pub fn say(g: &[bool], n: usize) -> Option<String> {
    if !(21..=177).contains(&n) || n % 4 != 1 || g.len() != n * n { return None; } let v = (n - 17) / 4; let (ec, mask) = form(g, n)?; let f = fixed(v, n);
    let (mut all, mut cur, mut k) = (vec![], 0u8, 0); let (mut x, mut up) = (n - 1, true);
    loop { if x == 6 { x -= 1; } for i in 0..n { let y = if up { n - 1 - i } else { i }; for x in [x, x - 1] { if !f[y * n + x] { cur = cur << 1 | (g[y * n + x] ^ over(mask, x, y)) as u8; k += 1; if k == 8 { all.push(cur); cur = 0; k = 0; } } } } up = !up; if x < 2 { break; } x -= 2; if x == 0 { break; } }
    // The bytes of the blocks are dealt like cards.
    let (fix, blocks) = (MEND[ec][v - 1] as usize, BLOCKS[ec][v - 1] as usize); let whole = all.len(); let (short, long) = (whole / blocks, whole % blocks); let data = short.checked_sub(fix)?; let mut b = vec![vec![]; blocks]; let mut it = all.into_iter();
    for i in 0..=data { for (j, b) in b.iter_mut().enumerate() { if i < data || j >= blocks - long { b.push(it.next()?); } } } for _ in 0..fix { for b in &mut b { b.push(it.next()?); } }
    let mut d = vec![]; for mut b in b { mend(&mut b, fix)?; b.truncate(b.len() - fix); d.extend(b); } text(&d, v)
}

// ---- repair (Reed and Solomon) ----
struct Field { e: [u8; 512], l: [u8; 256] }
const fn field() -> Field { let (mut e, mut l, mut x, mut i) = ([0u8; 512], [0u8; 256], 1u16, 0); while i < 255 { e[i] = x as u8; e[i + 255] = x as u8; l[x as usize] = i as u8; x <<= 1; if x & 256 != 0 { x ^= 0x11d; } i += 1; } Field { e, l } }
static F: Field = field();
fn mul(a: u8, b: u8) -> u8 { if a == 0 || b == 0 { 0 } else { F.e[F.l[a as usize] as usize + F.l[b as usize] as usize] } }
fn inv(a: u8) -> u8 { F.e[255 - F.l[a as usize] as usize] }
/// Puts wrong bytes right. Nothing when there are too many.
fn mend(b: &mut [u8], fix: usize) -> Option<()> {
    if b.len() > 255 || b.len() <= fix { return None; } let look = |b: &[u8]| -> Vec<u8> { (0..fix).map(|i| b.iter().fold(0, |s, &c| mul(s, F.e[i]) ^ c)).collect() }; let s = look(b); if s.iter().all(|&v| v == 0) { return Some(()); }
    // Which polynomial has the wrong places as its roots (Berlekamp and Massey).
    let (mut c, mut old, mut len, mut gap, mut last) = (vec![0u8; fix + 1], vec![0u8; fix + 1], 0usize, 1usize, 1u8); c[0] = 1; old[0] = 1;
    for i in 0..fix { let d = (1..=len).fold(s[i], |d, j| d ^ mul(c[j], s[i - j])); if d == 0 { gap += 1; continue; } let k = mul(d, inv(last)); let t = c.clone(); for j in gap..=fix { c[j] ^= mul(k, old[j - gap]); } if 2 * len <= i { len = i + 1 - len; old = t; last = d; gap = 1; } else { gap += 1; } }
    if len * 2 > fix { return None; } let w: Vec<u8> = (0..fix).map(|i| (0..=i.min(len)).fold(0, |v, j| v ^ mul(c[j], s[i - j]))).collect(); let mut hits = 0;
    for i in 0..b.len() { let p = b.len() - 1 - i; let z = F.e[(255 - p) % 255]; if c[..=len].iter().rev().fold(0, |v, &k| mul(v, z) ^ k) != 0 { continue; }
        let top = w.iter().rev().fold(0, |v, &k| mul(v, z) ^ k); let low = (1..=len).step_by(2).fold(0, |v, j| v ^ mul(c[j], (1..j).fold(1, |q, _| mul(q, z)))); if low == 0 { return None; } b[i] ^= mul(F.e[p % 255], mul(top, inv(low))); hits += 1; }
    (hits == len && look(b).iter().all(|&v| v == 0)).then_some(())
}

// ---- the words ----
struct Take<'a> { b: &'a [u8], at: usize }
impl Take<'_> { fn left(&self) -> usize { self.b.len() * 8 - self.at } fn get(&mut self, n: usize) -> Option<usize> { if self.left() < n { return None; } let mut v = 0; for _ in 0..n { v = v << 1 | (self.b[self.at / 8] >> (7 - self.at % 8) & 1) as usize; self.at += 1; } Some(v) } }
fn text(d: &[u8], v: usize) -> Option<String> {
    const SIGNS: &[u8; 45] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:"; let mut t = Take { b: d, at: 0 }; let mut o = String::new(); let long = |a: usize, b: usize, c: usize| match v { 1..=9 => a, 10..=26 => b, _ => c }; let (mut set, mut raw): (Option<usize>, Vec<u8>) = (None, vec![]);
    while t.left() >= 4 {
        let kind = t.get(4)?; if kind != 4 && !raw.is_empty() { o += &bytes(&std::mem::take(&mut raw), set); }
        match kind {
            0 => break,
            1 => { let mut n = t.get(long(10, 12, 14))?; while n > 0 { let (k, w, m) = match n { 1 => (1, 4, 10), 2 => (2, 7, 100), _ => (3, 10, 1000) }; let x = t.get(w)?; if x >= m { return None; } o += &format!("{x:0k$}"); n -= k; } }
            2 => { let mut n = t.get(long(9, 11, 13))?; while n > 1 { let x = t.get(11)?; if x >= 45 * 45 { return None; } o.push(SIGNS[x / 45] as char); o.push(SIGNS[x % 45] as char); n -= 2; } if n == 1 { o.push(*SIGNS.get(t.get(6)?)? as char); } }
            4 => { let n = t.get(long(8, 16, 16))?; if t.left() < n * 8 { return None; } for _ in 0..n { raw.push(t.get(8)? as u8); } }
            8 => { let n = t.get(long(8, 10, 12))?; if t.left() < n * 13 { return None; } let mut b = vec![]; for _ in 0..n { let x = t.get(13)?; let c = x / 0xc0 << 8 | x % 0xc0; let c = c + if c < 0x1f00 { 0x8140 } else { 0xc140 }; b.extend([(c >> 8) as u8, c as u8]); } o += &page(&b, 932)?; }
            7 => { let a = t.get(8)?; set = Some(if a & 0x80 == 0 { a } else if a & 0x40 == 0 { (a & 0x3f) << 8 | t.get(8)? } else { (a & 0x1f) << 16 | t.get(16)? }); }
            3 => { t.get(16)?; } 5 => {} 9 => { t.get(8)?; } _ => return None,
        }
    }
    if !raw.is_empty() { o += &bytes(&raw, set); } (!o.is_empty()).then_some(o)
}
/// Letters as the code says, or as they look: most are UTF-8, older Japanese ones are not.
fn bytes(b: &[u8], set: Option<usize>) -> String { let plain = || b.iter().map(|&c| c as char).collect::<String>(); match set { Some(1 | 3) => plain(), Some(20) => page(b, 932).unwrap_or_else(plain), _ => match std::str::from_utf8(b) { Ok(s) => s.into(), Err(_) => page(b, 932).unwrap_or_else(plain) } } }
fn page(b: &[u8], page: u32) -> Option<String> { use windows::Win32::Globalization::{MultiByteToWideChar, MB_ERR_INVALID_CHARS}; if b.is_empty() { return Some(String::new()); } let mut w = vec![0u16; b.len() + 1]; let n = unsafe { MultiByteToWideChar(page, MB_ERR_INVALID_CHARS, b, Some(&mut w)) }; (n > 0).then(|| String::from_utf16_lossy(&w[..n as usize])) }

/// Fit to be shown and copied: no signs that can't be seen, or that turn the direction of writing and make an address look like another.
pub fn clean(s: &str) -> String { s.replace("\r\n", "\n").chars().map(|c| if c == '\r' { '\n' } else { c }).filter(|&c| c == '\n' || !(c.is_control() || matches!(c, '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{61c}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{ad}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}'))).take(8000).collect::<String>().trim().into() }

#[cfg(test)]
mod tests {
    use super::*;
    /// Made by another program (OpenCV, `tests/codes.py`): size, text and the parts of each code.
    fn others() -> Vec<(usize, String, Vec<bool>)> { include_str!("../tests/codes.txt").lines().filter(|l| !l.starts_with('#')).map(|l| { let mut p = l.split('\t'); let n: usize = p.next().unwrap().parse().unwrap(); let t: Vec<u8> = (|h: &str| (0..h.len() / 2).map(|i| u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).unwrap()).collect())(p.next().unwrap()); let h = p.next().unwrap(); let b: Vec<bool> = h.bytes().flat_map(|c| { let v = (c as char).to_digit(16).unwrap(); [8, 4, 2, 1].map(|m| v & m != 0) }).take(n * n).collect(); (n, String::from_utf8(t).unwrap(), b) }).collect() }
    /// As a lens sees it: turned, tilted, soft, with a shadow and grain.
    fn seen(g: &[bool], n: usize, w: usize, h: usize, q: &[Pt; 4], r: &mut u32) -> Vec<u8> {
        let d = n as f64; let k = lay(q, &[(0.0, 0.0), (d, 0.0), (d, d), (0.0, d)]).unwrap(); let mut o = vec![0u8; w * h];
        for y in 0..h { for x in 0..w { let mut s = 0.0; for (dx, dy) in [(0.17, 0.17), (0.5, 0.17), (0.83, 0.17), (0.17, 0.5), (0.5, 0.5), (0.83, 0.5), (0.17, 0.83), (0.5, 0.83), (0.83, 0.83)] { let p = at(&k, (x as f64 + dx, y as f64 + dy)); s += if p.0 < -4.0 || p.1 < -4.0 || p.0 > d + 4.0 || p.1 > d + 4.0 { 90.0 } else if p.0 >= 0.0 && p.1 >= 0.0 && p.0 < d && p.1 < d && g[p.1 as usize * n + p.0 as usize] { 45.0 } else { 215.0 }; } *r ^= *r << 13; *r ^= *r >> 17; *r ^= *r << 5; o[y * w + x] = (s / 9.0 * (0.62 + 0.38 * x as f64 / w as f64) + (*r % 9) as f64) as u8; } } o
    }
    #[test] fn reads_what_others_wrote() { let all = others(); assert!(all.len() >= 40); let bad: Vec<_> = all.iter().filter(|(n, t, g)| say(g, *n).as_deref() != Some(t.as_str())).map(|(n, t, g)| (n, t.len(), form(g, *n), say(g, *n).map(|s| s.len()))).collect(); assert!(bad.is_empty(), "{bad:?}"); }
    #[test] fn puts_wrong_parts_right() {
        let (mut r, mut good) = (5u32, 0); for (n, t, g) in others() { let mut g = g; let f = fixed((n - 17) / 4, n); for i in 0..3 { r ^= r << 13; r ^= r >> 17; r ^= r << 5; let at = (r as usize + i) % (n * n); if !f[at] { g[at] ^= true; } } match say(&g, n) { Some(s) => { assert_eq!(s, t); good += 1; } None => {} } } assert!(good > 35, "{good}");
        // Far too many: nothing, never something wrong.
        for (n, t, g) in others() { let mut g = g; for p in g.iter_mut() { r ^= r << 13; r ^= r >> 17; r ^= r << 5; if r % 4 == 0 { *p ^= true; } } if let Some(s) = say(&g, n) { assert_eq!(s, t); } }
    }
    #[test] fn finds_them_in_a_picture() {
        let mut r = 77u32; let (mut all, mut good, mut slow) = (0, 0, 0); let mut lost = vec![];
        for (n, t, g) in others().into_iter().filter(|c| c.0 <= 57) { for (k, q) in [[(400.0, 120.0), (880.0, 120.0), (880.0, 600.0), (400.0, 600.0)], [(640.0, 60.0), (940.0, 360.0), (640.0, 660.0), (340.0, 360.0)], [(460.0, 150.0), (900.0, 110.0), (860.0, 620.0), (420.0, 560.0)], [(880.0, 620.0), (390.0, 590.0), (430.0, 130.0), (860.0, 100.0)]].into_iter().enumerate() {
            let p = seen(&g, n, 1280, 720, &q, &mut r); let from = std::time::Instant::now(); let got = read(&p, 1280, 720); slow = slow.max(from.elapsed().as_millis()); all += 1; match got { Some((s, c)) => { assert_eq!(s, t); good += 1; for (a, b) in c.iter().zip(&q) { assert!((a.0 * 1280.0 - b.0).hypot(a.1 * 720.0 - b.1) < if n == 21 { 40.0 } else { 25.0 }, "{n}/{k}: {c:?}"); } } None => lost.push((n, k)) }
        } }
        assert!(good * 100 >= all * 95, "{good} of {all}, slowest {slow} ms, not: {lost:?}"); println!("{good} of {all}, slowest {slow} ms, not: {lost:?}");
    }
    #[test] fn anything_may_come() {
        let mut r = 3u32; let mut next = || { r ^= r << 13; r ^= r >> 17; r ^= r << 5; r };
        for n in (21..=177).step_by(4) { let g: Vec<bool> = (0..n * n).map(|_| next() % 2 == 0).collect(); let _ = say(&g, n); } for n in [0, 1, 20, 22, 181] { assert!(say(&vec![true; n * n], n).is_none()); }
        let more: usize = std::env::var("SEKISHO_MORE").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
        for v in [1, 9, 10, 26, 27, 40] { for _ in 0..4000 * more { let d: Vec<u8> = (0..next() % 40).map(|_| next() as u8).collect(); let _ = text(&d, v); } }
        for (w, h) in [(0, 0), (20, 20), (21, 21), (300, 40), (40, 300), (200, 200)] { let _ = read(&(0..w * h).map(|i| if i % 3 == 0 { next() as u8 } else { (next() % 2 * 255) as u8 }).collect::<Vec<_>>(), w, h); } assert!(read(&[1, 2, 3], 100, 100).is_none());
        // Nothing but eyes everywhere.
        let mut p = vec![230u8; 700 * 700]; for (i, v) in p.iter_mut().enumerate() { let (x, y) = (i % 700 % 50 / 5, i / 700 % 50 / 5); if x < 7 && y < 7 && !((x == 1 || x == 5) && (1..6).contains(&y) || (y == 1 || y == 5) && (1..6).contains(&x)) { *v = 20; } } let t = std::time::Instant::now(); assert!(read(&p, 700, 700).is_none()); assert!(t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
    }
    #[test] fn nothing_hidden_in_the_words() { assert_eq!(clean("https://good.example/\u{202e}moc.live\u{200b}\0\x07\r\nsecond\r"), "https://good.example/moc.live\nsecond"); assert_eq!(clean("関所 привет"), "関所 привет"); assert_eq!(clean(&"a".repeat(20_000)).len(), 8000); }
}
