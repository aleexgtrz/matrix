//! Places: a bridge, a city of neon and a lighthouse on a cliff. For the wallpaper.
//!
//! As in `sights`, `x` goes from the middle and `y` up, in the dots of a screen that is 160 high. What never moves is worked out once.
use crate::wall::{chance, level, noise, Grid, HOT, TOP};
use smooth_core::config::Scene;
use std::f32::consts::PI;

struct Space {
    k: f32,
    mid: f32,
    floor: f32,
}
impl Space {
    fn of(g: &Grid) -> Space {
        let k = g.h.min(g.w * 9 / 16) as f32 / 160.0;
        Space { k, mid: g.w as f32 / 2.0, floor: (g.h as f32 + 160.0 * k) / 2.0 }
    }
    fn at(&self, gx: usize, gy: usize) -> (f32, f32) {
        ((gx as f32 + 0.5 - self.mid) / self.k, (self.floor - gy as f32 - 0.5) / self.k)
    }
    fn dot(&self, g: &mut Grid, x: f32, y: f32, v: u8) {
        let (gx, gy) = ((self.mid + x * self.k).floor() as i32, (self.floor - y * self.k).floor() as i32);
        g.set(gx, gy, v);
    }
    /// Go over the dots of a part of the picture, and change those that have something there.
    fn part(&self, g: &mut Grid, (l, r): (f32, f32), (low, high): (f32, f32), f: impl Fn(f32, f32) -> Option<u8>) {
        let x = |x: f32| (self.mid + x * self.k).clamp(0.0, g.w as f32) as usize;
        let y = |y: f32| (self.floor - y * self.k).clamp(0.0, g.h as f32) as usize;
        for gy in y(high)..y(low) {
            for gx in x(l)..x(r) {
                let (px, py) = self.at(gx, gy);
                if let Some(v) = f(px, py) {
                    g.cells[gy * g.w + gx] = v;
                }
            }
        }
    }
}

fn star(gx: usize, gy: usize, t: f32) -> u8 {
    if chance(gx, gy, 1) > 0.993 {
        level(0.32 + 0.32 * (t * (0.4 + chance(gx, gy, 2)) + chance(gy, gx, 4) * 6.0).sin())
    } else {
        0
    }
}

/// Water below `shore` that shows what is above it.
fn mirror(g: &mut Grid, s: &Space, shore: f32, squeeze: f32, dim: f32, t: f32, wet: impl Fn(usize, usize) -> bool) {
    let from = s.floor - shore * s.k;
    for gy in from.ceil().max(0.0) as usize..g.h {
        let deep = gy as f32 + 0.5 - from;
        let up = from - deep * squeeze;
        for gx in 0..g.w {
            let x = s.at(gx, gy).0;
            if !wet(gx, gy) {
                continue;
            }
            let d = deep / s.k;
            let sway = ((d * 1.1 - t * 1.5).sin() + (d * 0.43 + t * 0.8 + x * 0.05).sin()) * (0.4 + d * 0.09).min(2.6) * s.k;
            let at = (gx as f32 + sway).clamp(0.0, g.w as f32 - 1.0) as usize;
            let v = if up < 0.0 { 0 } else { g.cells[up as usize * g.w + at] };
            let fade = dim * (1.0 - 0.45 * d / shore.max(1.0));
            g.cells[gy * g.w + gx] = (v & HOT) | ((v & TOP) as f32 * fade.max(0.0)).round() as u8;
        }
    }
}

pub fn draw(scene: Scene, g: &mut Grid, base: &mut Vec<u8>, t: f32) {
    let s = Space::of(g);
    if base.is_empty() {
        let still: fn(f32, f32) -> u8 = match scene {
            Scene::Cyberpunk => streets,
            _ => cliff,
        };
        let far = s.mid / s.k;
        let still = |x, y| if scene == Scene::Bridge { span(x, y, far) } else { still(x, y) };
        *base = (0..g.w * g.h).map(|i| s.at(i % g.w, i / g.w)).map(|(x, y)| still(x, y)).collect();
    }
    match scene {
        Scene::Bridge => bridge(g, &s, base, t),
        Scene::Cyberpunk => city(g, &s, base, t),
        _ => lighthouse(g, &s, base, t),
    }
}

// ---- The bridge

/// It is as wide as there is room: on two screens a tower stands on each, and the road goes from one to the other.
const SEA: f32 = 36.0;
const ROAD: f32 = 66.0;
const PEAK: f32 = 133.0;

/// How high the big cable hangs, this far from the middle. The towers are at `tower`.
fn cable(x: f32, tower: f32) -> f32 {
    let x = x.abs();
    if x < tower {
        ROAD + 6.0 + (PEAK - ROAD - 6.0) * (x / tower).powi(2)
    } else {
        let f = ((x - tower) / tower).min(1.0);
        PEAK - (PEAK - ROAD) * (1.32 * f - 0.32 * f * f)
    }
}

