//! Windows that stick together: which one is close enough to join another, and how those that
//! did share their place. Everything here is in pixels of the desktop.
use crate::{rect, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Top,
    Right,
    Bottom,
}

impl Side {
    const ALL: [Side; 4] = [Side::Left, Side::Top, Side::Right, Side::Bottom];
    fn across(self) -> bool {
        matches!(self, Side::Left | Side::Right)
    }
    fn before(self) -> bool {
        matches!(self, Side::Left | Side::Top)
    }
}

/// A window that could be joined, or that at least hides others.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Other {
    pub id: isize,
    pub at: Rect,
    /// The sides something can be put on, in the order of `Side`.
    pub open: [bool; 4],
}

/// Where a window that is being moved comes close to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Near {
    pub id: isize,
    /// Of the other window.
    pub side: Side,
    /// Between the two. Less than nothing when they overlap.
    pub gap: f32,
    /// Where they face each other, along the edge.
    pub from: f32,
    pub to: f32,
}

/// The closest side of another window, not further away than `reach`. `others` are front to back;
/// a side that is hidden by something else does not count.
pub fn nearest(d: Rect, others: &[Other], reach: f32) -> Option<Near> {
    let mut best: Option<Near> = None;
    for o in others {
        let t = o.at;
        for side in Side::ALL {
            if !o.open[side as usize] {
                continue;
            }
            let gap = match side {
                Side::Left => t.x - d.right(),
                Side::Right => d.x - t.right(),
                Side::Top => t.y - d.bottom(),
                Side::Bottom => d.y - t.bottom(),
            };
            let (from, to, least) = if side.across() { (d.y.max(t.y), d.bottom().min(t.bottom()), d.h.min(t.h)) } else { (d.x.max(t.x), d.right().min(t.right()), d.w.min(t.w)) };
            if gap > reach || gap < -reach * 0.5 || to - from < least * 0.3 || best.is_some_and(|b| b.gap.abs() <= gap.abs()) {
                continue;
            }
            let m = (from + to) / 2.0;
            let (x, y) = match side {
                Side::Left => (t.x + 2.0, m),
                Side::Right => (t.right() - 2.0, m),
                Side::Top => (m, t.y + 2.0),
                Side::Bottom => (m, t.bottom() - 2.0),
            };
            if others.iter().find(|w| w.at.contains(x, y)).is_some_and(|w| w.id == o.id) {
                best = Some(Near { id: o.id, side, gap, from, to });
            }
        }
    }
    best
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pane {
    pub id: isize,
    /// It does not get smaller than this.
    pub min: (f32, f32),
}

#[derive(Clone, Debug, PartialEq)]
struct Kid {
    node: Node,
    len: f32,
}

#[derive(Clone, Debug, PartialEq)]
enum Node {
    One(Pane),
    /// Side by side, or one above the other.
    Many {
        across: bool,
        kids: Vec<Kid>,
    },
}

/// The gap between two neighbours, which can be dragged.
#[derive(Clone, Debug, PartialEq)]
pub struct Seam {
    path: Vec<usize>,
    index: usize,
    /// It lies between two that are side by side, so it moves left and right.
    pub across: bool,
    pub at: Rect,
}
impl Seam {
    /// The same gap, wherever it is now.
    pub fn is(&self, o: &Seam) -> bool {
        (&self.path, self.index) == (&o.path, o.index)
    }
}

/// Windows that share one area.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub area: Rect,
    root: Node,
    gap: f32,
    work: Rect,
}

