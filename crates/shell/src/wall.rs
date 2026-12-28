//! Moving wallpapers. Each is a field of dots, and all it does is say how strong every dot is.
//!
//! The dots are stamped from a few ready-made ones, and only where something changed, so a field that moves
//! gently costs very little. It rests while windows cover it, while the screen is off and in battery saver.
use crate::outside::{self, Outside};
use crate::places;
use crate::sights;
use smooth_compose::dots;
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::Scene;
use smooth_core::date::{clock, minutes, Date};
use smooth_core::earth::EARTH;
use smooth_core::i18n::{long_date, percent, tr};
use smooth_platform::backdrop::{self, Canvas};
use smooth_platform::image::Pixels;
use smooth_platform::media::Track;
use smooth_platform::util::{self, Monitor};
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

/// The strongest a dot gets.
pub const TOP: u8 = 15;
/// The dot has the accent colour.
pub const HOT: u8 = 16;
/// How many dots a screen is high, about.
const ROWS: usize = 160;
/// How often to look whether a window covers the screen.
const LOOK: Duration = Duration::from_millis(400);

/// "Good morning" and its kind, for an hour of the day.
pub fn hello(hour: i64) -> &'static str {
    match hour {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    ground: Color,
    dot: Color,
    accent: Color,
}
impl Colors {
    pub fn of(p: &Palette) -> Colors {
        Colors { ground: if p.dark { rgb(0x0b0c0e) } else { rgb(0xe6e5e1) }, dot: p.text.alpha(1.0), accent: p.accent.alpha(1.0) }
    }
    /// Mars is red whatever the accent is.
    fn on(self, s: Scene) -> Colors {
        Colors { accent: if s == Scene::Mars { rgb(0xe8643a) } else { self.accent }, ..self }
    }
}

/// What a field may tell.
#[derive(Clone, Debug, PartialEq)]
pub struct Facts {
    pub name: String,
    pub h24: bool,
    /// Local time in seconds.
    pub now: i64,
    /// What is playing.
    pub track: Option<Track>,
    /// What it is like outside.
    pub out: Option<Outside>,
    /// The country, as `EARTH` counts them.
    pub home: Option<u8>,
}

pub struct Grid {
    pub w: usize,
    pub h: usize,
    pub cells: Vec<u8>,
}
impl Grid {
    pub fn new(w: usize, h: usize) -> Grid {
        Grid { w, h, cells: vec![0; w * h] }
    }
    pub fn set(&mut self, x: i32, y: i32, v: u8) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.cells[y as usize * self.w + x as usize] = v;
        }
    }
    pub fn each(&mut self, mut f: impl FnMut(usize, usize) -> u8) {
        let w = self.w;
        self.cells.iter_mut().enumerate().for_each(|(i, c)| *c = f(i % w, i / w));
    }
}
pub fn level(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * TOP as f32).round() as u8
}

/// A number from 0 to 1 that is always the same for the same place.
pub fn chance(x: usize, y: usize, seed: u32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    n = (n ^ n >> 15).wrapping_mul(0x2C1B_3C6D);
    n = (n ^ n >> 12).wrapping_mul(0x297A_2D39);
    (n ^ n >> 15) as f32 / u32::MAX as f32
}
/// Smooth noise from 0 to 1 that repeats after `wrap` in x.
pub fn noise(x: f32, y: f32, wrap: usize, seed: u32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (ease(x - fx), ease(y - fy));
    let at = |i: i32, k: i32| chance((fx as i32 + i).rem_euclid(wrap as i32) as usize, (fy as i32 + k + 4096) as usize, seed);
    let row = |k: i32| at(0, k) + (at(1, k) - at(0, k)) * u;
    row(0) + (row(1) - row(0)) * v
}

/// A line of text as the places of its dots.
struct Line {
    w: i32,
    h: i32,
    dots: Vec<(i32, i32)>,
}
impl Line {
    fn new(text: &str, rows: usize) -> Line {
        let mut dots = vec![];
        if dots::is(text, dots::FROM) {
            dots::each(text, |x, y| dots.push((x as i32, y as i32)));
            let w = dots.iter().map(|d| d.0 + 1).max().unwrap_or(0);
            return Line { w, h: 7, dots };
        }
        let (w, on) = backdrop::letters(text, rows);
        on.iter().enumerate().filter(|x| *x.1).for_each(|(i, _)| dots.push(((i % w) as i32, (i / w) as i32)));
        Line { w: w as i32, h: rows as i32, dots }
    }
    /// Cut short if it is too wide even at its smallest.
    fn fit(text: &str, rows: usize, room: i32) -> Line {
        let mut l = Line::new(text, rows);
        let mut kept: Vec<char> = text.chars().take(200).collect();
        while l.w > room && kept.len() > 1 {
            // Most of what is too much at once, so that long texts do not take long.
            let n = (kept.len() * room as usize / l.w as usize).clamp(1, kept.len() - 1);
            kept.truncate(n);
            l = Line::new(&format!("{}...", kept.iter().collect::<String>().trim_end()), rows);
        }
        l
    }
    /// The largest of the sizes up to `most` at which it is no wider than `room`. Other scripts have their rows already.
    fn size(&self, most: i32, room: i32) -> i32 {
        let most = if self.h > 7 { 1 } else { most };
        most.min(room / self.w.max(1)).max(1)
    }
    fn draw(&self, g: &mut Grid, x: i32, y: i32, k: i32, mut v: impl FnMut(i32, i32) -> Option<u8>) {
        for &(dx, dy) in &self.dots {
            for i in 0..k * k {
                let (px, py) = (x + dx * k + i % k, y + dy * k + i / k);
                if let Some(v) = v(px, py) {
                    g.set(px, py, v);
                }
            }
        }
    }
}

/// How many dots the cover on a record has in a row.
const SLEEVE: usize = 40;
/// A cover in light and dark, from 0 to 1, with all the contrast there is.
fn greys(p: &Pixels) -> Vec<f32> {
    let (w, h) = (p.w as usize, p.h as usize);
    let side = w.min(h);
    if side == 0 {
        return vec![1.0; SLEEVE * SLEEVE];
    }
    let at = |i: usize| i * side / SLEEVE..((i + 1) * side / SLEEVE).max(i * side / SLEEVE + 1);
    let mut all = vec![];
    for y in 0..SLEEVE {
        for x in 0..SLEEVE {
            let (mut sum, mut n) = (0.0, 0.0);
            for py in at(y) {
                for px in at(x) {
                    let i = ((py + (h - side) / 2) * w + px + (w - side) / 2) * 4;
                    sum += p.bgra[i] as f32 * 0.11 + p.bgra[i + 1] as f32 * 0.59 + p.bgra[i + 2] as f32 * 0.30;
                    n += 1.0;
                }
            }
            all.push(sum / n);
        }
    }
    let (low, high) = all.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
    all.iter().map(|v| if high - low < 8.0 { 0.8 } else { (v - low) / (high - low) }).collect()
}

struct Drip {
    x: usize,
    y: f32,
    speed: f32,
    len: f32,
    hot: bool,
}

