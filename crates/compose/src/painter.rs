//! A small vocabulary for drawing interface: rounded boxes, text, icons, rings, charts.
//! All coordinates are device-independent pixels.
use crate::dots;
use crate::gfx::Gfx;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows_numerics::{Matrix3x2, Vector2};

const ICONS: &str = "Segoe Fluent Icons";
const ICONS_FALLBACK: &str = "Segoe MDL2 Assets";
/// The small print: signs of equal width, as on an instrument. The first that is there is taken.
const MONO: [&str; 2] = ["Cascadia Mono", "Consolas"];
/// They run wider than the typeface the views were laid out for.
const MONO_SIZE: f32 = 0.92;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub weight: u16,
    pub align: Align,
    pub color: Color,
    /// Break into lines instead of ending with an ellipsis.
    pub wrap: bool,
}

type Key = (u32, u16, Align, bool, bool);

/// Fonts; the same for every device.
pub struct Shared {
    dwrite: IDWriteFactory,
    formats: RefCell<HashMap<Key, IDWriteTextFormat>>,
    family: RefCell<HSTRING>,
    /// How much smaller the chosen typeface is set.
    shrink: std::cell::Cell<f32>,
    /// The language of the texts. It decides which typeface stands in for signs that the chosen one does not have.
    locale: RefCell<HSTRING>,
    /// Figures of equal width, so clocks and percentages do not wobble.
    tabular: IDWriteTypography,
    widths: RefCell<Widths>,
    /// What can be chosen as a typeface, once somebody asked.
    families: RefCell<Option<Rc<[String]>>>,
    /// Texts that did not fit where they were drawn, once somebody asked for them.
    cut: RefCell<Option<std::collections::BTreeSet<String>>>,
}

/// The size of a line of text, by its text, size and weight.
type Widths = HashMap<(String, u32, u16), (f32, f32)>;

