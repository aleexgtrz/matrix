//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island};
use smooth_core::layout::{fit_apps, grow, row, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar.
const STRIP: f32 = bar::PILL_H + MARGIN * 2.0 - 4.0;
/// How high a bar in one piece is.
const FULL: f32 = 48.0;

pub fn strip(st: &State) -> f32 {
    if st.cfg.bar.full {
        FULL
    } else {
        STRIP
    }
}
/// How far the bar reaches from the edge.
pub fn reach(st: &State) -> f32 {
    if st.cfg.bar.full {
        FULL
    } else {
        MARGIN + bar::PILL_H
    }
}
/// What is between the islands and the edges of the screen.
fn margin(st: &State) -> f32 {
    if st.cfg.bar.full {
        (FULL - bar::H) / 2.0
    } else {
        MARGIN
    }
}
/// The bar in one piece, if it is.
pub fn plate(st: &State, ctx: Ctx) -> Option<Rect> {
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - FULL } else { 0.0 };
    st.cfg.bar.full.then(|| rect(0.0, y, ctx.w, FULL))
}
/// Is an island part of that, with nothing of its own behind it? What is higher or stands beside the bar is not.
pub fn bare(st: &State, i: Island, r: Rect) -> bool {
    st.cfg.bar.full && r.h <= bar::H && !(i == Island::Pill && st.pill_floats())
}
/// As on the bar of Windows: the apps in the middle, what comes before them on the left and the rest on the right.
/// The search stays with the apps when it is next to them.
fn spread(items: &[Item<Island>], w: f32, margin: f32) -> Vec<Placed<Island>> {
    let near = |i: Option<&Item<Island>>| i.is_some_and(|i| i.kind == Island::Search);
    let Some(at) = items.iter().position(|i| i.kind == Island::Apps) else { return row(items, w, GAP) };
    let from = if at > 0 && near(items.get(at - 1)) { at - 1 } else { at };
    let to = if near(items.get(at + 1)) { at + 2 } else { at + 1 };
    let gap = |v: &[Item<Island>], n: usize| if v[n].w == bar::SIGN && v.get(n + 1).is_some_and(|i| i.w == bar::SIGN) { 0.0 } else { GAP };
    let wide = |v: &[Item<Island>]| (0..v.len()).map(|n| v[n].w + gap(v, n)).sum::<f32>();
    let (left, mid, right) = (&items[..from], &items[from..to], &items[to..]);
    let end = w - margin - wide(right);
    let x = ((w - wide(mid) + GAP) / 2.0).min(end - wide(mid)).max(margin + wide(left)).round();
    let mut out = vec![];
    for (part, mut x) in [(left, margin), (mid, x), (right, (end + GAP).round())] {
        for (n, i) in part.iter().enumerate() {
            out.push(Placed { kind: i.kind, x, w: i.w });
            x += i.w + gap(part, n);
        }
    }
    out
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let order = &st.cfg.bar.order;
    let (edge, full) = (margin(st), st.cfg.bar.full);
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed.
    // Nor is there an island for music when nothing plays, or a pill that has nothing to say.
    let opens = grown.is_some_and(|g| g.0 == Island::Pill);
    let passing = items.iter().find(|i| i.kind == Island::Pill).map(|i| i.w).filter(|_| st.pill_floats() && !opens);
    items.retain(|i| match i.kind {
        Island::Pill => opens || passing.is_none() && i.w > 0.0,
        // An open player stays when the song is over.
        Island::Music => i.w > 0.0 || grown.is_some_and(|g| g.0 == Island::Music),
        Island::Tray | Island::Discord => i.w > 0.0,
        _ => true,
    });
    // The apps take what the others leave.
    let n = st.tasks_on(ctx.monitor).len();
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
        let (least, room) = (10.0 + bar::SLOT, ctx.w - edge * 2.0 - others);
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed() && grown.is_none_or(|g| g.0 != i.kind)).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    // At the end of the row, the button for the desktop goes to the corner, where Windows has its own. The rest stays in the middle.
    let corner = items.pop_if(|i| i.kind == Island::ShowDesktop && !full).map(|i| Placed { kind: i.kind, x: (ctx.w - MARGIN - i.w).floor(), w: i.w });
    let mut placed = if full { spread(&items, ctx.w, edge) } else { row(&items, ctx.w, GAP) };
    let corner = corner.filter(|c| {
        let room = placed.last().is_none_or(|p| p.x + p.w + GAP <= c.x);
        if !room {
            items.push(Item { kind: c.kind, w: c.w });
            placed = row(&items, ctx.w, GAP);
        }
        room
    });
    if let Some((i, s)) = grown {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        placed = grow(&placed, i, s.0, hold, ctx.w, GAP, MARGIN);
    }
    // Like everything next to a panel, it leaves when there is no room for both.
    placed.extend(corner.filter(|c| placed.last().is_none_or(|p| p.x + p.w + GAP <= c.x)));
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let line = if bottom { ctx.h - edge - bar::PILL_H / 2.0 } else { edge + bar::PILL_H / 2.0 };
    let place = |p: Placed<Island>| {
        let rest = if p.kind == Island::Pill { bar::PILL_H } else { bar::H };
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::pill_height(st),
            _ => bar::H,
        };
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    let mut all: Vec<_> = placed.into_iter().map(place).collect();
    if let Some(w) = passing {
        let h = bar::pill_height(st);
        let away = bar::H / 2.0 + GAP + if full { edge } else { 0.0 };
        let mut r = rect(((ctx.w - w) / 2.0).round(), if bottom { line - away - h } else { line + away }, w, h);
        // Beside an open panel, not behind it.
        if let Some((_, p)) = grown.and_then(|g| all.iter().find(|p| p.0 == g.0)).filter(|(_, p)| p.x < r.right() + GAP && r.x < p.right() + GAP) {
            let left = p.x - GAP - w;
            r.x = if left >= MARGIN { left } else { (p.right() + GAP).min(ctx.w - MARGIN - w) };
        }
        all.push((Island::Pill, r));
    }
    all
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    let inset = margin(st) + if st.pill_floats() { bar::H } else { bar::pill_height(st) }.max(reach(st) - margin(st)) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// The start menu. Over a bar in one piece it is in the middle of the screen, wherever its button is.
pub fn start(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let from = if st.cfg.bar.full { rect(0.0, from.y, ctx.w, from.h) } else { from };
    popover(st, ctx, from, size)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let bottom = ctx.h - reach(st);
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(bottom + 3.0) - gap - s.1 } else { from.bottom().max(reach(st) - 3.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    if if bottom { y > ctx.h - strip(st) } else { y < strip(st) } {
        return above(st, ctx, rect(x, if bottom { ctx.h - strip(st) } else { strip(st) }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// At the foot of the screen, above the bar if that is there.
pub fn foot(st: &State, ctx: Ctx, s: (f32, f32)) -> Rect {
    let bar = if st.cfg.bar.edge == Edge::Bottom { reach(st) + 14.0 } else { MARGIN + 14.0 };
    rect(((ctx.w - s.0) / 2.0).round(), (ctx.h - bar - s.1).max(MARGIN).round(), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

/// Where a window of ours has been put, but never out of reach.
pub fn put(ctx: Ctx, s: (f32, f32), x: f32, y: f32) -> Rect {
    let keep = |v: f32, room: f32| v.min(room - MARGIN).max(MARGIN).round();
    rect(keep(x, ctx.w - s.0), keep(y, ctx.h - s.1), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_window_stays_within_reach() {
        let (ctx, _) = screen(1600.0, 900.0);
        let at = |x, y| (put(ctx, (1000.0, 620.0), x, y).x, put(ctx, (1000.0, 620.0), x, y).y);
        assert_eq!(at(200.0, 100.0), (200.0, 100.0));
        assert_eq!(at(-500.0, -500.0), (MARGIN, MARGIN));
        assert_eq!(at(5000.0, 5000.0), (600.0 - MARGIN, 280.0 - MARGIN));
        // One larger than the screen still shows its beginning.
        assert_eq!(put(ctx, (1700.0, 950.0), 50.0, 50.0).x, MARGIN);
    }
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    fn sample() -> smooth_platform::media::Track {
        smooth_platform::media::Track {
            app: String::new(),
            title: "Song".into(),
            artist: String::new(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 0.0,
            at: std::time::Instant::now(),
            can_next: false,
            can_prev: false,
            can_seek: false,
            sources: 1,
        }
    }
    #[test]
    fn music_has_its_own_island_only_while_there_is_some() {
        use crate::state::Pill;
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let there = |st: &State, ctx: &mut Ctx| islands(st, &sh, ctx, None).iter().any(|(i, r)| *i == Island::Music && r.w > 0.0);
        assert!(!there(&st, &mut ctx));
        st.track = Some(sample());
        assert!(there(&st, &mut ctx) && st.pill() != Pill::Media);
        // It turns into the player where it stands, and that stays when the song is over.
        let place = |v: Vec<(Island, Rect)>| v.into_iter().find(|i| i.0 == Island::Music).unwrap().1;
        let small = place(islands(&st, &sh, &mut ctx, None));
        let track = st.track.take();
        for t in [track, None] {
            let playing = t.is_some();
            st.track = t;
            let v = islands(&st, &sh, &mut ctx, Some((Island::Music, (456.0, 182.0))));
            assert!(v.windows(2).all(|p| p[0].1.right() + GAP <= p[1].1.x));
            let r = place(v);
            assert_eq!((r.w, r.h, r.bottom()), (456.0, 182.0, small.bottom()));
            assert!(!playing || r.x <= small.x && r.right() >= small.right());
            if playing {
                continue;
            }
            assert!(!there(&st, &mut ctx));
        }
        st.track = Some(sample());
        st.cfg.bar.order.retain(|i| *i != Island::Music);
        assert!(!there(&st, &mut ctx) && st.pill() == Pill::Media);
    }
    /// The islands have one top and one bottom, whatever the pill shows at rest.
    #[test]
    fn all_islands_are_equally_high() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        for code in [false, true] {
            let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
            st.code = code.then(|| crate::state::Code { digits: "482913".into(), from: String::new(), until, copied: false });
            let v = islands(&st, &sh, &mut ctx, None);
            assert_eq!(v.iter().any(|i| i.0 == Island::Pill), code);
            assert!(v.iter().all(|(_, r)| (r.y, r.h) == (v[0].1.y, v[0].1.h)));
        }
    }
    #[test]
    fn what_passes_by_moves_nothing_on_the_bar() {
        let sh = shared();
        for edge in [Edge::Bottom, Edge::Top] {
            let (mut ctx, mut st) = screen(1920.0, 1080.0);
            st.cfg.bar.edge = edge;
            for grown in [None, Some((Island::Status, (456.0, 600.0)))] {
                st.volume_until = None;
                let still = islands(&st, &sh, &mut ctx, grown);
                st.volume_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(60));
                let mut v = islands(&st, &sh, &mut ctx, grown);
                let (i, r) = v.pop().unwrap();
                assert_eq!((i, &v), (Island::Pill, &still));
                assert!(r.y >= 0.0 && r.bottom() <= ctx.h);
                assert!(v.iter().all(|(_, o)| r.right() <= o.x || r.x >= o.right() || r.bottom() <= o.y || r.y >= o.bottom()));
            }
        }
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0))), Some((Island::Apps, (640.0, 700.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert_eq!(v.iter().any(|i| i.0 == Island::Pill), grown.is_some_and(|g| g.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    /// In one piece it goes from side to side, with the apps in the middle and everything else at the sides.
    #[test]
    fn a_full_bar_is_laid_out_like_the_one_of_windows() {
        let sh = shared();
        for (w, edge) in [(1920.0, Edge::Bottom), (2560.0, Edge::Top), (1080.0, Edge::Bottom), (800.0, Edge::Top)] {
            let (mut ctx, mut st) = screen(w, 1000.0);
            (st.cfg.bar.full, st.cfg.bar.edge) = (true, edge);
            st.cfg.bar.order = vec![Island::Memory, Island::Cpu, Island::Search, Island::Apps, Island::Pill, Island::Status, Island::ShowDesktop];
            let v = islands(&st, &sh, &mut ctx, None);
            let plate = plate(&st, ctx).unwrap();
            assert_eq!((plate.x, plate.w), (0.0, w));
            assert!(v.windows(2).all(|p| p[0].1.right() + GAP <= p[1].1.x + 1.0), "{v:?}");
            assert!(v.iter().all(|(i, r)| bare(&st, *i, *r) && r.x >= 4.0 && r.right() <= w - 3.0 && r.y == plate.y + 4.0 && r.bottom() == plate.bottom() - 4.0), "{v:?}");
            let at = |i| v.iter().find(|x| x.0 == i).map(|x| x.1);
            assert!((at(Island::ShowDesktop).unwrap().right() - (w - 4.0)).abs() <= 1.0);
            if w > 1900.0 {
                assert_eq!(at(Island::Memory).unwrap().x, 4.0);
                assert!((at(Island::Search).unwrap().x + at(Island::Apps).unwrap().right() - w).abs() <= 2.0);
            }
            // What passes by stands beside it, and panels too.
            st.volume_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(60));
            let (i, r) = islands(&st, &sh, &mut ctx, None).pop().unwrap();
            assert!(!bare(&st, i, r) && (r.bottom() <= plate.y || r.y >= plate.bottom()));
            let r = start(&st, ctx, at(Island::Memory).unwrap(), (700.0, 600.0));
            assert_eq!(r.cx(), w / 2.0);
            let r = popover(&st, ctx, at(Island::Status).unwrap(), (400.0, 500.0));
            assert!(r.bottom() + 10.0 <= plate.y || r.y >= plate.bottom() + 10.0);
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 10.0);
        }
    }
    #[test]
    fn the_button_for_the_desktop_goes_to_the_corner() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.4, 864.0);
        let before = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.order.push(Island::ShowDesktop);
        let mut after = islands(&st, &sh, &mut ctx, None);
        let (i, r) = after.pop().unwrap();
        assert_eq!((i, r.w, r.h), (Island::ShowDesktop, bar::H, bar::H));
        assert!((ctx.w - MARGIN - 1.0..=ctx.w - MARGIN).contains(&r.right()));
        assert_eq!(after, before, "the others do not make room for it");
        // It gives way to a panel that needs its place.
        for (w, stays) in [(300.0, true), (1500.0, false)] {
            let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, (w, 500.0))));
            assert_eq!(v.iter().any(|(i, _)| *i == Island::ShowDesktop), stays);
        }
        // Anywhere else, and without room to stand apart, it is one of the row.
        st.cfg.bar.order.rotate_right(1);
        let v = islands(&st, &sh, &mut ctx, None);
        assert_eq!((v[0].0, v[0].1.right() + GAP), (Island::ShowDesktop, v[1].1.x));
        st.cfg.bar.order.rotate_left(1);
        let w = before.last().unwrap().1.right() - before[0].1.x + 2.0 * MARGIN + GAP + bar::H;
        let v = islands(&st, &sh, &mut screen(w, 864.0).0, None);
        assert_eq!(v[v.len() - 2].1.right() + GAP, v[v.len() - 1].1.x);
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        // One that may stand apart from the row has a test of its own.
        st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| *i != Island::ShowDesktop).collect();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
