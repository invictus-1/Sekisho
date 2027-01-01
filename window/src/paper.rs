// SPDX-License-Identifier: GPL-3.0-only

//! A sheet of paper in the picture: where its four corners are, and the sheet alone, seen from straight above.
use crate::cam::Frame;

pub type Pt = (f64, f64);
/// Four corners, clockwise from the top left, each from 0 to 1 across the picture.
pub type Quad = [Pt; 4];

/// The rule that carries four points onto four others, as seen by a lens. Nothing when they lie in a line.
pub fn lay(from: &[Pt; 4], to: &[Pt; 4]) -> Option<[f64; 8]> {
    let mut m = [[0f64; 9]; 8];
    for i in 0..4 { let ((x, y), (u, v)) = (from[i], to[i]); m[i * 2] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u]; m[i * 2 + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v]; }
    for c in 0..8 {
        let p = (c..8).max_by(|&a, &b| m[a][c].abs().total_cmp(&m[b][c].abs()))?; if m[p][c].abs() < 1e-9 { return None; } m.swap(c, p);
        for r in 0..8 { if r != c { let k = m[r][c] / m[c][c]; for j in c..9 { m[r][j] -= k * m[c][j]; } } }
    }
    Some(std::array::from_fn(|i| m[i][8] / m[i][i]))
}
pub fn at(k: &[f64; 8], (x, y): Pt) -> Pt { let d = k[6] * x + k[7] * y + 1.0; ((k[0] * x + k[1] * y + k[2]) / d, (k[3] * x + k[4] * y + k[5]) / d) }
fn cross(a: Pt, b: Pt, c: Pt) -> f64 { (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0) }
fn far(a: Pt, b: Pt) -> f64 { (a.0 - b.0).hypot(a.1 - b.1) }
fn area(p: &[Pt]) -> f64 { (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a.0 * b.1 - b.0 * a.1 }).sum::<f64>() / 2.0 }
/// Where two lines meet.
fn meet(a: Pt, b: Pt, c: Pt, d: Pt) -> Option<Pt> { let (r, s) = ((b.0 - a.0, b.1 - a.1), (d.0 - c.0, d.1 - c.1)); let k = r.0 * s.1 - r.1 * s.0; if k.abs() < 1e-9 * r.0.hypot(r.1) * s.0.hypot(s.1) { return None; } let t = ((c.0 - a.0) * s.1 - (c.1 - a.1) * s.0) / k; Some((a.0 + t * r.0, a.1 + t * r.1)) }

