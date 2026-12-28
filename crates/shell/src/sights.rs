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
        _ => 0.70,
    }
}

/// The building in a field of this size. Zero is the sky.
pub fn draw(s: Scene, w: usize, h: usize) -> Vec<u8> {
    let k = h.min(w * 9 / 16) as f32 / 160.0;
    let mid = (h as f32 - 160.0 * k) / 2.0 + 160.0 * k * ground(s);
    let of: fn(f32, f32) -> u8 = match s {
        Scene::Sagrada => sagrada,
        _ => fuji,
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

/// Something solid that is the same colour whatever the time.
pub const FLAT: u8 = 128;

/// How far a place is from a line.
pub fn line(x: f32, y: f32, (ax, ay): (f32, f32), (bx, by): (f32, f32)) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let k = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (x - ax - dx * k).hypot(y - ay - dy * k)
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