/// What does not move. `far` is where the picture ends on both sides.
fn span(x: f32, y: f32, far: f32) -> u8 {
    let tower = (far * 0.5).round();
    let m = x.abs() - tower;
    // The towers: two legs that get thinner, held together above the road.
    if y > SEA - 1.0 && y < PEAK + 3.0 {
        let (out, thick) = match y {
            y if y < ROAD => (10.0, 5.0),
            y if y < 96.0 => (9.0, 4.0),
            y if y < 122.0 => (8.0, 3.4),
            _ => (7.0, 3.0),
        };
        if m.abs() < out && m.abs() > out - thick {
            return HOT | if m * x.signum() < 0.0 { 14 } else { 9 };
        }
        let beam = [(88.0, 97.0), (110.0, 117.0), (126.0, 133.0)].iter().any(|b| (b.0..b.1).contains(&y));
        if beam && m.abs() < out {
            return HOT | if (y as i32) % 3 == 0 { 7 } else { 11 };
        }
        if y < ROAD - 8.0 && m.abs() < out && ((m + y * 0.9).rem_euclid(14.0) < 1.3 || (m - y * 0.9).rem_euclid(14.0) < 1.3) {
            return HOT | 7;
        }
    }
    // What they stand on.
    if (SEA - 1.0..SEA + 5.0).contains(&y) && m.abs() < 15.0 {
        return if y > SEA + 3.5 { 9 } else { 5 };
    }
    // The road, and what makes it stiff.
    let d = y - ROAD;
    if (-1.0..1.0).contains(&d) {
        return HOT | 13;
    }
    if (-7.5..-6.5).contains(&d) {
        return HOT | 9;
    }
    if (-6.5..-1.0).contains(&d) {
        let z = (x + 1200.0).rem_euclid(12.0);
        return if ((z - 6.0).abs() - (d + 7.0)).abs() < 0.8 { HOT | 7 } else { 0 };
    }
    let top = cable(x, tower);
    if d > 0.0 {
        let slope = (cable(x + 0.5, tower) - cable(x - 0.5, tower)).abs();
        if (y - top).abs() < 0.8 + slope * 0.45 {
            return HOT | TOP;
        }
        if y < top && (x + 1200.0).rem_euclid(7.0) < 1.0 {
            return HOT | 5;
        }
    }
    // The other side, with its lights.
    let hill = |seed: u32, wide: f32| noise(x / wide + 300.0, 0.0, 4096, seed) * 0.7 + noise(x / wide * 3.1 + 300.0, 0.0, 4096, seed + 1) * 0.3;
    let edge = (x.abs() / far).powi(2);
    if y > SEA {
        let near = SEA + 2.0 + 13.0 * hill(141, 40.0) + 12.0 * edge;
        if y < near {
            let (gx, gy) = ((x + 2000.0) as usize, y as usize);
            let lamp = y < SEA + 9.0 && chance(gx, gy, 143) > 0.93;
            return if lamp { 9 } else { 2 };
        }
        if y < SEA + 14.0 + 26.0 * hill(145, 75.0) + 16.0 * edge {
            return 1;
        }
    }
    0
}

/// A ship that takes minutes to pass, with its bow to the right. `x` goes from its middle and `y` up from the water.
fn ship(x: f32, y: f32) -> Option<u8> {
    if y < 6.0 {
        let (stern, bow) = (-33.0 - y * 0.2, 30.0 + y * 1.1);
        return (x > stern && x < bow).then_some(if y > 4.8 { 12 } else { 4 });
    }
    if (-31.0..-22.0).contains(&x) && y < 19.0 {
        let pane = (y.rem_euclid(4.0) < 1.6) && (x + 40.0).rem_euclid(3.0) < 1.8 && y > 8.0;
        return Some(if pane { TOP } else { 6 });
    }
    if (-28.0..-26.0).contains(&x) && y < 23.0 {
        return Some(8);
    }
    // Boxes, higher in the middle.
    let n = ((x + 20.0) / 7.0).floor();
    if (0.0..6.0).contains(&n) {
        let high = 1.0 + (chance(n as usize, 3, 151) * 2.99).floor();
        let (bx, by) = ((x + 20.0).rem_euclid(7.0), y - 6.0);
        if by < high * 4.0 && bx < 6.2 && by.rem_euclid(4.0) < 3.2 {
            return Some([3, 5, 8, HOT | 6][(chance(n as usize, (by / 4.0) as usize, 152) * 3.99) as usize]);
        }
    }
    None
}

