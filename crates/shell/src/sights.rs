//! Famous buildings, drawn once as a field of dots. The wallpapers let the lights in them live.
//!
//! Everything is measured in the dots of a screen that is 160 high: `x` from the middle, `y` up from the ground.
use crate::wall::{chance, level, noise};
use smooth_core::config::Scene;
use std::f32::consts::PI;

/// A window or an arch with light behind it, as strong as the rest says.
pub const GLOW: u8 = 32;
/// A lamp that is the brightest thing there.
pub const LAMP: u8 = 64;

/// How far down the ground is, as a part of the height.
pub fn ground(s: Scene) -> f32 {
    match s {
        Scene::Sagrada => 0.865,
        Scene::Eiffel => 0.90,
        Scene::BigBen | Scene::Liberty => 0.915,
        Scene::Giza => 0.76,
        Scene::Fuji => 0.70,
        _ => 0.755,
    }
}

/// The building in a field of this size. Zero is the sky.
pub fn draw(s: Scene, w: usize, h: usize) -> Vec<u8> {
    let k = h.min(w * 9 / 16) as f32 / 160.0;
    let mid = (h as f32 - 160.0 * k) / 2.0 + 160.0 * k * ground(s);
    let of: fn(f32, f32) -> u8 = match s {
        Scene::Sagrada => sagrada,
        Scene::Eiffel => eiffel,
        Scene::BigBen => |x, y| big_ben(x / SMALL, y / SMALL),
        Scene::Liberty => |x, y| liberty(x / 0.92, y / 0.92),
        Scene::Giza => giza,
        Scene::Fuji => fuji,
        _ => colosseum,
    };
    (0..w * h).map(|i| of(((i % w) as f32 + 0.5 - w as f32 / 2.0) / k, (mid - (i / w) as f32 - 0.5) / k)).collect()
}

/// A tower that narrows like a candle, with slits for the sound of its bells.
fn spire(x: f32, y: f32, high: f32, wide: f32, seed: u32) -> Option<u8> {
    let f = y / high;
    if !(0.0..1.0).contains(&f) {
        return None;
    }
    let q = x / (wide * (1.0 - 0.84 * f.powf(2.4)));
    if q.abs() >= 1.0 {
        return None;
    }
    let light = 0.60 - 0.36 * q - 0.10 * q * q;
    if y.rem_euclid(17.0) < 1.0 {
        return Some(level(light + 0.22));
    }
    let around = q.asin() / PI * 4.0 + 0.5;
    let slit = (0.24..0.76).contains(&around.rem_euclid(1.0)) && y.rem_euclid(4.0) > 1.3;
    if slit && (0.36..0.93).contains(&f) {
        // Darker towards the side in the shade, and here and there one is out.
        let lit = chance((around.floor() + 9.0) as usize, (y / 4.0) as usize, seed) > 0.12;
        return Some(if lit { GLOW | level(0.72 - 0.25 * q.abs()) } else { 1 });
    }
    Some(level(light))
}
/// What is on top of the towers of the bells.
fn finial(x: f32, y: f32) -> Option<u8> {
    let bud = (0.0..6.0).contains(&y) && x.abs() < 1.0 + 1.5 * (y / 6.0 * PI).sin();
    let cross = (6.0..10.0).contains(&y) && x.abs() < 0.6 || (7.4..8.6).contains(&y) && x.abs() < 1.7;
    (bud || cross).then_some(14)
}