/// What a map with a value for each degree says about a place.
fn value(land: &[f32], lon: f32, lat: f32) -> f32 {
    land[((90.0 - lat) as usize).min(179) * 360 + (lon + 180.0).rem_euclid(360.0) as usize % 360]
}
/// Mars, a value for each degree from the north west: how bright it is, or 2 where there is ice.
/// The big things are where they really are, what is small is made up.
fn mars() -> Vec<f32> {
    // Longitude, latitude, half of width and height, and how much brighter.
    const PATCHES: [(f32, f32, f32, f32, f32); 15] = [
        (70.0, 9.0, 9.0, 14.0, -0.46),     // Syrtis Major
        (74.0, -5.0, 14.0, 6.0, -0.34),    // Iapygia
        (100.0, -20.0, 25.0, 8.0, -0.4),   // Mare Tyrrhenum
        (140.0, -22.0, 27.0, 8.0, -0.4),   // Mare Cimmerium
        (-155.0, -32.0, 27.0, 7.0, -0.38), // Mare Sirenum
        (-32.0, -26.0, 24.0, 11.0, -0.36), // Mare Erythraeum
        (-2.0, -4.0, 9.0, 5.0, -0.44),     // Sinus Meridiani
        (24.0, -9.0, 19.0, 4.5, -0.42),    // Sinus Sabaeus
        (-22.0, -8.0, 8.0, 7.0, -0.32),    // Margaritifer Terra
        (-30.0, 47.0, 18.0, 13.0, -0.4),   // Mare Acidalium
        (105.0, 48.0, 23.0, 9.0, -0.24),   // Utopia Planitia
        (-87.0, -27.0, 7.0, 5.0, -0.36),   // Solis Lacus
        (70.0, -42.0, 15.0, 9.0, 0.3),     // Hellas
        (-43.0, -50.0, 8.0, 6.0, 0.24),    // Argyre
        (20.0, 20.0, 30.0, 16.0, 0.1),     // Arabia Terra
    ];
    // Olympus, Ascraeus, Pavonis, Arsia and Elysium Mons.
    const PEAKS: [(f32, f32, f32); 5] = [(-134.0, 18.6, 7.0), (-104.0, 11.0, 4.0), (-113.0, 1.0, 3.8), (-120.0, -9.0, 4.2), (147.0, 25.0, 4.0)];
    const VALLES: [(f32, f32); 6] = [(-96.0, -6.0), (-84.0, -8.0), (-72.0, -11.0), (-60.0, -14.0), (-48.0, -13.0), (-38.0, -6.0)];
    let apart = |a: f32, b: f32| (a - b + 540.0).rem_euclid(360.0) - 180.0;
    let craters: Vec<(f32, f32, f32)> = (0..90).map(|i| (chance(i, 1, 61) * 360.0 - 180.0, chance(i, 2, 61) * 95.0 - 68.0, 1.6 + chance(i, 3, 61).powi(3) * 4.0)).collect();
    let mut all = vec![];
    for i in 0..360 * 180 {
        let (lon, lat) = ((i % 360) as f32 - 179.5, 89.5 - (i / 360) as f32);
        let rough = |n: usize, seed: u32| noise((lon + 180.0) / 360.0 * n as f32, (90.0 - lat) / 360.0 * n as f32, n, seed) - 0.5;
        let wide = lat.to_radians().cos().max(0.05);
        // Nothing there has a straight edge.
        let (bx, by) = (lon + rough(30, 51) * 16.0 + rough(90, 53) * 6.0, lat + rough(30, 52) * 11.0 + rough(90, 54) * 5.0);
        let mut v = 0.76 + rough(24, 55) * 0.14 + rough(80, 56) * 0.14;
        for (x, y, w, h, much) in PATCHES {
            let d = (apart(bx, x) * wide / w).hypot((by - y) / h);
            v += much * ((1.25 - d) / 0.5).clamp(0.0, 1.0);
        }
        for (x, y, size) in &craters {
            let d = (apart(lon, *x) * wide).hypot(lat - y) / size;
            v += if d < 0.7 {
                -0.14
            } else if d < 1.1 {
                0.12
            } else {
                0.0
            };
        }
        for (x, y, size) in PEAKS {
            let d = (apart(lon, x) * wide).hypot(lat - y) / size;
            v = match d {
                d if d < 0.24 => 0.35,
                d if d < 0.95 => 1.0,
                d if d < 1.3 => v - 0.32,
                _ => v,
            };
        }
        for p in VALLES.windows(2) {
            let ((ax, ay), (bx, by)) = (p[0], p[1]);
            let (px, py) = (lon + rough(120, 57) * 3.0, lat + rough(120, 58) * 4.0);
            let k = (((px - ax) * (bx - ax) + (py - ay) * (by - ay)) / ((bx - ax).powi(2) + (by - ay).powi(2))).clamp(0.0, 1.0);
            if (px - ax - (bx - ax) * k).hypot(py - ay - (by - ay) * k) < 1.7 {
                v = 0.16;
            }
        }
        let edge = rough(24, 59) * 9.0 + rough(70, 60) * 5.0;
        all.push(if lat > 77.0 + edge || lat < -80.0 + edge { 2.0 } else { v.clamp(0.1, 1.0) });
    }
    all
}

/// The Moon, a value for each degree from the north west: how bright it is. Its seas and the craters with rays are
/// where they really are, the small craters are made up.
fn moon() -> Vec<f32> {
    // Longitude, latitude, half of width and height, and how much darker.
    const SEAS: [(f32, f32, f32, f32, f32); 19] = [
        (-16.0, 33.0, 19.0, 16.0, 0.44),   // Imbrium
        (18.0, 28.0, 11.0, 10.0, 0.44),    // Serenitatis
        (31.0, 8.0, 14.0, 10.0, 0.48),     // Tranquillitatis
        (59.0, 17.0, 8.5, 6.5, 0.48),      // Crisium
        (51.0, -7.0, 8.5, 11.0, 0.42),     // Fecunditatis
        (35.0, -15.0, 5.5, 5.5, 0.42),     // Nectaris
        (-16.0, -21.0, 11.0, 9.0, 0.38),   // Nubium
        (-39.0, -24.0, 6.5, 6.5, 0.44),    // Humorum
        (-57.0, 18.0, 16.0, 26.0, 0.42),   // Procellarum
        (-25.0, -8.0, 8.0, 6.0, 0.38),     // Cognitum
        (-31.0, 6.0, 9.0, 7.0, 0.36),      // Insularum
        (4.0, 13.0, 5.0, 4.0, 0.36),       // Vaporum
        (0.0, 57.0, 26.0, 3.5, 0.32),      // Frigoris
        (-9.0, 51.5, 2.4, 2.0, 0.5),       // Plato
        (-68.0, -5.0, 3.0, 3.0, 0.5),      // Grimaldi
        (-93.0, -19.0, 5.5, 5.5, 0.4),     // Orientale
        (147.0, 27.0, 6.0, 5.0, 0.42),     // Moscoviense
        (129.0, -20.0, 3.2, 3.2, 0.5),     // Tsiolkovskiy
        (-170.0, -52.0, 32.0, 18.0, 0.16), // The basin at the south pole
    ];
    // Longitude, latitude, size and how far the rays go: Tycho, Copernicus, Kepler, Aristarchus, Proclus, Langrenus, Jackson.
    const RAYS: [(f32, f32, f32, f32); 7] =
        [(-11.0, -43.0, 2.6, 42.0), (-20.0, 10.0, 2.6, 13.0), (-38.0, 8.0, 1.6, 9.0), (-47.0, 24.0, 1.7, 8.0), (47.0, 16.0, 1.4, 8.0), (61.0, -9.0, 2.4, 7.0), (-163.0, 22.0, 2.2, 26.0)];
    let apart = |a: f32, b: f32| (a - b + 540.0).rem_euclid(360.0) - 180.0;
    let craters: Vec<(f32, f32, f32)> = (0..260).map(|i| (chance(i, 1, 71) * 360.0 - 180.0, (chance(i, 2, 71) * 1.92 - 0.96).asin().to_degrees(), 1.7 + chance(i, 3, 71).powi(4) * 4.5)).collect();
    let mut all = vec![];
    for i in 0..360 * 180 {
        let (lon, lat) = ((i % 360) as f32 - 179.5, 89.5 - (i / 360) as f32);
        let rough = |n: usize, seed: u32| noise((lon + 180.0) / 360.0 * n as f32, (90.0 - lat) / 360.0 * n as f32, n, seed) - 0.5;
        let wide = lat.to_radians().cos().max(0.05);
        let (bx, by) = (lon + rough(40, 72) * 9.0 + rough(110, 74) * 4.0, lat + rough(40, 73) * 8.0 + rough(110, 75) * 4.0);
        // Where two seas meet they are not darker than one.
        let sea = SEAS.iter().fold(0.0f32, |most, (x, y, w, h, much)| {
            let d = (apart(bx, *x) * wide / w).hypot((by - y) / h);
            most.max(much * ((1.2 - d) / 0.3).clamp(0.0, 1.0))
        });
        let mut v = 0.72 + rough(30, 76) * 0.12 + rough(100, 77) * 0.16 - sea;
        for (x, y, size) in &craters {
            let d = (apart(lon, *x) * wide).hypot(lat - y) / size;
            // The seas are younger and have few.
            let much = if sea > 0.2 { 0.25 } else { 1.0 };
            v += much
                * if d < 0.65 {
                    -0.2
                } else if d < 1.1 {
                    0.14
                } else {
                    0.0
                };
        }
        for (x, y, size, far) in RAYS {
            // As an angle over the ball, or rays this long would bend.
            let dx = apart(lon, x);
            let (a, b) = (lat.to_radians(), y.to_radians());
            let d = (a.sin() * b.sin() + a.cos() * b.cos() * dx.to_radians().cos()).clamp(-1.0, 1.0).acos().to_degrees();
            if d < size {
                v = if d < size * 0.5 { 0.6 } else { 1.0 };
            } else if d < far {
                let way = (dx.to_radians().sin() * a.cos()).atan2(a.sin() * b.cos() - a.cos() * b.sin() * dx.to_radians().cos());
                let ray = noise((way / std::f32::consts::TAU + 0.5) * 22.0, 0.0, 22, 78 + size.to_bits() % 7);
                v += (1.0 - d / far) * (((ray - 0.45) * 1.7).max(0.0) + if d < size * 2.0 { 0.2 } else { 0.0 });
            }
        }
        all.push(v.clamp(0.12, 1.0));
    }
    all
}