fn bridge(g: &mut Grid, s: &Space, base: &[u8], t: f32) {
    let far = s.mid / s.k;
    let tower = (far * 0.5).round();
    let moon = (-tower * 0.42, 113.0, 15.0);
    let w = g.w;
    g.each(|gx, gy| {
        let v = base[gy * w + gx];
        let (x, y) = s.at(gx, gy);
        if v > 1 || y < SEA {
            return v;
        }
        let (dx, dy) = ((x - moon.0) / moon.2, (y - moon.1) / moon.2);
        let d = dx.hypot(dy);
        if d < 1.0 {
            let sea = noise(dx * 1.7 + 40.3, dy * 1.7 + 0.4, 4096, 147) * 0.6 + noise(dx * 4.3 + 40.0, dy * 4.3, 4096, 148) * 0.4;
            return level(0.8 - 0.22 * d * d - ((sea - 0.44) * 2.4).clamp(0.0, 0.34));
        }
        if v > 0 {
            return v;
        }
        star(gx, gy, t).max(level(0.13 * (1.7 - d)))
    });
    // Both lamps on the towers go on and off together.
    let lamp = level(0.35 + 0.65 * (t * 1.6).sin().max(0.0));
    for side in [-1.0, 1.0] {
        s.part(g, (side * tower - 1.5, side * tower + 1.5), (PEAK + 3.0, PEAK + 6.0), |_, _| Some(lamp));
    }
    // Lamps along the road, and what drives there from one end to the other.
    let mut x = -(far / 28.0).floor() * 28.0 + 14.0;
    while x < far {
        s.dot(g, x, ROAD + 7.0, 13);
        x += 28.0;
    }
    let long = 2.0 * far + 40.0;
    let cars = (long / 26.0) as usize;
    for i in 0..cars * 2 {
        let right = i % 2 == 0;
        // Those in one direction keep their distance.
        let at = (i / 2) as f32 / cars as f32 * long + chance(i, 1, 153) * 13.0 + t * if right { 11.0 } else { 9.0 };
        let x = (at.rem_euclid(long) - long / 2.0) * if right { 1.0 } else { -1.0 };
        let y = ROAD + if right { 1.0 } else { 3.4 };
        let size = if chance(i, 2, 153) > 0.82 { 8.0 } else { 4.0 };
        s.part(g, (x - size / 2.0, x + size / 2.0), (y, y + 2.0), |px, _| {
            let front = (px - x) * if right { 1.0 } else { -1.0 } + size / 2.0;
            Some(if front > size - 1.2 { TOP } else { 6 })
        });
    }
    let way = 2.0 * far + 140.0;
    let sail = (t * 2.6 + way * 0.42).rem_euclid(way) - way / 2.0;
    s.part(g, (sail - 42.0, sail + 42.0), (SEA - 1.0, SEA + 25.0), |x, y| ship(x - sail, y - SEA + 1.0));
    mirror(g, s, SEA, 3.0, 0.62, t, |_, _| true);
    // Fog comes in low, behind the bridge.
    for gy in 0..g.h {
        for gx in 0..w {
            let ((x, y), i) = (s.at(gx, gy), gy * w + gx);
            let mid = 1.0 - ((y - SEA - 11.0) / 20.0).abs();
            if mid <= 0.0 || g.cells[i] & HOT != 0 {
                continue;
            }
            let f = noise(x * 0.016 - t * 0.05 + 500.0, y * 0.05, 4096, 155) * 0.6 + noise(x * 0.05 - t * 0.11 + 500.0, y * 0.16 + t * 0.02, 4096, 156) * 0.4;
            g.cells[i] = g.cells[i].max(level(((f - 0.4) * 1.5 * mid).clamp(0.0, 0.36)));
        }
    }
}

// ---- The city

const STREET: f32 = 24.0;
/// Windows that go on and off, neon that breathes, and neon that does not.
const PANE: u8 = 0x10;
const NEON: u8 = 0x20;
const TUBE: u8 = 0x40;
const SOLID: u8 = 0x80;

/// The towers in front: where the middle is, half the width, the height, and which kind.
const TOWERS: [(f32, f32, f32, u8); 9] = [
    (-131.0, 15.0, 118.0, 0),
    (-97.0, 17.0, 88.0, 1),
    (-63.0, 13.0, 124.0, 2),
    (-36.0, 11.0, 72.0, 3),
    (37.0, 11.0, 82.0, 0),
    (64.0, 13.0, 112.0, 1),
    (96.0, 16.0, 78.0, 2),
    (128.0, 14.0, 130.0, 3),
    (156.0, 12.0, 96.0, 0),
];

