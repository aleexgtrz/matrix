//! Places that are nowhere: a forest at night, a city of neon, and a turtle that carries a village. For the wallpaper.
//!
//! As in `sights`, `x` goes from the middle and `y` up, in the dots of a screen that is 160 high. What never moves is worked out once.
use crate::sights::line;
use crate::wall::{chance, level, noise, Grid, HOT, TOP};
use smooth_core::config::Scene;
use std::f32::consts::{PI, TAU};

/// Kinds of dots in what never moves. The lower half of a byte is how strong they are.
const KIND: u8 = 0xF0;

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
            Scene::Forest => woods,
            Scene::Cyberpunk => streets,
            _ => |_, _| 0,
        };
        *base = (0..g.w * g.h).map(|i| s.at(i % g.w, i / g.w)).map(|(x, y)| still(x, y)).collect();
    }
    match scene {
        Scene::Forest => forest(g, &s, base, t),
        Scene::Cyberpunk => city(g, &s, base, t),
        _ => turtle(g, &s, t),
    }
}

// ---- The forest

const SHORE: f32 = 27.0;
const FAR: u8 = 0x10;
const MIDDLE: u8 = 0x20;
const NEAR: u8 = 0x30;
const MOON: (f32, f32, f32) = (30.0, 116.0, 21.0);

/// A fir with its foot at zero. How bright it is, with the moon to its right or left.
fn fir(x: f32, y: f32, high: f32, seed: usize, moon: f32) -> Option<f32> {
    let f = y / high;
    if !(0.0..1.0).contains(&f) {
        return None;
    }
    if f < 0.10 {
        return (x.abs() < high * 0.018 + 0.5).then_some(0.6);
    }
    // Branches in tiers, each hangs over the one below.
    let tiers = 7.0 + chance(seed, 1, 201) * 4.0;
    let up = (1.0 - f) / 0.90 * tiers;
    let rough = (chance((x + 300.0) as usize, (y / 1.5) as usize + seed * 7, 202) - 0.5) * high * 0.035;
    let wide = high * 0.225 * (up.floor() * 0.72 + up.fract() * 1.55 + 0.12) / tiers + rough;
    if x.abs() > wide {
        return None;
    }
    let side = (x / wide.max(0.6) * moon).clamp(-1.0, 1.0);
    Some(0.70 + 1.5 * side.max(0.0).powi(5) + 0.35 * (up.fract() - 0.5))
}

/// The nearest fir of a row that is at a place.
fn row(x: f32, y: f32, wide: f32, foot: impl Fn(f32) -> f32, highs: (f32, f32), seed: usize, stands: impl Fn(f32) -> bool) -> Option<f32> {
    let n = ((x + 600.0) / wide).floor() as i32;
    (n - 2..=n + 2)
        .filter_map(|i| {
            let r = |k| chance(i as usize, k, 203 + seed as u32);
            let at = (i as f32 + 0.2 + 0.6 * r(1)) * wide - 600.0;
            if !stands(at) {
                return None;
            }
            fir(x - at, y - foot(at), highs.0 + (highs.1 - highs.0) * r(2), i as usize + seed * 100, (MOON.0 - at).signum())
        })
        .reduce(f32::max)
}

fn bank(x: f32) -> f32 {
    // The land comes down to the water from both sides.
    ((x.abs() - 62.0).max(0.0) * 0.34).min(20.0) - 2.0 + noise(x * 0.06 + 50.0, 0.0, 4096, 204) * 4.0
}

