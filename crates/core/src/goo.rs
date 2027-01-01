//! The liquid around windows that stick together: a rim around each, and what stretches from one to
//! the next. Computed for each pixel from how far it is from the edge, on the processor; only the
//! pixels near an edge are looked at.
use crate::color::Color;
use crate::{rect, Rect};

/// A window with liquid around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drop {
    pub at: Rect,
    pub rim: f32,
}

/// What reaches from one window to another over the gap between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Neck {
    /// The gap itself, as long as the two face each other.
    pub at: Rect,
    /// The windows are side by side.
    pub across: bool,
    /// How far it has come: at 0 there is nothing, at a half the two touch, at 1 the gap is filled.
    pub grown: f32,
    /// How thick the liquid is that it grows out of.
    pub rim: f32,
    /// How much of the signal colour it has.
    pub heat: f32,
}

/// The mark on a gap that can be dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grip {
    pub at: Rect,
    pub color: Color,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub fill: Color,
    /// The thin line on the outside.
    pub line: Color,
    pub hot: Color,
    /// Of the corners of the windows.
    pub radius: f32,
    pub scale: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub drops: Vec<Drop>,
    pub necks: Vec<Neck>,
    pub grips: Vec<Grip>,
    /// It goes on under the windows, for when they are not quite where they will be.
    pub solid: bool,
}

const BLOCK: usize = 16;

/// How far a point is from the edge of a rounded box; negative inside.
fn boxed(x: f32, y: f32, r: Rect, q: f32) -> f32 {
    let (dx, dy) = ((x - r.cx()).abs() - r.w / 2.0 + q, (y - r.cy()).abs() - r.h / 2.0 + q);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - q
}
/// The smaller of two, with a soft bend where they meet.
fn melt(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k / 4.0
}
fn over(under: [f32; 4], c: Color, a: f32) -> [f32; 4] {
    let a = a * c.a;
    [c.b * a + under[0] * (1.0 - a), c.g * a + under[1] * (1.0 - a), c.r * a + under[2] * (1.0 - a), a + under[3] * (1.0 - a)]
}

impl Neck {
    /// From both sides a hill grows towards the other; where they meet, the liquid opens to both ends.
    fn edge(&self, x: f32, y: f32, radius: f32) -> f32 {
        let (gap, long) = if self.across { (self.at.w, self.at.h) } else { (self.at.h, self.at.w) };
        let (u, v) = if self.across { (x - self.at.cx(), y - self.at.cy()) } else { (y - self.at.cy(), x - self.at.cx()) };
        let (u, v) = (u.abs(), v.abs());
        let g = self.grown.clamp(0.0, 1.0);
        // Where the windows end it has to be back at the edge, unless it is there to stay.
        let out = v - long / 2.0 + radius - (radius + self.rim) * ((g - 0.85) / 0.15).max(0.0);
        if out > 40.0 {
            return out;
        }
        let wide = long * (0.10 + 0.55 * g * g);
        let high = (gap / 2.0 - self.rim).max(1.0) * (g * 2.0).powf(1.5);
        let taper = (1.0 - g) * radius * 7.0 + 0.01;
        let hill = |v: f32| {
            let t = ((long / 2.0 - radius * (1.0 - g) - v) / taper).clamp(0.0, 1.0);
            high * (-(v / wide).powi(2)).exp() * t * t * (3.0 - 2.0 * t)
        };
        let here = hill(v);
        let slope = if g < 1.0 { hill(v + 1.0) - here } else { 0.0 };
        let up = (gap / 2.0 - u - self.rim - here) / (1.0 + slope * slope).sqrt();
        // Under the windows it goes on, so that there is no line where it begins.
        up.max(u - gap / 2.0 - 6.0).max(out)
    }
}