fn streets(x: f32, y: f32) -> u8 {
    let y = y - STREET;
    if y < 0.0 {
        return 0;
    }
    for (i, (mid, half, high, kind)) in TOWERS.iter().enumerate() {
        let (m, f) = (x - mid, y / high);
        // Upwards they get narrower, in steps.
        let wide = match kind {
            0 => {
                half * if f > 0.86 {
                    0.55
                } else if f > 0.68 {
                    0.8
                } else {
                    1.0
                }
            }
            1 => half * (1.0 - 0.16 * f),
            2 => half * if f > 0.92 { 0.4 } else { 1.0 },
            _ => half * if m > 0.0 && f > 0.78 { 0.35 } else { 1.0 },
        };
        let mast = y - high;
        if (0.0..14.0).contains(&mast) && m.abs() < 0.6 {
            return SOLID | if mast > 12.5 { NEON | 15 } else { 6 };
        }
        if y >= *high || m.abs() >= wide {
            continue;
        }
        let edge = wide - m.abs();
        if edge < 1.0 || high - y < 1.0 {
            return if *kind == 1 || *kind == 3 && m < 0.0 { SOLID | TUBE | 12 } else { SOLID | 9 };
        }
        if *kind == 2 && y.rem_euclid(24.0) < 1.0 {
            return SOLID | TUBE | 9;
        }
        if *kind == 0 && y.rem_euclid(17.0) < 1.0 {
            return SOLID | 7;
        }
        // Shops below.
        if y < 9.0 {
            return if y > 7.0 {
                SOLID | TUBE | 13
            } else if m.rem_euclid(6.0) < 1.0 {
                SOLID | 3
            } else {
                SOLID | level(0.75 - (7.0 - y) * 0.05)
            };
        }
        let (a, b) = (m + half, y);
        let (col, line) = if *kind == 3 { (a.rem_euclid(5.0) < 3.2, b.rem_euclid(3.0) < 1.0) } else { (a.rem_euclid(3.0) < 1.6, b.rem_euclid(4.0) < 2.0) };
        if col && line && edge > 1.8 {
            let lit = chance((a / 3.0) as usize + i * 40, (b / 4.0) as usize, 221);
            return if lit > 0.62 { SOLID | PANE | level(0.45 + lit * 0.45) } else { SOLID | 2 };
        }
        return SOLID | 1;
    }
    // More of it behind, paler the further it is.
    for (seed, wide, low, more, v) in [(222, 13.0, 34.0, 62.0, 4), (223, 9.0, 52.0, 72.0, 2)] {
        let n = ((x + 400.0) / wide).floor() as usize;
        // Lower in the middle, where the sun is.
        let high = (low + chance(n, 1, seed) * more) * (0.45 + (x.abs() / 90.0).min(0.75));
        if y < high {
            let a = (x + 400.0).rem_euclid(wide);
            let window = a.rem_euclid(2.0) < 1.0 && y.rem_euclid(3.0) < 1.0 && chance((x + 400.0) as usize, (y / 3.0) as usize, seed + 2) > 0.72;
            return if window {
                PANE | SOLID | (v * 2 + 1)
            } else if high - y < 1.0 || a < 1.0 {
                SOLID | (v + 2)
            } else {
                SOLID | (v / 2 + 1)
            };
        }
    }
    0
}

/// A sign that nobody can read, up a tower. Its letters change now and then.
fn sign(g: &mut Grid, s: &Space, (x, top): (f32, f32), letters: usize, seed: u32, t: f32) {
    let (wide, high) = (9.0, letters as f32 * 8.0 + 3.0);
    let out = chance((t * 9.0) as usize, 1, seed) > 0.985;
    s.part(g, (x, x + wide), (top - high, top), |px, py| {
        let (a, b) = ((px - x).floor() as i32, (top - py).floor() as i32);
        if a == 0 || a == wide as i32 - 1 || b == 0 || b == high as i32 - 1 {
            return Some(HOT | if out { 4 } else { 13 });
        }
        let (n, row, col) = ((b - 2).max(0) / 8, (b - 2).rem_euclid(8), a - 2);
        if !(0..5).contains(&col) || row > 6 || b < 2 {
            return Some(0);
        }
        let now = ((t + chance(n as usize, 2, seed) * 11.0) / 11.0) as usize;
        // The same on both sides looks like a letter.
        let (c, r) = (col.min(4 - col) as usize, row as usize / 2 * 2);
        let on = row % 2 == 0 && chance(c + n as usize * 5 + now * 97, r, seed) > 0.42 || row % 2 == 1 && c != 1 && chance(c + n as usize * 5 + now * 97, row as usize, seed) > 0.55;
        Some(if on && !out { 15 } else { 0 })
    });
}