fn woods(x: f32, y: f32) -> u8 {
    let near = |v: f32| NEAR | level(v).max(1);
    if let Some(v) = row(x, y, 27.0, |a| bank(a) + 2.0, (92.0, 138.0), 1, |a| a.abs() > 80.0) {
        return near(v * 0.19);
    }
    if y < bank(x) && x.abs() > 40.0 {
        let grass = bank(x) - y < 1.2;
        return near(if grass { 0.42 } else { 0.10 + 0.10 * noise(x * 0.4 + 90.0, y * 0.6, 4096, 205) });
    }
    if y < SHORE {
        return 0;
    }
    if let Some(v) = row(x, y, 14.0, |a| SHORE - 1.0 + (a.abs() * 0.05).min(7.0), (34.0, 66.0), 2, |a| a.abs() > 27.0) {
        return MIDDLE | level(v * 0.33).max(1);
    }
    if y < SHORE + 2.0 + noise(x * 0.1 + 60.0, 0.0, 4096, 206) * 3.0 {
        return MIDDLE | 4;
    }
    let hill = 38.0 + noise(x * 0.02 + 70.0, 0.0, 4096, 207) * 26.0;
    if let Some(v) = row(x, y, 8.0, |a| 34.0 + noise(a * 0.02 + 70.0, 0.0, 4096, 207) * 26.0, (17.0, 32.0), 3, |_| true) {
        return FAR | level(v * 0.56).max(2);
    }
    if y < hill {
        return FAR | 4;
    }
    let (dx, dy) = (x - MOON.0, y - MOON.1);
    if dx.hypot(dy) < MOON.2 {
        let seas = noise(dx * 0.11 + 40.0, dy * 0.11 + 40.0, 4096, 208) * 0.7 + noise(dx * 0.3 + 40.0, dy * 0.3 + 40.0, 4096, 209) * 0.3;
        return 0x40 | level(1.0 - ((seas - 0.42) * 1.9).clamp(0.0, 0.5));
    }
    0
}

/// A deer by the water. `down` says how far it has lowered its head to drink.
fn deer(x: f32, y: f32, down: f32) -> bool {
    let near = |a, b, wide: f32| line(x, y, a, b) < wide;
    let (hx, hy) = (13.0 + 3.5 * down, 24.0 - 20.5 * down);
    let body = (x / 9.5).powi(2) + ((y - 13.5 - x * 0.05) / 3.9).powi(2) < 1.0;
    let legs = [(-7.5, -8.3), (-5.6, -5.0), (5.6, 5.2), (7.4, 8.2)].iter().any(|(a, b)| near((*a, 12.0), (a + (b - a) * 2.0, 6.0), 0.95) || near((a + (b - a) * 2.0, 6.0), (*b, 0.0), 0.7));
    let neck = near((7.0, 15.0), (hx - 1.0, hy), 2.0);
    // Its head turns down with the neck.
    let (s, c) = (-0.35 - 0.75 * down).sin_cos();
    let head = near((hx - 0.5, hy + 0.3), (hx + 4.6 * c, hy + 4.6 * s), 1.35);
    let part = |a: (f32, f32), b: (f32, f32)| {
        let turn = |p: (f32, f32)| {
            let (s, c) = (-1.5 * down).sin_cos();
            (hx - 1.0 + p.0 * c - p.1 * s, hy + 1.0 + p.0 * s + p.1 * c)
        };
        near(turn(a), turn(b), 0.6)
    };
    let horns =
        [((0.0, 0.0), (-2.5, 5.0)), ((-2.5, 5.0), (-1.0, 10.0)), ((-1.8, 3.6), (1.6, 6.6)), ((-2.3, 6.0), (-5.4, 8.6)), ((0.8, 0.0), (3.4, 4.2)), ((3.4, 4.2), (4.4, 8.6)), ((3.0, 3.6), (6.0, 5.4))]
            .iter()
            .any(|(a, b)| part(*a, *b));
    body || legs || neck || head || horns || near((-9.0, 15.5), (-11.0, 13.0), 0.9)
}