fn sagrada(x: f32, y: f32) -> u8 {
    if y < 0.0 {
        return 1;
    }
    let m = x.abs();
    // The three doors under their gables, soft like wax.
    for (cx, high, wide) in [(0.0, 47.0, 14.5), (26.0, 36.0, 12.5)] {
        let d = (m - cx) / wide;
        let top = high * (1.0 - d.abs().powf(1.5)) + (noise(x * 0.55 + 90.0, y * 0.2, 4096, 81) - 0.5) * 3.5;
        if y >= top || d.abs() >= 1.0 {
            continue;
        }
        let door = high * 0.52 * (1.0 - (d / 0.46).powi(2));
        if y < door {
            // A pillar in the middle carries it.
            return if (m - cx).abs() < 0.7 && y < high * 0.3 { 5 } else { GLOW | level(1.0 - 0.55 * y / door) };
        }
        if y < high * 0.60 * (1.0 - (d / 0.60).powi(2)) {
            return 13;
        }
        let rose = (m - cx).hypot(y - high * 0.73);
        if rose < high * 0.062 {
            return GLOW | 14;
        }
        let rough = noise(x * 0.6 + 60.0, y * 0.45, 4096, 82) - 0.5;
        let fold = (y * 0.55 + (x * 0.8).sin() * 1.4).sin() * 0.10;
        return level(if top - y < 1.3 { 0.85 } else { 0.42 + rough * 0.5 + fold - d * x.signum() * 0.12 });
    }
    // The tree of life between the towers.
    let tree = y - 46.0;
    if (0.0..13.0).contains(&tree) && m < (13.0 - tree) * 0.30 + 0.4 {
        return if chance((x + 50.0) as usize, y as usize, 83) > 0.72 { 15 } else { 7 };
    }
    // Four towers in front, the evangelists behind them, and that of Jesus above all.
    for (cx, high, wide, seed) in [(13.5, 82.0, 6.6, 1), (38.0, 71.0, 6.6, 2)] {
        if let Some(v) = spire((m - cx) * x.signum(), y, high, wide, seed + (x > 0.0) as u32 * 7).or_else(|| finial(m - cx, y - high)) {
            return v;
        }
    }
    let far = |v: u8| if v >= GLOW { v } else { (v * 7 / 10).max(2) };
    for (dx, high, wide, seed) in [((m - 25.8) * x.signum(), 95.0, 6.6, 3), (x, 111.0, 11.5, 4), (x - 60.0, 88.0, 8.0, 5)] {
        if let Some(v) = spire(dx, y, high, wide, seed) {
            return far(v);
        }
    }
    let up = y - 95.0;
    if (0.0..5.0).contains(&up) && (m - 25.8).abs() < 0.7 + (up * 0.9).min(5.0 - up) {
        return 14;
    }
    // Its cross, and the star of Mary.
    let up = y - 110.0;
    if (0.0..14.0).contains(&up) && m < 1.5 || (up - 8.5).abs() < 1.5 && m < 5.2 {
        return LAMP | 15;
    }
    if (x - 60.0).abs().sqrt() + (y - 93.0).abs().sqrt() < 2.65 {
        return LAMP | 15;
    }
    // The nave, with a small tower for each window, and the sacristy.
    let dome = 45.0 * (1.0 - ((x + 60.0) / 10.5).powi(2).min(1.0)).powf(0.55);
    if y < dome {
        let rib = ((x + 60.0) / 10.5).asin() * 4.0;
        return if y > 14.0 && (rib - rib.round()).abs() < 0.16 { 9 } else { level(0.34 - (x + 60.0) * 0.012) };
    }
    if (x + 60.0).abs() < 0.8 && y < 51.0 {
        return 12;
    }
    let bay = (x + 200.0).rem_euclid(9.0) - 4.5;
    if m < 78.0 && y < 27.0 + (5.0 - bay.abs() * 2.6).max(0.0) {
        let arch = bay.abs() < 1.9 && y > 7.0 && y < 19.0 + (1.0 - (bay / 1.9).powi(2)) * 3.0;
        return if arch {
            GLOW | 8
        } else if (y - 25.5).abs() < 0.6 {
            8
        } else {
            4
        };
    }
    // Trees in front of the park.
    let crown = 6.0 + noise(x * 0.13 + 70.0, 0.0, 4096, 84) * 10.0;
    if m > 74.0 && y < crown * ((m - 72.0) / 14.0).min(1.0) {
        return if chance((x + 200.0) as usize, y as usize, 85) > 0.6 { 4 } else { 2 };
    }
    0
}

/// Half the width of the tower at a height, both in metres.
fn half(m: f32) -> f32 {
    const AT: [(f32, f32); 9] = [(0.0, 62.5), (20.0, 51.0), (57.0, 35.0), (90.0, 25.0), (115.0, 20.0), (150.0, 14.6), (200.0, 9.6), (276.0, 5.0), (400.0, 5.0)];
    let i = AT.iter().rposition(|a| a.0 <= m).unwrap_or(0).min(AT.len() - 2);
    let ((a, from), (b, to)) = (AT[i], AT[i + 1]);
    from * (to / from).powf((m - a) / (b - a))
}