/// One wallpaper on one screen.
pub struct Show {
    scene: Scene,
    pub grid: Grid,
    /// Texts and since when they are there.
    lines: Vec<Line>,
    said: Vec<String>,
    since: f32,
    drops: Vec<Drip>,
    ringing: bool,
    /// Of the record: how far it has turned, how fast it is, where its arm is and whether any of it moves.
    turn: f32,
    speed: f32,
    arm: f32,
    busy: bool,
    /// A building, as `sights` draws it.
    base: Vec<u8>,
    /// What Mars or the Moon looks like.
    land: Vec<f32>,
    /// The cover on its label.
    sleeve: Option<(std::sync::Arc<Pixels>, Vec<f32>)>,
    last: f32,
}

impl Show {
    pub fn new(scene: Scene, w: usize, h: usize) -> Show {
        let mut s = Show {
            scene,
            grid: Grid::new(w, h),
            lines: vec![],
            said: vec![],
            since: 0.0,
            drops: vec![],
            ringing: false,
            turn: 0.0,
            speed: 0.0,
            arm: 0.0,
            busy: false,
            sleeve: None,
            base: vec![],
            land: vec![],
            last: 0.0,
        };
        if scene == Scene::Rain {
            s.drops = (0..w / 2)
                .map(|i| {
                    let r = |n| chance(i, n, 5);
                    Drip { x: (r(0) * w as f32) as usize, y: r(1) * h as f32 * 1.4, speed: 14.0 + r(2) * 40.0, len: 6.0 + r(3) * 26.0, hot: i % 23 == 0 }
                })
                .collect();
        }
        s
    }
    /// How long a picture stays, in milliseconds.
    pub fn pace(&self, t: f32) -> u32 {
        match self.scene {
            Scene::Year => 1000,
            Scene::Record if !self.busy && t - self.since > 1.5 => 400,
            Scene::Alarm if !self.ringing => 200,
            // A new minute comes in with movement, the rest of it is only the seconds.
            Scene::Clock if t - self.since > 1.5 => 250,
            Scene::Greeting | Scene::Contours if t - self.since > 2.0 => 80,
            _ => 48,
        }
    }

    /// Texts that change come in dot by dot.
    fn say(&mut self, t: f32, texts: [String; 2], rows: [usize; 2]) {
        if texts[..] != self.said[..] {
            let room = (self.grid.w as f32 * 0.86) as i32;
            self.lines = texts.iter().zip(rows).map(|(x, rows)| Line::fit(x, rows, room)).collect();
            self.said = texts.into();
            self.since = t;
        }
    }
    fn arrived(&self, t: f32) -> impl Fn(i32, i32) -> bool {
        let part = (t - self.since) / 1.2;
        move |x, y| chance(x as usize, y as usize, 9) < part
    }

    /// The picture at `t` seconds since the beginning.
    pub fn draw(&mut self, f: &Facts, t: f32) {
        match self.scene {
            Scene::Off => {}
            Scene::Greeting => self.greeting(f, t),
            Scene::Clock => self.clock(f, t),
            Scene::Alarm => self.alarm(f, t),
            Scene::Record => self.record(f, t),
            Scene::Year => self.year(f),
            Scene::Waves => self.waves(t),
            Scene::Rain => self.rain(t),
            Scene::Earth => self.earth(f, t),
            Scene::Moon => self.luna(t),
            Scene::Mars => self.mars(t),
            Scene::Forest | Scene::Cyberpunk | Scene::Turtle => places::draw(self.scene, &mut self.grid, &mut self.base, t),
            Scene::Window => self.window(f, t),
            Scene::Sagrada | Scene::Eiffel | Scene::Colosseum | Scene::BigBen | Scene::Liberty | Scene::Giza | Scene::Fuji => self.sight(f, t),
            Scene::Contours => self.contours(t),
        }
        self.last = t;
    }

    fn greeting(&mut self, f: &Facts, t: f32) {
        let min = minutes(f.now);
        let hi = hello(min / 60);
        let full = if f.name.is_empty() { hi.to_string() } else { format!("{hi}, {}", f.name) };
        self.say(t, [full, smooth_core::i18n::capital(&long_date(Date::of(f.now)))], [26, 15]);
        let (w, h) = (self.grid.w as f32, self.grid.h as f32);

        let (a, b) = (&self.lines[0], &self.lines[1]);
        let k = a.size(2, (w * 0.86) as i32);
        let j = b.size(1, (w * 0.86) as i32);
        let (x, y) = ((w as i32 - a.w * k) / 2, (h as i32 - a.h * k) / 2 - 4);
        let (bx, by) = ((w as i32 - b.w * j) / 2, y + a.h * k + 12);
        let y0 = y;

        // The sun goes over the screen from six to nine in the evening, the moon through the night.
        let hour = min as f32 / 60.0;
        let day = (6.0..21.0).contains(&hour);
        let way = if day { (hour - 6.0) / 15.0 } else { (hour - 21.0).rem_euclid(24.0) / 9.0 };
        let radius = h * if day { 0.30 } else { 0.17 } + (t * 0.5).sin() * 0.6;
        let (sx, sy) = (w * (0.14 + 0.72 * way), if day { h * (0.86 - 0.62 * (way * std::f32::consts::PI).sin()) } else { h * (0.27 - 0.06 * (way * std::f32::consts::PI).sin()) });
        self.grid.each(|x, y| {
            let (px, py) = (x as f32, y as f32);
            let d = (px - sx).hypot(py - sy);
            if d < radius {
                let in_it = d / radius;
                if day {
                    // Cut open where the words are.
                    if [(y0, a.h * k), (by, b.h * j)].iter().any(|(top, high)| (top - 3..top + high + 3).contains(&(y as i32))) {
                        return 0;
                    }
                    // Coarser towards the bottom, like a print.
                    let low = ((py - sy) / radius + 1.0) / 2.0;
                    return HOT | level((0.95 - 0.55 * low) * (1.0 - in_it.powi(6))).max(2);
                }
                let dark = (px - sx - radius * 0.45).hypot(py - sy + radius * 0.2) < radius * 0.9;
                return if dark { 1 } else { level(0.62 - 0.2 * chance(x, y, 3)) };
            }
            if !day && chance(x, y, 1) > 0.992 {
                return level(0.35 + 0.35 * (t * (0.4 + chance(x, y, 2)) + chance(y, x, 4) * 6.0).sin());
            }
            // Quiet rings around it.
            let ring = ((d - radius) * 0.16 - t * 0.45).sin();
            level((ring - 0.55).max(0.0) * 0.75 * (1.0 - (d - radius) / (h * 0.9)).max(0.0))
        });

        let there = self.arrived(t);
        // Room around the letters, or the sun would swallow them.
        for (l, x, y, k) in [(a, x, y, k), (b, bx, by, j)] {
            for o in 0..9 {
                l.draw(&mut self.grid, x + (o % 3 - 1) * 2, y + (o / 3 - 1) * 2, k, |_, _| Some(0));
            }
            for o in 0..9 {
                l.draw(&mut self.grid, x + o % 3 - 1, y + o / 3 - 1, k, |_, _| Some(0));
            }
        }
        // Now and then a light runs over the words.
        let glint = (t * 0.11).fract() * w * 3.0 - w * 0.2;
        a.draw(&mut self.grid, x, y, k, |x, y| there(x, y).then_some(if ((x + y / 2) as f32 - glint).abs() < 5.0 && !day { HOT | TOP } else { TOP }));
        b.draw(&mut self.grid, bx, by, j, |x, y| there(x, y).then_some(8));
    }

    fn clock(&mut self, f: &Facts, t: f32) {
        self.say(t, [clock(minutes(f.now), f.h24), long_date(Date::of(f.now)).to_uppercase()], [44, 15]);
        let (w, h) = (self.grid.w as i32, self.grid.h as i32);
        self.grid.cells.fill(0);
        let there = self.arrived(t);
        let (a, b) = (&self.lines[0], &self.lines[1]);
        let k = a.size(6, w * 7 / 10);
        let (x, y) = ((w - a.w * k) / 2, (h - a.h * k) / 2 - 10);
        a.draw(&mut self.grid, x, y, k, |x, y| Some(if there(x, y) { TOP } else { 2 }));
        // A minute is a row of sixty.
        let sec = f.now.rem_euclid(60) as i32;
        let step = (a.w * k / 60).max(2);
        let sx = (w - step * 60) / 2 + step / 2;
        for s in 0..60 {
            let v = match s.cmp(&sec) {
                std::cmp::Ordering::Less => 9,
                std::cmp::Ordering::Equal => HOT | TOP,
                std::cmp::Ordering::Greater => 3,
            };
            for i in 0..4 {
                self.grid.set(sx + s * step + i % 2, y + a.h * k + 9 + i / 2, v);
            }
        }
        let j = b.size(1, w * 8 / 10);
        b.draw(&mut self.grid, (w - b.w * j) / 2, y + a.h * k + 20, j, |x, y| there(x, y).then_some(8));
    }