impl Shared {
    pub(crate) fn new() -> Result<Self> {
        unsafe {
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let tabular = dwrite.CreateTypography()?;
            tabular.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 })?;
            let new = Self {
                dwrite,
                tabular,
                widths: Default::default(),
                cut: Default::default(),
                families: Default::default(),
                formats: Default::default(),
                family: Default::default(),
                shrink: std::cell::Cell::new(1.0),
                locale: Default::default(),
            };
            new.set_family("");
            Ok(new)
        }
    }
    /// Empty name: the one that goes with the dots.
    pub fn set_family(&self, name: &str) {
        let own = !name.is_empty() && self.has_family(name);
        let name = if own { name } else { MONO.into_iter().find(|n| self.has_family(n)).unwrap_or("Segoe UI") };
        self.shrink.set(if MONO.contains(&name) { MONO_SIZE } else { 1.0 });
        *self.family.borrow_mut() = name.into();
        self.formats.borrow_mut().clear();
        self.widths.borrow_mut().clear();
    }
    /// Texts that were drawn since the last call and had to be cut. Nothing is collected before the first one.
    pub fn cut(&self) -> Vec<String> {
        self.cut.replace(Some(Default::default())).into_iter().flatten().collect()
    }
    /// A tag such as `ja-JP`.
    pub fn set_locale(&self, tag: &str) {
        if *self.locale.borrow() != tag {
            *self.locale.borrow_mut() = tag.into();
            self.formats.borrow_mut().clear();
            self.widths.borrow_mut().clear();
        }
    }
    pub fn has_family(&self, name: &str) -> bool {
        unsafe {
            let mut c = None;
            let (mut i, mut ok) = (0, BOOL(0));
            self.dwrite.GetSystemFontCollection(&mut c, false).is_ok() && c.is_some_and(|c: IDWriteFontCollection| c.FindFamilyName(&HSTRING::from(name), &mut i, &mut ok).is_ok()) && ok.as_bool()
        }
    }
    /// The installed typefaces that can write, by name.
    pub fn families(&self) -> Rc<[String]> {
        self.families.borrow_mut().get_or_insert_with(|| self.installed().unwrap_or_default().into()).clone()
    }
    /// Look again the next time: one may have been installed since.
    pub fn forget_families(&self) {
        *self.families.borrow_mut() = None;
    }
    fn installed(&self) -> Result<Vec<String>> {
        unsafe {
            let mut c = None;
            self.dwrite.GetSystemFontCollection(&mut c, true)?;
            let Some(c): Option<IDWriteFontCollection> = c else { return Ok(vec![]) };
            let name = |i: u32| -> Result<Option<String>> {
                let f = c.GetFontFamily(i)?;
                let font = f.GetFirstMatchingFont(DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL)?;
                // Nobody can read an interface made of pictures.
                if font.IsSymbolFont().as_bool() || !font.HasCharacter('a' as u32)?.as_bool() {
                    return Ok(None);
                }
                let names = f.GetFamilyNames()?;
                let (mut at, mut there) = (0, BOOL(0));
                names.FindLocaleName(w!("en-us"), &mut at, &mut there)?;
                let at = if there.as_bool() { at } else { 0 };
                let mut text = vec![0u16; names.GetStringLength(at)? as usize + 1];
                names.GetString(at, &mut text)?;
                text.pop();
                Ok(Some(String::from_utf16_lossy(&text)))
            };
            // Names with an at sign are the same typefaces turned on their side.
            let mut all: Vec<String> = (0..c.GetFontFamilyCount()).filter_map(|i| name(i).ok().flatten()).filter(|n| !n.starts_with('@')).collect();
            all.sort_by_key(|n| n.to_lowercase());
            all.dedup();
            Ok(all)
        }
    }
    fn format(&self, size: f32, weight: u16, align: Align, wrap: bool, icon: bool) -> Result<IDWriteTextFormat> {
        let key = ((size * 100.0) as u32, weight, align, wrap, icon);
        if let Some(f) = self.formats.borrow().get(&key) {
            return Ok(f.clone());
        }
        unsafe {
            let name = if icon { HSTRING::from(if self.has_family(ICONS) { ICONS } else { ICONS_FALLBACK }) } else { self.family.borrow().clone() };
            let size = if icon { size } else { size * self.shrink.get() };
            let f = self.dwrite.CreateTextFormat(&name, None, DWRITE_FONT_WEIGHT(weight as i32), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, &*self.locale.borrow())?;
            f.SetTextAlignment(match align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            f.SetParagraphAlignment(if wrap { DWRITE_PARAGRAPH_ALIGNMENT_NEAR } else { DWRITE_PARAGRAPH_ALIGNMENT_CENTER })?;
            f.SetWordWrapping(if wrap { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP })?;
            if !icon {
                let dots = self.dwrite.CreateEllipsisTrimmingSign(&f)?;
                f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &dots)?;
            }
            self.formats.borrow_mut().insert(key, f.clone());
            Ok(f)
        }
    }
    fn layout(&self, text: &str, size: f32, weight: u16, wrap: Option<f32>) -> Result<IDWriteTextLayout> {
        unsafe {
            let f = self.format(size, weight, Align::Left, wrap.is_some(), false)?;
            let l = self.dwrite.CreateTextLayout(&text.encode_utf16().collect::<Vec<_>>(), &f, wrap.unwrap_or(1e5), 1e5)?;
            l.SetTypography(&self.tabular, DWRITE_TEXT_RANGE { startPosition: 0, length: u32::MAX })?;
            Ok(l)
        }
    }
    /// Width and height of one line, or of a wrapped paragraph.
    pub fn measure(&self, text: &str, size: f32, weight: u16, wrap: Option<f32>) -> (f32, f32) {
        if wrap.is_none() && dots::is(text, size) {
            return dots::measure(text, size);
        }
        let key = (text.to_string(), (size * 100.0) as u32, weight);
        if let Some(m) = self.widths.borrow().get(&key).filter(|_| wrap.is_none()) {
            return *m;
        }
        let mut m = DWRITE_TEXT_METRICS::default();
        let Ok(()) = self.layout(text, size, weight, wrap).and_then(|l| unsafe { l.GetMetrics(&mut m) }) else { return (0.0, 0.0) };
        let out = (m.widthIncludingTrailingWhitespace, m.height);
        if wrap.is_none() {
            let mut w = self.widths.borrow_mut();
            if w.len() > 2000 {
                w.clear();
            }
            w.insert(key, out);
        }
        out
    }
    /// Which character is at `x`.
    pub fn char_at(&self, text: &str, size: f32, weight: u16, x: f32) -> usize {
        unsafe {
            let (mut trail, mut inside, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
            let Ok(l) = self.layout(text, size, weight, None) else { return 0 };
            if l.HitTestPoint(x, 1.0, &mut trail, &mut inside, &mut m).is_err() {
                return 0;
            }
            let u16s = m.textPosition as usize + if trail.as_bool() { m.length as usize } else { 0 };
            let mut n = 0;
            text.chars()
                .take_while(|c| {
                    n += c.len_utf16();
                    n <= u16s
                })
                .count()
        }
    }
}