fn eiffel(x: f32, y: f32) -> u8 {
    const DOT: f32 = 2.45;
    if y < 0.0 {
        // A wide way leads to it.
        let edge = 16.0 - y * 3.2;
        return if (x.abs() - edge).abs() < 1.2 {
            5
        } else if x.abs() > edge && chance((x + 200.0) as usize, (-y) as usize, 91) > 0.75 {
            3
        } else {
            1
        };
    }
    // In metres, or its shape would be a guess.
    let (m, w) = (y * DOT, x.abs() * DOT);
    for (from, to, wide) in [(56.0, 64.5, 38.5), (114.0, 121.0, 22.5), (275.0, 281.0, 8.0)] {
        if (from..to).contains(&m) && w < wide {
            let inside = m > from + DOT * 0.9 && m < to - DOT * 0.9;
            return if inside && (x + 200.0).rem_euclid(2.0) < 1.0 {
                GLOW | 15
            } else if inside {
                3
            } else {
                15
            };
        }
    }
    if (281.0..297.0).contains(&m) && w < 5.4 - (m - 281.0) * 0.14 {
        return 12;
    }
    if (297.0..303.0).contains(&m) && w < 4.0 {
        return LAMP | 15;
    }
    if (303.0..329.0).contains(&m) && w < 1.3 {
        return 13;
    }
    let out = half(m);
    if m < 276.0 && w < out {
        let thick = match m {
            m if m < 57.0 => 25.0 - 9.0 * m / 57.0,
            m if m < 115.0 => 15.0 - 5.5 * (m - 57.0) / 58.0,
            _ => 9.0,
        };
        let inner = out - thick;
        let line = DOT * 0.95;
        let cross = |p: f32, q: f32, t: f32| (p - q).abs() < t || (1.0 - p - q).abs() < t;
        let shade = if x < 0.0 { 0 } else { 3 };
        if inner < 2.5 {
            // The four legs are one from here.
            let p = (2.9 * ((m - 115.0) * 0.0088).exp()).fract();
            let side = out - w < line;
            return if side {
                14 - shade
            } else if cross(p, (x * DOT / out + 1.0) / 2.0, 0.17) {
                10 - shade
            } else {
                3
            };
        }
        if w > inner {
            if m < 5.0 {
                return 8;
            }
            let (p, q) = ((m / thick / 0.9).fract(), (w - inner) / thick);
            return if out - w < line || w - inner < line {
                14 - shade
            } else if cross(p, q, 0.13) || p < 0.09 {
                10 - shade
            } else {
                3
            };
        }
        // Between the legs: the arch, and what fills the corners above it.
        let far = w.hypot(m - 12.0);
        if m < 57.0 && m > 12.0 {
            if (far - 37.0).abs() < 1.7 {
                return 14;
            }
            if far > 37.0 {
                return if (x + y + 300.0).rem_euclid(3.0) < 1.0 || (x - y + 300.0).rem_euclid(3.0) < 1.0 { 7 } else { 2 };
            }
        }
        if m > 121.0 && (m / 11.0).fract() < 0.2 {
            return 6;
        }
    }
    // The roofs of Paris.
    let n = ((x + 300.0) / 13.0).floor();
    let (in_it, r) = ((x + 300.0).rem_euclid(13.0), chance(n as usize, 1, 92));
    let high = 8.0 + r * 9.0;
    let near = ((x.abs() - 30.0) / 10.0).clamp(0.0, 1.0);
    if x.abs() > 30.0 && y < high * near {
        let window = in_it.rem_euclid(3.0) > 1.6 && y.rem_euclid(3.0) > 1.6 && y < high - 3.0;
        let lit = window && chance((x + 300.0) as usize / 3 + 7, y as usize / 3, 93) > 0.72;
        return if lit {
            GLOW | 9
        } else if high * near - y < 1.0 {
            5
        } else {
            3
        };
    }
    if x.abs() > 30.0 && r > 0.4 && (3.0..4.6).contains(&in_it) && y < high * near + 2.5 {
        return 4;
    }
    0
}

/// The wall with its arches: `turn` is where around the building, `z` how high.
fn arcade(turn: f32, z: f32) -> u8 {
    let bay = turn / (PI / 40.0);
    let (n, u) = (bay.floor(), bay.rem_euclid(1.0) - 0.5);
    let light = 0.30 + 0.34 * (turn + 0.75).cos().max(0.0) + (noise(turn * 30.0 + 200.0, z * 22.0, 4096, 95) - 0.5) * 0.2;
    if z < 0.03 {
        return level(light + 0.1);
    }
    let floor = z / 0.25;
    let v = floor.fract();
    if floor >= 3.0 {
        // Above there are only small windows.
        let window = n.rem_euclid(2.0) < 1.0 && u.abs() < 0.2 && (0.35..0.62).contains(&v);
        return if v > 0.88 || v < 0.06 {
            level(light + 0.36)
        } else if window {
            0
        } else {
            level(light + if u.abs() > 0.42 { 0.12 } else { 0.0 })
        }
        .max(1);
    }
    if v > 0.88 {
        return level(light + 0.36);
    }
    let arch = u.abs() < 0.29 && v > 0.05 && (v < 0.52 || (u / 0.29).powi(2) + ((v - 0.52) / 0.24).powi(2) < 1.0);
    if arch {
        return GLOW | level(1.0 - 0.75 * v);
    }
    level(light + if u.abs() > 0.40 { 0.16 } else { 0.0 })
}