    /// The one with two bells. It rings, without a sound, when an hour begins, and for a moment when it is new.
    fn alarm(&mut self, f: &Facts, t: f32) {
        if self.lines.is_empty() {
            self.lines = (1..=12).map(|n| Line::new(&n.to_string(), 16)).collect();
            self.since = t;
        }
        self.ringing = f.now.rem_euclid(3600) < 8 || t - self.since < 2.2;
        let (w, h) = (self.grid.w as f32, self.grid.h as f32);
        let r = (h * 0.29).min(w * 0.3);
        let swing = if self.ringing { (t * 38.0).sin() } else { 0.0 };
        let (cx, cy) = (w / 2.0 + (swing * 1.4).round(), h * 0.55);
        // From the middle of the face, which is one wide. A turn begins at the top.
        let to = |turn: f32| (turn * std::f32::consts::TAU).sin_cos();
        let line = |x: f32, y: f32, (ax, ay): (f32, f32), (bx, by): (f32, f32)| {
            let (dx, dy) = (bx - ax, by - ay);
            let k = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            (x - ax - dx * k).hypot(y - ay - dy * k)
        };
        let ringing = self.ringing;
        self.grid.each(|gx, gy| {
            let (x, y) = ((gx as f32 + 0.5 - cx) / r, (gy as f32 + 0.5 - cy) / r);
            // Both halves are the same but for the hammer.
            let (m, d) = (x.abs(), x.hypot(y));
            if d < 1.0 {
                if d > 0.89 {
                    // Metal, lit from the left above.
                    return level(0.62 - 0.38 * (x + y) / d / 1.42);
                }
                return if d > 0.855 { 0 } else { 1 };
            }
            let (sin, cos) = to(0.108);
            let (bx, by) = (m - sin * 1.13, y + cos * 1.13);
            let out = bx * sin - by * cos;
            if out > 0.0 && bx.hypot(by) < 0.43 {
                let side = (bx * cos + by * sin) / 0.43 * x.signum();
                let edge = if out < 0.05 { 0.25 } else { 0.0 };
                return level(0.62 - 0.34 * side + edge);
            }
            let bell = |k: f32| (sin * k, -cos * k);
            if line(m, y, bell(0.95), bell(1.13)) < 0.05 || line(m, y, bell(1.5), bell(1.6)) < 0.055 {
                return 9;
            }
            // The hammer swings between the bells.
            let head = (swing * 0.13, -1.3);
            if line(x, y, (head.0 - 0.1, head.1), (head.0 + 0.1, head.1)) < 0.06 {
                return HOT | TOP;
            }
            if line(x, y, (0.0, -0.98), head) < 0.026 {
                return 10;
            }
            if y < -1.2 && ((m / 0.36).hypot((y + 1.2) / 0.42) - 1.0).abs() < 0.085 {
                return 10;
            }
            let foot = |k: f32| (0.56 * k, 0.83 * k);
            if line(m, y, foot(0.98), foot(1.2)) < 0.06 || (m - foot(1.24).0).hypot(y - foot(1.24).1) < 0.095 {
                return 11;
            }
            // What it stands on, and what can be heard.
            if (y - 1.14).abs() < 0.018 && m < 1.5 && m > 0.2 && gx % 2 == 0 {
                return level(0.4 * (1.0 - m / 1.5));
            }
            let far = bx.hypot(by);
            if ringing && out > 0.1 && far > 0.6 && far < 1.15 && ((far - 0.6) * 5.5 - t * 3.0).rem_euclid(1.0) < 0.3 {
                return HOT | level(1.15 - far);
            }
            0
        });
        let at = |turn: f32, k: f32| ((cx + to(turn).0 * k * r).floor() as i32, (cy - to(turn).1 * k * r).floor() as i32);
        for i in 0..60 {
            let (x, y) = at(i as f32 / 60.0, 0.81);
            let big = i % 5 == 0;
            self.grid.set(x, y, if big { 13 } else { 5 });
        }
        for (i, l) in self.lines.iter().enumerate() {
            let (x, y) = at((i + 1) as f32 / 12.0, 0.64);
            l.draw(&mut self.grid, x - l.w / 2, y - l.h / 2, 1, |_, _| Some(8));
        }
        let (min, sec) = (f.now.rem_euclid(43_200) as f32 / 60.0, f.now.rem_euclid(60) as f32);
        let end = |turn: f32, k: f32| (to(turn).0 * k, -to(turn).1 * k);
        let (hour, minute, second) = (min / 720.0, min.floor() / 60.0, sec / 60.0);
        for y in (cy - r) as i32..=(cy + r) as i32 {
            for x in (cx - r) as i32..=(cx + r) as i32 {
                let (px, py) = ((x as f32 + 0.5 - cx) / r, (y as f32 + 0.5 - cy) / r);
                let (a, b) = (line(px, py, (0.0, 0.0), end(hour, 0.4)), line(px, py, (0.0, 0.0), end(minute, 0.62)));
                if line(px, py, end(second, -0.17), end(second, 0.74)) < 0.5 / r + 0.004 || px.hypot(py) < 0.06 {
                    self.grid.set(x, y, HOT | TOP);
                } else if a < 0.046 || b < 0.03 {
                    self.grid.set(x, y, TOP);
                } else if a < 0.046 + 1.3 / r || b < 0.03 + 1.3 / r {
                    self.grid.set(x, y, 0);
                }
            }
        }
    }

    /// A record player from above. It turns while there is music, and its arm is as far as the song is.
    fn record(&mut self, f: &Facts, t: f32) {
        let song = f.track.as_ref();
        self.say(t, song.map_or_else(Default::default, |s| [s.title.clone(), s.artist.clone()]), [20, 15]);
        let playing = song.is_some_and(|s| s.playing);
        let cover = song.and_then(|s| s.cover.as_ref());
        if cover.map(|c| std::sync::Arc::as_ptr(c) as usize) != self.sleeve.as_ref().map(|s| std::sync::Arc::as_ptr(&s.0) as usize) {
            self.sleeve = cover.map(|c| (c.clone(), greys(c)));
        }

        // Degrees of the arm: beside the record, at its edge, at its label.
        const REST: f32 = 107.4;
        const EDGE: f32 = 118.7;
        const LABEL: f32 = 138.5;
        let goal = match song {
            None => REST,
            Some(s) if s.duration > 0.0 => EDGE + (LABEL - EDGE) * (s.now() / s.duration).clamp(0.0, 1.0) as f32,
            Some(_) => EDGE + 2.0,
        };
        let speed = if playing { 1.0 } else { 0.0 };
        let passed = t - self.last;
        if self.arm == 0.0 || !(0.0..1.0).contains(&passed) {
            // Nobody saw what happened in between.
            (self.arm, self.speed) = (goal, speed);
        } else {
            // The motor takes a moment, and the arm is not thrown.
            self.speed += (speed - self.speed) * (passed * 2.2).min(1.0);
            self.arm += (goal - self.arm) * (passed * 3.0).min(1.0);
            self.turn = (self.turn + self.speed * passed * 0.42).fract();
        }
        self.busy = playing || self.speed > 0.01 || (goal - self.arm).abs() > 0.05;

        let (w, h) = (self.grid.w as f32, self.grid.h as f32);
        let s = h.min(w * 9.0 / 16.0);
        let top = (h - s) / 2.0;
        let r = s * 0.29;
        // Everything is measured from the middle of the record, which is one wide.
        let (cx, cy) = ((w / 2.0 - 0.37 * r).round(), (top + s * 0.415).round());
        let line = |x: f32, y: f32, (ax, ay): (f32, f32), (bx, by): (f32, f32)| {
            let (dx, dy) = (bx - ax, by - ay);
            let k = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            (x - ax - dx * k).hypot(y - ay - dy * k)
        };
        let pivot = (1.5f32, -0.78f32);
        let along = |from: (f32, f32), deg: f32, far: f32| (from.0 + deg.to_radians().cos() * far, from.1 + deg.to_radians().sin() * far);
        let (elbow, tip) = (along(pivot, self.arm, 1.36), along(pivot, self.arm, 1.55));
        let tail = along(pivot, self.arm, -0.2);
        let (sin, cos) = (self.turn * std::f32::consts::TAU).sin_cos();
        let one = 1.0 / r;
        let sleeve = self.sleeve.as_ref().map(|s| &s.1);
        self.grid.each(|gx, gy| {
            let (x, y) = ((gx as f32 + 0.5 - cx) / r, (gy as f32 + 0.5 - cy) / r);
            // The box, with round corners.
            let (qx, qy) = (((x - 0.37).abs() - 1.55 + 0.14).max(0.0), (y.abs() - 1.17 + 0.14).max(0.0));
            let edge = qx.hypot(qy) - 0.14;
            if edge > 0.0 {
                return 0;
            }
            // The arm lies above all else, with a little room around it.
            let arm = line(x, y, pivot, elbow) - 0.026;
            let head = line(x, y, elbow, tip) - 0.055;
            let base = (x - pivot.0).hypot(y - pivot.1);
            let weight = line(x, y, along(pivot, self.arm, -0.12), tail) - 0.075;
            if head < 0.0 {
                return HOT | TOP;
            }
            if arm < 0.0 || weight < 0.0 || base < 0.09 {
                return TOP;
            }
            if arm.min(head).min(weight) < 1.4 * one {
                return 0;
            }
            if base < 0.24 {
                return if base > 0.24 - 1.3 * one { 9 } else { 3 };
            }
            let d = x.hypot(y);
            if d < 1.0 {
                if d < 0.035 {
                    return 0;
                }
                // Where this place of the record was before it turned.
                let (u, v) = (x * cos + y * sin, y * cos - x * sin);
                if d < 0.34 {
                    let light = match sleeve {
                        Some(p) => {
                            let at = |q: f32| (((q / 0.34 + 1.0) / 2.0 * SLEEVE as f32) as usize).min(SLEEVE - 1);
                            0.3 + 0.7 * p[at(v) * SLEEVE + at(u)]
                        }
                        // Without a cover it has a ring and a mark, or nobody would see it turn.
                        None if (d - 0.24).abs() < 0.03 && u < 0.12 => 0.4,
                        None => 0.85,
                    };
                    return HOT | level(light);
                }
                if d < 0.40 || d > 1.0 - 1.3 * one {
                    return if d > 0.5 { 8 } else { 1 };
                }
                // Two wedges of light stay where they are, small flaws go around.
                let shine = ((x * 0.8 + y * 0.6) / d).powi(2);
                let glow = (shine - 0.55).max(0.0) * 1.1;
                let flaw = noise((v.atan2(u) / std::f32::consts::TAU + 0.5) * 14.0, d * 9.0, 14, 41);
                let groove = if (d * r) as i32 % 3 == 0 { 0.55 } else { 1.0 };
                let gap = [0.55, 0.71, 0.86].iter().any(|g| (d - g).abs() < 0.6 * one);
                return if gap { 1 } else { level((0.15 + glow + (flaw - 0.5).max(0.0) * 0.55) * groove) };
            }
            if d < 1.0 + 1.5 * one {
                return 0;
            }
            // The switch, with its light, and how fast it goes.
            let switch = (x + 1.0).hypot(y - 0.98);
            if switch < 0.075 {
                return if playing { HOT | TOP } else { 7 };
            }
            if (x - 1.72).abs() < 0.075 && (y - 0.65).abs() < 0.045 {
                return 13;
            }
            if (x - 1.72).abs() < 0.7 * one && (0.32..0.98).contains(&y) {
                return 6;
            }
            if edge > -1.2 * one {
                8
            } else {
                2
            }
        });

        let there = self.arrived(t);
        let room = (w * 0.86) as i32;
        for (l, most, mid, v) in [(&self.lines[0], 2, 0.83, TOP), (&self.lines[1], 1, 0.925, 8)] {
            let k = l.size(most, room);
            l.draw(&mut self.grid, (w as i32 - l.w * k) / 2, (top + s * mid) as i32 - l.h * k / 2, k, |x, y| there(x, y).then_some(v));
        }
    }