/// An image in main memory; uploaded once per device.
pub struct Bitmap {
    pub w: u32,
    pub h: u32,
    /// Premultiplied BGRA.
    pub bgra: Vec<u8>,
    gpu: RefCell<Option<(u64, ID2D1Bitmap1)>>,
    grey: std::cell::OnceCell<Rc<Bitmap>>,
}

impl Bitmap {
    pub fn new(w: u32, h: u32, bgra: Vec<u8>) -> Rc<Bitmap> {
        assert_eq!(bgra.len(), (w * h * 4) as usize);
        Rc::new(Bitmap { w, h, bgra, gpu: RefCell::new(None), grey: Default::default() })
    }
    /// The same picture without its colours; made once.
    pub fn grey(&self) -> Rc<Bitmap> {
        let make = || {
            let mut px = self.bgra.clone();
            for p in px.as_chunks_mut::<4>().0 {
                let l = (p[0] as u32 * 29 + p[1] as u32 * 150 + p[2] as u32 * 77) >> 8;
                // A little brighter, or dark logos would sink into the black.
                let l = (l * 9 / 10 + p[3] as u32 / 7).min(p[3] as u32) as u8;
                p[..3].fill(l);
            }
            Bitmap::new(self.w, self.h, px)
        };
        self.grey.get_or_init(make).clone()
    }
}

/// The four panes of Windows. The icon font has no such sign, so `Painter::icon` draws it.
pub const WINDOWS: char = '\u{F0000}';
pub struct Painter<'a> {
    dc: &'a ID2D1DeviceContext,
    gfx: &'a Gfx,
    base: Matrix3x2,
    pub scale: f32,
    pub size: (f32, f32),
    /// What can be seen of the area; anything outside is not worth drawing.
    seen: Rect,
    clips: Vec<Rect>,
}

fn c(v: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: v.r, g: v.g, b: v.b, a: v.a }
}
fn r(v: Rect) -> D2D_RECT_F {
    D2D_RECT_F { left: v.x, top: v.y, right: v.right(), bottom: v.bottom() }
}
fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