fn colosseum(x: f32, y: f32) -> u8 {
    const R: f32 = 104.0;
    const HIGH: f32 = 74.0;
    const DEEP: f32 = 14.0;
    // The front of a round wall `r` wide, seen from a little above.
    let front = |r: f32| (x.abs() < R * r).then(|| (x / R / r).asin()).map(|a| (a, (y + DEEP * r * a.cos()) / HIGH));
    if let Some((a, z)) = front(1.0) {
        // Most of the outer wall fell on the right, floor by floor.
        let step = (z * 8.0).floor() / 8.0;
        let end = 0.20 + 0.62 * (1.0 - step) + (chance((z * 30.0).max(0.0) as usize, 3, 96) - 0.5) * 0.05;
        if (0.0..1.0).contains(&z) && a < end {
            // The edge of the break shows how thick it is.
            return if end - a < 0.035 { 13 } else { arcade(a, z) };
        }
    }
    if let Some((a, z)) = front(0.90) {
        let top = 0.50 + (noise(a * 9.0 + 40.0, 0.0, 4096, 97) - 0.4) * 0.10;
        if (0.0..top).contains(&z) {
            let v = arcade(a, z);
            return if top - z < 0.02 {
                12
            } else if v >= GLOW {
                v
            } else {
                (v * 8 / 10).max(2)
            };
        }
    }
    // The inside of the far wall.
    if x.abs() < R * 0.88 {
        let a = (x / R / 0.88).asin();
        let z = (y - DEEP * 0.88 * a.cos()) / HIGH;
        let top = 0.60 + (noise(a * 11.0 + 80.0, 0.0, 4096, 98) - 0.5) * 0.12;
        if (-0.4..top).contains(&z) && y > -DEEP * 0.9 * (x / R / 0.9).asin().cos() {
            let (u, v) = ((a / (PI / 40.0)).rem_euclid(1.0) - 0.5, (z * 6.0).rem_euclid(1.0));
            return if top - z < 0.018 || v < 0.16 {
                7
            } else if u.abs() < 0.25 && v < 0.7 {
                GLOW | 4
            } else {
                3
            };
        }
    }
    // Pines like umbrellas.
    for (px, high, wide) in [(-126.0, 40.0, 17.0), (-109.0, 27.0, 11.0), (124.0, 34.0, 15.0), (137.0, 46.0, 14.0)] {
        let (dx, dy) = ((x - px) / wide, (y + 4.0 - high) / (wide * 0.36));
        if dx.hypot(dy) < 1.0 + (chance((x + 200.0) as usize, (y + 50.0) as usize, 99) - 0.5) * 0.25 && dy > -0.55 {
            return if dy > 0.35 && dx < 0.5 { 7 } else { 4 };
        }
        if (x - px).abs() < 0.9 && y > -4.0 && y + 4.0 < high {
            return 5;
        }
    }
    if y < 0.0 {
        // Light falls out of the arches onto the stones.
        let ring = (x / R).hypot(y / DEEP);
        if ring < 1.55 && (y * 1.0).floor().rem_euclid(2.0) < 1.0 {
            return GLOW | level(0.42 * (1.55 - ring) / 0.55);
        }
        return if chance((x + 200.0) as usize, (-y) as usize, 94) > 0.86 { 3 } else { 1 };
    }
    0
}

/// Something solid that is the same colour whatever the time.
pub const FLAT: u8 = 128;
/// Big Ben is drawn a little smaller than it is measured.
pub const SMALL: f32 = 0.93;
/// Where its clock is and how large.
pub const DIAL: (f32, f32) = (93.0, 11.5);

/// How far a place is from a line.
pub fn line(x: f32, y: f32, (ax, ay): (f32, f32), (bx, by): (f32, f32)) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let k = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (x - ax - dx * k).hypot(y - ay - dy * k)
}
/// Houses far away, with some windows lit.
fn skyline(x: f32, y: f32, wide: f32, low: f32, more: f32, seed: u32) -> u8 {
    let n = ((x + 400.0) / wide).floor() as usize;
    let high = low + chance(n, 1, seed).powi(2) * more;
    if y >= high {
        return 0;
    }
    let (a, b) = ((x + 400.0).rem_euclid(wide), y.rem_euclid(3.0));
    let window = a > 1.0 && a < wide - 1.0 && a.rem_euclid(2.0) < 1.0 && b < 1.0 && y > 2.0 && high - y > 2.0;
    match () {
        _ if window && chance((x + 400.0) as usize, (y / 3.0) as usize, seed + 1) > 0.68 => GLOW | 9,
        _ if high - y < 1.0 || a < 1.0 => 4,
        _ => 2,
    }
}