    fn year(&mut self, f: &Facts) {
        let today = Date::of(f.now);
        let first = Date::new(today.y, 1, 1);
        let (gone, all) = (today.days() - first.days(), Date::new(today.y + 1, 1, 1).days() - first.days());
        self.say(0.0, [today.y.to_string(), percent((gone + 1) * 100 / all)], [16, 16]);
        let (w, h) = (self.grid.w as i32, self.grid.h as i32);
        self.grid.cells.fill(0);
        // A row for each month, a square for each day.
        let step = (w * 7 / 10 / 31).min(h * 6 / 10 / 12).max(3);
        let (x, y) = ((w - step * 31 + 1) / 2, (h - step * 12) / 2 + 10);
        for m in 1..=12u8 {
            for d in 1..=Date::new(today.y, m, 1).month_len() {
                let day = Date::new(today.y, m, d).days();
                let v = match day.cmp(&today.days()) {
                    std::cmp::Ordering::Less => 11,
                    std::cmp::Ordering::Equal => HOT | TOP,
                    std::cmp::Ordering::Greater => 3,
                };
                let side = (step - 2).max(1);
                for i in 0..side * side {
                    self.grid.set(x + (d as i32 - 1) * step + i % side, y + (m as i32 - 1) * step + i / side, v);
                }
            }
        }
        let (a, b) = (&self.lines[0], &self.lines[1]);
        a.draw(&mut self.grid, x, y - 22, 2, |_, _| Some(TOP));
        b.draw(&mut self.grid, x + step * 31 - 2 - b.w * 2, y - 22, 2, |_, _| Some(HOT | TOP));
    }

    fn waves(&mut self, t: f32) {
        self.grid.each(|x, y| {
            let (x, y) = (x as f32, y as f32);
            let bend = (x * 0.034 + t * 0.15).sin() * 1.9;
            let v = ((x * 0.052 + t * 0.36).sin() + (y * 0.098 - t * 0.28 + bend).sin() * 1.3 + ((x + y * 1.7) * 0.043 + t * 0.19).sin()) / 3.3;
            let v = (v + 1.0) / 2.0;
            if v > 0.88 {
                return HOT | level((v - 0.88) * 4.0 + 0.6);
            }
            level(v.powf(2.4) * 0.95)
        });
    }

    fn rain(&mut self, t: f32) {
        let (h, passed) = (self.grid.h as f32, (t - self.last).clamp(0.0, 0.2));
        self.grid.cells.fill(0);
        for (i, d) in self.drops.iter_mut().enumerate() {
            d.y += d.speed * passed;
            if d.y - d.len > h {
                d.y = 0.0;
                d.x = (chance(i, (t * 8.0) as usize, 6) * self.grid.w as f32) as usize;
            }
            let head = d.y as i32;
            for n in 0..d.len as i32 {
                let v = level((1.0 - n as f32 / d.len).powf(1.6) * (0.35 + d.speed / 85.0));
                let y = head - n;
                // Drops that cross do not put each other out.
                if y >= 0 && y < h as i32 && self.grid.cells[y as usize * self.grid.w + d.x] & TOP < v {
                    self.grid.set(d.x as i32, y, if d.hot { HOT | v } else { v });
                }
            }
        }
    }

    /// A ball in space, lit from the left above, with its north leaning over. `lon` and `lat` face us, in degrees.
    /// What is there is asked with longitude, latitude and light.
    fn ball(&mut self, t: f32, r: f32, lon: f32, lat: f32, mut what: impl FnMut(f32, f32, f32) -> u8) {
        let (cx, cy) = (self.grid.w as f32 / 2.0, self.grid.h as f32 / 2.0);
        let (sin, cos) = 0.38f32.sin_cos();
        let (up, on) = lat.to_radians().sin_cos();
        self.grid.each(|x, y| {
            let (u, v) = ((x as f32 + 0.5 - cx) / r, (y as f32 + 0.5 - cy) / r);
            let q = u * u + v * v;
            if q >= 1.0 {
                if chance(x, y, 1) > 0.994 {
                    return level(0.3 + 0.3 * (t * (0.4 + chance(x, y, 2)) + chance(y, x, 4) * 6.0).sin());
                }
                return 0;
            }
            let z = (1.0 - q).sqrt();
            let (a, b) = (u * cos + v * sin, u * sin - v * cos);
            let (north, front) = (b * on + z * up, z * on - b * up);
            let light = (-0.52 * u - 0.38 * v + 0.77 * z).max(0.0);
            what(a.atan2(front).to_degrees() + lon, north.clamp(-1.0, 1.0).asin().to_degrees(), light)
        });
    }

    /// The Earth. The country of whoever looks has the accent, and stays in front longer than the others.
    fn earth(&mut self, f: &Facts, t: f32) {
        let r = self.grid.h.min(self.grid.w) as f32 * 0.4;
        let home = f.home.unwrap_or(0);
        let (lon, lat) = EARTH.middle(home).unwrap_or((10.0, 25.0));
        let way = t * std::f32::consts::TAU / 75.0;
        let turn = if home == 0 { way } else { way - 0.85 * way.sin() };
        let glow = 0.9 + 0.1 * (t * 1.6).sin();
        self.ball(t, r, lon - turn.to_degrees(), (lat * 0.6).clamp(-32.0, 32.0), |lon, lat, light| {
            let c = EARTH.at(lon, lat);
            if c == 0 {
                return level(0.04 + light * 0.14);
            }
            if c == home {
                return HOT | level((0.8 + light * 0.3) * glow);
            }
            let high = noise((lon + 180.0) / 360.0 * 60.0, lat / 6.0, 60, 22);
            level(if EARTH.icy(c) { 0.25 + light * 0.95 } else { 0.24 + light * (0.42 + 0.3 * high) })
        });
    }

    /// The Moon. The side that is known from here stays in front longer than the other.
    fn luna(&mut self, t: f32) {
        if self.land.is_empty() {
            self.land = moon();
        }
        let land = std::mem::take(&mut self.land);
        let r = self.grid.h.min(self.grid.w) as f32 * 0.4;
        let way = t * std::f32::consts::TAU / 90.0;
        self.ball(t, r, 8.0 - (way - 0.7 * way.sin()).to_degrees(), 0.0, |lon, lat, light| level(0.07 + light * value(&land, lon, lat) * 1.16));
        self.land = land;
    }

