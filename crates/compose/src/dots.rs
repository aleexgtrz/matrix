//! A typeface of dots, seven high and five wide, drawn for this program.
//! A glyph is a list of columns; the lowest bit is the top row, the eighth hangs below the line.
use smooth_shapes::Rect;

/// From this size on text is made of dots. Smaller ones would only be a blur.
pub const FROM: f32 = 18.0;
const ROWS: f32 = 7.0;

#[rustfmt::skip]
const ASCII: [[u8; 5]; 95] = [
    [0, 0, 0, 0, 0], [0, 0, 0x5f, 0, 0], [0, 7, 0, 7, 0], [0x14, 0x7f, 0x14, 0x7f, 0x14], [0x24, 0x2a, 0x7f, 0x2a, 0x12],
    [0x23, 0x13, 0x08, 0x64, 0x62], [0x36, 0x49, 0x56, 0x20, 0x50], [0, 0, 3, 0, 0], [0, 0x1c, 0x22, 0x41, 0], [0, 0x41, 0x22, 0x1c, 0],
    [0x14, 0x08, 0x3e, 0x08, 0x14], [0x08, 0x08, 0x3e, 0x08, 0x08], [0, 0x80, 0x60, 0, 0], [0, 0x08, 0x08, 0x08, 0], [0, 0, 0x40, 0, 0], [0x20, 0x10, 0x08, 0x04, 0x02],
    [0x3e, 0x41, 0x41, 0x41, 0x3e], [0, 0x42, 0x7f, 0x40, 0], [0x42, 0x61, 0x51, 0x49, 0x46], [0x22, 0x41, 0x49, 0x49, 0x36], [0x18, 0x14, 0x12, 0x7f, 0x10],
    [0x27, 0x45, 0x45, 0x45, 0x39], [0x3e, 0x49, 0x49, 0x49, 0x32], [0x01, 0x71, 0x09, 0x05, 0x03], [0x36, 0x49, 0x49, 0x49, 0x36], [0x26, 0x49, 0x49, 0x49, 0x3e],
    [0, 0, 0x14, 0, 0], [0, 0x80, 0x64, 0, 0], [0, 0x08, 0x14, 0x22, 0], [0x14, 0x14, 0x14, 0x14, 0x14], [0, 0x22, 0x14, 0x08, 0], [0x02, 0x01, 0x51, 0x09, 0x06],
    [0x3e, 0x41, 0x5d, 0x55, 0x1e],
    [0x7e, 0x09, 0x09, 0x09, 0x7e], [0x7f, 0x49, 0x49, 0x49, 0x36], [0x3e, 0x41, 0x41, 0x41, 0x22], [0x7f, 0x41, 0x41, 0x41, 0x3e], [0x7f, 0x49, 0x49, 0x49, 0x41],
    [0x7f, 0x09, 0x09, 0x09, 0x01], [0x3e, 0x41, 0x49, 0x49, 0x3a], [0x7f, 0x08, 0x08, 0x08, 0x7f], [0, 0x41, 0x7f, 0x41, 0], [0x20, 0x40, 0x40, 0x40, 0x3f],
    [0x7f, 0x08, 0x14, 0x22, 0x41], [0x7f, 0x40, 0x40, 0x40, 0x40], [0x7f, 0x02, 0x0c, 0x02, 0x7f], [0x7f, 0x04, 0x08, 0x10, 0x7f], [0x3e, 0x41, 0x41, 0x41, 0x3e],
    [0x7f, 0x09, 0x09, 0x09, 0x06], [0x3e, 0x41, 0x51, 0x21, 0x5e], [0x7f, 0x09, 0x19, 0x29, 0x46], [0x26, 0x49, 0x49, 0x49, 0x32], [0x01, 0x01, 0x7f, 0x01, 0x01],
    [0x3f, 0x40, 0x40, 0x40, 0x3f], [0x1f, 0x20, 0x40, 0x20, 0x1f], [0x3f, 0x40, 0x38, 0x40, 0x3f], [0x63, 0x14, 0x08, 0x14, 0x63], [0x07, 0x08, 0x70, 0x08, 0x07],
    [0x61, 0x51, 0x49, 0x45, 0x43], [0, 0x7f, 0x41, 0x41, 0], [0x02, 0x04, 0x08, 0x10, 0x20], [0, 0x41, 0x41, 0x7f, 0], [0x04, 0x02, 0x01, 0x02, 0x04], [0x40, 0x40, 0x40, 0x40, 0x40],
    [0, 0x01, 0x02, 0, 0],
    [0x20, 0x54, 0x54, 0x54, 0x78], [0x7f, 0x44, 0x44, 0x44, 0x38], [0x38, 0x44, 0x44, 0x44, 0x28], [0x38, 0x44, 0x44, 0x44, 0x7f], [0x38, 0x54, 0x54, 0x54, 0x18],
    [0, 0x04, 0x7e, 0x05, 0x01], [0x18, 0xa4, 0xa4, 0xa4, 0x7c], [0x7f, 0x04, 0x04, 0x04, 0x78], [0, 0x44, 0x7d, 0x40, 0], [0, 0x80, 0x84, 0x7d, 0],
    [0, 0x7f, 0x10, 0x28, 0x44], [0, 0x41, 0x7f, 0x40, 0], [0x7c, 0x04, 0x78, 0x04, 0x78], [0x7c, 0x04, 0x04, 0x04, 0x78], [0x38, 0x44, 0x44, 0x44, 0x38],
    [0xfc, 0x24, 0x24, 0x24, 0x18], [0x18, 0x24, 0x24, 0x24, 0xfc], [0, 0x7c, 0x08, 0x04, 0x04], [0x48, 0x54, 0x54, 0x54, 0x24], [0, 0x04, 0x3f, 0x44, 0x40],
    [0x3c, 0x40, 0x40, 0x40, 0x7c], [0x1c, 0x20, 0x40, 0x20, 0x1c], [0x3c, 0x40, 0x30, 0x40, 0x3c], [0x44, 0x28, 0x10, 0x28, 0x44], [0x1c, 0xa0, 0xa0, 0xa0, 0x7c],
    [0x44, 0x64, 0x54, 0x4c, 0x44], [0, 0x08, 0x36, 0x41, 0], [0, 0, 0x7f, 0, 0], [0, 0x41, 0x36, 0x08, 0], [0x08, 0x04, 0x08, 0x10, 0x08],
];