fn big_ben(x: f32, y: f32) -> u8 {
    if y < 0.0 {
        return 1;
    }
    let m = x.abs();
    let shade = |v: f32| level(v - x * 0.013);
    // The spire, with a lantern in it.
    if (128.0..146.0).contains(&y) {
        if m < 4.6 * ((146.0 - y) / 18.0).powf(1.25) + 0.4 {
            return shade(0.75);
        }
        if (140.0..141.2).contains(&y) && m < 2.6 {
            return 13;
        }
    }
    if (121.0..128.0).contains(&y) && m < 5.6 {
        let post = m.rem_euclid(2.8) < 1.0;
        return if y > 126.8 || y < 122.2 {
            14
        } else if post {
            10
        } else {
            GLOW | 15
        };
    }
    if (111.0..121.0).contains(&y) && m < 13.4 - (y - 111.0) * 0.78 {
        let dormer = y < 116.0 && (m - 5.0).abs() < 1.2 || y < 117.5 && m < 1.2;
        return if dormer {
            GLOW | 12
        } else if (y + m * 0.3).rem_euclid(2.0) < 1.0 {
            shade(0.55)
        } else {
            shade(0.38)
        };
    }
    // Four pinnacles on the corners.
    if (111.0..119.0).contains(&y) && (m - 13.9).abs() < (119.0 - y) * 0.22 + 0.2 {
        return 12;
    }
    if (106.0..111.0).contains(&y) && m < 14.2 {
        return if y > 109.8 {
            14
        } else if m.rem_euclid(3.4) < 1.9 && y < 109.2 {
            GLOW | 10
        } else {
            shade(0.66)
        };
    }
    if (79.0..106.0).contains(&y) && m < 15.2 {
        let d = x.hypot(y - DIAL.0);
        if d < DIAL.1 {
            return if d > DIAL.1 - 1.4 { LAMP | 15 } else { 13 };
        }
        if !(80.2..104.8).contains(&y) || m > 14.0 {
            return 14;
        }
        return if d < DIAL.1 + 1.2 {
            2
        } else if chance((x + 40.0) as usize, y as usize, 121) > 0.5 {
            shade(0.72)
        } else {
            shade(0.45)
        };
    }
    if y < 79.0 && m < 13.0 {
        let floor = y.rem_euclid(15.0);
        if m > 11.0 || floor < 1.2 {
            return shade(0.86);
        }
        let rib = (m + 0.7).rem_euclid(3.6);
        let window = rib > 1.3 && (4.0..12.0).contains(&floor);
        let lit = chance((x + 40.0) as usize / 3, (y / 15.0) as usize, 122) > 0.66;
        return if rib < 1.3 {
            shade(0.74)
        } else if window && lit {
            GLOW | 9
        } else if window {
            3
        } else {
            shade(0.5)
        };
    }
    // Parliament to the left, with the tower at its other end.
    if (-130.0..-112.0).contains(&x) && y < 70.0 {
        let a = (x + 121.0).abs();
        let corner = a > 6.8;
        if y < 60.0 || corner && y < 60.0 + (8.9 - a) * 4.0 {
            let arch = a < 5.4 && a.rem_euclid(3.6) < 1.9 && y.rem_euclid(18.0) > 5.0 && y < 56.0;
            return if arch {
                GLOW | 7
            } else if corner || y > 58.6 || y.rem_euclid(18.0) < 1.0 {
                9
            } else {
                5
            };
        }
    }
    if a_flag(x, y) {
        return 10;
    }
    if (-112.0..-13.0).contains(&x) {
        let bay = (x + 112.0).rem_euclid(9.0) - 4.5;
        let top = 26.0 + if bay.abs() > 3.6 { 4.5 } else { 0.0 };
        if y < top {
            let window = bay.abs() < 2.6 && bay.abs() > 0.5 && ((4.0..11.0).contains(&y) || (14.0..22.0).contains(&y));
            return if window {
                GLOW | if y > 13.0 { 11 } else { 7 }
            } else if bay.abs() > 3.6 || y > 24.8 {
                9
            } else {
                5
            };
        }
        // The roof, and the tower in the middle.
        if y < 32.0 && bay.abs() < 3.6 {
            return 3;
        }
        let a = (x + 66.0).abs();
        if y < 62.0 && a < if y < 44.0 { 6.0 } else { 6.0 * (1.0 - (y - 44.0) / 18.0) + 0.3 } {
            return if y < 42.0 && a < 3.6 && a.rem_euclid(2.4) < 1.2 { GLOW | 8 } else { 7 };
        }
    }
    // The bridge to the right, with its lamps.
    if x > 12.0 {
        if (13.0..15.5).contains(&y) {
            return if y > 14.5 { 11 } else { 6 };
        }
        let bay = (x - 14.0).rem_euclid(30.0) - 15.0;
        if y < 13.0 {
            let arch = (bay / 12.8).powi(2) + (y / 10.5).powi(2);
            return if arch > 1.22 {
                5
            } else if arch > 1.0 {
                10
            } else {
                1
            };
        }
        if bay.abs() > 14.4 && y < 23.0 {
            return if y > 20.6 { LAMP | 15 } else { 7 };
        }
        return skyline(x, y - 15.0, 11.0, 6.0, 20.0, 123);
    }
    0
}
fn a_flag(x: f32, y: f32) -> bool {
    (x + 121.0).abs() < 0.6 && (60.0..80.0).contains(&y) || (75.0..80.0).contains(&y) && (-121.0..-113.0).contains(&x)
}