    fn mars(&mut self, t: f32) {
        if self.land.is_empty() {
            self.land = mars();
        }
        let land = std::mem::take(&mut self.land);
        let r = self.grid.h.min(self.grid.w) as f32 * 0.4;
        self.ball(t, r, -72.0 - t * 5.0, 5.0, |lon, lat, light| {
            let v = value(&land, lon, lat);
            if v > 1.5 {
                level(0.25 + light)
            } else {
                HOT | level(0.13 + light * v)
            }
        });
        self.land = land;
    }

    /// A famous building at night. Its lights live, and each has something of its own.
    fn sight(&mut self, f: &Facts, t: f32) {
        let (w, h) = (self.grid.w, self.grid.h);
        if self.base.is_empty() {
            self.base = sights::draw(self.scene, w, h);
        }
        let k = h.min(w * 9 / 16) as f32 / 160.0;
        let floor = (h as f32 - 160.0 * k) / 2.0 + 160.0 * k * sights::ground(self.scene);
        let (base, scene) = (&self.base, self.scene);
        // As in Paris, it sparkles for the first minutes of every hour, and a little in between.
        let sparks = if f.now.rem_euclid(3600) < 300 { 0.90 } else { 0.988 };
        let tick = (t * 5.0) as u32;
        // The two beams at its top go around.
        let (beam, top) = ((t * 0.35).cos(), floor - 122.5 * k);
        self.grid.each(|x, y| {
            let v = base[y * w + x];
            if v & sights::FLAT != 0 {
                return HOT | v & TOP;
            }
            if v & sights::LAMP != 0 {
                return HOT | level(0.86 + 0.14 * (t * 1.5).sin());
            }
            if v & sights::GLOW != 0 {
                let near = noise(x as f32 * 0.09, y as f32 * 0.09 + t * 0.35, 4096, 88);
                return HOT | level((v & TOP) as f32 / TOP as f32 * (0.55 + 0.75 * near));
            }
            if scene == Scene::Eiffel && v >= 6 && chance(x, y, tick) > sparks {
                return HOT | TOP;
            }
            if v > 0 {
                return v;
            }
            let star = if chance(x, y, 1) > 0.994 { 0.3 + 0.3 * (t * (0.4 + chance(x, y, 2)) + chance(y, x, 4) * 6.0).sin() } else { 0.0 };
            if scene == Scene::Eiffel {
                let (dx, dy) = ((x as f32 + 0.5 - w as f32 / 2.0) / k, (y as f32 + 0.5 - top) / k);
                let far = dx.abs() / (150.0 * beam.abs()).max(1.0);
                let wide = 1.2 + dx.abs() * 0.075;
                // One comes towards us while the other goes away.
                let bright = if (dx > 0.0) == (beam > 0.0) { 0.55 } else { 0.32 };
                let lit = (1.0 - far).max(0.0) * (1.0 - (dy + dx.abs() * 0.05).abs() / wide).max(0.0) * bright;
                return level(star.max(lit));
            }
            level(star)
        });
        let mid = w as f32 / 2.0;
        let mut dot = |x: f32, y: f32, v: u8| self.grid.set((mid + x * k).floor() as i32, (floor - y * k).floor() as i32, v);
        match scene {
            Scene::BigBen => {
                // It tells the real time.
                let (cy, r) = (sights::DIAL.0 * sights::SMALL, sights::DIAL.1 * sights::SMALL);
                let min = f.now.rem_euclid(43_200) as f32 / 60.0;
                for i in 0..12 {
                    let (s, c) = (i as f32 / 12.0 * std::f32::consts::TAU).sin_cos();
                    dot(s * (r - 2.6), cy + c * (r - 2.6), 3);
                }
                for (turn, long, wide) in [(min / 720.0, r * 0.50, 1.0), (min.floor() / 60.0, r * 0.80, 0.5)] {
                    let (s, c) = (turn * std::f32::consts::TAU).sin_cos();
                    for i in 0..=40 {
                        let far = long * i as f32 / 40.0;
                        for side in [-wide, 0.0, wide] {
                            dot(s * far + c * side * 0.6, cy + c * far - s * side * 0.6, 0);
                        }
                    }
                }
                // A bus goes over the bridge, and behind the tower.
                let at = 160.0 - (t * 9.0).rem_euclid(420.0);
                for i in 0..19 * 11 {
                    let (bx, by) = (at + (i % 19) as f32, 14.6 + (i / 19) as f32);
                    if bx < 14.0 || bx > 158.0 {
                        continue;
                    }
                    let (a, b) = (i % 19, i / 19);
                    let v = match b {
                        0 if a == 3 || a == 4 || a == 14 || a == 15 => 12,
                        0 => continue,
                        3 | 4 | 7 | 8 if a % 3 != 0 => 14,
                        _ => HOT | 13,
                    };
                    dot(bx, by, v);
                }
                // The great bell at the full hour, for those who can see it.
                if f.now.rem_euclid(3600) < 12 {
                    for i in 0..720 {
                        let (s, c) = (i as f32 / 720.0 * std::f32::consts::TAU).sin_cos();
                        for n in 0..3 {
                            let far = 20.0 + ((t * 14.0) + n as f32 * 18.0).rem_euclid(54.0);
                            if s.abs() > 0.5 {
                                dot(s * far, cy + 14.0 + c * far, HOT | level(0.95 - far / 80.0));
                            }
                        }
                    }
                }
            }
            Scene::Giza => {
                // A caravan, as slow as they are.
                const CAMEL: [&str; 10] =
                    [".........##..", ".........####", "....#....##..", "...###..##...", ".#########...", "#.########...", "#.########...", "..##...##....", "..#.#..#.#...", "..#.#..#.#..."];
                for n in 0..5 {
                    let at = (t * 2.6 + 60.0 - n as f32 * 21.0).rem_euclid(330.0) - 165.0;
                    let step = (t * 2.2 + n as f32 * 1.3).sin();
                    let foot = sights::dune(at + 6.0);
                    for (row, text) in CAMEL.iter().enumerate() {
                        for (i, _) in text.bytes().enumerate().filter(|c| c.1 == b'#') {
                            // The legs of a pair meet at every step.
                            let sway = if row < 8 || step < 0.0 {
                                0.0
                            } else if i == 2 || i == 7 {
                                1.0
                            } else {
                                -1.0
                            };
                            dot(at + i as f32 + sway, foot + 10.0 - row as f32, 14);
                        }
                    }
                    // Whoever rides has a lantern.
                    for (a, b, v) in [(4.0, 9.0, 11), (5.0, 9.0, 11), (4.0, 10.0, 11), (5.0, 10.0, 11), (4.5, 11.0, 15), (7.0, 9.0, HOT | TOP), (7.0, 8.0, HOT | TOP)] {
                        dot(at + a, foot + b, v);
                    }
                }
            }
            _ => {}
        }
        // Water in front, and how much of what is above fits into it.
        let water = match scene {
            Scene::Sagrada => 3.4,
            Scene::BigBen => 5.0,
            Scene::Liberty => 4.0,
            Scene::Fuji => 2.3,
            _ => 0.0,
        };
        if water > 0.0 {
            let from = floor.ceil().max(0.0) as usize;
            for y in from..h {
                let deep = y as f32 + 0.5 - floor;
                let up = floor - deep * water;
                for x in 0..w {
                    let sway = ((deep / k * 1.1 - t * 1.6).sin() + (deep / k * 0.43 + t * 0.9 + x as f32 * 0.03).sin()) * (0.4 + deep * 0.13).min(3.2);
                    let at = (x as f32 + sway).clamp(0.0, w as f32 - 1.0) as usize;
                    let v = if up < 0.0 { 0 } else { self.grid.cells[up as usize * w + at] };
                    let fade = 0.85 - 0.5 * deep / (h as f32 - floor);
                    let line = if (deep / k) < 1.0 { 5 } else { 0 };
                    self.grid.cells[y * w + x] = (v & HOT | ((v & TOP) as f32 * fade).round() as u8).max(line);
                }
            }
        }
        if scene == Scene::Fuji {
            // Cherry petals.
            for i in 0..34 {
                let r = |n| chance(i, n, 157);
                let y = (r(1) * 200.0 - t * (3.0 + r(2) * 4.0)).rem_euclid(170.0) - 48.0;
                let x = (r(3) * 300.0 + t * (4.0 + r(4) * 4.0) + (t * (0.6 + r(5)) + y * 0.08).sin() * 5.0).rem_euclid(300.0) - 150.0;
                let turn = (t * (1.0 + r(6)) + r(7) * 6.0).sin();
                for (a, b) in [(0.0, 0.0), (1.0, turn.signum())].into_iter().take(if turn.abs() > 0.35 { 2 } else { 1 }) {
                    let (gx, gy) = ((mid + (x + a) * k).floor() as i32, (floor - (y + b) * k).floor() as i32);
                    self.grid.set(gx, gy, if i % 3 == 0 { 15 } else { HOT | 14 });
                }
            }
        }
    }