impl<'a> Painter<'a> {
    pub(crate) fn new(dc: &'a ID2D1DeviceContext, gfx: &'a Gfx, base: Matrix3x2, scale: f32, size: (f32, f32)) -> Self {
        unsafe {
            dc.SetTransform(&base);
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        }
        Self { dc, gfx, base, scale, size, seen: rect(0.0, 0.0, size.0, size.1), clips: vec![] }
    }
    pub fn shared(&self) -> &'a Shared {
        &self.gfx.shared
    }
    pub fn area(&self) -> Rect {
        rect(0.0, 0.0, self.size.0, self.size.1)
    }
    /// Whether any of `a` shows.
    pub fn sees(&self, a: Rect) -> bool {
        a.x < self.seen.right() && a.right() > self.seen.x && a.y < self.seen.bottom() && a.bottom() > self.seen.y
    }
    fn brush(&self, col: Color) -> Option<ID2D1SolidColorBrush> {
        unsafe { self.dc.CreateSolidColorBrush(&c(col), None).ok() }
    }
    fn gradient(&self, stops: &[(f32, Color)], a: (f32, f32), b: (f32, f32)) -> Option<ID2D1LinearGradientBrush> {
        unsafe {
            let s: Vec<_> = stops.iter().map(|s| D2D1_GRADIENT_STOP { position: s.0, color: c(s.1) }).collect();
            let col = self.dc.cast::<ID2D1RenderTarget>().ok()?.CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
            self.dc.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: v2(a.0, a.1), endPoint: v2(b.0, b.1) }, None, &col).ok()
        }
    }
    pub fn fill(&self, a: Rect, radius: f32, col: Color) {
        if col.a <= 0.0 || a.w <= 0.0 || a.h <= 0.0 || !self.sees(a) {
            return;
        }
        let q = radius.min(a.w / 2.0).min(a.h / 2.0);
        if let Some(b) = self.brush(col) {
            unsafe { self.dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r(a), radiusX: q, radiusY: q }, &b) }
        }
    }
    pub fn fill_gradient(&self, a: Rect, radius: f32, stops: &[(f32, Color)], horizontal: bool) {
        let q = radius.min(a.w / 2.0).min(a.h / 2.0);
        let end = if horizontal { (a.right(), a.y) } else { (a.x, a.bottom()) };
        if let Some(b) = self.gradient(stops, (a.x, a.y), end) {
            unsafe { self.dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r(a), radiusX: q, radiusY: q }, &b) }
        }
    }
    pub fn stroke(&self, a: Rect, radius: f32, width: f32, col: Color) {
        let a = a.inset(width / 2.0, width / 2.0);
        let q = (radius - width / 2.0).max(0.0).min(a.w / 2.0).min(a.h / 2.0);
        if let Some(b) = self.brush(col) {
            unsafe { self.dc.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r(a), radiusX: q, radiusY: q }, &b, width, None) }
        }
    }
    pub fn circle(&self, x: f32, y: f32, radius: f32, col: Color) {
        if let Some(b) = self.brush(col) {
            unsafe { self.dc.FillEllipse(&D2D1_ELLIPSE { point: v2(x, y), radiusX: radius, radiusY: radius }, &b) }
        }
    }
    /// A circle of dots, lit clockwise from twelve o'clock up to `value`.
    #[allow(clippy::too_many_arguments)]
    pub fn ring(&self, x: f32, y: f32, radius: f32, width: f32, value: f32, col: Color, track: Color) {
        let v = value.clamp(0.0, 1.0);
        let n = (std::f32::consts::TAU * radius / (width * 1.5)).round().max(6.0) as usize;
        let lit = if v > 0.0 { ((n as f32 * v).round() as usize).max(1) } else { 0 };
        let (Some(on), Some(off)) = (self.brush(col), self.brush(track)) else { return };
        for i in 0..n {
            let (s, c) = (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
            self.dot(x + radius * s, y - radius * c, width * 0.46, if i < lit { &on } else { &off });
        }
    }
    /// An arrow that goes round nearly once, clockwise or the other way round, with its tip at the top.
    pub fn turn(&self, x: f32, y: f32, radius: f32, width: f32, clockwise: bool, col: Color) {
        let Some(b) = self.brush(col) else { return };
        let d = if clockwise { 1.0 } else { -1.0 };
        let at = |dx: f32, dy: f32| v2(x + d * dx, y + dy);
        let draw = || -> windows::core::Result<()> {
            unsafe {
                let factory = self.dc.GetFactory()?;
                let line = factory.CreatePathGeometry()?;
                let sink = line.Open()?;
                let (s, c) = 0.8f32.sin_cos();
                sink.BeginFigure(at(radius * s, -radius * c), D2D1_FIGURE_BEGIN_HOLLOW);
                sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: at(0.0, -radius),
                    size: windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_F { width: radius, height: radius },
                    rotationAngle: 0.0,
                    sweepDirection: if clockwise { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE },
                    arcSize: D2D1_ARC_SIZE_LARGE,
                });
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                sink.Close()?;
                self.dc.DrawGeometry(&line, &b, width, None);
                let tip = factory.CreatePathGeometry()?;
                let sink = tip.Open()?;
                let k = radius * 0.36;
                sink.BeginFigure(at(k * 1.4, -radius), D2D1_FIGURE_BEGIN_FILLED);
                sink.AddLine(at(-k * 0.2, -radius - k));
                sink.AddLine(at(-k * 0.2, -radius + k));
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                sink.Close()?;
                self.dc.FillGeometry(&tip, &b, None);
            }
            Ok(())
        };
        let _ = draw();
    }
    fn dot(&self, x: f32, y: f32, radius: f32, b: &ID2D1SolidColorBrush) {
        unsafe { self.dc.FillEllipse(&D2D1_ELLIPSE { point: v2(x, y), radiusX: radius, radiusY: radius }, b) }
    }
    /// The nearest place where a dot of an even width looks sharp.
    fn snap(&self, x: f32, y: f32) -> (f32, f32) {
        let k = self.scale;
        (((self.base.M31 + x * k).round() - self.base.M31) / k, ((self.base.M32 + y * k).round() - self.base.M32) / k)
    }
    /// An arrow of dots around a point, pointing up or down.
    pub fn arrow(&self, x: f32, y: f32, step: f32, up: bool, col: Color) {
        let Some(b) = self.brush(col) else { return };
        for (row, line) in ["  #  ", "  #  ", "# # #", " ### ", "  #  "].iter().enumerate() {
            for (at, _) in line.char_indices().filter(|p| p.1 == '#') {
                let dy = (row as f32 - 2.0) * step;
                let (x, y) = self.snap(x + (at as f32 - 2.0) * step, y + if up { -dy } else { dy });
                self.dot(x, y, step * 0.4, &b);
            }
        }
    }
    /// How far something is, as a band of dots.
    pub fn meter(&self, a: Rect, value: f32, col: Color, track: Color) {
        if !self.sees(a) {
            return;
        }
        let rows = (a.h / 3.5).round().max(1.0) as usize;
        let step = a.h / rows as f32;
        let (n, w) = dots::row(a.w, step.max(3.6));
        let v = value.clamp(0.0, 1.0);
        let lit = if v > 0.0 { ((n as f32 * v).round() as usize).max(1) } else { 0 };
        let (Some(on), Some(off)) = (self.brush(col), self.brush(track)) else { return };
        for i in 0..n {
            for k in 0..rows {
                self.dot(a.x + (i as f32 + 0.5) * w, a.y + (k as f32 + 0.5) * step, (step * 0.38).min(1.9), if i < lit { &on } else { &off });
            }
        }
    }
    /// The latest of `values` (0..=1) as columns of dots, the newest on the right and in `hot`.
    pub fn columns(&self, a: Rect, pitch: f32, values: &[f32], col: Color, hot: Color, track: Color) {
        let (n, rows) = dots::field(a, pitch);
        if values.is_empty() || !self.sees(a) {
            return;
        }
        let (Some(on), Some(new), Some(off)) = (self.brush(col), self.brush(hot), self.brush(track)) else { return };
        let (x, y) = self.snap(a.right() - (n as f32 - 0.5) * pitch, a.bottom() - pitch * 0.5);
        for i in 0..n {
            // Several values may share a column; the highest of them counts.
            let (from, to) = (i * values.len() / n, ((i + 1) * values.len() / n).max(i * values.len() / n + 1));
            let v = values[from..to.min(values.len())].iter().copied().fold(0.0, f32::max).clamp(0.0, 1.0);
            let lit = ((v * rows as f32).round() as usize).max(1);
            for k in 0..rows {
                let b = if k >= lit {
                    &off
                } else if i + 1 == n {
                    &new
                } else {
                    &on
                };
                self.dot(x + i as f32 * pitch, y - k as f32 * pitch, pitch * 0.36, b);
            }
        }
    }
    /// A line of dots through `values` (0..=1, left to right).
    pub fn trail(&self, a: Rect, pitch: f32, values: &[f32], col: Color) {
        let Some(b) = self.brush(col) else { return };
        if values.len() < 2 {
            return;
        }
        let (n, w) = dots::row(a.w, pitch);
        for i in 0..=n {
            let t = i as f32 / n as f32 * (values.len() - 1) as f32;
            let k = (t as usize).min(values.len() - 2);
            let v = values[k] + (values[k + 1] - values[k]) * (t - k as f32);
            self.dot(a.x + i as f32 * w, a.bottom() - v.clamp(0.0, 1.0) * a.h, pitch * 0.3, &b);
        }
    }
    /// One line, vertically centred in `a`, ending with an ellipsis when it does not fit.
    pub fn text(&self, s: &str, a: Rect, t: TextStyle) {
        if let Some(cut) = self.gfx.shared.cut.borrow_mut().as_mut() {
            let (w, h) = self.gfx.shared.measure(s, t.size, t.weight, t.wrap.then_some(a.w));
            let small = !t.wrap && dots::is(s, t.size) && dots::fit(s, t.size, a.w).is_some();
            if a.w > 0.0 && !small && if t.wrap { h > a.h + 0.5 } else { w > a.w + 0.5 } {
                cut.insert(s.to_string());
            }
        }
        if s.is_empty() || a.w <= 0.0 || !self.sees(a) {
            return;
        }
        let Some(b) = self.brush(t.color) else { return };
        let mut t = t;
        if !t.wrap && dots::is(s, t.size) {
            if let Some(p) = dots::fit(s, t.size, a.w) {
                let w = dots::measure(s, t.size).0.min(a.w);
                let x = match t.align {
                    Align::Left => a.x,
                    Align::Center => a.x + (a.w - w) / 2.0,
                    Align::Right => a.right() - w,
                };
                let (x, y) = self.snap(x, a.cy() - 3.5 * p);
                // Two units hold one sharp dot and the space after it.
                let (at, r) = if p < 3.0 { (0.5, 0.86) } else { ((p - 1.0) / 2.0, p * 0.41) };
                return dots::each(s, |c, l| self.dot(x + c * p + at, y + l * p + at, r, &b));
            }
            t.size = (t.size * 0.8).min(16.0);
        }
        unsafe {
            let sh = &self.gfx.shared;
            let Ok(f) = sh.format(t.size, t.weight, t.align, t.wrap, false) else { return };
            let utf: Vec<u16> = s.encode_utf16().collect();
            let Ok(l) = sh.dwrite.CreateTextLayout(&utf, &f, a.w, a.h) else { return };
            let _ = l.SetTypography(&sh.tabular, DWRITE_TEXT_RANGE { startPosition: 0, length: utf.len() as u32 });
            self.dc.DrawTextLayout(v2(a.x, a.y), &l, &b, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | D2D1_DRAW_TEXT_OPTIONS_CLIP);
        }
    }
    /// A line in another typeface than the chosen one, to show what it is like.
    pub fn specimen(&self, s: &str, family: &str, a: Rect, size: f32, col: Color) {
        if !self.sees(a) {
            return;
        }
        let Some(b) = self.brush(col) else { return };
        unsafe {
            let d = &self.gfx.shared.dwrite;
            let Ok(f) = d.CreateTextFormat(&HSTRING::from(family), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("")) else { return };
            let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            let utf: Vec<u16> = s.encode_utf16().collect();
            let Ok(l) = d.CreateTextLayout(&utf, &f, a.w, a.h) else { return };
            self.dc.DrawTextLayout(v2(a.x, a.y), &l, &b, D2D1_DRAW_TEXT_OPTIONS_CLIP);
        }
    }
    pub fn measure(&self, s: &str, size: f32, weight: u16) -> f32 {
        self.gfx.shared.measure(s, size, weight, None).0
    }
    /// How high the text gets when it is broken into lines of this width.
    pub fn height(&self, s: &str, size: f32, weight: u16, w: f32) -> f32 {
        self.gfx.shared.measure(s, size, weight, Some(w)).1
    }
    /// A glyph from the system icon font, centred in `a`.
    pub fn icon(&self, glyph: char, a: Rect, size: f32, col: Color) {
        if !self.sees(a) {
            return;
        }
        if glyph == WINDOWS {
            let (part, gap) = (size * 0.4, size * 0.08);
            for (x, y) in [(-part - gap / 2.0, -part - gap / 2.0), (gap / 2.0, -part - gap / 2.0), (-part - gap / 2.0, gap / 2.0), (gap / 2.0, gap / 2.0)] {
                self.fill(Rect { x: a.cx() + x, y: a.cy() + y, w: part, h: part }, size * 0.05, col);
            }
            return;
        }
        let Some(b) = self.brush(col) else { return };
        unsafe {
            let Ok(f) = self.gfx.shared.format(size, 400, Align::Center, false, true) else { return };
            let mut buf = [0u16; 2];
            let grow = a.inset(-size, -size);
            self.dc.DrawText(glyph.encode_utf16(&mut buf), &f, &r(grow), &b, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        }
    }
    /// A picture sign such as ☁ in one colour, centred in `a`.
    pub fn symbol(&self, s: &str, a: Rect, size: f32, col: Color) {
        if !self.sees(a) {
            return;
        }
        let Some(b) = self.brush(col) else { return };
        unsafe {
            let Ok(f) = self.gfx.shared.dwrite.CreateTextFormat(w!("Segoe UI Emoji"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("")) else {
                return;
            };
            let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
            let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            self.dc.DrawText(&s.encode_utf16().collect::<Vec<_>>(), &f, &r(a.inset(-size, -size)), &b, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        }
    }
    fn upload(&self, b: &Bitmap) -> Option<ID2D1Bitmap1> {
        let gen = self.gfx.generation();
        if let Some((g, x)) = b.gpu.borrow().as_ref() {
            if *g == gen {
                return Some(x.clone());
            }
        }
        let made = unsafe {
            self.dc.CreateBitmap(
                D2D_SIZE_U { width: b.w, height: b.h },
                Some(b.bgra.as_ptr() as _),
                b.w * 4,
                &D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                    dpiX: 96.0,
                    dpiY: 96.0,
                    ..Default::default()
                },
            )
        }
        .ok()?;
        *b.gpu.borrow_mut() = Some((gen, made.clone()));
        Some(made)
    }
    /// The image covering `a` (cropped, never stretched), with rounded corners.
    pub fn image(&self, b: &Bitmap, a: Rect, radius: f32, opacity: f32) {
        if !self.sees(a) {
            return;
        }
        let Some(img) = self.upload(b) else { return };
        let k = (a.w / b.w as f32).max(a.h / b.h as f32);
        let (w, h) = (b.w as f32 * k, b.h as f32 * k);
        let m = Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: a.cx() - w / 2.0, M32: a.cy() - h / 2.0 };
        unsafe {
            let props = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC };
            let bp = D2D1_BRUSH_PROPERTIES { opacity, transform: m };
            if let Ok(br) = self.dc.CreateBitmapBrush(&img, Some(&props), Some(&bp)) {
                self.dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r(a), radiusX: radius, radiusY: radius }, &br);
            }
        }
    }
    /// The whole image inside `a`, keeping its shape.
    pub fn image_fit(&self, b: &Bitmap, a: Rect, opacity: f32) {
        if !self.sees(a) {
            return;
        }
        let Some(img) = self.upload(b) else { return };
        let k = (a.w / b.w as f32).min(a.h / b.h as f32);
        let to = r(a.center(b.w as f32 * k, b.h as f32 * k));
        unsafe { self.dc.DrawBitmap(&img, Some(&to), opacity, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) }
    }
    /// Draw inside `r` as if it were a painter of its own.
    pub fn inner(&mut self, r: Rect, draw: impl FnOnce(&mut Painter)) {
        let base = Matrix3x2 { M31: self.base.M31 + r.x * self.scale, M32: self.base.M32 + r.y * self.scale, ..self.base };
        let mut p = Painter::new(self.dc, self.gfx, base, self.scale, (r.w, r.h));
        // Things may stick out of `r`, so only the outer limits count.
        p.seen = self.seen.offset(-r.x, -r.y);
        draw(&mut p);
        drop(p);
        unsafe { self.dc.SetTransform(&self.base) }
    }
    pub fn clip(&mut self, a: Rect) {
        unsafe { self.dc.PushAxisAlignedClip(&r(a), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) }
        self.clips.push(self.seen);
        let s = self.seen;
        let (x, y) = (s.x.max(a.x), s.y.max(a.y));
        self.seen = rect(x, y, (s.right().min(a.right()) - x).max(0.0), (s.bottom().min(a.bottom()) - y).max(0.0));
    }
    pub fn unclip(&mut self) {
        if let Some(s) = self.clips.pop() {
            self.seen = s;
            unsafe { self.dc.PopAxisAlignedClip() }
        }
    }
    /// Black pixels of a rounded, blurred box: the shadow texture.
    pub(crate) fn raw(&self, w: u32, h: u32, bgra: &[u8]) {
        let b = Bitmap { w, h, bgra: bgra.to_vec(), gpu: RefCell::new(None), grey: Default::default() };
        if let Some(img) = self.upload(&b) {
            unsafe { self.dc.DrawBitmap(&img, Some(&r(rect(0.0, 0.0, w as f32 / self.scale, h as f32 / self.scale))), 1.0, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None, None) }
        }
    }
}

impl Drop for Painter<'_> {
    fn drop(&mut self) {
        while !self.clips.is_empty() {
            self.unclip();
        }
    }
}