fn liberty(x: f32, y: f32) -> u8 {
    if y < 0.0 {
        return 1;
    }
    // The arm with the torch is on the left for whoever looks.
    let flame = y - 137.0;
    if (0.0..11.0).contains(&flame) && (x + 15.0 + (flame * 0.5).sin() * 0.7).abs() < 3.4 * (1.0 - (flame / 11.0).powf(1.4)) * (0.55 + flame * 0.16).min(1.0) {
        return LAMP | 15;
    }
    if (134.6..137.0).contains(&y) && (x + 15.0).abs() < 4.4 || (131.5..134.6).contains(&y) && (x + 15.0).abs() < 1.0 + (y - 131.5) * 0.7 {
        return 15;
    }
    if (124.0..131.5).contains(&y) && (x + 15.0).abs() < 1.1 {
        return 13;
    }
    let shade = |v: f32, side: f32| level(v - side * 0.24);
    // The arm, with the sleeve that falls from it.
    let hand = line(x, y, (-14.8, 125.5), (-13.6, 115.0));
    if hand < 1.9 {
        return shade(0.86, (x + 14.2) / 1.9);
    }
    let sleeve = line(x, y, (-13.4, 114.0), (-6.0, 100.0)) - 2.4 - (115.0 - y).clamp(0.0, 14.0) * 0.13;
    if sleeve < 0.0 {
        return level(if (x * 0.9 + y * 0.5).rem_euclid(3.0) < 1.0 { 0.42 } else { 0.78 });
    }
    // Head and crown with its seven rays.
    let (dx, dy) = (x - 0.4, y - 111.5);
    if (113.8..116.6).contains(&y) && dx.abs() < 5.0 {
        return if y > 115.6 {
            15
        } else if dx.abs().rem_euclid(1.8) < 0.8 {
            GLOW | 13
        } else {
            11
        };
    }
    let far = dx.hypot(y - 114.0);
    if y > 115.0 && (5.0..13.5).contains(&far) {
        let turn = dx.atan2(y - 114.0) / (PI * 0.46 / 3.0);
        if turn.abs() < 3.4 && (turn - turn.round()).abs() * far * 0.48 < 0.75 * (1.25 - far / 14.0) + 0.12 {
            return 14;
        }
    }
    if (dx / 4.2).hypot(dy / 6.0) < 1.0 {
        // Eyes, nose and mouth are not more than a hint.
        let eyes = (110.9..112.0).contains(&y) && (1.0..2.8).contains(&dx.abs());
        let mouth = (107.6..108.5).contains(&y) && dx.abs() < 1.5;
        return if eyes || mouth { 4 } else { shade(0.86, dx / 4.2) };
    }
    if (102.0..107.0).contains(&y) && dx.abs() < 2.6 {
        return 8;
    }
    // The tablet in the other arm.
    let (tx, ty) = (x - 11.6, y - 87.0);
    let (a, b) = (tx * 0.97 + ty * 0.24, ty * 0.97 - tx * 0.24);
    if a.abs() < 4.4 && b.abs() < 8.0 {
        let text = a.abs() < 2.8 && (b.abs() < 0.6 || (b - 2.6).abs() < 0.6);
        return if text {
            5
        } else if a.abs() > 3.4 || b.abs() > 7.0 {
            15
        } else {
            11
        };
    }
    if line(x, y, (7.0, 98.0), (12.5, 82.0)) < 3.0 {
        return level(if (y - x * 0.4).rem_euclid(3.2) < 1.1 { 0.36 } else { 0.66 });
    }
    // Her robe, in long folds, one end of it thrown over.
    if (58.0..104.0).contains(&y) {
        let half = if y > 97.0 { 8.6 - (y - 97.0) * 0.85 } else { 8.6 + (97.0 - y) * 0.085 };
        if x.abs() < half {
            let q = x / half;
            let over = y - 80.0 + x * 1.3;
            let fold = if over > 0.0 { ((x * 0.75 + y * 0.62) * 0.9).sin() } else { (q * 9.0 + (y * 0.07).sin() * 1.2).sin() };
            let hem = if over.abs() < 1.0 || y < 59.6 { 0.22 } else { 0.0 };
            return level(0.56 + fold * 0.24 - q * 0.20 + hem);
        }
    }
    // The pedestal, on the walls of a fort like a star.
    let m = x.abs();
    let (top, v) = match y {
        y if y >= 58.0 => (0.0, 0.0),
        y if y >= 54.5 => (15.5, 0.92),
        y if y >= 52.0 => (13.6, 0.6),
        y if y >= 35.0 => (12.8, 0.56),
        y if y >= 32.0 => (15.0, 0.86),
        y if y >= 14.0 => (14.2 + (32.0 - y) * 0.10, 0.5),
        y if y >= 11.0 => (21.0, 0.85),
        _ => (40.0 + (11.0 - y) * 0.7, 0.42),
    };
    if m < top {
        let loggia = (36.5..49.5).contains(&y) && m < 9.0;
        if loggia {
            return if m.rem_euclid(3.6) < 1.1 { 13 } else { GLOW | level(1.0 - (y - 36.5) * 0.045) };
        }
        if (14.0..23.0).contains(&y) && m < 2.4 {
            return GLOW | 13;
        }
        if y < 11.0 {
            let edge = (x + 60.0).rem_euclid(16.0) < 1.0 || y > 9.8;
            return if edge { 10 } else { shade(v, x / 40.0) };
        }
        let joint = y.rem_euclid(4.0) < 1.0 || top - m < 1.2;
        return shade(if joint { v + 0.18 } else { v }, x / 16.0);
    }
    // Trees on the island, and the city over the water.
    let tree = 5.0 + noise(x * 0.16 + 60.0, 0.0, 4096, 131) * 8.0;
    if m < 76.0 && y < tree * ((76.0 - m) / 14.0).min(1.0) {
        return if chance((x + 200.0) as usize, y as usize, 132) > 0.6 { 5 } else { 3 };
    }
    if m > 62.0 {
        return skyline(x, y, 9.0, 7.0, 46.0, 133);
    }
    0
}