/// The smallest shape around them that bends only one way.
fn hull(mut p: Vec<Pt>) -> Vec<Pt> {
    p.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))); p.dedup(); if p.len() < 3 { return p; } let mut h: Vec<Pt> = vec![];
    for turn in 0..2 { let from = h.len(); let all: Box<dyn Iterator<Item = &Pt>> = if turn == 0 { Box::new(p.iter()) } else { Box::new(p.iter().rev()) }; for &q in all { while h.len() >= from + 2 && cross(h[h.len() - 2], h[h.len() - 1], q) <= 0.0 { h.pop(); } h.push(q); } h.pop(); }
    h
}
/// The same with four corners: the side that costs least is left out, and its neighbours go on until they meet.
fn four(mut h: Vec<Pt>) -> Option<[Pt; 4]> {
    while h.len() > 4 {
        let n = h.len(); let mut best: Option<(f64, usize, Pt)> = None;
        for i in 0..n { let (a, b, c, d) = (h[(i + n - 1) % n], h[i], h[(i + 1) % n], h[(i + 2) % n]); let Some(m) = meet(a, b, d, c) else { continue }; if cross(b, c, m) > 0.0 { continue; } let more = cross(b, c, m).abs(); if best.is_none_or(|x| more < x.0) { best = Some((more, i, m)); } }
        let (_, i, m) = best?; let j = (i + 1) % n; h[i] = m; h.remove(j);
    }
    h.try_into().ok()
}
/// The light in the picture, smaller: each point the middle of those it stands for.
fn small(f: &Frame, w: usize) -> (Vec<u8>, usize, usize) {
    let w = w.min(f.w); let h = (f.h * w / f.w).max(1); let mut o = vec![0u8; w * h];
    for y in 0..h { let (y0, y1) = (y * f.h / h, ((y + 1) * f.h / h).max(y * f.h / h + 1)); for x in 0..w { let (x0, x1) = (x * f.w / w, ((x + 1) * f.w / w).max(x * f.w / w + 1)); let mut s = 0u32; for r in y0..y1 { s += f.b[r * f.w + x0..r * f.w + x1].iter().map(|&b| b as u32).sum::<u32>(); } o[y * w + x] = (s / ((y1 - y0) * (x1 - x0)) as u32) as u8; } }
    (o, w, h)
}
/// The sheet: the largest bright patch with four straight sides that lies in the picture with all of it.
pub fn find(f: &Frame) -> Option<Quad> {
    if f.w < 64 || f.h < 64 || f.b.len() < f.w * f.h { return None; }
    let (l, w, h) = small(f, 480); let mut many = [0usize; 256]; for &b in &l { many[b as usize] += 1; } let all = w * h;
    // So bright that a tenth, a fifth ... of the picture is brighter.
    let mut steps = vec![]; let (mut sum, mut next) = (0, 1); for b in (0..256).rev() { sum += many[b]; while next < 19 && sum * 20 >= all * next { steps.push(b as u8); next += 1; } } steps.dedup();
    let mut best: Option<(f64, [Pt; 4])> = None; let mut seen = vec![0u8; all]; let mut stack = vec![];
    for (n, &t) in steps.iter().enumerate() {
        let n = n as u8 + 1;
        for from in 0..all { if seen[from] == n || l[from] < t { continue; }
            // One patch: how large, and its outermost points in each row.
            let (mut count, mut edge) = (0usize, 0usize); let mut ends = vec![(usize::MAX, 0usize); h]; seen[from] = n; stack.push(from);
            while let Some(i) = stack.pop() {
                let (x, y) = (i % w, i / w); count += 1; if x == 0 || y == 0 || x == w - 1 || y == h - 1 { edge += 1; } ends[y] = (ends[y].0.min(x), ends[y].1.max(x));
                let mut go = |j: usize| if seen[j] != n && l[j] >= t { seen[j] = n; stack.push(j); }; if x > 0 { go(i - 1); } if x + 1 < w { go(i + 1); } if y > 0 { go(i - w); } if y + 1 < h { go(i + w); }
            }
            if count * 16 < all || edge > (w + h) / 40 { continue; }
            let pts: Vec<Pt> = ends.iter().enumerate().filter(|(_, e)| e.0 != usize::MAX).flat_map(|(y, e)| [(e.0 as f64, y as f64), (e.0 as f64, y as f64 + 1.0), (e.1 as f64 + 1.0, y as f64), (e.1 as f64 + 1.0, y as f64 + 1.0)]).collect();
            let hl = hull(pts); let solid = area(&hl).abs(); let Some(q) = four(hl) else { continue }; let whole = area(&q).abs(); if whole < 1.0 { continue; }
            let (fill, straight) = (count as f64 / whole, solid / whole); if fill < 0.72 || straight < 0.93 || !fair(&q, w as f64, h as f64) { continue; }
            // Brighter on the inside along each side, or it is no edge.
            let c = (q.iter().map(|p| p.0).sum::<f64>() / 4.0, q.iter().map(|p| p.1).sum::<f64>() / 4.0); let g = |x: f64, y: f64| l[(y.clamp(0.0, h as f64 - 1.0)) as usize * w + x.clamp(0.0, w as f64 - 1.0) as usize] as f64;
            let edge = (0..4).map(|i| { let (a, b) = (q[i], q[(i + 1) % 4]); let d = far(a, b); let (mut nx, mut ny) = ((b.1 - a.1) / d, -(b.0 - a.0) / d); if (c.0 - a.0) * nx + (c.1 - a.1) * ny < 0.0 { nx = -nx; ny = -ny; } (2..30).filter(|k| { let s = *k as f64 / 31.0; let (x, y) = (a.0 + (b.0 - a.0) * s, a.1 + (b.1 - a.1) * s); g(x + nx * 2.5, y + ny * 2.5) - g(x - nx * 2.5, y - ny * 2.5) > 10.0 }).count() }).min().unwrap_or(0) as f64 / 28.0; if edge < 0.5 { continue; }
            let score = whole / all as f64 * straight * straight * fill.min(0.9) * edge; if best.as_ref().is_none_or(|b| score > b.0) { best = Some((score, q)); }
        }
    }
    let q = best?.1; let (kx, ky) = (f.w as f64 / w as f64, f.h as f64 / h as f64); let q = sharpen(f, &q.map(|p| (p.0 * kx, p.1 * ky)), kx.max(ky) * 3.0 + 2.0);
    Some(first(q).map(|p| ((p.0 / f.w as f64).clamp(0.0, 1.0), (p.1 / f.h as f64).clamp(0.0, 1.0))))
}
/// Four corners as a sheet has them, seen from not too flat.
fn fair(q: &[Pt; 4], w: f64, h: f64) -> bool {
    (0..4).all(|i| { let (a, b, c) = (q[(i + 3) % 4], q[i], q[(i + 1) % 4]); let (u, v) = (far(a, b), far(c, b)); let m = w.min(h); if u < m * 0.12 || v < m * 0.12 || b.0 < -w * 0.02 || b.1 < -h * 0.02 || b.0 > w * 1.02 || b.1 > h * 1.02 { return false; } (((a.0 - b.0) * (c.0 - b.0) + (a.1 - b.1) * (c.1 - b.1)) / (u * v)).abs() < 0.75 })
}
/// Clockwise, and the one nearest to the top left first.
fn first(mut q: [Pt; 4]) -> [Pt; 4] { if area(&q) < 0.0 { q.reverse(); } let i = (0..4).min_by(|&a, &b| (q[a].0 + q[a].1).total_cmp(&(q[b].0 + q[b].1))).unwrap_or(0); q.rotate_left(i); q }
/// Each side where the light really changes, measured in the whole picture.
fn sharpen(f: &Frame, q: &[Pt; 4], reach: f64) -> [Pt; 4] {
    let light = |p: Pt| -> f64 { let (x, y) = (p.0.clamp(0.0, f.w as f64 - 1.001), p.1.clamp(0.0, f.h as f64 - 1.001)); let (i, j, s, t) = (x as usize, y as usize, x.fract(), y.fract()); let g = |x: usize, y: usize| f.b[(y.min(f.h - 1)) * f.w + x.min(f.w - 1)] as f64; (g(i, j) * (1.0 - s) + g(i + 1, j) * s) * (1.0 - t) + (g(i, j + 1) * (1.0 - s) + g(i + 1, j + 1) * s) * t };
    let inward = if area(q) > 0.0 { 1.0 } else { -1.0 };
    let sides: Vec<(Pt, Pt)> = (0..4).map(|i| {
        let (a, b) = (q[i], q[(i + 1) % 4]); let d = far(a, b); let (dx, dy) = ((b.0 - a.0) / d, (b.1 - a.1) / d); let (nx, ny) = (-dy * inward, dx * inward);
        let mut v: Vec<(f64, f64)> = (0..40).filter_map(|k| { let s = d * (0.08 + 0.84 * k as f64 / 39.0); let p = |o: f64| light((a.0 + dx * s + nx * o - 0.5, a.1 + dy * s + ny * o - 0.5)); let n = (reach * 2.0) as i32; let (o, rise) = (-n..=n).map(|o| o as f64 / 2.0).map(|o| (o, p(o + 1.0) - p(o - 1.0))).max_by(|x, y| x.1.total_cmp(&y.1))?; (rise > 12.0).then_some((s, o)) }).collect();
        if v.len() < 12 { return (a, b); }
        // A straight line through them; what lies off it, such as a finger, is left out.
        let line = |v: &[(f64, f64)]| { let n = v.len() as f64; let (mx, my) = (v.iter().map(|p| p.0).sum::<f64>() / n, v.iter().map(|p| p.1).sum::<f64>() / n); let k = v.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum::<f64>() / v.iter().map(|p| (p.0 - mx).powi(2)).sum::<f64>().max(1e-9); (k, my - k * mx) };
        let mid = { let mut o: Vec<f64> = v.iter().map(|p| p.1).collect(); o.sort_by(f64::total_cmp); o[o.len() / 2] }; v.retain(|p| (p.1 - mid).abs() < reach * 0.7); for _ in 0..3 { if v.len() < 8 { return (a, b); } let (k, c) = line(&v); let worst = v.iter().map(|p| (p.1 - k * p.0 - c).abs()).fold(0.0, f64::max); if worst < 0.8 { break; } v.retain(|p| (p.1 - k * p.0 - c).abs() < worst * 0.6); }
        if v.len() < 8 { return (a, b); } let (k, c) = line(&v); let p = |s: f64| { let o = k * s + c; (a.0 + dx * s + nx * o, a.1 + dy * s + ny * o) }; (p(0.0), p(d))
    }).collect();
    std::array::from_fn(|i| { let (a, b) = (sides[(i + 3) % 4], sides[i]); meet(a.0, a.1, b.0, b.1).filter(|m| far(*m, q[i]) < reach * 4.0).unwrap_or(q[i]) })
}
/// How wide it really is for its height: what is farther away looks smaller. Counts with the lens most cameras in a PC have.
fn shape(p: &[Pt; 4], w: f64, h: f64) -> Option<f64> {
    type V = [f64; 3]; let lens = w.max(h) * 0.95; let m = p.map(|p| [(p.0 - w / 2.0) / lens, (p.1 - h / 2.0) / lens, 1.0]); let x = |a: V, b: V| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]; let dot = |a: V, b: V| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (a, r, o, u) = (m[0], m[1], m[2], m[3]); let (k, l) = (dot(x(a, o), u) / dot(x(r, o), u), dot(x(a, o), r) / dot(x(u, o), r)); let side = |k: f64, v: V| { let n = [k * v[0] - a[0], k * v[1] - a[1], k * v[2] - a[2]]; dot(n, n).sqrt() }; let s = side(k, r) / side(l, u); s.is_finite().then_some(s)
}
/// The sheet alone, seen from straight above. Nearly the shape of A4 or US Letter becomes just that.
pub fn straight(f: &Frame, q: &Quad) -> Option<Frame> {
    let p = q.map(|p| (p.0 * f.w as f64, p.1 * f.h as f64)); let (mut w, mut h) = (far(p[0], p[1]).max(far(p[3], p[2])), far(p[0], p[3]).max(far(p[1], p[2])));
    if let Some(k) = shape(&p, f.w as f64, f.h as f64).filter(|k| (0.1..10.0).contains(k)) { if w / h > k { h = w / k; } else { w = h * k; } }
    let r = w.max(h) / w.min(h); if let Some(k) = [std::f64::consts::SQRT_2, 11.0 / 8.5].into_iter().min_by(|a, b| (r / a - 1.0).abs().total_cmp(&(r / b - 1.0).abs())).filter(|k| (r / k - 1.0).abs() < 0.05) { if w > h { w = h * k; } else { h = w * k; } }
    let (w, h) = ((w as usize / 2 * 2).min(f.w * 2), (h as usize / 2 * 2).min(f.w * 2)); if w < 32 || h < 32 { return None; }
    let k = lay(&[(0.0, 0.0), (w as f64, 0.0), (w as f64, h as f64), (0.0, h as f64)], &p)?; let (yy, uv) = f.b.split_at(f.w * f.h); let mut b = vec![0u8; w * h * 3 / 2]; let (oy, ouv) = b.split_at_mut(w * h);
    // `n` values beside each other, `s` how much coarser the plane is.
    let mix = |src: &[u8], sw: usize, sh: usize, n: usize, c: usize, x: f64, y: f64| -> u8 { let (x, y) = (x.clamp(0.0, sw as f64 - 1.0), y.clamp(0.0, sh as f64 - 1.0)); let (i, j, s, t) = (x as usize, y as usize, x.fract(), y.fract()); let g = |x: usize, y: usize| src[y.min(sh - 1) * sw * n + x.min(sw - 1) * n + c] as f64; ((g(i, j) * (1.0 - s) + g(i + 1, j) * s) * (1.0 - t) + (g(i, j + 1) * (1.0 - s) + g(i + 1, j + 1) * s) * t + 0.5) as u8 };
    let parts = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 4); let rows = h.div_ceil(parts * 2) * 2; let (k, mix) = (&k, &mix);
    std::thread::scope(|s| for (n, (a, c)) in oy.chunks_mut(rows * w).zip(ouv.chunks_mut(rows / 2 * w)).enumerate() { s.spawn(move || {
        for (i, row) in a.chunks_mut(w).enumerate() { for (x, o) in row.iter_mut().enumerate() { let p = at(k, (x as f64 + 0.5, (n * rows + i) as f64 + 0.5)); *o = mix(yy, f.w, f.h, 1, 0, p.0 - 0.5, p.1 - 0.5); } }
        for (i, row) in c.chunks_mut(w).enumerate() { for (x, o) in row.chunks_mut(2).enumerate() { let p = at(k, (x as f64 * 2.0 + 1.0, (n * rows + i * 2) as f64 + 1.0)); for (c, o) in o.iter_mut().enumerate() { *o = mix(uv, f.w / 2, f.h / 2, 2, c, p.0 / 2.0 - 0.5, p.1 / 2.0 - 0.5); } } }
    }); });
    Some(Frame { w, h, b, hd: f.hd, full: f.full })
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A desk with a sheet on it that has lines of writing, as a lens sees it.
    pub fn desk(w: usize, h: usize, q: &[Pt; 4], paper: u8, wood: u8) -> Frame {
        let k = lay(q, &[(0.0, 0.0), (210.0, 0.0), (210.0, 297.0), (0.0, 297.0)]).unwrap(); let mut b = vec![128u8; w * h * 3 / 2]; let mut r = 7u32;
        for y in 0..h { for x in 0..w { let mut s = 0u32; for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] { let (u, v) = at(&k, (x as f64 + dx, y as f64 + dy)); s += if (0.0..210.0).contains(&u) && (0.0..297.0).contains(&v) { if u > 20.0 && u < 190.0 && v > 25.0 && v < 270.0 && v % 9.0 < 3.0 && (u as u32 * 7 / 5) % 5 != 0 { 40 } else { paper as u32 - (v / 12.0) as u32 } } else { wood as u32 + (x * 13 / w) as u32 }; } r ^= r << 13; r ^= r >> 17; r ^= r << 5; b[y * w + x] = (s / 4 + r % 7) as u8; } }
        Frame { w, h, b, hd: true, full: true }
    }
    #[test] fn finds_the_sheet() {
        for (w, h, q) in [(1280usize, 720usize, [(400.0, 80.0), (820.0, 90.0), (880.0, 660.0), (340.0, 650.0)]), (1920, 1080, [(700.0, 100.0), (1300.0, 260.0), (1080.0, 980.0), (480.0, 800.0)]), (640, 360, [(200.0, 40.0), (420.0, 50.0), (430.0, 330.0), (190.0, 320.0)])] {
            for (paper, wood) in [(235u8, 60u8), (200, 110), (160, 30)] {
                let f = desk(w, h, &q, paper, wood); let t = std::time::Instant::now(); let got = find(&f).unwrap_or_else(|| panic!("{w}x{h} {paper} on {wood}: not found")); let ms = t.elapsed().as_millis();
                for i in 0..4 { let d = far((got[i].0 * w as f64, got[i].1 * h as f64), q[i]); assert!(d < 2.5, "{w}x{h} {paper} on {wood}, corner {i}: {d:.1} off, {ms} ms, {:?}", got.map(|p| (p.0 * w as f64, p.1 * h as f64))); }
                let s = straight(&f, &got).unwrap(); assert!(s.b.len() == s.w * s.h * 3 / 2);
                // Nothing of the desk is left at its edges, and a row of writing is level.
                let row = |y: usize, a: usize, b: usize| s.b[y * s.w + a..y * s.w + b].iter().map(|&v| v as u32).sum::<u32>() / (b - a) as u32; for y in [3, s.h - 4] { assert!(row(y, 3, s.w - 3) > (paper as u32 + wood as u32) / 2, "edge {y}"); }
            }
        }
    }
    /// A4 held at a slant before lenses of different width comes out as A4, and its lines level.
    #[test] fn keeps_its_shape() {
        for lens in [0.8, 0.95, 1.15] { for (tip, turn) in [(0.0f64, 0.0f64), (0.5, 0.0), (0.0, 0.5), (0.4, -0.3), (-0.45, 0.25)] { for wide in [false, true] {
            let (w, h) = (1280usize, 720usize); let (a, b) = if wide { (148.5, 105.0) } else { (105.0, 148.5) }; let q = [(-a, -b), (a, -b), (a, b), (-a, b)].map(|(x, y): Pt| { let (y, z) = (y * tip.cos(), y * tip.sin()); let (x, z) = (x * turn.cos() + z * turn.sin(), z * turn.cos() - x * turn.sin()); let k = w as f64 * lens / (z + 620.0 * lens); (x * k + 640.0, y * k + 360.0) });
            let s = straight(&Frame { w, h, b: vec![128; w * h * 3 / 2], hd: true, full: true }, &q.map(|p| (p.0 / w as f64, p.1 / h as f64))).unwrap(); let r = s.w.max(s.h) as f64 / s.w.min(s.h) as f64; assert!((s.w > s.h) == wide && (r - 1.414).abs() < 0.01, "lens {lens}, {tip} {turn}: {}x{}", s.w, s.h);
        } } }
    }
    #[test] fn no_sheet_is_no_sheet() {
        let plain = Frame { w: 640, h: 360, b: vec![120; 640 * 360 * 3 / 2], hd: true, full: true }; assert!(find(&plain).is_none());
        // One that hangs out of the picture, one that is far too small, a landscape, and round things.
        assert!(find(&desk(640, 360, &[(300.0, -60.0), (700.0, -40.0), (720.0, 300.0), (290.0, 320.0)], 230, 50)).is_none()); assert!(find(&desk(640, 360, &[(300.0, 100.0), (340.0, 100.0), (340.0, 150.0), (300.0, 150.0)], 230, 50)).is_none());
        let mut f = plain.clone(); for y in 0..360i32 { for x in 0..640i32 { f.b[(y * 640 + x) as usize] = if (x - 320).pow(2) + (y - 180).pow(2) < 120 * 120 { 220 } else { 40 }; } } assert!(find(&f).is_none());
        for (w, h) in [(0, 0), (10, 10), (64, 64)] { let _ = find(&Frame { w, h, b: vec![0; w * h * 3 / 2], hd: true, full: true }); }
    }
    #[test] fn anything_may_come() {
        let mut r = 99u32; for n in 0..60 { let (w, h) = (64 + n * 7 / 2 * 2, 64 + n * 3 / 2 * 2); let b = (0..w * h * 3 / 2).map(|i| { r ^= r << 13; r ^= r >> 17; r ^= r << 5; if n % 3 == 0 { r as u8 } else { (r as usize % 90 + (i / 97) % 160) as u8 } }).collect(); let f = Frame { w, h, b, hd: true, full: false }; if let Some(q) = find(&f) { let _ = straight(&f, &q); } }
        let f = Frame { w: 100, h: 100, b: vec![9; 15000], hd: true, full: true }; for q in [[(0.0, 0.0); 4], [(0.0, 0.0), (1.0, 1.0), (0.5, 0.5), (0.2, 0.2)], [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]] { let _ = straight(&f, &q); }
    }
}