/// Signs over (or under) a letter, two rows; the lowest bit is the upper one.
const MARKS: [(&str, [u8; 5]); 8] = [
    ("áéíóúýćńśźÁÉÍÓÚÝĆŃŚŹ", [0, 0, 2, 1, 0]),
    ("àèìòùÀÈÌÒÙ", [0, 1, 2, 0, 0]),
    ("äëïöüÄËÏÖÜ", [0, 2, 0, 2, 0]),
    ("âêîôûÂÊÎÔÛ", [0, 2, 1, 2, 0]),
    ("ãñõÃÑÕ", [0, 2, 2, 2, 0]),
    ("čěňřšžČĚŇŘŠŽ", [0, 1, 2, 1, 0]),
    ("åůÅŮżŻİ", [0, 0, 2, 0, 0]),
    ("őűŐŰ", [0, 2, 1, 2, 1]),
];
const LETTERS: [&str; 8] = ["aeiouycnszAEIOUYCNSZ", "aeiouAEIOU", "aeiouAEIOU", "aeiouAEIOU", "anoANO", "cenrszCENRSZ", "auAUzZI", "ouOU"];

struct Glyph {
    cols: [u8; 5],
    mark: Option<[u8; 5]>,
    /// The row of the upper line of the mark.
    top: i32,
}

fn glyph(ch: char) -> Option<Glyph> {
    let plain = |cols| Some(Glyph { cols, mark: None, top: 0 });
    if let Some(i) = (ch as usize).checked_sub(32).filter(|i| *i < ASCII.len()) {
        return plain(ASCII[i]);
    }
    match ch {
        '\u{a0}' | '\u{202f}' => return plain([0; 5]),
        '°' => return plain([0, 0x02, 0x05, 0x02, 0]),
        '·' => return plain([0, 0, 0x08, 0, 0]),
        '•' => return plain([0, 0x1c, 0x1c, 0x1c, 0]),
        '–' | '—' => return plain([0x08; 5]),
        '…' => return plain([0x40, 0, 0x40, 0, 0x40]),
        '€' => return plain([0x14, 0x3e, 0x55, 0x41, 0x22]),
        '¡' => return plain([0, 0, 0x7d, 0, 0]),
        '¿' => return plain([0x30, 0x48, 0x45, 0x40, 0x20]),
        '×' => return plain([0x22, 0x14, 0x08, 0x14, 0x22]),
        '’' | '‘' => return plain([0, 0, 3, 0, 0]),
        '“' | '”' => return plain([0, 3, 0, 3, 0]),
        'ı' => return plain([0, 0x44, 0x7c, 0x40, 0]),
        'ß' => return plain([0x7e, 0x01, 0x49, 0x4e, 0x30]),
        'ç' => return plain([0x38, 0x44, 0xc4, 0x44, 0x28]),
        'Ç' => return plain([0x3e, 0x41, 0xc1, 0x41, 0x22]),
        'ł' => return plain([0, 0x51, 0x7f, 0x44, 0]),
        'Ł' => return plain([0x7f, 0x48, 0x44, 0x40, 0x40]),
        _ => {}
    }
    for ((with, mark), without) in MARKS.iter().zip(LETTERS) {
        if let Some(n) = with.chars().position(|c| c == ch) {
            let base = without.chars().nth(n)?;
            let cols = if base == 'i' { [0, 0x44, 0x7c, 0x40, 0] } else { ASCII[base as usize - 32] };
            return Some(Glyph { cols, mark: Some(*mark), top: if base.is_lowercase() { -1 } else { -3 } });
        }
    }
    None
}