/// The people and the camels walk along here.
pub fn dune(x: f32) -> f32 {
    -17.0 + (x * 0.021 + 0.6).sin() * 4.0 + (x * 0.05).sin() * 1.2
}
fn giza(x: f32, y: f32) -> u8 {
    // The sand in front, with the ripples of the wind.
    let near = dune(x);
    if y < near {
        let ripple = (y * 1.5 + (x * 0.045).sin() * 3.0 + noise(x * 0.05 + 90.0, y * 0.2 + 90.0, 4096, 141) * 5.0).sin();
        return if near - y < 1.0 {
            9
        } else if ripple > 0.72 {
            5
        } else {
            2
        };
    }
    // The sphinx looks to the right.
    let (sx, sy) = ((x - 24.0) / 1.25, (y + 11.5) / 1.25);
    let (hx, hy) = (sx - 24.0, sy - 18.0);
    // Its face, with a chin and an eye, and the cloth that falls behind the ear.
    if (-5.0..5.0).contains(&hy) && (0.0..4.6 - (hy - 1.0).abs() * 0.22 + if (-1.0..1.0).contains(&hy) { 0.9 } else { 0.0 }).contains(&hx) {
        return if (1.0..2.2).contains(&hy) && (2.0..3.6).contains(&hx) { 1 } else { 14 };
    }
    let cloth = if hy > 2.0 { 5.6 - (hy - 2.0) * 0.7 } else { 5.6 + (2.0 - hy) * 0.34 };
    if (-9.5..6.4).contains(&hy) && hx < if hy > 4.6 { 3.4 } else { 0.6 } && hx > -cloth {
        return if (hy + hx * 0.25 + 20.0).rem_euclid(2.4) < 1.2 { 11 } else { 4 };
    }
    let back = if sx > 14.0 { 12.0 } else { 9.6 + (sx * 0.16).sin() * 0.7 } - if sx < -12.0 { (sx + 12.0).powi(2) * 0.12 } else { 0.0 };
    let chest = sx < 27.0 - (sy - 4.0).max(0.0) * 0.18;
    if (0.0..back).contains(&sy) && sx > -20.0 && chest || (0.0..3.8).contains(&sy) && (20.0..43.0).contains(&sx) {
        let layer = (sy + (sx * 0.12).sin() * 0.7).rem_euclid(3.0) < 1.0;
        let top = if sx < 27.0 { back } else { 3.8 };
        return if top - sy < 0.9 {
            13
        } else if layer {
            5
        } else {
            9
        };
    }
    // The middle one still has some of its smooth coat at the top.
    for (i, (cx, high, half)) in [(134.0f32, 21.0f32, 16.0f32), (96.0, 48.0, 37.0), (4.0, 92.0, 72.0), (-84.0, 84.0, 64.0)].into_iter().enumerate() {
        let foot = -7.0;
        let f = (y - foot) / high;
        if !(0.0..1.0).contains(&f) {
            continue;
        }
        let (d, wide) = (x - cx, half * (1.0 - f));
        if d.abs() >= wide {
            continue;
        }
        let edge = half * 0.34 * (1.0 - f);
        let lit = d < edge;
        let coat = i == 2 && f > 0.76 + (chance((x + 200.0) as usize / 2, 1, 142) - 0.5) * 0.09;
        // Rows of stones, each with its own grey.
        let row = (y + 20.0) as usize / 2;
        let stone = chance(((x + 300.0) / 3.0 + (row % 2) as f32 * 0.5) as usize, row, 143 + i as u32);
        let v = if lit { 0.50 } else { 0.15 } + (stone - 0.5) * if coat { 0.04 } else { 0.24 } + if coat { 0.24 } else { 0.0 };
        // Lamps shine up from the ground.
        let glow = 1.0 - (y - foot) / 34.0;
        if glow > 0.0 && lit && chance((x + 200.0) as usize, (y + 60.0) as usize, 144) < glow * 1.1 {
            return GLOW | level(0.35 + 0.65 * glow);
        }
        let side = if (d - edge).abs() < 0.8 { 0.2 } else { 0.0 };
        return level(v + side).max(2);
    }
    if y < 0.0 {
        return if (y * 1.3 + x * 0.05).sin() > 0.6 { 5 } else { 3 };
    }
    // Three stars stand over the three, as some say they were meant to.
    for (cx, cy) in [(-88.0, 101.0), (0.0, 106.0), (74.0, 97.0)] {
        if (x - cx).abs().sqrt() + (y - cy as f32).abs().sqrt() < 2.0 {
            return LAMP | 15;
        }
    }
    0
}