fn city(g: &mut Grid, s: &Space, base: &[u8], t: f32) {
    let w = g.w;
    let tick = (t / 2.5) as usize;
    let (sx, sy, sr) = (0.0, STREET + 62.0, 40.0);
    g.each(|gx, gy| {
        let v = base[gy * w + gx];
        if v & TUBE != 0 {
            return HOT | v & TOP;
        }
        if v & NEON != 0 {
            return if (t * 0.8 + gx as f32 * 0.37).sin() > 0.0 { HOT | TOP } else { 4 };
        }
        if v & PANE != 0 {
            let (a, b) = (gx / 3, gy / 3);
            let on = chance(a + tick / 4 * 131, b, 224) > 0.12;
            let dot = if on { v & TOP } else { 2 };
            return if chance(a, b, 225) > 0.72 { HOT | dot } else { dot };
        }
        if v != 0 {
            return v & TOP;
        }
        let (x, y) = s.at(gx, gy);
        if y < STREET {
            return 0;
        }
        let d = (x - sx).hypot(y - sy);
        if d < sr {
            // Stripes that slide down over it.
            let f = (sy + sr - y) / (2.0 * sr);
            let gap = f > 0.42 && (y + t * 1.6).rem_euclid(6.0) < (f - 0.42) * 7.5;
            return if gap { 0 } else { HOT | level(1.0 - f * 0.45) };
        }
        level(0.20 * (1.0 - (d - sr) / 40.0).max(0.0)).max(star(gx, gy, t))
    });

    // Cars in the air, on three lanes. They pass behind the towers in front.
    for i in 0..13usize {
        let r = |n| chance(i, n, 226);
        let lane = i % 3;
        let to = if lane == 1 { -1.0 } else { 1.0 };
        let speed = 13.0 + lane as f32 * 5.0 + r(1) * 7.0;
        let x = ((r(2) * 400.0 + t * speed).rem_euclid(400.0) - 200.0) * to;
        let y = STREET + [48.0, 71.0, 97.0][lane] + r(3) * 7.0 + (t * 0.7 + r(4) * 6.0).sin();
        for n in -13..6i32 {
            for up in 0..3i32 {
                let v = match (n, up) {
                    (5, 0 | 1) => TOP,
                    (-1..=4, 0) => 10,
                    (-2..=5, 1) => 7,
                    (0..=2, 2) => 12,
                    (-13..=-3, 1) => HOT | level(0.95 + (n + 3) as f32 * 0.085),
                    _ => continue,
                };
                let (px, py) = (x + n as f32 * to, y + up as f32);
                let (gx, gy) = ((s.mid + px * s.k) as i32, (s.floor - py * s.k) as i32);
                if gx < 0 || gy < 0 || gx >= g.w as i32 || gy >= g.h as i32 {
                    continue;
                }
                let front = TOWERS.iter().any(|(m, half, high, _)| (px - m).abs() < *half && py - STREET < *high);
                if !front || lane == 0 && i % 2 == 0 {
                    g.cells[gy as usize * w + gx as usize] = v;
                }
            }
        }
    }

    for (at, letters, seed) in [((-113.0, 104.0), 4, 231), ((-70.0, 138.0), 6, 232), ((-31.0, 88.0), 4, 233), ((45.0, 96.0), 5, 234), ((84.0, 92.0), 4, 235), ((118.0, 140.0), 6, 236)] {
        sign(g, s, at, letters, seed, t);
    }
    // A screen on a tower, with waves on it.
    s.part(g, (55.0, 74.0), (100.0, 122.0), |x, y| {
        let (a, b) = (x - 55.0, y - 100.0);
        if !(1.0..18.0).contains(&a) || !(1.0..21.0).contains(&b) {
            return Some(11);
        }
        let v = (a * 0.55 + t * 1.3).sin() * 4.0 + (a * 0.23 - t * 0.9).sin() * 3.0 + 11.0;
        Some(if b < v { HOT | level(0.35 + 0.6 * b / v) } else { 0 })
    });

    // The railway across, and a train.
    let rail = STREET + 25.0;
    s.part(g, (-400.0, 400.0), (STREET, rail + 1.0), |x, y| {
        let post = (x + 21.0).rem_euclid(42.0) < 3.0;
        if y > rail - 3.0 {
            return Some(if y > rail { 13 } else { 4 });
        }
        post.then_some(if (x + 21.0).rem_euclid(42.0) < 1.0 { 9 } else { 3 })
    });
    let front = (t * 34.0).rem_euclid(760.0) - 260.0;
    s.part(g, (front - 126.0, front), (rail + 1.0, rail + 11.0), |x, y| {
        let (a, b) = (front - x, y - rail - 1.0);
        let car = a.rem_euclid(42.0);
        if a < 9.0 && b > 9.0 - (9.0 - a) * 0.8 || car > 41.0 {
            return None;
        }
        Some(match () {
            _ if a < 1.6 && b < 3.0 => TOP,
            _ if (4.0..7.5).contains(&b) && a > 5.0 => {
                if car.rem_euclid(6.0) < 1.0 {
                    5
                } else {
                    15
                }
            }
            _ if (1.6..2.8).contains(&b) => HOT | TOP,
            _ if b > 8.6 => 12,
            _ => 6,
        })
    });

    // People under umbrellas, dark before the shops.
    for i in 0..11usize {
        let r = |n| chance(i, n, 227);
        let to = if i % 2 == 0 { 1.0 } else { -1.0 };
        let x = ((r(1) * 320.0 + t * (2.6 + r(2) * 2.4)).rem_euclid(320.0) - 160.0) * to;
        let y = STREET - 1.0;
        let step = (t * 5.0 + r(3) * 6.0).sin() * 1.3;
        s.part(g, (x - 5.0, x + 5.0), (y, y + 12.0), |px, py| {
            let (a, b) = (px - x, py - y);
            let hood = (8.0..11.5).contains(&b) && (a / 4.6).powi(2) + ((b - 8.0) / 3.2).powi(2) < 1.0;
            if hood {
                return Some(if i % 3 == 0 { HOT | 14 } else { 13 });
            }
            let body = (2.8..7.5).contains(&b) && a.abs() < 1.5;
            let legs = b < 2.8 && ((a - step * (1.0 - b / 2.8)).abs() < 0.6 || (a + step * (1.0 - b / 2.8)).abs() < 0.6);
            (body || legs).then_some(0)
        });
    }
    mirror(g, s, STREET - 1.0, 4.2, 0.78, t, |_, _| true);
    s.part(g, (-400.0, 400.0), (STREET - 1.6, STREET - 0.6), |_, _| Some(9));

    // Rain, thin.
    for i in 0..g.w / 4 {
        let r = |n| chance(i, n, 228);
        let fall = (r(1) * 200.0 + t * (75.0 + r(2) * 40.0)).rem_euclid(200.0);
        for n in 0..4 {
            let (gx, gy) = ((r(3) * g.w as f32) as i32, (s.floor - (180.0 - fall + n as f32) * s.k) as i32);
            if gy >= 0 && gy < g.h as i32 {
                let c = &mut g.cells[gy as usize * w + gx as usize];
                if *c < 6 {
                    *c = 6 - n as u8;
                }
            }
        }
    }
}