fn forest(g: &mut Grid, s: &Space, base: &[u8], t: f32) {
    let w = g.w;
    g.each(|gx, gy| {
        let v = base[gy * w + gx];
        let (x, y) = s.at(gx, gy);
        // Mist between the rows, and none in front of the nearest.
        let mist = |low: f32, high: f32, most: f32| {
            let f = ((y - low) / (high - low)).clamp(0.0, 1.0);
            let n = noise(x * 0.022 + t * 0.045 + 200.0, y * 0.10 + 20.0, 4096, 210) * 0.7 + noise(x * 0.05 - t * 0.07 + 400.0, y * 0.2 + 20.0, 4096, 211) * 0.3;
            level((n * 1.5 - 0.35).max(0.0) * (f * PI).sin() * most)
        };
        match v & KIND {
            NEAR => v & TOP,
            MIDDLE => (v & TOP).max(mist(SHORE - 8.0, 56.0, 0.85)),
            FAR => (v & TOP).max(mist(24.0, 84.0, 0.95)),
            0x40 => v & TOP,
            _ => {
                let d = (x - MOON.0).hypot(y - MOON.1) - MOON.2;
                level(0.24 * (1.0 - d / 42.0).max(0.0)).max(star(gx, gy, t))
            }
        }
    });
    // A star falls now and then.
    let (n, since) = ((t / 13.0) as usize, t % 13.0 - 6.0);
    if (0.0..1.1).contains(&since) {
        let (x, y) = (-110.0 + chance(n, 1, 212) * 90.0, 152.0 - chance(n, 2, 212) * 14.0);
        for i in 0..26 {
            let far = since * 62.0 - i as f32;
            if far > 0.0 {
                s.dot(g, x + far, y - far * 0.42, level((1.0 - i as f32 / 26.0) * (1.2 - since).min(1.0)));
            }
        }
    }
    mirror(g, s, SHORE, 3.6, 0.72, t, |gx, gy| base[gy * w + gx] & KIND != NEAR);
    // It lifts its head for a while, then drinks again.
    let way = (t % 22.0) / 22.0;
    let down = ((way - 0.42) / 0.09).clamp(0.0, 1.0) - ((way - 0.86) / 0.09).clamp(0.0, 1.0);
    let down = down * down * (3.0 - 2.0 * down);
    let (dx, dy) = (-58.0, 21.0);
    s.part(g, (-100.0, -24.0), (dy - 6.0, dy + 1.0), |x, y| {
        let top = dy + 0.5 - ((x + 62.0) / 21.0).powi(4) * 2.0;
        (y < top && (x + 62.0).abs() < 32.0 && y > dy - 4.0 - noise(x * 0.3 + 90.0, 0.0, 4096, 213) * 2.0).then_some(if top - y < 1.1 { 8 } else { 2 })
    });
    let one = |x: f32, y: f32| deer((x - dx) / 1.35, (y - dy) / 1.35, down);
    s.part(g, (dx - 24.0, dx + 34.0), (dy - 1.0, dy + 54.0), |x, y| one(x, y).then(|| if !one(x + 1.0 / s.k, y) || !one(x, y + 1.0 / s.k) || !one(x - 1.0 / s.k, y) { 15 } else { 9 }));
    if down > 0.95 {
        // Rings in the water where it drinks.
        let far = (t * 3.2) % 11.0;
        for i in 0..80 {
            let (a, b) = (i as f32 / 80.0 * TAU).sin_cos();
            s.dot(g, dx + 27.0 + a * far, 18.0 + b * far * 0.28, level(0.75 - far * 0.06));
        }
    }
    // An owl looks out of the firs.
    if (t % 5.3) > 0.22 {
        for x in [-111.0, -110.0, -106.0, -105.0] {
            s.dot(g, x, 74.0, HOT | TOP);
            s.dot(g, x, 75.0, HOT | TOP);
        }
    }
    // Fireflies.
    for i in 0..38 {
        let r = |n| chance(i, n, 214);
        let x = (r(1) - 0.5) * 270.0 + (t * (0.15 + 0.2 * r(2)) + r(3) * 6.0).sin() * 13.0;
        let y = 12.0 + r(4) * r(4) * 62.0 + (t * (0.2 + 0.25 * r(5)) + r(6) * 6.0).sin() * 7.0;
        let glow = (t * (0.5 + 0.7 * r(7)) + r(8) * 6.0).sin();
        if glow > -0.2 {
            s.dot(g, x, y, HOT | level(0.45 + 0.55 * glow));
            if glow > 0.75 {
                for (a, b) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                    s.dot(g, x + a / s.k, y + b / s.k, HOT | 5);
                }
            }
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

// ---- The turtle

/// How fast the land goes by, and how long two steps take.
const WALK: f32 = 4.6;
const CYCLE: f32 = 6.4;
const GROUND: f32 = 21.0;
/// The shell: its middle, half its width and its height.
const SHELL: (f32, f32, f32, f32) = (-14.0, 51.0, 68.0, 37.0);

/// Where a foot is: how far forward, and how high.
fn foot(phase: f32) -> (f32, f32) {
    let p = phase.rem_euclid(1.0);
    let long = WALK * CYCLE * 0.72;
    if p < 0.72 {
        return (long * (0.5 - p / 0.72), 0.0);
    }
    let f = (p - 0.72) / 0.28;
    (long * (f * f * (3.0 - 2.0 * f) - 0.5), (f * PI).sin() * 7.0)
}

/// Height of the shell over its rim.
fn dome(x: f32) -> f32 {
    let q = (x / SHELL.2).abs();
    if q < 1.0 {
        SHELL.3 * (1.0 - q.powf(2.5)).sqrt()
    } else {
        0.0
    }
}

/// The village on the shell. Zero is the rim, in the middle of the shell.
fn village(x: f32, y: f32, t: f32) -> Option<u8> {
    // Houses: where, half the width, height of the walls, and of the roof.
    const HOUSES: [(f32, f32, f32, f32); 8] =
        [(-43.0, 6.0, 9.0, 7.0), (-29.0, 5.0, 14.0, 8.0), (-17.5, 6.5, 9.0, 8.0), (-5.0, 5.0, 17.0, 9.0), (6.5, 6.5, 10.0, 7.0), (33.0, 5.5, 8.0, 7.0), (43.0, 4.5, 12.0, 8.0), (52.0, 4.0, 6.0, 6.0)];
    // The lighthouse is above all of it.
    let m = x - 20.0;
    let b = if m.abs() < 6.5 { y - dome(20.0) + 2.0 } else { -1.0 };
    if (0.0..50.0).contains(&b) {
        let wide = 5.0 - b * 0.055;
        match () {
            _ if b < 36.0 && m.abs() < wide => {
                if (b < 6.0 && m.abs() < 1.5) || (m.abs() < 0.8 && (14.0..17.0).contains(&b)) || (m.abs() < 0.8 && (25.0..28.0).contains(&b)) {
                    return Some(HOT | 14);
                }
                let light = 0.62 - 0.26 * m / wide;
                return Some(level(if (b / 6.0) as i32 % 2 == 0 { light + 0.28 } else { light - 0.25 }));
            }
            _ if (36.0..37.6).contains(&b) => return (m.abs() < 5.4).then_some(14),
            _ if (37.6..43.0).contains(&b) => {
                return if m.abs() < 2.2 {
                    Some(HOT | TOP)
                } else if m.abs() < 3.4 {
                    Some(HOT | 9)
                } else {
                    None
                };
            }
            _ if (43.0..48.0).contains(&b) && m.abs() < (48.0 - b) * 0.9 => return Some(12),
            _ if b >= 48.0 && m.abs() < 0.6 => return Some(12),
            _ => {}
        }
    }
    // A windmill at the back.
    let hx = x + 43.0;
    let hy = if hx.abs() < 13.0 { y - dome(-43.0) - 24.0 } else { 99.0 };
    let far = hx.hypot(hy);
    if far < 13.0 {
        let a = (hy.atan2(hx) + t * 0.55).rem_euclid(PI / 2.0);
        let off = far * a.sin();
        if far < 1.6 || a < 1.0 && off < 0.8 || far > 3.5 && a < 1.0 && off < 3.2 && (far * 1.0).rem_euclid(2.4) < 1.2 {
            return Some(if off < 0.8 || far < 1.6 { 15 } else { 9 });
        }
    }
    for (i, (mid, half, wall, roof)) in HOUSES.iter().enumerate() {
        // The smoke goes the furthest from it.
        if !(-18.0..12.0).contains(&(x - mid)) {
            continue;
        }
        let (m, b) = (x - mid, y - dome(mid.abs() + half) + 0.5);
        let mill = i == 0;
        let (wall, half) = if mill { (22.0, half - b.clamp(0.0, 22.0) * 0.09) } else { (*wall, *half) };
        if b > 0.0 && b < wall && m.abs() < half {
            let pane = (m.abs() - half * 0.45).abs() < 1.0 && (b - 3.0).rem_euclid(6.0) < 2.4 && b > 3.0 && b < wall - 1.0;
            if pane {
                return Some(if chance(i, (b / 6.0) as usize + (m > 0.0) as usize * 9, 241) > 0.2 { HOT | level(0.85 + 0.12 * (t * 1.3 + i as f32 * 2.0).sin()) } else { 2 });
            }
            return Some(level(0.52 - 0.17 * m / half + if half - m.abs() < 1.0 { 0.12 } else { 0.0 }));
        }
        let up = b - wall;
        if (0.0..*roof).contains(&up) && m.abs() < (half + 1.6) * (1.0 - up / roof) {
            return Some(if up < 1.0 {
                13
            } else if (up + m * 0.0).rem_euclid(2.0) < 1.0 {
                4
            } else {
                8
            });
        }
        if !mill && (up > 1.0 && up < roof + 1.5) && (m - half * 0.45).abs() < 1.1 {
            return Some(8);
        }
        // Smoke goes back, for they are on their way.
        let smoke = up - roof - 1.5;
        if i % 3 == 1 && (0.0..24.0).contains(&smoke) {
            let line = half * 0.45 - smoke * 0.42 - (smoke * 0.3 - t * 1.2).sin() * (0.4 + smoke * 0.08);
            if (m - line).abs() < 0.8 + smoke * 0.08 && chance((x + 200.0) as usize, (y - t * 5.0 + 9000.0) as usize, 242) > 0.3 + smoke * 0.024 {
                return Some(level(0.5 - smoke * 0.016));
            }
        }
    }
    // Round trees among them.
    for (at, high, r) in [(-54.0, 8.0, 5.0), (-36.0, 7.0, 4.0), (-11.0, 7.0, 3.6), (13.0, 8.0, 4.2), (28.0, 6.0, 3.8), (59.0, 6.0, 4.0)] {
        if (x - at).abs() > 7.0 {
            continue;
        }
        let (m, b) = (x - at, y - dome(at));
        let leaves = m.hypot(b - high) + (chance((x + 200.0) as usize, (y + 20.0) as usize, 243) - 0.5) * 1.4;
        if leaves < r {
            return Some(level(0.42 - 0.22 * m / r + 0.12 * (b - high) / r));
        }
        if (0.0..high).contains(&b) && m.abs() < 0.7 {
            return Some(6);
        }
    }
    None
}

fn turtle(g: &mut Grid, s: &Space, t: f32) {
    let gone = t * WALK;
    let phase = t / CYCLE;
    // It sinks a little with every step, and leans.
    let bob = (phase * 2.0 * TAU).sin() * 0.9;
    let lean = (phase * TAU).sin() * 0.008;
    let hills = |x: f32, part: f32, low: f32, more: f32, seed: u32| {
        low + noise((x + gone * part) * 0.017 + 100.0, 0.0, 4096, seed) * more + noise((x + gone * part) * 0.06 + 100.0, 0.0, 4096, seed + 1) * more * 0.18
    };
    let columns: Vec<[f32; 2]> = (0..g.w).map(|i| s.at(i, 0).0).map(|x| [hills(x, 0.10, 30.0, 42.0, 244), hills(x, 0.32, 20.0, 27.0, 246)]).collect();
    let lamp = (SHELL.0 + 20.0, SHELL.1 + bob + dome(20.0) + 38.5);
    let beam = (t * 0.42).cos();
    g.each(|gx, gy| {
        let (x, y) = s.at(gx, gy);
        if y < GROUND {
            let deep = GROUND - y;
            // Nearer is faster.
            let px = x + gone * (1.0 + deep * 0.035) + 4000.0;
            let grass = deep < 2.5 && chance(px as usize, 0, 248) > 0.55 && deep < 0.8 + 1.8 * chance(px as usize, 1, 248);
            let stone = noise(px * 0.16, deep * 0.55, 4096, 249) > 0.76;
            return match () {
                _ if deep < 1.0 => 9,
                _ if grass => 6,
                _ if stone => 6,
                _ => level(0.16 + 0.10 * noise(px * 0.05, deep * 0.5, 4096, 250) - deep * 0.004),
            };
        }
        let mist = |low: f32, high: f32| {
            let f = ((y - low) / (high - low)).clamp(0.0, 1.0);
            (noise(x * 0.02 + t * 0.12 + 200.0, y * 0.09 + 20.0, 4096, 251) * 1.5 - 0.4).max(0.0) * (f * PI).sin() * 0.36
        };
        if y < columns[gx][1] {
            return level((if columns[gx][1] - y < 1.0 { 0.34 } else { 0.17_f32 }).max(mist(14.0, 46.0)));
        }
        if y < columns[gx][0] {
            return level((if columns[gx][0] - y < 1.0 { 0.26 } else { 0.10_f32 }).max(mist(20.0, 72.0)));
        }
        // The light at the top goes around.
        let (dx, dy) = (x - lamp.0, y - lamp.1);
        let far = dx.abs() / (165.0 * beam.abs()).max(1.0);
        let lit = if (dx > 0.0) == (beam > 0.0) { (1.0 - far).max(0.0) * (1.0 - (dy - dx.abs() * 0.05).abs() / (1.4 + dx.abs() * 0.075)).max(0.0) * 0.75 } else { 0.0 };
        if lit > 0.06 {
            return HOT | level(lit);
        }
        star(gx, gy, t)
    });

    // Birds go along with it.
    for i in 0..5 {
        let (x, y) = (72.0 + [0.0, -7.0, -14.0, -6.0, -13.0][i] + (t * 0.21).sin() * 14.0, 124.0 + [0.0, 4.0, 8.0, -5.0, -10.0][i] + (t * 0.33).sin() * 4.0);
        let flap = (t * 4.2 + i as f32 * 0.9).sin();
        for n in -3..=3i32 {
            s.dot(g, x + n as f32, y + n.abs() as f32 * 0.8 * flap, 11);
        }
    }

    let skin = |x: f32, y: f32, v: f32| {
        // Wrinkles and scales, that go along with it.
        let n = noise(x * 0.35 + 200.0, y * 0.5 + 40.0, 4096, 252);
        level(v + (n - 0.5) * 0.34 - if (y + (x * 0.4).sin()).rem_euclid(5.0) < 1.0 { 0.12 } else { 0.0 })
    };
    let leg = |g: &mut Grid, hip: f32, phase: f32, light: f32| {
        let (fx, fy) = foot(phase);
        let (hx, hy) = (SHELL.0 + hip, SHELL.1 - 4.0 + bob);
        let end = (hx + fx, GROUND + 4.0 + fy);
        // The knee goes forward as the foot is lifted.
        let knee = ((hx + end.0) / 2.0 + 2.0 + fy * 0.6, (hy + end.1) / 2.0 + fy * 0.3);
        s.part(g, (hx - 30.0, hx + 32.0), (GROUND - 1.0, hy + 8.0), |x, y| {
            let d = (line(x, y, (hx, hy), knee) - 10.0).min(line(x, y, knee, end) - 8.2);
            let sole = (x - end.0 - 1.5).abs() < 11.0 && (0.0..5.0).contains(&(y - end.1 + 4.0)) && (x - end.0 - 1.5).abs() < 11.0 - (y - end.1 + 4.0) * 0.5;
            if d > 0.0 && !sole {
                return None;
            }
            let toe = y < end.1 - 1.0 && (x - end.0 - 1.5) > 0.0 && (x - end.0 - 1.5).rem_euclid(3.6) < 2.4;
            if toe {
                return Some(level(light + 0.42));
            }
            let mid = if y > knee.1 { knee.0 + (hx - knee.0) * (y - knee.1) / (hy - knee.1).max(1.0) } else { end.0 + (knee.0 - end.0) * (y - end.1) / (knee.1 - end.1).max(1.0) };
            let edge = d > -1.1 && !sole;
            Some(if edge { level(light + 0.26) } else { skin(x - mid, y, light - (x - mid) * 0.012) })
        });
    };
    leg(g, -34.0, phase + 0.5, 0.16);
    leg(g, 40.0, phase, 0.16);

    // The tail, and the head on its long neck.
    let tail = (phase * TAU).sin() * 2.0;
    let back = (SHELL.0 - 62.0, SHELL.1 + bob);
    s.part(g, (back.0 - 26.0, back.0 + 8.0), (GROUND, back.1 + 8.0), |x, y| {
        let f = (back.0 + 4.0 - x) / 24.0;
        let off = (y - back.1 + 2.0 + f * f * 12.0 - f * tail).abs() - 5.0 * (1.0 - f);
        ((0.0..1.0).contains(&f) && off < 0.0).then(|| if off > -1.0 { 9 } else { skin(x, y, 0.38) })
    });
    let nod = (t * 0.55).sin();
    let (hx, hy) = (SHELL.0 + 96.0 + (phase * 2.0 * TAU).cos() * 1.2, SHELL.1 + 19.0 + nod * 2.6 + bob);
    let root = (SHELL.0 + 54.0, SHELL.1 - 2.0 + bob);
    let bend = (SHELL.0 + 80.0, SHELL.1 + 1.0 + bob + nod);
    s.part(g, (root.0 - 4.0, hx + 24.0), (SHELL.1 - 16.0, hy + 16.0), |x, y| {
        let neck = (line(x, y, root, bend) - 10.5).min(line(x, y, bend, (hx - 2.0, hy - 1.0)) - 8.2);
        let (a, b) = (x - hx, y - hy);
        // The head, with a beak that points a little down.
        let skull = ((a / 13.0).powi(2) + (b / 9.6).powi(2)).sqrt() - 1.0;
        let beak = (0.0..15.5).contains(&a) && b < 7.6 - a * a * 0.024 && b > -8.6 + a * 0.12;
        if skull < 0.0 || beak {
            let eye = (a - 6.5).hypot(b - 2.6);
            if eye < 3.0 {
                // It blinks now and then.
                let shut = (t % 6.1) < 0.18;
                return Some(match () {
                    _ if shut => {
                        if (b - 2.6).abs() < 0.7 {
                            2
                        } else {
                            9
                        }
                    }
                    _ if eye < 1.9 => HOT | TOP,
                    _ => 1,
                });
            }
            if (b + 3.0 - (a - 8.0) * 0.10).abs() < 0.6 && a > 3.0 {
                return Some(2);
            }
            let edge = !(((a + 0.8) / 13.0).powi(2) + ((b + 1.0) / 9.6).powi(2) < 1.0 || beak && b < 6.4 - a * a * 0.024 && a < 14.3) && b > 0.0;
            return Some(if edge { 14 } else { skin(a, b, 0.56 + b * 0.018) });
        }
        (neck < 0.0).then(|| if neck > -1.1 { 10 } else { skin(a, b, 0.40 + b * 0.006) })
    });

    leg(g, -44.0, phase + 0.25, 0.40);
    leg(g, 31.0, phase + 0.75, 0.40);

    s.part(g, (SHELL.0 - 90.0, SHELL.0 + 80.0), (SHELL.1 - 12.0, 160.0), |px, py| {
        let (x, y) = (px - SHELL.0, py - SHELL.1 - bob);
        let y = y - x * lean;
        let top = dome(x);
        if y >= 0.0 && y < top {
            // Plates: rows of them that follow the curve of the shell.
            let f = y / SHELL.3;
            let around = (x / (SHELL.2 * (1.0 - f.powf(2.0)).max(0.02).powf(0.4))).clamp(-1.0, 1.0).asin();
            let (a, b) = (around * 2.7, f * 2.75 + 0.15);
            let (mut one, mut two) = (9.0f32, 9.0f32);
            let (near, up) = (a.floor() as i32, b.floor() as i32);
            for r in up - 1..=up + 2 {
                for c in near - 1..=near + 1 {
                    let d = (a - c as f32 - if r % 2 == 0 { 0.0 } else { 0.5 }).hypot((b - r as f32) * 0.87);
                    if d < one {
                        (one, two) = (d, one);
                    } else if d < two {
                        two = d;
                    }
                }
            }
            let seam = (two - one) / 2.0;
            let light = 0.40 + 0.22 * f - 0.16 * around;
            if top - y < 2.6 {
                // Grass on top.
                return Some(if chance((x + 200.0) as usize, 3, 253) > (top - y) / 3.4 { 13 } else { 8 });
            }
            return Some(match () {
                _ if seam < 0.045 => 1,
                _ if seam < 0.095 => level(light + 0.34),
                _ if seam > 0.24 && seam < 0.275 => level(light - 0.18),
                _ => level(light),
            });
        }
        if (-6.0..0.0).contains(&y) && x.abs() < SHELL.2 + 4.0 - (y + 3.0).abs() * 1.2 {
            // The rim, with lanterns hanging from it.
            return Some(if y > -1.2 {
                14
            } else if (x + 200.0).rem_euclid(9.0) < 1.0 {
                2
            } else {
                level(0.52 - x * 0.002)
            });
        }
        if (-10.0..-6.0).contains(&y) && x.abs() < 60.0 {
            let a = (x + 200.0).rem_euclid(18.0);
            if a < 3.0 && y < -7.0 {
                return Some(HOT | level(0.85 + 0.15 * (t * 2.0 + (x / 18.0).floor() * 1.7).sin()));
            }
            if (1.0..2.0).contains(&a) {
                return Some(6);
            }
        }
        village(x, y, t)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "only to see how long a picture takes"]
    fn how_long_a_picture_takes() {
        for scene in [Scene::Forest, Scene::Cyberpunk, Scene::Turtle] {
            let (mut g, mut base) = (Grid::new(284, 160), vec![]);
            draw(scene, &mut g, &mut base, 0.0);
            let from = std::time::Instant::now();
            (1..=100).for_each(|i| draw(scene, &mut g, &mut base, i as f32 * 0.05));
            println!("{scene:?}: {:?}", from.elapsed() / 100);
        }
    }
    #[test]
    fn a_foot_on_the_ground_stays_where_it_is() {
        // While it stands, it goes back as fast as the land does.
        for i in 0..70 {
            let (a, b) = (foot(i as f32 / 100.0), foot((i + 1) as f32 / 100.0));
            assert!((a.0 - b.0 - WALK * CYCLE / 100.0).abs() < 1e-3 && a.1 == 0.0);
        }
        // And there is no jump when it is put down.
        assert!((foot(0.9999).0 - foot(0.0).0).abs() < 0.1);
    }
}