fn fuji(x: f32, y: f32) -> u8 {
    if y < 0.0 {
        return 1;
    }
    // A pagoda on the left, on its hill.
    let px = x + 92.0;
    let hill = 13.0 * (1.0 - ((x + 100.0) / 52.0).powi(2)).max(0.0).sqrt() + noise(x * 0.2 + 90.0, 0.0, 4096, 151) * 3.0;
    let py = y - 12.0;
    if py >= 0.0 {
        for i in 0..5 {
            let (from, half) = (i as f32 * 10.5, 10.5 - i as f32 * 1.25);
            let r = py - from;
            if (0.0..6.0).contains(&r) && px.abs() < half {
                let post = px.abs().rem_euclid(3.4) < 1.0 || half - px.abs() < 1.0;
                return if post {
                    9
                } else if (1.0..5.0).contains(&r) {
                    GLOW | 13
                } else {
                    5
                };
            }
            // The roofs turn up at their ends.
            let eave = half + 6.0 - (r - 6.0) * 2.0;
            if (6.0..10.5).contains(&r) && px.abs() < eave || (6.8..8.6).contains(&r) && (half + 4.0..half + 7.2).contains(&px.abs()) {
                return if r < 7.0 { 14 } else { 7 };
            }
        }
        if (52.5..68.0).contains(&py) && px.abs() < if (py * 0.9).rem_euclid(2.0) < 1.0 { 1.8 } else { 0.6 } {
            return 12;
        }
    }
    if y < hill {
        return if chance((x + 200.0) as usize, y as usize, 152) > 0.6 { 5 } else { 2 };
    }
    // Woods along the shore.
    if y < 3.0 + noise(x * 0.11 + 70.0, 0.0, 4096, 153) * 6.0 {
        return if chance((x + 200.0) as usize, y as usize, 154) > 0.72 { 5 } else { 3 };
    }
    let c = x - 18.0;
    let rim = 91.0 + (c * 0.75).sin() * 0.9 - c * 0.04;
    let high = if c.abs() < 9.0 { rim } else { rim * (-(c.abs() - 9.0) / 53.0).exp() };
    if y < high {
        // Gullies run down from the top.
        let around = c / (12.0 + (91.0 - y) * 0.9);
        let gully = noise(around * 9.0 + 50.0, y * 0.03, 4096, 155) - 0.5;
        let snow = 56.0 + (noise(around * 13.0 + 80.0, 0.0, 4096, 156) - 0.5) * 36.0;
        if y > snow {
            return level(0.86 + gully * 0.5 - (c / 40.0).max(0.0) * 0.5).max(7);
        }
        return if high - y < 1.0 { 8 } else { level(0.27 + gully * 0.34 - (c / 90.0) * 0.12).max(2) };
    }
    // The sun behind it, cut like in a print.
    let (dx, dy) = (x - 56.0, y - 75.0);
    if dx.hypot(dy) < 31.0 {
        let cut = dy < 4.0 && (dy + 40.0).rem_euclid(6.0) < 0.6 + (4.0 - dy) * 0.075;
        return if cut { 0 } else { FLAT | level(0.95 - (31.0 - dy) * 0.006) };
    }
    0
}