// ---- The lighthouse

/// Where the sea ends, and where the top of the cliff is.
const HORIZON: f32 = 50.0;
const CLIFF: f32 = 74.0;
/// The middle of the lighthouse, and how high its lamp is.
const HOUSE: f32 = 60.0;
const LAMP: f32 = CLIFF + 56.0;

/// Where the rock begins at a height: it leans out over the sea, with ledges and cracks.
fn brink(y: f32) -> f32 {
    let f = ((y - 14.0) / (CLIFF - 14.0)).clamp(0.0, 1.0);
    let ledge = (noise(y * 0.13 + 30.0, 2.0, 4096, 261) - 0.5) * 11.0 + (noise(y * 0.5 + 30.0, 7.0, 4096, 262) - 0.5) * 4.0;
    12.0 + 20.0 * f.powf(0.7) - 7.0 * (f * PI).sin() * f + ledge
}
/// Its top, that goes up a little inland.
fn ridge(x: f32) -> f32 {
    let inland = (x - HOUSE - 22.0).max(0.0);
    CLIFF + (inland * 0.16).min(17.0) + (noise(x * 0.07 + 90.0, 0.0, 4096, 263) - 0.5) * (inland * 0.2).min(7.0)
}
/// Where it stands in the water, nearer to us the further it goes to the right.
fn shore(x: f32) -> f32 {
    22.0 - (x - 12.0) * 0.13 + (noise(x * 0.12 + 90.0, 3.0, 4096, 264) - 0.5) * 5.0
}
/// Two rocks that have broken off: the middle, half the width, the water and the height.
const STACKS: [(f32, f32, f32, f32); 2] = [(-9.0, 7.0, 25.0, 19.0), (-27.0, 4.5, 30.0, 8.0)];

fn rock(x: f32, y: f32, edge: f32) -> u8 {
    // The light falls on it from the left, from above, and the cracks between its blocks stay dark.
    let stone = |x: f32, y: f32| noise(x * 0.10 + 90.0, y * 0.055, 4096, 265) * 0.62 + noise(x * 0.27 + 90.0, y * 0.13, 4096, 266) * 0.38;
    let slope = stone(x + 1.3, y - 1.0) - stone(x - 1.3, y + 1.0);
    let layer = (y + x * 0.12 + (noise(x * 0.06 + 90.0, y * 0.06, 4096, 267) - 0.5) * 9.0).rem_euclid(9.0) < 1.0;
    let lit = (1.0 - edge / 9.0).max(0.0) * 0.3;
    level((0.19 + lit + slope * 2.3 - if layer { 0.13 } else { 0.0 }).clamp(0.07, 0.86))
}

