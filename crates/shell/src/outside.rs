//! A window over some hills, with the weather of the town outside. For the wallpaper.
use crate::wall::{chance, level, noise, Grid, HOT, TOP};
use smooth_core::date::Date;
use smooth_core::feeds::Sky;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Debug, PartialEq)]
pub struct Outside {
    pub sky: Sky,
    /// In kilometres an hour.
    pub wind: f32,
    /// Ready to be written, empty while it is not known.
    pub temp: String,
    pub town: String,
    pub lat: f32,
    pub lon: f32,
}

/// How high the sun is, in degrees, and how much of its way over the sky it has gone. At night the way is that of the moon.
pub fn sun(utc: i64, lat: f32, lon: f32) -> (f32, f32) {
    let date = Date::of(utc);
    let day = (date.days() - Date::new(date.y, 1, 1).days()) as f32;
    let lean = (-23.44 * (TAU * (day + 10.0) / 365.0).cos()).to_radians();
    let hour = (utc.rem_euclid(86_400) as f32 / 3600.0 + lon / 15.0 - 12.0 + 12.0).rem_euclid(24.0) - 12.0;
    let (a, lat) = (hour / 12.0 * PI, lat.to_radians());
    let high = (lat.sin() * lean.sin() + lat.cos() * lean.cos() * a.cos()).clamp(-1.0, 1.0).asin().to_degrees();
    // Half of the day, as an angle. Near the poles it may be all or nothing.
    let half = (-lat.tan() * lean.tan()).clamp(-0.98, 0.98).acos();
    let way = if a.abs() < half { (a + half) / (2.0 * half) } else { (a.rem_euclid(TAU) - half) / (TAU - 2.0 * half) };
    (high, way.clamp(0.0, 1.0))
}

/// Half the width of the window, and how high it reaches over the lower edge.
const WIDE: f32 = 126.0;
const LOW: f32 = 15.0;
const HIGH: f32 = 146.0;

struct Cloud {
    x: f32,
    y: f32,
    size: f32,
}
/// How bright a cloud is at a place, if it is there.
fn cloud(c: &Cloud, x: f32, y: f32) -> Option<f32> {
    const PUFFS: [(f32, f32, f32); 5] = [(-1.25, 0.10, 0.48), (-0.55, 0.38, 0.72), (0.25, 0.55, 0.85), (0.95, 0.28, 0.62), (1.45, 0.08, 0.42)];
    let (dx, dy) = ((x - c.x) / c.size, (y - c.y) / c.size);
    if !(-1.8..1.95).contains(&dx) || !(0.0..1.5).contains(&dy) {
        return None;
    }
    // Lit from above, flat below.
    PUFFS.iter().filter(|p| (dx - p.0).hypot(dy - p.1) < p.2).map(|p| 0.45 + 0.5 * (dy - p.1) / p.2 - 0.12 * (dx - p.0) / p.2).reduce(f32::max)
}