impl Scene {
    /// Everything that has to be painted lies in here.
    pub fn bounds(&self) -> Option<Rect> {
        let mut all = self.drops.iter().map(|d| d.at.inset(-d.rim - 3.0, -d.rim - 3.0)).chain(self.necks.iter().map(|n| n.at));
        let first = all.next()?;
        let r = all.fold(first, |a, b| {
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            rect(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
        });
        let (x, y) = (r.x.floor(), r.y.floor());
        Some(rect(x, y, r.right().ceil() - x, r.bottom().ceil() - y))
    }
    pub fn moved(mut self, x: f32, y: f32) -> Scene {
        let all = self.drops.iter_mut().map(|d| &mut d.at).chain(self.necks.iter_mut().map(|n| &mut n.at)).chain(self.grips.iter_mut().map(|g| &mut g.at));
        for r in all {
            (r.x, r.y) = (r.x + x, r.y + y);
        }
        self
    }
    fn edge(&self, x: f32, y: f32, l: &Look) -> f32 {
        let mut f = f32::MAX;
        for d in &self.drops {
            let e = boxed(x, y, d.at, l.radius) - d.rim;
            f = if f == f32::MAX { e } else { melt(f, e, 10.0 * l.scale) };
        }
        for n in &self.necks {
            f = f.min(n.edge(x, y, l.radius));
        }
        f
    }
    /// How far inside a window; nobody sees what is there.
    fn covered(&self, x: f32, y: f32, l: &Look) -> f32 {
        self.drops.iter().map(|d| -boxed(x, y, d.at, l.radius)).fold(f32::MIN, f32::max)
    }
    fn heat(&self, x: f32, y: f32, scale: f32) -> f32 {
        let one = |n: &Neck| {
            let (dx, dy) = ((x - n.at.cx()).abs() - n.at.w / 2.0, (y - n.at.cy()).abs() - n.at.h / 2.0);
            let far = dx.max(0.0).hypot(dy.max(0.0)) / (70.0 * scale);
            n.heat * (1.0 - far).clamp(0.0, 1.0).powi(2)
        };
        self.necks.iter().filter(|n| n.heat > 0.0).map(one).fold(0.0, f32::max)
    }
    /// Paint the part `area` of the desktop into premultiplied BGRA, `stride` pixels to a row.
    pub fn paint(&self, area: Rect, stride: usize, l: &Look, out: &mut [u32]) {
        let (w, h) = (area.w as usize, area.h as usize);
        for y in 0..h {
            out[y * stride..][..w].fill(0);
        }
        let inside = pack(over([0.0; 4], l.fill, 1.0));
        let half = BLOCK as f32 / 2.0;
        // Nothing within a block is further from its middle than this. The bends are a little steeper than a distance.
        let reach = half * 1.415 * 1.3 + 2.0;
        for by in (0..h).step_by(BLOCK) {
            for bx in (0..w).step_by(BLOCK) {
                let (cx, cy) = (area.x + bx as f32 + half, area.y + by as f32 + half);
                let hidden = self.covered(cx, cy, l) > reach;
                if hidden && self.solid {
                    for y in by..(by + BLOCK).min(h) {
                        out[y * stride + bx..][..BLOCK.min(w - bx)].fill(inside);
                    }
                }
                if hidden || self.edge(cx, cy, l) > reach {
                    continue;
                }
                for y in by..(by + BLOCK).min(h) {
                    for x in bx..(bx + BLOCK).min(w) {
                        out[y * stride + x] = self.pixel(area.x + x as f32 + 0.5, area.y + y as f32 + 0.5, l);
                    }
                }
            }
        }
        for g in &self.grips {
            let r = g.at.w.min(g.at.h) / 2.0;
            let (x0, y0) = ((g.at.x - area.x - 1.0).max(0.0) as usize, (g.at.y - area.y - 1.0).max(0.0) as usize);
            for y in y0..((g.at.bottom() - area.y + 2.0).max(0.0) as usize).min(h) {
                for x in x0..((g.at.right() - area.x + 2.0).max(0.0) as usize).min(w) {
                    let a = (0.5 - boxed(area.x + x as f32 + 0.5, area.y + y as f32 + 0.5, g.at, r)).clamp(0.0, 1.0);
                    if a > 0.0 {
                        let p = &mut out[y * stride + x];
                        *p = pack(over(p.to_le_bytes().map(|b| b as f32 / 255.0), g.color, a));
                    }
                }
            }
        }
    }
    fn pixel(&self, x: f32, y: f32, l: &Look) -> u32 {
        let f = self.edge(x, y, l);
        let shown = (0.5 - f).clamp(0.0, 1.0) * if self.solid { 1.0 } else { (2.0 - self.covered(x, y, l)).clamp(0.0, 1.0) };
        if shown <= 0.0 {
            return 0;
        }
        let heat = self.heat(x, y, l.scale);
        let c = over([0.0; 4], l.fill.mix(l.hot, heat), 1.0);
        let c = over(c, l.line, (f + l.scale.max(1.0) + 0.5).clamp(0.0, 1.0) * (1.0 - heat));
        pack(c.map(|v| v * shown))
    }
}
fn pack(c: [f32; 4]) -> u32 {
    u32::from_le_bytes(c.map(|v| (v * 255.0 + 0.5) as u8))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::rgb;
    const LOOK: Look = Look { fill: rgb(0x202427), line: Color::WHITE.alpha(0.2), hot: rgb(0xff3d14), radius: 8.0, scale: 1.0 };

    fn scene(gap: f32, grown: f32) -> Scene {
        Scene {
            drops: vec![Drop { at: rect(20.0, 20.0, 200.0, 160.0), rim: 5.0 }, Drop { at: rect(220.0 + gap, 20.0, 200.0, 160.0), rim: 5.0 }],
            necks: vec![Neck { at: rect(220.0, 20.0, gap, 160.0), across: true, grown, rim: 5.0, heat: 0.0 }],
            ..Default::default()
        }
    }
    fn alpha(s: &Scene, x: f32, y: f32) -> u32 {
        let a = s.bounds().unwrap();
        let mut px = vec![0; (a.w * a.h) as usize];
        s.paint(a, a.w as usize, &LOOK, &mut px);
        px[(y - a.y) as usize * a.w as usize + (x - a.x) as usize] >> 24
    }

    #[test]
    fn it_goes_around_the_windows_and_not_over_them() {
        let s = scene(60.0, 0.0);
        assert_eq!(alpha(&s, 17.0, 100.0), 255, "the rim");
        assert_eq!(alpha(&s, 100.0, 100.0), 0, "the window");
        assert_eq!(alpha(&s, 250.0, 100.0), 0, "the gap");
    }
    #[test]
    fn it_reaches_over_as_they_come_closer() {
        assert_eq!(alpha(&scene(40.0, 0.3), 240.0, 100.0), 0);
        assert_eq!(alpha(&scene(40.0, 0.75), 240.0, 100.0), 255);
        assert_eq!(alpha(&scene(40.0, 0.75), 240.0, 24.0), 0, "in the middle first");
        assert_eq!(alpha(&scene(8.0, 1.0), 224.0, 24.0), 255);
    }
    #[test]
    fn leaving_blocks_out_changes_nothing() {
        for (gap, grown) in [(50.0, 0.2), (40.0, 0.5), (30.0, 0.8), (8.0, 1.0)] {
            let s = Scene { solid: gap == 30.0, ..scene(gap, grown) };
            let a = s.bounds().unwrap();
            let (w, h) = (a.w as usize, a.h as usize);
            let mut px = vec![0; w * h];
            s.paint(a, w, &LOOK, &mut px);
            for (i, p) in px.iter().enumerate() {
                assert_eq!(*p, s.pixel(a.x + (i % w) as f32 + 0.5, a.y + (i / w) as f32 + 0.5, &LOOK), "{} {} at {gap}", i % w, i / w);
            }
        }
    }
}