/// All that is made of stone.
fn cliff(x: f32, y: f32) -> u8 {
    // The lighthouse, thinner towards its top.
    let (m, up) = (x - HOUSE, y - CLIFF);
    if (-1.0..50.0).contains(&up) {
        let half = 9.4 - 3.6 * (up / 50.0).max(0.0).powf(0.8);
        if m.abs() < half {
            // Round: the light comes from the left.
            let shade = 0.92 - 0.5 * ((m / half + 0.35).abs()).powf(1.6);
            let door = m.abs() < 2.0 && up < 6.0;
            let window = m.abs() < 1.1 && [17.0, 29.0, 41.0].iter().any(|w| (0.0..3.4).contains(&(up - w)));
            return match () {
                _ if door => 1,
                _ if window => 2,
                _ if (10.0..20.0).contains(&up) || (30.0..40.0).contains(&up) => HOT | level(shade),
                _ => level(shade),
            };
        }
    }
    // The gallery, the room of the lamp and its roof.
    if (50.0..52.0).contains(&up) && m.abs() < 8.6 {
        return 14;
    }
    if (52.0..55.0).contains(&up) && m.abs() < 8.2 && (m.abs() > 7.2 || up > 54.0 || (m + 50.0).rem_euclid(3.0) < 1.0) {
        return 7;
    }
    if (52.0..61.0).contains(&up) && (3.6..4.8).contains(&m.abs()) {
        return 10;
    }
    if (61.0..66.0).contains(&up) && m.abs() < 6.2 * (1.0 - ((up - 61.0) / 5.4).powi(2)).sqrt() {
        return HOT | if m < 0.0 { 13 } else { 8 };
    }
    if (66.0..70.0).contains(&up) && m.abs() < 0.6 {
        return 9;
    }
    // Where the keeper lives.
    let (a, b) = (x - HOUSE - 23.0, up);
    if (-1.0..9.0).contains(&b) && a.abs() < 11.0 {
        let pane = (2.6..6.2).contains(&b) && (-7.0..-3.4).contains(&a) || (2.6..6.2).contains(&b) && (3.4..7.0).contains(&a);
        return if pane { HOT | TOP } else { level(0.5 - a * 0.014) };
    }
    if (9.0..16.0).contains(&b) && a.abs() < 13.0 - (b - 9.0) * 1.3 {
        return if b.rem_euclid(2.0) < 1.0 { 5 } else { 3 };
    }
    if (12.0..19.0).contains(&b) && (5.0..8.0).contains(&a) {
        return 7;
    }
    let edge = x - brink(y);
    let top = ridge(x);
    if edge > 0.0 && y < top && y > shore(x) {
        let deep = top - y;
        return match () {
            // Grass, longer here and there.
            _ if deep < 1.0 => 11,
            _ if deep < 3.4 && chance((x + 900.0) as usize, 5, 268) > deep / 4.0 => 7,
            _ => rock(x, y, edge),
        };
    }
    if (0.0..1.6 * chance((x + 900.0) as usize, 6, 268)).contains(&(y - top)) && x > brink(top) + 1.0 {
        return 7;
    }
    for (mid, half, low, high) in STACKS {
        let f = (y - low) / high;
        let wide = half * (1.0 - f.clamp(0.0, 1.0).powf(1.7) * 0.75) + (noise(y * 0.4 + mid.abs(), 1.0, 4096, 269) - 0.5) * 3.0;
        if (0.0..1.0).contains(&f) && (x - mid).abs() < wide {
            return rock(x, y, x - mid + wide);
        }
    }
    0
}