pub fn draw(g: &mut Grid, o: &Outside, utc: i64, t: f32) {
    let (w, h) = (g.w, g.h);
    let k = h.min(w * 9 / 16) as f32 / 160.0;
    let floor = (h as f32 + 160.0 * k) / 2.0;
    let (up, way) = sun(utc, o.lat, o.lon);
    let day = up > -3.0;
    let wet = matches!(o.sky, Sky::Rain | Sky::Storm);
    let open = matches!(o.sky, Sky::Clear | Sky::Partly);
    // From one to nothing at dusk.
    let bright = ((up + 6.0) / 14.0).clamp(0.0, 1.0);

    let wind = 0.6 + o.wind.clamp(0.0, 80.0) * 0.07;
    let many = match o.sky {
        Sky::Clear => 1,
        Sky::Partly => 4,
        Sky::Fog => 0,
        Sky::Snow => 9,
        _ => 11,
    };
    let clouds: Vec<Cloud> = (0..many)
        .map(|i| {
            let r = |n| chance(i, n, 111);
            let size = if o.sky == Sky::Clear { 9.0 } else { 13.0 + r(1) * 11.0 };
            let speed = wind * (0.6 + 0.7 * r(2));
            Cloud { x: ((i as f32 + r(3) * 0.6) / many as f32 * 340.0 + t * speed).rem_euclid(340.0) - 170.0, y: if open { 88.0 + r(4) * 34.0 } else { 98.0 + r(4) * 28.0 }, size }
        })
        .collect();
    // Now and then lightning, always somewhere else.
    let (storm, since) = ((t / 6.5) as usize, t % 6.5);
    let flash = o.sky == Sky::Storm && (since < 0.14 || (0.24..0.42).contains(&since));
    let bolt: Vec<(f32, f32)> = (0..9).map(|i| (chance(storm, 1, 112) * 180.0 - 90.0 + (chance(storm, i + 2, 112) - 0.5) * 22.0, 106.0 - i as f32 * 7.0)).collect();

    let ridge = |x: f32, n: usize| {
        let x = x + 400.0;
        match n {
            0 => 44.0 + noise(x * 0.022, 0.0, 4096, 101) * 34.0 + noise(x * 0.07, 0.0, 4096, 102) * 7.0,
            1 => 34.0 + noise(x * 0.018, 0.0, 4096, 103) * 24.0 + noise(x * 0.06, 0.0, 4096, 104) * 3.0,
            _ => 22.0 + noise(x * 0.014, 0.0, 4096, 105) * 17.0,
        }
    };
    let ridges: Vec<[f32; 3]> = (0..w).map(|x| (x as f32 + 0.5 - w as f32 / 2.0) / k).map(|x| [ridge(x, 0), ridge(x, 1), ridge(x, 2)]).collect();
    let (sx, sy) = (-104.0 + 208.0 * way, 44.0 + 78.0 * (way * PI).sin().powf(0.8));
    let house = (38.0, ridge(38.0, 2) - 2.0);
    let slant = if o.wind < 20.0 { 0.0 } else { (o.wind * 0.009).min(0.5) };

    g.each(|gx, gy| {
        let (x, y) = ((gx as f32 + 0.5 - w as f32 / 2.0) / k, (floor - gy as f32 - 0.5) / k);
        // The frame, and a bar across.
        let out = (x.abs() - WIDE).max(y - HIGH).max(LOW - y);
        if out > 0.0 {
            let sill = y < LOW && x.abs() < WIDE + 9.0;
            return match () {
                _ if sill && y > LOW - 1.5 => 13,
                _ if sill && y > LOW - 5.0 => 6,
                _ if sill && y > LOW - 6.2 => 9,
                _ if out < 1.2 => 12,
                _ if out < 4.2 => 4,
                _ if out < 5.4 => 8,
                _ => 0,
            };
        }
        if x.abs() < 1.6 || (y - 108.0).abs() < 1.6 {
            return if x.abs() < 0.6 && (y - 108.0).abs() > 1.6 || (y - 108.0).abs() < 0.6 && x.abs() > 1.6 { 5 } else { 10 };
        }

        // What falls is in front of everything.
        if wet {
            let (lane, fall) = (x + y * slant + 600.0, 85.0 + o.wind.min(60.0) * 0.4);
            let n = lane as usize;
            let (r, far) = (chance(n, 1, 106), 34.0 + chance(n, 2, 106) * 40.0);
            let at = (y + t * fall * (0.8 + r * 0.4) + r * 900.0).rem_euclid(far);
            if r < if o.sky == Sky::Storm { 0.55 } else { 0.38 } && at < 6.0 {
                return if n.is_multiple_of(19) { HOT | 13 } else { (4.0 + 7.0 * (1.0 - at / 6.0)) as u8 };
            }
        }
        if o.sky == Sky::Snow {
            for i in 0..3usize {
                let size = 9.0 + i as f32 * 4.0;
                let (sway, fall) = ((t * 0.6 + i as f32 * 2.0 + y * 0.05).sin() * 2.5 + t * o.wind.min(40.0) * 0.08, t * (5.0 + i as f32 * 3.0));
                let (px, py) = ((x - sway + 9000.0) / size, (y + fall + 900.0) / size);
                let (cx, cy) = (px as usize, py as usize);
                let (fx, fy) = (0.2 + 0.6 * chance(cx, cy, 107 + i as u32), 0.2 + 0.6 * chance(cx, cy, 117 + i as u32));
                if (px.fract() - fx).hypot(py.fract() - fy) * size < 0.55 + i as f32 * 0.3 {
                    return 11 + i as u8 * 2;
                }
            }
        }

        let light = 0.45 + 0.55 * bright + if flash { 0.5 } else { 0.0 };
        let haze = if o.sky == Sky::Fog {
            (noise(x * 0.018 + t * 0.05 + 300.0, y * 0.09 + 50.0, 4096, 108) * 0.75 + noise(x * 0.05 - t * 0.09 + 900.0, y * 0.16 + 50.0, 4096, 109) * 0.35 - 0.22).max(0.0)
        } else {
            0.0
        };
        let land = |v: f32| level((v * light).max(haze * 0.95).max(0.07));

        // A house, with somebody in when it is dark.
        let (hx, hy) = (x - house.0, y - house.1);
        if (0.0..9.0).contains(&hy) && hx.abs() < 8.0 {
            let pane = ((hx - 3.8).abs() < 1.7 || (hx + 3.8).abs() < 1.7) && (3.4..6.6).contains(&hy);
            if pane {
                return if bright < 0.7 || !open { HOT | TOP } else { 2 };
            }
            return if hx.abs() < 1.3 && hy < 5.0 { 2 } else { land(0.95) };
        }
        if (9.0..15.0).contains(&hy) && hx.abs() < 10.0 - (hy - 9.0) * 1.35 {
            return if o.sky == Sky::Snow { 14 } else { land(0.36) };
        }
        if (4.0..6.6).contains(&hx) && (9.0..17.0).contains(&hy) {
            return land(0.6);
        }
        let smoke = hy - 17.0;
        if (0.0..26.0).contains(&smoke) && !wet {
            let mid = 5.3 + (smoke * 0.24 - t * 1.1).sin() * (0.5 + smoke * 0.09) + smoke * o.wind.min(50.0) * 0.012;
            if (hx - mid).abs() < 0.9 + smoke * 0.07 && chance(gx, (gy as f32 + t * 6.0) as usize, 110) > 0.25 + smoke * 0.022 {
                return land(0.5 - smoke * 0.012);
            }
        }

        let near = ridges[gx];
        // Firs on the hill in front.
        let tree = (x + 400.0) / 11.0;
        let (n, fx) = (tree as usize, (tree.fract() - 0.5) * 11.0);
        if chance(n, 1, 113) > 0.45 && hx.abs() > 15.0 {
            let (foot, high) = (ridge((n as f32 + 0.5) * 11.0 - 400.0, 2) - 1.0, 9.0 + chance(n, 2, 113) * 9.0);
            let ty = y - foot;
            if (2.0..high).contains(&ty) && fx.abs() < (high - ty) * 0.30 + (1.0 - (ty * 0.4).fract()) * 0.8 {
                return if o.sky == Sky::Snow && (ty * 0.4).fract() > 0.55 { 13 } else { land(0.16) };
            }
            if (0.0..2.0).contains(&ty) && fx.abs() < 0.7 {
                return land(0.4);
            }
        }
        let white = if o.sky == Sky::Snow { 0.28 } else { 0.0 };
        for (i, v) in [(2, 0.66), (1, 0.48), (0, 0.32)] {
            if y < near[i] {
                let edge = if near[i] - y < 1.0 { 0.18 } else { 0.0 };
                let grain = (chance(gx, gy, 114) - 0.5) * 0.10 + (noise(x * 0.09 + 90.0, y * 0.22 - x * 0.03 + 90.0, 4096, 115) - 0.5) * 0.18;
                return land(v + edge + grain + white);
            }
        }

        if flash {
            let i = ((106.0 - y) / 7.0).floor();
            if (0.0..8.0).contains(&i) {
                let (a, b) = (bolt[i as usize], bolt[i as usize + 1]);
                let mid = a.0 + (b.0 - a.0) * (a.1 - y) / 7.0;
                if (x - mid).abs() < 1.3 {
                    return HOT | TOP;
                }
            }
        }
        if let Some(v) = clouds.iter().filter_map(|c| cloud(c, x, y)).reduce(f32::max) {
            let dark = if wet { 0.5 } else { 0.85 };
            return level(v * dark * light).max(2);
        }
        let d = (x - sx).hypot(y - sy);
        if haze > 0.0 {
            // The sun is only a pale spot.
            return level(haze * light + if d < 11.0 { 0.25 } else { 0.0 });
        }
        if open {
            if day {
                if d < 11.5 {
                    return HOT | level(0.95 - 0.25 * (sy - y).max(0.0) / 11.5);
                }
                let ray = ((y - sy).atan2(x - sx) / TAU * 14.0 + t * 0.06).rem_euclid(1.0);
                if (14.5..20.0 + (t * 0.8).sin()).contains(&d) && (ray - 0.5).abs() < 2.2 / d {
                    return HOT | 11;
                }
                return level((0.30 - (d - 11.0) * 0.0016).max(0.12) * bright.max(0.4));
            }
            if d < 9.0 && (x - sx - 4.0).hypot(y - sy - 2.0) > 8.2 {
                return 14;
            }
            if chance(gx, gy, 1) > 0.990 {
                return level(0.35 + 0.35 * (t * (0.4 + chance(gx, gy, 2)) + chance(gy, gx, 4) * 6.0).sin());
            }
            return 0;
        }
        if flash {
            5
        } else {
            level(0.14 * bright)
        }
    });

    // The cat likes the place by the window. It is dark against the light, with a bright edge.
    let tail = (t * 0.9).sin();
    let cat = |x: f32, y: f32| {
        let body = (x / (9.4 - y * 0.24)).powi(2) + ((y - 7.0) / 13.0).powi(2) < 1.0 && y > 0.0;
        let head = (x / 6.4).powi(2) + ((y - 23.0) / 4.9).powi(2) < 1.0;
        let ear = (24.0..32.5).contains(&y) && (x.abs() - 4.3 - (y - 24.0) * 0.12).abs() < (32.5 - y) * 0.33;
        // The tail lies on the sill, and its end goes up and down.
        let along = (x - 6.0) / 17.0;
        let lies = (0.0..1.0).contains(&along) && (y - 1.7 - along.powi(3) * (8.0 + tail * 4.0)).abs() < 1.9 - along * 0.5;
        body || head || ear || lies
    };
    for gy in 0..h {
        for gx in 0..w {
            let (x, y) = ((gx as f32 + 0.5 - w as f32 / 2.0) / k + 84.0, (floor - gy as f32 - 0.5) / k - LOW);
            if (-14.0..27.0).contains(&x) && (0.0..36.0).contains(&y) && cat(x, y) {
                let edge = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0)].iter().any(|(a, b)| !cat(x + a / k, y + b / k));
                g.cells[gy * w + gx] = if edge { 14 } else { 1 };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sun_is_where_it_should_be() {
        let at = |m, d, hour: i64, lat, lon| sun(Date::new(2026, m, d).at(hour * 60), lat, lon);
        // Barcelona at noon in winter and in summer, and at night.
        assert!((at(12, 28, 12, 41.4, 2.2).0 - 25.3).abs() < 1.5);
        assert!((at(6, 21, 12, 41.4, 2.2).0 - 72.0).abs() < 1.5);
        assert!(at(12, 28, 23, 41.4, 2.2).0 < -40.0);
        // It is morning in Buenos Aires then.
        let (high, way) = at(12, 28, 12, -34.6, -58.4);
        assert!(high > 30.0 && (0.1..0.45).contains(&way), "{high} {way}");
        for lat in [-90.0, -70.0, 0.0, 70.0, 90.0] {
            for hour in 0..24 {
                let (high, way) = at(6, 21, hour, lat, 0.0);
                assert!(high.is_finite() && (0.0..=1.0).contains(&way));
            }
        }
    }
    #[test]
    fn every_weather_can_be_drawn() {
        for sky in [Sky::Clear, Sky::Partly, Sky::Cloudy, Sky::Fog, Sky::Rain, Sky::Snow, Sky::Storm] {
            for (w, h) in [(284, 160), (270, 480), (150, 84)] {
                for wind in [0.0, 25.0, 200.0] {
                    let mut g = Grid::new(w, h);
                    let o = Outside { sky, wind, temp: String::new(), town: String::new(), lat: 41.0, lon: 2.0 };
                    for i in 0..5 {
                        draw(&mut g, &o, Date::new(2026, 5, 14).at(i * 300), i as f32 * 1.7);
                    }
                    assert!(g.cells.iter().all(|c| *c < 32) && g.cells.iter().any(|c| c & TOP > 8), "{sky:?}");
                }
            }
        }
    }
}