fn side_of(r: Rect, across: bool) -> (f32, f32) {
    if across {
        (r.x, r.w)
    } else {
        (r.y, r.h)
    }
}
/// The part of `r` from `at`, `len` long.
fn part(r: Rect, across: bool, at: f32, len: f32) -> Rect {
    if across {
        rect(at, r.y, len, r.h)
    } else {
        rect(r.x, at, r.w, len)
    }
}
/// Share `total` in proportion to `lens`, but nobody gets less than its minimum if that can be helped.
fn share(lens: &[f32], mins: &[f32], total: f32) -> Vec<f32> {
    let least: f32 = mins.iter().sum();
    if least >= total {
        return mins.iter().map(|m| m * total / least.max(1.0)).collect();
    }
    let mut held = vec![false; lens.len()];
    loop {
        let free: f32 = total - mins.iter().zip(&held).filter(|x| *x.1).map(|x| x.0).sum::<f32>();
        let sum: f32 = lens.iter().zip(&held).filter(|x| !*x.1).map(|x| x.0.max(1.0)).sum();
        let out: Vec<f32> = (0..lens.len()).map(|i| if held[i] { mins[i] } else { lens[i].max(1.0) * free / sum }).collect();
        match (0..lens.len()).find(|i| !held[*i] && out[*i] < mins[*i]) {
            Some(i) => held[i] = true,
            None => return out,
        }
    }
}

impl Node {
    fn min(&self, across: bool, gap: f32) -> f32 {
        match self {
            Node::One(p) => {
                if across {
                    p.min.0
                } else {
                    p.min.1
                }
            }
            Node::Many { across: a, kids } if *a == across => kids.iter().map(|k| k.node.min(across, gap)).sum::<f32>() + gap * (kids.len() - 1) as f32,
            Node::Many { kids, .. } => kids.iter().map(|k| k.node.min(across, gap)).fold(0.0, f32::max),
        }
    }
    fn arrange(&mut self, r: Rect, gap: f32) {
        let Node::Many { across, kids } = self else { return };
        let across = *across;
        let (mut at, len) = side_of(r, across);
        let lens: Vec<f32> = kids.iter().map(|k| k.len).collect();
        let mins: Vec<f32> = kids.iter().map(|k| k.node.min(across, gap)).collect();
        let (mut exact, last) = (at, kids.len() - 1);
        for (i, (k, l)) in kids.iter_mut().zip(share(&lens, &mins, len - gap * last as f32)).enumerate() {
            exact += l;
            // Whole pixels, and the last one ends where all of it ends.
            let end = if i == last { side_of(r, across).0 + len } else { exact.round() };
            k.len = end - at;
            k.node.arrange(part(r, across, at, k.len), gap);
            at = end + gap;
            exact += gap;
        }
    }
    fn slots(&self, r: Rect, gap: f32, out: &mut Vec<(Pane, Rect)>) {
        match self {
            Node::One(p) => out.push((*p, r)),
            Node::Many { across, kids } => {
                let mut at = side_of(r, *across).0;
                for k in kids {
                    k.node.slots(part(r, *across, at, k.len), gap, out);
                    at += k.len + gap;
                }
            }
        }
    }
    fn seams(&self, r: Rect, gap: f32, path: &mut Vec<usize>, out: &mut Vec<Seam>) {
        let Node::Many { across, kids } = self else { return };
        let mut at = side_of(r, *across).0;
        for (i, k) in kids.iter().enumerate() {
            path.push(i);
            k.node.seams(part(r, *across, at, k.len), gap, path, out);
            path.pop();
            at += k.len;
            if i + 1 < kids.len() {
                out.push(Seam { path: path.clone(), index: i, across: *across, at: part(r, *across, at, gap) });
            }
            at += gap;
        }
    }
    fn trail(&self, id: isize, path: &mut Vec<usize>) -> bool {
        match self {
            Node::One(p) => p.id == id,
            Node::Many { kids, .. } => kids.iter().enumerate().any(|(i, k)| {
                path.push(i);
                let here = k.node.trail(id, path);
                if !here {
                    path.pop();
                }
                here
            }),
        }
    }
    fn at(&mut self, path: &[usize]) -> &mut Node {
        match (path, self) {
            ([i, rest @ ..], Node::Many { kids, .. }) => kids[*i].node.at(rest),
            (_, me) => me,
        }
    }
    fn scale(&mut self, by: f32) {
        match self {
            Node::One(p) => p.min = (p.min.0 * by, p.min.1 * by),
            Node::Many { kids, .. } => kids.iter_mut().for_each(|k| {
                k.len *= by;
                k.node.scale(by);
            }),
        }
    }
    /// One that is alone takes the place of the row it was in; a row in a row of the same kind is one row.
    fn tidy(&mut self) {
        let Node::Many { across, kids } = self else { return };
        let mut i = 0;
        while i < kids.len() {
            kids[i].node.tidy();
            match &mut kids[i].node {
                Node::Many { across: a, kids: inner } if a == across => {
                    let inner = std::mem::take(inner);
                    let n = inner.len();
                    kids.splice(i..=i, inner);
                    i += n;
                }
                _ => i += 1,
            }
        }
        if kids.len() == 1 {
            *self = kids.remove(0).node;
        }
    }
}