/// Which columns of a glyph count. Figures are all equally wide, so that a clock does not wobble.
fn span(ch: char, g: &Glyph) -> (usize, usize) {
    if ch.is_ascii_digit() {
        return (0, 5);
    }
    let used = |i: &usize| g.cols[*i] != 0 || g.mark.is_some_and(|m| m[*i] != 0);
    match ((0..5).find(used), (0..5).rev().find(used)) {
        (Some(a), Some(b)) => (a, b + 1),
        _ => (0, 2),
    }
}

/// How far apart the dots of a text of this size are. Whole units, so that they stay sharp.
fn pitch(size: f32) -> f32 {
    (size * 0.72 / ROWS).round().max(2.0)
}

/// Whether this text is made of dots: large enough, and only of signs there are dots for.
pub fn is(text: &str, size: f32) -> bool {
    size >= FROM && !text.is_empty() && text.chars().all(|c| glyph(c).is_some())
}

fn units(text: &str) -> usize {
    let w: usize = text.chars().filter_map(|c| Some((c, glyph(c)?))).map(|(c, g)| (span(c, &g), 1)).map(|((a, b), gap)| b - a + gap).sum();
    w.saturating_sub(1)
}
pub fn measure(text: &str, size: f32) -> (f32, f32) {
    let p = pitch(size);
    (units(text) as f32 * p, ROWS * p)
}
/// The largest spacing at which the text fits, if there is one.
pub fn fit(text: &str, size: f32, w: f32) -> Option<f32> {
    let n = units(text) as f32;
    let mut p = pitch(size);
    while n * p > w + 0.5 {
        p -= 1.0;
        if p < 2.0 {
            return None;
        }
    }
    Some(p)
}

/// Calls `dot` with the column and row of every dot; rows may be negative.
pub fn each(text: &str, mut dot: impl FnMut(f32, f32)) {
    let mut x = 0;
    for ch in text.chars() {
        let Some(g) = glyph(ch) else { continue };
        let (a, b) = span(ch, &g);
        for i in a..b {
            let col = (x + i - a) as f32;
            (0..8).filter(|r| g.cols[i] >> r & 1 == 1).for_each(|r| dot(col, r as f32));
            if let Some(m) = g.mark {
                (0..2).filter(|r| m[i] >> r & 1 == 1).for_each(|r| dot(col, (g.top + r) as f32));
            }
        }
        x += b - a + 1;
    }
}

/// How many dots fit side by side in `len`, and how far apart they then are.
pub fn row(len: f32, pitch: f32) -> (usize, f32) {
    let n = (len / pitch).round().max(1.0) as usize;
    (n, len / n as f32)
}

/// The dots of a field of `a`, as columns, rows and the space between them.
pub fn field(a: Rect, pitch: f32) -> (usize, usize) {
    ((((a.w + pitch * 0.4) / pitch) as usize).max(1), (((a.h + pitch * 0.4) / pitch) as usize).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_marked_letter_has_its_plain_one() {
        for ((with, _), without) in MARKS.iter().zip(LETTERS) {
            assert_eq!(with.chars().count(), without.chars().count(), "{with}");
        }
        assert!(is("Año, ¿qué tal? ÁÉÍÓÚÑÜ 100 % 17°", 20.0));
    }
    #[test]
    fn small_or_foreign_text_is_left_to_a_typeface() {
        assert!(!is("12:30", 13.0));
        assert!(!is("Привет", 24.0));
        assert!(!is("", 24.0));
    }
    #[test]
    fn figures_are_equally_wide() {
        assert_eq!(measure("11:11", 18.0), measure("20:48", 18.0));
        assert!(measure("i", 18.0).0 < measure("m", 18.0).0);
    }
    #[test]
    fn text_shrinks_before_it_gives_up() {
        let w = measure("Ajustes", 30.0).0;
        assert_eq!(fit("Ajustes", 30.0, w), Some(3.0));
        assert_eq!(fit("Ajustes", 30.0, w - 5.0), Some(2.0));
        assert_eq!(fit("Ajustes", 30.0, 20.0), None);
    }
    #[test]
    fn dots_stay_inside_the_measured_width() {
        let n = units("Señal 42%") as f32;
        each("Señal 42%", |x, y| assert!(x < n && (-3.0..8.0).contains(&y)));
    }
}