fn lighthouse(g: &mut Grid, s: &Space, base: &[u8], t: f32) {
    let w = g.w;
    let moon = (-88.0, 122.0, 12.0);
    let turn = (t * 0.36).cos();
    // It is brightest when it looks at us.
    let flash = (t * 0.36).sin().max(0.0).powi(10);
    g.each(|gx, gy| {
        let v = base[gy * w + gx];
        if v > 0 {
            return v;
        }
        let (x, y) = s.at(gx, gy);
        if y < HORIZON {
            let deep = HORIZON - y;
            if deep < 1.0 {
                return 5;
            }
            // Waves come in, larger the nearer they are.
            let near = 1.0 / (1.0 + deep * 0.075);
            let row = (deep + 2.0).ln() * 9.0;
            let swell = noise(x * 0.16 * near + 300.0 + t * 0.10, row - t * 0.42 + 4000.0, 8192, 271);
            let chop = noise(x * 0.5 * near + 300.0 - t * 0.2, row * 2.3 - t * 0.7 + 4000.0, 8192, 272);
            let crest = ((swell * 0.65 + chop * 0.35 - 0.5) * 3.4).clamp(0.0, 1.0);
            // The moon lies on the water, broken by them.
            let path = (1.0 - (x - moon.0).abs() / (7.0 + deep * 0.55)).max(0.0);
            return level((0.07 + crest * 0.42 + path * (crest * 0.7 + 0.1)).min(0.95));
        }
        let (dx, dy) = (x - HOUSE, y - LAMP);
        let glow = (1.0 - dx.hypot(dy) / (10.0 + 26.0 * flash)).max(0.0) * (0.35 + 0.55 * flash);
        let far = dx.abs() / (230.0 * turn.abs()).max(1.0);
        let ray = if (dx > 0.0) == (turn > 0.0) { (1.0 - far).max(0.0) * (1.0 - dy.abs() / (1.6 + dx.abs() * 0.10)).max(0.0) * 0.8 } else { 0.0 };
        let lit = glow.max(ray);
        if lit > 0.06 {
            return HOT | level(lit);
        }
        // A moon that is not full.
        let (mx, my) = ((x - moon.0) / moon.2, (y - moon.1) / moon.2);
        if mx.hypot(my) < 1.0 {
            return if (mx - 0.52).hypot(my - 0.2) > 0.92 { 14 } else { 1 };
        }
        let cloud = noise(x * 0.013 + t * 0.012 + 300.0, y * 0.075, 4096, 273) * 0.65 + noise(x * 0.05 + t * 0.02 + 300.0, y * 0.2, 4096, 274) * 0.35;
        let cloud = ((cloud - 0.54) * 1.6).clamp(0.0, 0.2) * ((y - HORIZON) / 24.0).min(1.0);
        star(gx, gy, t).max(level(cloud))
    });
    // The lamp itself.
    s.part(g, (HOUSE - 2.6, HOUSE + 2.6), (LAMP - 2.6, LAMP + 3.0), |_, _| Some(HOT | TOP));

    // Foam where the water meets the stone. It comes and goes with the waves.
    let foam = |g: &mut Grid, x: f32, low: f32, i: usize| {
        let high = 1.2 + 2.6 * (0.5 + 0.5 * (t * 0.9 + x * 0.09).sin()) * (0.4 + noise(x * 0.3 + 90.0 + t * 0.3, t * 0.25 + 9.0, 4096, 275));
        let mut y = low - 1.6;
        while y < low + high {
            if chance(i, (y + t * 3.0).floor().rem_euclid(97.0) as usize, 276) > 0.3 {
                s.dot(g, x, y, if y > low + high - 1.4 { TOP } else { 10 });
            }
            y += 1.0 / s.k.max(0.5);
        }
    };
    for gx in 0..w {
        let x = s.at(gx, 0).0;
        let low = shore(x);
        if x > brink(low.max(14.0)) - 1.0 && low > 0.0 {
            foam(g, x, low, gx);
        }
        for (mid, half, low, _) in STACKS {
            if (x - mid).abs() < half + 2.5 {
                foam(g, x, low, gx);
            }
        }
    }
    // Now and then one breaks, and the spray flies up along the rock.
    for (n, (x0, every)) in [(13.0, 6.3), (30.0, 8.9), (-14.0, 7.7), (74.0, 10.3)].into_iter().enumerate() {
        let at = t + n as f32 * 2.9;
        let (round, now) = ((at / every).floor() as usize % 4096, at.rem_euclid(every));
        if now > 2.6 {
            continue;
        }
        let from = if x0 < 0.0 { STACKS[0].2 } else { shore(x0) };
        for i in 0..70 {
            let (a, b) = (chance(i, round, 277) - 0.62, chance(i, round, 278));
            let (x, y) = (x0 + a * 15.0 * now, from + (8.0 + 21.0 * b) * now - 10.5 * now * now);
            if y > from {
                s.dot(g, x, y, level(0.95 - now * 0.27));
            }
        }
    }
    // Gulls over the edge of the cliff.
    for i in 0..4 {
        let u = t * 0.16 + i as f32 * 1.7;
        let (x, y) = (-6.0 + 30.0 * u.sin() + i as f32 * 6.0, 92.0 + 7.0 * (u * 1.7).sin() + [0.0, 8.0, -5.0, 14.0][i]);
        // Mostly they glide.
        let flap = 0.5 + 0.6 * (t * 5.0 + i as f32).sin() * (t * 0.5 + i as f32 * 2.0).sin().max(0.0);
        for k in -3..=3i32 {
            s.dot(g, x + k as f32, y + k.abs() as f32 * 0.8 * flap, 11);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "only to see how long a picture takes"]
    fn how_long_a_picture_takes() {
        for scene in [Scene::Cyberpunk, Scene::Lighthouse] {
            let (mut g, mut base) = (Grid::new(284, 160), vec![]);
            draw(scene, &mut g, &mut base, 0.0);
            let from = std::time::Instant::now();
            (1..=100).for_each(|i| draw(scene, &mut g, &mut base, i as f32 * 0.05));
            println!("{scene:?}: {:?}", from.elapsed() / 100);
        }
    }
}
