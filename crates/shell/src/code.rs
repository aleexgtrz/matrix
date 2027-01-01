//! Signs that rain down in columns. For the wallpaper.
use crate::wall::{chance, level, Grid, HOT, TOP};

/// Katakana, figures and a few marks, five dots wide and seven high. They are drawn the wrong way round.
const SIGNS: [[u8; 7]; 48] = [
    [0b11111, 0b00001, 0b00101, 0b00110, 0b00100, 0b00100, 0b01000],
    [0b00001, 0b00010, 0b00100, 0b01100, 0b10100, 0b00100, 0b00100],
    [0b00100, 0b11111, 0b10001, 0b00001, 0b00001, 0b00010, 0b00100],
    [0b00000, 0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b11111],
    [0b00010, 0b11111, 0b00010, 0b00110, 0b01010, 0b10010, 0b00010],
    [0b01000, 0b11111, 0b01001, 0b01001, 0b01001, 0b01001, 0b10010],
    [0b00100, 0b11111, 0b00100, 0b11111, 0b00100, 0b00100, 0b00100],
    [0b01000, 0b01111, 0b01001, 0b10001, 0b00001, 0b00010, 0b01100],
    [0b01000, 0b01111, 0b10010, 0b00010, 0b00010, 0b00010, 0b00100],
    [0b00000, 0b11111, 0b00001, 0b00001, 0b00001, 0b00001, 0b11111],
    [0b01010, 0b11111, 0b01010, 0b01010, 0b00010, 0b00100, 0b01000],
    [0b00000, 0b11000, 0b00001, 0b11001, 0b00001, 0b00010, 0b11100],
    [0b00000, 0b11111, 0b00001, 0b00010, 0b00100, 0b01010, 0b10001],
    [0b01000, 0b11111, 0b01001, 0b01010, 0b01000, 0b01000, 0b00111],
    [0b10001, 0b10001, 0b10001, 0b01001, 0b00001, 0b00010, 0b01100],
    [0b01000, 0b01111, 0b01001, 0b10101, 0b00011, 0b00010, 0b01100],
    [0b00010, 0b11100, 0b00100, 0b11111, 0b00100, 0b00100, 0b01000],
    [0b10101, 0b10101, 0b10101, 0b00001, 0b00001, 0b00010, 0b00100],
    [0b01110, 0b00000, 0b11111, 0b00100, 0b00100, 0b00100, 0b01000],
    [0b01000, 0b01000, 0b01000, 0b01100, 0b01010, 0b01000, 0b01000],
    [0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b01000, 0b10000],
    [0b00000, 0b01110, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111],
    [0b00000, 0b11111, 0b00001, 0b01010, 0b00100, 0b01010, 0b10000],
    [0b00100, 0b11111, 0b00010, 0b00100, 0b01110, 0b10101, 0b00100],
    [0b00000, 0b00100, 0b00010, 0b10001, 0b10001, 0b10001, 0b10001],
    [0b10000, 0b10000, 0b11111, 0b10000, 0b10000, 0b10000, 0b01111],
    [0b00100, 0b11111, 0b00100, 0b00100, 0b10101, 0b10101, 0b00100],
    [0b01110, 0b00001, 0b01110, 0b00001, 0b01110, 0b00001, 0b00000],
    [0b00100, 0b00100, 0b01000, 0b10000, 0b10001, 0b11111, 0b00001],
    [0b11111, 0b01000, 0b11111, 0b01000, 0b01000, 0b01000, 0b00111],
    [0b01000, 0b01000, 0b11111, 0b01001, 0b01010, 0b01000, 0b01000],
    [0b01110, 0b00000, 0b11111, 0b00001, 0b00001, 0b00010, 0b00100],
    [0b10010, 0b10010, 0b10010, 0b10010, 0b00010, 0b00100, 0b01000],
    [0b11111, 0b10001, 0b10001, 0b00001, 0b00001, 0b00010, 0b01100],
    [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
    [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
    [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111],
    [0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110],
    [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
    [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
    [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
    [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
    [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
    [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
    [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000],
    [0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000],
    [0b00000, 0b00100, 0b10101, 0b01110, 0b10101, 0b00100, 0b00000],
    [0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000],
];
/// The room for one sign, with the gap to the next.
const WIDE: usize = 7;
const HIGH: usize = 9;

/// The signs stay where they are, only the light falls through them. Everything follows from the time, so that no
/// picture depends on the one before it.
pub fn draw(g: &mut Grid, t: f32) {
    g.cells.fill(0);
    // Those at the edges may be cut off, as if it went on behind them.
    let (columns, rows) = (g.w.div_ceil(WIDE), g.h.div_ceil(HIGH));
    let (left, top) = ((g.w as i32 - (columns * WIDE) as i32 + 2) / 2, (g.h as i32 - (rows * HIGH) as i32 + 2) / 2);
    for c in 0..columns {
        for r in 0..rows {
            let Some((v, head, round)) = light(c, r, rows, t) else { continue };
            // Now and then a sign turns into another one, and the falling one all the time.
            let stay = if head { 0.12 } else { 0.8 + chance(c, r, 71) * 7.0 };
            let turn = (t / stay + chance(c, r, 72)) as usize;
            let sign = SIGNS[(chance(c + round * 512, r + turn * 64, 73) * SIGNS.len() as f32) as usize % SIGNS.len()];
            let v = if head { HOT | TOP } else { v };
            for (y, row) in sign.iter().enumerate() {
                for x in (0..5).filter(|x| row >> x & 1 == 1) {
                    g.set(left + (c * WIDE + x) as i32, top + (r * HIGH + y) as i32, v);
                }
            }
        }
    }
}
/// How bright a sign is, whether it is the one falling, and which fall it belongs to. `None` where it is dark.
fn light(c: usize, r: usize, rows: usize, t: f32) -> Option<(u8, bool, usize)> {
    let mut best = None::<(u8, bool, usize)>;
    for k in 0..2 {
        let of = |n: usize| chance(c, n + k * 8, 70);
        // The faster ones are nearer, and brighter.
        let near = of(0);
        let (speed, tail) = (3.5 + near * 9.0, 7.0 + of(1) * 17.0);
        let way = rows as f32 + tail + of(2) * 14.0;
        let fallen = t * speed + of(3) * way;
        let behind = fallen % way - r as f32;
        if !(0.0..tail).contains(&behind) {
            continue;
        }
        let v = level((1.0 - behind / tail).powf(0.75) * (0.58 + near * 0.42)).max(1);
        let head = behind < 1.0 && near > 0.25;
        if best.is_none_or(|b| (head, v) > (b.1, b.0)) {
            best = Some((v, head, (fallen / way) as usize * 2 + k));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_light_falls_and_the_signs_stay() {
        let rows = 26;
        let heads = |t: f32| -> Vec<(usize, usize)> { (0..61).flat_map(|c| (0..rows).map(move |r| (c, r))).filter(|(c, r)| light(*c, *r, rows, t).is_some_and(|l| l.1)).collect() };
        let (a, b) = (heads(5.0), heads(5.05));
        assert!(a.len() > 20, "{}", a.len());
        // From one picture to the next, each is where it was or one further down.
        let on = b.iter().filter(|(c, r)| *r > 0 && !a.contains(&(*c, *r)) && !a.contains(&(*c, r - 1))).count();
        assert_eq!(on, 0);
        let lit = (0..61 * rows).filter(|i| light(i % 61, i / 61, rows, 5.0).is_some()).count() as f32 / (61 * rows) as f32;
        assert!((0.35..0.8).contains(&lit), "{lit}");
    }
}