    /// The hills outside a window, with the weather and the light there are.
    fn window(&mut self, f: &Facts, t: f32) {
        let Some(o) = &f.out else { return };
        self.say(t, [o.temp.clone(), o.town.clone()], [20, 15]);
        // The moment everywhere, from the one here.
        outside::draw(&mut self.grid, o, f.now - (util::local_now() - util::now()), t);
        let (w, h) = (self.grid.w as f32, self.grid.h as f32);
        let k = h.min(w * 9.0 / 16.0) / 160.0;
        let there = self.arrived(t);
        let (a, b) = (&self.lines[0], &self.lines[1]);
        let size = if a.h > 7 || k < 0.8 { 1 } else { 2 };
        let right = (w / 2.0 + 118.0 * k) as i32;
        let y = ((h - 160.0 * k) / 2.0 + 18.5 * k) as i32;
        // It is written on the glass, so whatever is behind makes room.
        for (l, x, y, k, v) in [(a, right - a.w * size, y, size, TOP), (b, right - b.w, y + a.h * size + 5, 1, 10)] {
            for o in 0..9 {
                l.draw(&mut self.grid, x + o % 3 - 1, y + o / 3 - 1, k, |_, _| Some(0));
            }
            l.draw(&mut self.grid, x, y, k, |x, y| there(x, y).then_some(v));
        }
    }

    fn contours(&mut self, t: f32) {
        let (w, h) = (self.grid.w, self.grid.h);
        let band = |x: usize, y: usize| {
            let (x, y) = (x as f32 * 0.021, y as f32 * 0.021);
            let (a, b) = (t * 0.035, t * 0.022);
            // Two sheets that slide over each other change the land without it going anywhere.
            let v = noise(x + a, y, 4096, 31) * 0.5 + noise(x - a + 40.0, y + b, 4096, 32) * 0.5;
            let v = v * 0.86 + noise(x * 2.3 + 9.0, y * 2.3 - b, 4096, 33) * 0.14;
            (v * 17.0) as i32
        };
        let bands: Vec<i32> = (0..(w + 1) * (h + 1)).map(|i| band(i % (w + 1), i / (w + 1))).collect();
        self.grid.each(|x, y| {
            let i = y * (w + 1) + x;
            let (v, side, below) = (bands[i], bands[i + 1], bands[i + w + 1]);
            if v == side && v == below {
                return if v > 10 { 2 } else { 0 };
            }
            match v.max(side).max(below) {
                11 => HOT | 13,
                n if n % 4 == 3 => 12,
                _ => 6,
            }
        });
    }
}

/// The ready-made dots, one for each strength, with and without the accent.
pub struct Stamps {
    pitch: usize,
    ground: u32,
    all: Vec<u32>,
}
impl Stamps {
    pub fn new(pitch: usize, c: Colors) -> Stamps {
        let mut all = vec![];
        for i in 0..32u8 {
            let v = (i & TOP) as f32 / TOP as f32;
            let to = if i & HOT != 0 { c.accent } else { c.dot };
            let col = c.ground.mix(to, 0.09 + 0.91 * v.powf(1.15));
            let r = pitch as f32 * (0.13 + 0.30 * v.powf(0.8));
            let mid = pitch as f32 / 2.0;
            for p in 0..pitch * pitch {
                let (x, y) = ((p % pitch) as f32 + 0.5 - mid, (p / pitch) as f32 + 0.5 - mid);
                all.push(number(c.ground.mix(col, (r + 0.5 - x.hypot(y)).clamp(0.0, 1.0))));
            }
        }
        Stamps { pitch, ground: number(c.ground), all }
    }
    /// Stamp the dots that differ from `was`, and say where: left, top, width, height.
    pub fn press(&self, g: &Grid, was: &mut Vec<u8>, to: &mut [u32], w: usize) -> Vec<(usize, usize, usize, usize)> {
        let p = self.pitch;
        let (ox, oy) = ((w - g.w * p) / 2, (to.len() / w - g.h * p) / 2);
        let mut parts: Vec<(usize, usize, usize, usize)> = vec![];
        if was.len() != g.cells.len() {
            to.fill(self.ground);
            *was = vec![255; g.cells.len()];
            parts.push((0, 0, w, to.len() / w));
        }
        let whole = !parts.is_empty();
        for y in 0..g.h {
            let row = y * g.w..(y + 1) * g.w;
            let mut span = None::<(usize, usize)>;
            for (x, (new, old)) in g.cells[row.clone()].iter().zip(&mut was[row]).enumerate() {
                if new == old {
                    continue;
                }
                *old = *new;
                span = Some(span.map_or((x, x), |s| (s.0, x)));
                let from = &self.all[*new as usize * p * p..][..p * p];
                for (k, line) in from.chunks(p).enumerate() {
                    let at = (oy + y * p + k) * w + ox + x * p;
                    to[at..at + p].copy_from_slice(line);
                }
            }
            if let (Some((a, b)), false) = (span, whole) {
                let one = (ox + a * p, oy + y * p, (b + 1 - a) * p, p);
                match parts.last_mut() {
                    // Rows next to each other go together.
                    Some(l) if l.1 + l.3 == one.1 => {
                        let right = (l.0 + l.2).max(one.0 + one.2);
                        l.0 = l.0.min(one.0);
                        (l.2, l.3) = (right - l.0, l.3 + p);
                    }
                    _ => parts.push(one),
                }
            }
        }
        parts
    }
}
fn number(c: Color) -> u32 {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    255 << 24 | b(c.r) << 16 | b(c.g) << 8 | b(c.b)
}

/// How far apart the dots of a screen are, and how many there are.
fn measure(w: usize, h: usize) -> (usize, usize, usize) {
    let p = (h.min(w * 9 / 16) as f32 / ROWS as f32).round().max(2.0) as usize;
    (p, w / p, h / p)
}

/// Something that plays, for the small picture in the settings.
pub fn sample() -> Track {
    Track {
        app: String::new(),
        title: "Matriz".into(),
        artist: String::new(),
        cover: None,
        playing: true,
        position: 40.0,
        duration: 100.0,
        at: Instant::now(),
        can_next: false,
        can_prev: false,
        can_seek: false,
        sources: 1,
    }
}

/// One moment of a wallpaper, for the settings and for `--render`.
pub fn picture(scene: Scene, colors: Colors, facts: &Facts, w: u32, h: u32, after: f32) -> Pixels {
    let (p, gw, gh) = measure(w as usize, h as usize);
    let mut show = Show::new(scene, gw, gh);
    let steps = if scene == Scene::Rain { 60 } else { 1 };
    for i in 0..=steps {
        show.draw(facts, after * i as f32 / steps as f32);
    }
    let mut px = vec![0u32; (w * h) as usize];
    Stamps::new(p, colors.on(scene)).press(&show.grid, &mut vec![], &mut px, w as usize);
    Pixels { w, h, bgra: px.iter().flat_map(|p| p.to_le_bytes()).collect() }
}

/// What the desktop should look like.
#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    pub colors: Colors,
    pub name: String,
    pub h24: bool,
    pub language: &'static str,
    pub home: Option<u8>,
    pub out: Option<Outside>,
    /// What is playing, if a wallpaper shows it.
    pub track: Option<Track>,
    /// Only those with a wallpaper of ours.
    pub screens: Vec<(Monitor, Scene)>,
    /// No movement, only what is true now.
    pub still: bool,
    /// Nobody can see it.
    pub hidden: bool,
}

/// The thread that draws it, for as long as there is something to draw.
#[derive(Default)]
pub struct Desk {
    to: Option<Sender<Order>>,
    was: Option<Order>,
}
impl Desk {
    pub fn show(&mut self, o: Order) {
        if o.screens.is_empty() {
            // The thread ends when nobody can write to it any more.
            *self = Desk::default();
            return;
        }
        if self.was.as_ref() == Some(&o) {
            return;
        }
        if self.to.as_ref().is_none_or(|t| t.send(o.clone()).is_err()) {
            let (to, from) = std::sync::mpsc::channel();
            let _ = to.send(o.clone());
            util::thread("backdrop", move || run(from));
            self.to = Some(to);
        }
        self.was = Some(o);
    }
}

struct Screen {
    of: (Monitor, Scene),
    canvas: Canvas,
    show: Show,
    stamps: Stamps,
    was: Vec<u8>,
    due: Instant,
    seen: bool,
}