/// How long a new one becomes along the row: as long as it is, unless the room to the edge is somewhat shorter.
fn room(wanted: f32, free: f32) -> f32 {
    wanted.min(free.max(wanted * 0.6))
}
/// `area` with `len` more on one side.
fn grown(area: Rect, side: Side, len: f32) -> Rect {
    match side {
        Side::Left => rect(area.x - len, area.y, area.w + len, area.h),
        Side::Right => rect(area.x, area.y, area.w + len, area.h),
        Side::Top => rect(area.x, area.y - len, area.w, area.h + len),
        Side::Bottom => rect(area.x, area.y, area.w, area.h + len),
    }
}
fn free(area: Rect, work: Rect, side: Side) -> f32 {
    match side {
        Side::Left => area.x - work.x,
        Side::Right => work.right() - area.right(),
        Side::Top => area.y - work.y,
        Side::Bottom => work.bottom() - area.bottom(),
    }
}

impl Group {
    /// Two windows become one group. The first keeps its place, the second goes to that side of it.
    pub fn pair(a: (Pane, Rect), b: (Pane, Rect), side: Side, gap: f32, work: Rect) -> Group {
        let mut g = Group { area: a.1, root: Node::One(a.0), gap, work };
        g.add(a.0.id, side, b.0, b.1);
        g
    }
    /// Put a window on that side of one that is here already. In the same direction the group grows,
    /// otherwise the two share the place.
    pub fn add(&mut self, target: isize, side: Side, new: Pane, at: Rect) -> bool {
        let mut path = vec![];
        if !self.root.trail(target, &mut path) {
            return false;
        }
        let across = side.across();
        let len = side_of(at, across).1;
        let slot = self.slots().iter().find(|s| s.0.id == target).map_or(self.area, |s| s.1);
        let i = path.last().copied().unwrap_or(0);
        let parent = &path[..path.len().saturating_sub(1)];
        let top = parent.is_empty();
        let row = matches!(self.root.at(parent), Node::Many { across: a, .. } if *a == across);
        let lone = matches!(self.root, Node::One(_));
        let mut len = if lone || row && top { room(len, free(self.area, self.work, side) - self.gap) } else { len };
        if row {
            if let Node::Many { kids, .. } = self.root.at(parent) {
                kids.insert(if side.before() { i } else { i + 1 }, Kid { node: Node::One(new), len });
            }
        } else {
            let own = side_of(slot, across).1;
            if !lone {
                len = len.clamp(own * 0.4, own * 1.5);
            }
            let leaf = self.root.at(&path);
            let old = Kid { node: leaf.clone(), len: own };
            let new = Kid { node: Node::One(new), len };
            *leaf = Node::Many { across, kids: if side.before() { vec![new, old] } else { vec![old, new] } };
        }
        if lone || row && top {
            self.area = grown(self.area, side, len + self.gap);
        }
        self.settle();
        true
    }
    /// Take a window out. The others keep together and fill its place, except at the ends, where the group gets shorter.
    pub fn remove(&mut self, id: isize) {
        let mut path = vec![];
        if !self.root.trail(id, &mut path) {
            return;
        }
        let Some(i) = path.pop() else { return };
        let gap = self.gap;
        let Node::Many { across, kids } = self.root.at(&path) else { return };
        let across = *across;
        let gone = kids.remove(i);
        if path.is_empty() && (i == 0 || i == kids.len()) {
            let side = match (across, i == 0) {
                (true, true) => Side::Left,
                (true, false) => Side::Right,
                (false, true) => Side::Top,
                (false, false) => Side::Bottom,
            };
            self.area = grown(self.area, side, -(gone.len + gap));
        }
        self.root.tidy();
        self.settle();
    }
    /// Give everyone their place inside the screen.
    fn settle(&mut self) {
        let (w, h) = (self.root.min(true, self.gap), self.root.min(false, self.gap));
        let (w, h) = (self.area.w.max(w).min(self.work.w), self.area.h.max(h).min(self.work.h));
        let x = self.area.x.min(self.work.right() - w).max(self.work.x);
        let y = self.area.y.min(self.work.bottom() - h).max(self.work.y);
        self.area = rect(x.round(), y.round(), w.round(), h.round());
        self.root.arrange(self.area, self.gap);
    }
    pub fn slots(&self) -> Vec<(Pane, Rect)> {
        let mut out = vec![];
        self.root.slots(self.area, self.gap, &mut out);
        out
    }
    pub fn seams(&self) -> Vec<Seam> {
        let mut out = vec![];
        self.root.seams(self.area, self.gap, &mut vec![], &mut out);
        out
    }
    pub fn len(&self) -> usize {
        self.slots().len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn has(&self, id: isize) -> bool {
        self.root.trail(id, &mut vec![])
    }
    /// Which sides of a window are not towards the others, in the order of `Side`.
    pub fn open(&self, id: isize) -> [bool; 4] {
        let a = self.area;
        self.slots().iter().find(|s| s.0.id == id).map_or([true; 4], |(_, r)| [r.x <= a.x, r.y <= a.y, r.right() >= a.right(), r.bottom() >= a.bottom()])
    }
    /// Move a gap so that its middle is at `to`.
    pub fn pull(&mut self, s: &Seam, to: f32) {
        let Some(now) = self.seams().into_iter().find(|x| x.is(s)) else { return };
        let (at, _) = side_of(now.at, now.across);
        let gap = self.gap;
        let Node::Many { across, kids } = self.root.at(&s.path) else { return };
        let [a, b] = &mut kids[s.index..s.index + 2] else { return };
        let both = a.len + b.len;
        let (least, most) = (a.node.min(*across, gap), both - b.node.min(*across, gap));
        if least <= most {
            a.len = (a.len + to - gap / 2.0 - at).clamp(least, most).round();
            b.len = both - a.len;
            self.root.arrange(self.area, gap);
        }
    }
    /// Somebody pulled at the edges of one window, which is now at `now`. Its neighbours give way,
    /// and on the outside the whole group follows.
    pub fn stretch(&mut self, id: isize, now: Rect) {
        for side in Side::ALL {
            let Some((_, was)) = self.slots().into_iter().find(|s| s.0.id == id) else { return };
            let edge = |r: Rect| match side {
                Side::Left => r.x,
                Side::Top => r.y,
                Side::Right => r.right(),
                Side::Bottom => r.bottom(),
            };
            let by = edge(now) - edge(was);
            if by.abs() < 1.0 {
                continue;
            }
            let mut path = vec![];
            self.root.trail(id, &mut path);
            // The closest row in which it, or what it is part of, has a neighbour on that side.
            let seam = self
                .seams()
                .into_iter()
                .filter(|s| s.across == side.across() && path.starts_with(&s.path))
                .filter(|s| s.index + side.before() as usize == path[s.path.len()])
                .max_by_key(|s| s.path.len());
            if let Some(s) = seam {
                self.pull(&s, side_of(s.at, s.across).0 + self.gap / 2.0 + by);
                continue;
            }
            let more = if side.before() { -by } else { by };
            if let Node::Many { across, kids } = &mut self.root {
                if *across == side.across() {
                    let k = if side.before() { kids.first_mut() } else { kids.last_mut() };
                    k.into_iter().for_each(|k| k.len = (k.len + more).max(1.0));
                }
            }
            self.area = grown(self.area, side, more);
            self.settle();
        }
    }
    /// A window turned out not to get smaller than this.
    pub fn least(&mut self, id: isize, min: (f32, f32)) {
        let mut path = vec![];
        if self.root.trail(id, &mut path) {
            if let Node::One(p) = self.root.at(&path) {
                p.min = min;
            }
            self.settle();
        }
    }
    /// All of it moves so that this window has its corner there, even if that is not on the screen.
    pub fn carry(&mut self, id: isize, x: f32, y: f32) {
        if let Some((_, r)) = self.slots().into_iter().find(|s| s.0.id == id) {
            (self.area.x, self.area.y) = (self.area.x + (x - r.x).round(), self.area.y + (y - r.y).round());
        }
    }
    /// It has come to a screen where everything is larger or smaller.
    pub fn scale(&mut self, by: f32) {
        let a = self.area;
        self.area = rect(a.x, a.y, (a.w * by).round(), (a.h * by).round());
        self.gap = (self.gap * by).round();
        self.root.scale(by);
        self.root.arrange(self.area, self.gap);
    }
    /// After it was carried: everything is on this screen again.
    pub fn land(&mut self, work: Rect) {
        self.work = work;
        self.settle();
    }
    /// The screen it is on has changed.
    pub fn within(&mut self, work: Rect) {
        if self.work != work {
            self.work = work;
            self.settle();
        }
    }
    /// How a gap can be told from the outside: is the point on it?
    pub fn seam_at(&self, x: f32, y: f32) -> Option<Seam> {
        self.seams().into_iter().find(|s| s.at.contains(x, y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const WORK: Rect = rect(0.0, 0.0, 2560.0, 1400.0);

    fn pane(id: isize) -> Pane {
        Pane { id, min: (100.0, 80.0) }
    }
    fn at(g: &Group, id: isize) -> Rect {
        g.slots().into_iter().find(|s| s.0.id == id).unwrap().1
    }
    fn other(id: isize, at: Rect) -> Other {
        Other { id, at, open: [true; 4] }
    }
    fn two() -> Group {
        Group::pair((pane(1), rect(200.0, 100.0, 800.0, 600.0)), (pane(2), rect(1020.0, 180.0, 500.0, 300.0)), Side::Right, 8.0, WORK)
    }
    fn three() -> Group {
        let mut g = two();
        assert!(g.add(2, Side::Bottom, pane(3), rect(1100.0, 720.0, 400.0, 500.0)));
        g
    }
    /// Nobody overlaps, everything is inside, and the gaps are as wide as they should be.
    fn sound(g: &Group) {
        let s = g.slots();
        for (i, (_, a)) in s.iter().enumerate() {
            assert!(a.w > 0.0 && a.h > 0.0 && a.x >= g.area.x && a.right() <= g.area.right() && a.y >= g.area.y && a.bottom() <= g.area.bottom(), "{a:?} in {:?}", g.area);
            assert!([a.x, a.y, a.w, a.h].iter().all(|v| v.fract() == 0.0), "{a:?}");
            for (_, b) in &s[i + 1..] {
                assert!(a.right() + 8.0 <= b.x || b.right() + 8.0 <= a.x || a.bottom() + 8.0 <= b.y || b.bottom() + 8.0 <= a.y, "{a:?} {b:?}");
            }
        }
        assert!(g.area.x >= WORK.x && g.area.right() <= WORK.right() && g.area.y >= WORK.y && g.area.bottom() <= WORK.bottom());
        assert_eq!(g.seams().len(), s.len() - 1);
    }

    #[test]
    fn a_window_that_comes_close_finds_the_side() {
        let a = other(1, rect(200.0, 100.0, 800.0, 600.0));
        let n = nearest(rect(1030.0, 180.0, 500.0, 300.0), &[a], 40.0).unwrap();
        assert_eq!((n.id, n.side, n.gap, n.from, n.to), (1, Side::Right, 30.0, 180.0, 480.0));
        assert_eq!(nearest(rect(1050.0, 180.0, 500.0, 300.0), &[a], 40.0), None, "too far");
        assert_eq!(nearest(rect(1010.0, 690.0, 500.0, 300.0), &[a], 40.0), None, "only the corners meet");
        assert_eq!(nearest(rect(300.0, 710.0, 500.0, 300.0), &[a], 40.0).unwrap().side, Side::Bottom);
        assert_eq!(nearest(rect(300.0, 200.0, 500.0, 300.0), &[a], 40.0), None, "on top of it");
    }
    #[test]
    fn a_side_that_is_hidden_or_taken_does_not_count() {
        let a = other(1, rect(200.0, 100.0, 800.0, 600.0));
        let over = Other { open: [false; 4], ..other(9, rect(0.0, 0.0, 2560.0, 1400.0)) };
        let d = rect(1010.0, 180.0, 500.0, 300.0);
        assert_eq!(nearest(d, &[over, a], 40.0), None);
        assert!(nearest(d, &[a, over], 40.0).is_some(), "behind it, that is no matter");
        assert_eq!(nearest(d, &[Other { open: [true, true, false, true], ..a }], 40.0), None);
    }
    #[test]
    fn the_second_takes_the_height_of_the_first() {
        let g = two();
        sound(&g);
        assert_eq!(at(&g, 1), rect(200.0, 100.0, 800.0, 600.0), "the first stays");
        assert_eq!(at(&g, 2), rect(1008.0, 100.0, 500.0, 600.0));
    }
    #[test]
    fn the_third_shares_the_column() {
        let g = three();
        sound(&g);
        assert_eq!(g.area, two().area, "the group keeps its size");
        assert_eq!(at(&g, 1), at(&two(), 1));
        let (b, c) = (at(&g, 2), at(&g, 3));
        assert_eq!((b.x, b.w, c.x, c.w), (1008.0, 500.0, 1008.0, 500.0));
        assert_eq!(b.h + c.h + 8.0, 600.0);
        assert_eq!(g.open(2), [false, true, true, false]);
        assert_eq!(g.open(1), [true, true, false, true]);
    }
    #[test]
    fn in_a_row_the_group_grows_but_not_off_the_screen() {
        let mut g = two();
        g.add(2, Side::Right, pane(3), rect(1520.0, 100.0, 600.0, 600.0));
        sound(&g);
        assert_eq!(at(&g, 3), rect(1516.0, 100.0, 600.0, 600.0));
        g.add(3, Side::Right, pane(4), rect(2120.0, 100.0, 900.0, 600.0));
        sound(&g);
        assert_eq!(g.area.right(), 2560.0);
        g.add(1, Side::Left, pane(5), rect(0.0, 100.0, 900.0, 600.0));
        sound(&g);
        assert_eq!(g.len(), 5);
    }
    #[test]
    fn a_gap_moves_everyone_beside_it() {
        let mut g = three();
        let s = g.seams().into_iter().find(|s| s.across).unwrap();
        assert_eq!(s.at, rect(1000.0, 100.0, 8.0, 600.0));
        g.pull(&s, 804.0);
        sound(&g);
        assert_eq!(at(&g, 1).w, 600.0);
        assert_eq!((at(&g, 2).x, at(&g, 3).x, at(&g, 3).w), (808.0, 808.0, 700.0));
        g.pull(&s, -5000.0);
        sound(&g);
        assert_eq!(at(&g, 1).w, 100.0, "as small as it gets");
        g.pull(&s, 5000.0);
        assert_eq!((at(&g, 2).w, at(&g, 3).w), (100.0, 100.0));
        assert!(g.seam_at(at(&g, 1).right() + 4.0, 300.0).is_some_and(|x| x.is(&s)));
    }
    #[test]
    fn who_does_not_shrink_pushes_the_others() {
        let mut g = three();
        g.least(3, (700.0, 80.0));
        sound(&g);
        assert_eq!((at(&g, 1).w, at(&g, 3).w), (600.0, 700.0));
        assert_eq!(g.area, two().area);
    }
    #[test]
    fn pulling_at_one_window_moves_the_rest() {
        let mut g = three();
        let mut r = at(&g, 2);
        (r.x, r.w) = (r.x - 100.0, r.w + 100.0);
        g.stretch(2, r);
        sound(&g);
        assert_eq!((at(&g, 1).w, at(&g, 2).w, at(&g, 3).w), (700.0, 600.0, 600.0));
        r.w += 50.0;
        g.stretch(2, r);
        sound(&g);
        assert_eq!((at(&g, 1).w, at(&g, 2).w, at(&g, 3).w), (700.0, 650.0, 650.0));
        let mut r = at(&g, 1);
        r.h += 60.0;
        g.stretch(1, r);
        sound(&g);
        assert_eq!(g.area.h, 660.0);
    }
    #[test]
    fn it_is_carried_as_it_is() {
        let was = three();
        let mut g = was.clone();
        let c = at(&g, 3);
        g.carry(3, c.x - 900.0, c.y + 50.0);
        for ((_, a), (_, b)) in was.slots().into_iter().zip(g.slots()) {
            assert_eq!(b, rect(a.x - 900.0, a.y + 50.0, a.w, a.h));
        }
        assert!(g.area.x < 0.0, "over the edge while it is held");
        g.land(WORK);
        sound(&g);
        assert_eq!((g.area.x, g.area.y, g.area.w), (0.0, 150.0, was.area.w));
        g.carry(1, 3000.0, 200.0);
        let small = rect(2560.0, 0.0, 900.0, 700.0);
        g.land(small);
        assert_eq!(g.area, rect(2560.0, 100.0, 900.0, 600.0), "it fits the other screen");
        assert_eq!(g.slots().iter().map(|s| s.1.right()).fold(0.0, f32::max), small.right());
    }
    #[test]
    fn on_a_finer_screen_it_is_larger() {
        let mut g = three();
        g.scale(1.5);
        let (a, b, c) = (at(&g, 1), at(&g, 2), at(&g, 3));
        assert_eq!((a.w, a.h), (1200.0, 900.0));
        assert_eq!((b.x - a.right(), c.y - b.bottom()), (12.0, 12.0));
        assert_eq!(g.slots()[0].0.min, (150.0, 120.0));
        g.scale(1.0 / 1.5);
        assert_eq!(g.area, three().area);
    }
    #[test]
    fn who_leaves_makes_room() {
        let mut g = three();
        g.remove(3);
        assert_eq!(g, two());
        g.remove(1);
        assert_eq!((g.len(), g.area), (1, rect(1008.0, 100.0, 500.0, 600.0)));
        let mut g = three();
        g.remove(1);
        sound(&g);
        assert_eq!(g.area, rect(1008.0, 100.0, 500.0, 600.0));
        let mut g = three();
        g.remove(77);
        assert_eq!(g, three());
    }
    #[test]
    fn whatever_is_done_to_it_the_group_stays_sound() {
        let mut seed = 7u32;
        let mut next = move |n: u32| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) % n
        };
        for _ in 0..200 {
            let mut g = two();
            let mut id = 2;
            for _ in 0..25 {
                let all = g.slots();
                let (p, r) = all[next(all.len() as u32) as usize];
                let side = Side::ALL[next(4) as usize];
                match next(4) {
                    0 if all.len() < 5 => {
                        id += 1;
                        g.add(p.id, side, pane(id), rect(0.0, 0.0, 200.0 + next(900) as f32, 150.0 + next(700) as f32));
                    }
                    1 if all.len() > 2 => g.remove(p.id),
                    2 => g.stretch(p.id, rect(r.x - next(80) as f32, r.y + next(40) as f32, r.w + next(90) as f32, r.h)),
                    _ => {
                        let s = &g.seams()[0];
                        g.pull(s, next(2000) as f32);
                    }
                }
                sound(&g);
            }
        }
    }
}