fn run(from: Receiver<Order>) {
    let Ok(mut order) = from.recv() else { return };
    let begin = Instant::now();
    let mut screens: Vec<Screen> = vec![];
    let (mut fresh, mut look) = (true, begin);
    loop {
        loop {
            match from.try_recv() {
                Ok(o) => {
                    if (o.colors, &o.name, o.h24, o.language, o.home) != (order.colors, &order.name, order.h24, order.language, order.home) {
                        screens.clear();
                    }
                    if o.track != order.track {
                        // At once, not when the next picture would be due.
                        screens.iter_mut().filter(|s| s.of.1 == Scene::Record).for_each(|s| s.due = begin);
                    }
                    fresh |= screens.is_empty() || o.screens != order.screens;
                    order = o;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        let now = Instant::now();
        if now >= look {
            look = now + LOOK;
            if screens.len() != order.screens.len() || screens.iter().any(|s| !s.canvas.alive()) {
                fresh = true;
            }
            for s in &mut screens {
                s.seen = !order.hidden && s.canvas.seen();
            }
        }
        if std::mem::take(&mut fresh) {
            // A screen whose wallpaper stays the same goes on without a blink.
            let mut old: Vec<Screen> = std::mem::take(&mut screens).into_iter().filter(|s| s.canvas.alive() && order.screens.contains(&s.of)).collect();
            for of in &order.screens {
                if let Some(i) = old.iter().position(|s| s.of == *of) {
                    screens.push(old.swap_remove(i));
                    continue;
                }
                let Some(canvas) = Canvas::new(&of.0) else { continue };
                let (pitch, w, h) = measure(canvas.w, canvas.h);
                screens.push(Screen { of: of.clone(), canvas, show: Show::new(of.1, w, h), stamps: Stamps::new(pitch, order.colors.on(of.1)), was: vec![], due: now, seen: !order.hidden });
            }
            if screens.len() < order.screens.len() {
                // Explorer is not there yet.
                look = now + Duration::from_secs(3);
            }
        }
        let facts = Facts { name: order.name.clone(), h24: order.h24, now: util::local_now(), track: order.track.clone(), home: order.home, out: order.out.clone() };
        for s in screens.iter_mut().filter(|s| s.seen && s.due <= now) {
            // Whoever wants no movement gets a picture in which everything has arrived.
            let t = if order.still { 4.0 } else { (now - begin).as_secs_f32() };
            if order.still && (s.was.is_empty() || s.of.1 != Scene::Rain) {
                s.show.draw(&facts, 0.0);
            }
            s.show.draw(&facts, t);
            let w = s.canvas.w;
            let parts = s.stamps.press(&s.show.grid, &mut s.was, s.canvas.pixels(), w);
            if !parts.is_empty() {
                s.canvas.show(&parts);
            }
            s.due = now + Duration::from_millis(if order.still { 20_000 } else { s.show.pace(t) as u64 });
        }
        let next = screens.iter().filter(|s| s.seen).map(|s| s.due).fold(look, Instant::min);
        backdrop::rest(next.saturating_duration_since(Instant::now()).as_millis() as u32 + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: [Scene; 22] = [
        Scene::Greeting,
        Scene::Clock,
        Scene::Alarm,
        Scene::Record,
        Scene::Year,
        Scene::Waves,
        Scene::Rain,
        Scene::Earth,
        Scene::Moon,
        Scene::Mars,
        Scene::Sagrada,
        Scene::Eiffel,
        Scene::Colosseum,
        Scene::BigBen,
        Scene::Liberty,
        Scene::Giza,
        Scene::Fuji,
        Scene::Forest,
        Scene::Cyberpunk,
        Scene::Turtle,
        Scene::Window,
        Scene::Contours,
    ];

    fn facts() -> Facts {
        Facts {
            name: "Ada".into(),
            h24: true,
            now: Date::new(2026, 5, 14).at(16 * 60 + 29) + 20,
            track: None,
            home: EARTH.coded("ES"),
            out: Some(Outside { sky: smooth_core::feeds::Sky::Partly, wind: 9.0, temp: "17°".into(), town: "Palma".into(), lat: 39.6, lon: 2.6 }),
        }
    }

    #[test]
    fn every_wallpaper_fits_every_screen() {
        for scene in ALL {
            for (w, h) in [(2560, 1440), (1366, 768), (1080, 1920), (3440, 1440), (300, 169)] {
                let (_, gw, gh) = measure(w, h);
                let mut s = Show::new(scene, gw, gh);
                for i in 0..12 {
                    s.draw(&facts(), i as f32 * 0.7);
                }
                assert!(s.grid.cells.iter().all(|c| *c < 32), "{scene:?}");
                assert!(s.grid.cells.iter().any(|c| c & TOP > 8), "{scene:?} is empty at {w}x{h}");
            }
        }
    }
    #[test]
    fn the_greeting_goes_with_the_hour() {
        let at = |h: i64| {
            let mut s = Show::new(Scene::Greeting, 284, 160);
            s.draw(&Facts { now: Date::new(2026, 5, 14).at(h * 60), ..facts() }, 0.0);
            s.said[0].clone()
        };
        assert_eq!([7, 13, 20, 2].map(at), [7, 13, 20, 2].map(|h| format!("{}, Ada", hello(h))));
        assert_ne!(hello(7), hello(13));
    }
    fn song(playing: bool, position: f64) -> Track {
        Track {
            app: String::new(),
            title: "Song".into(),
            artist: "Somebody".into(),
            cover: None,
            playing,
            position,
            duration: 100.0,
            at: Instant::now(),
            can_next: false,
            can_prev: false,
            can_seek: false,
            sources: 1,
        }
    }
    #[test]
    fn the_record_turns_only_with_music() {
        let mut s = Show::new(Scene::Record, 284, 160);
        let to = |s: &mut Show, track: Option<Track>, from: usize| {
            let f = Facts { track, ..facts() };
            (from..from + 100).for_each(|i| s.draw(&f, i as f32 * 0.05));
            (s.turn, s.arm, s.busy)
        };
        let (_, rest, busy) = to(&mut s, None, 0);
        assert!(!busy);
        let (a, early, busy) = to(&mut s, Some(song(true, 10.0)), 100);
        assert!(busy && a > 0.0 && early > rest);
        let (_, late, _) = to(&mut s, Some(song(true, 90.0)), 200);
        assert!(late > early);
        let (b, ..) = to(&mut s, Some(song(false, 90.0)), 300);
        let (c, still, busy) = to(&mut s, Some(song(false, 90.0)), 400);
        assert!(!busy && (b - c).abs() < 0.01 && still > early);
    }
    #[test]
    fn the_country_stands_out_on_the_earth() {
        let hot = |home| {
            let mut s = Show::new(Scene::Earth, 284, 160);
            s.draw(&Facts { home, ..facts() }, 0.0);
            s.grid.cells.iter().filter(|c| **c & HOT != 0).count()
        };
        assert_eq!(hot(None), 0);
        for c in ["ES", "PL", "US", "AU", "BR", "NO"] {
            assert!(hot(EARTH.coded(c)) > 20, "{c}: {}", hot(EARTH.coded(c)));
        }
    }
    #[test]
    fn long_titles_are_cut_short() {
        for t in ["A very long title ".repeat(20), "とても長い曲名".repeat(20)] {
            let l = Line::fit(&t, 20, 240);
            assert!(l.w <= 240 && l.w > 120, "{}", l.w);
        }
        assert_eq!(Line::fit("Song", 20, 240).w, Line::new("Song", 20).w);
    }
    #[test]
    fn covers_of_any_shape_fit_on_the_label() {
        for (w, h) in [(400, 400), (400, 225), (7, 30), (1, 1), (0, 0)] {
            let p = Pixels { w, h, bgra: (0..w * h * 4).map(|i| i as u8).collect() };
            let g = greys(&p);
            assert!(g.len() == SLEEVE * SLEEVE && g.iter().all(|v| (0.0..=1.0).contains(v)));
        }
    }
    #[test]
    fn only_what_changed_is_stamped() {
        let stamps = Stamps::new(4, Colors { ground: Color::BLACK, dot: Color::WHITE, accent: Color::WHITE });
        let (mut g, mut was, mut px) = (Grid::new(10, 6), vec![], vec![0u32; 42 * 26]);
        assert_eq!(stamps.press(&g, &mut was, &mut px, 42), [(0, 0, 42, 26)]);
        assert!(stamps.press(&g, &mut was, &mut px, 42).is_empty());
        g.set(3, 2, TOP);
        g.set(5, 3, TOP);
        assert_eq!(stamps.press(&g, &mut was, &mut px, 42), [(1 + 3 * 4, 1 + 2 * 4, 12, 8)]);
        assert_eq!(px[(1 + 2 * 4 + 1) * 42 + 1 + 3 * 4 + 1], 0xffffffff);
    }
    #[test]
    fn scripts_without_dots_are_written_too() {
        for t in ["おはようございます", "Добрый день", "좋은 아침입니다"] {
            let l = Line::new(t, 16);
            assert!(l.h == 16 && l.dots.len() > 40, "{t}");
        }
        assert_eq!(Line::new("Bon dia, Ada", 16).h, 7);
    }
}
