//! Trying a wallpaper on: a strip at the foot of the screen, and nothing in front of the picture.
use super::settings::{scene_name, small};
use crate::state::*;
use crate::ui::*;
use smooth_core::config::Scene;
use smooth_core::i18n::tr;
use smooth_core::rect;

const PAD: f32 = 16.0;
const HEAD: f32 = 36.0;
const GAP: f32 = 10.0;
const ARROW: f32 = 34.0;
const NAME: f32 = 24.0;

fn width(ctx: Ctx) -> f32 {
    1040.0f32.min(ctx.w - 24.0)
}
/// How many are next to each other.
pub fn shown(ctx: Ctx) -> usize {
    match width(ctx) {
        w if w >= 900.0 => 7,
        w if w >= 620.0 => 5,
        _ => 3,
    }
}
pub fn pages(ctx: Ctx) -> usize {
    Scene::ALL.len().div_ceil(shown(ctx))
}
/// The page a wallpaper is on.
pub fn page_of(ctx: Ctx, s: Scene) -> usize {
    Scene::ALL.iter().position(|x| *x == s).unwrap_or(0) / shown(ctx)
}
/// The one before or after it, round and round.
pub fn beside(s: Scene, by: isize) -> Scene {
    let i = Scene::ALL.iter().position(|x| *x == s).unwrap_or(0) as isize;
    Scene::ALL[(i + by).rem_euclid(Scene::ALL.len() as isize) as usize]
}
fn tile(ctx: Ctx) -> f32 {
    let n = shown(ctx) as f32;
    (width(ctx) - 2.0 * (PAD + ARROW) - GAP * (n - 1.0)) / n
}
pub fn size(ctx: Ctx) -> (f32, f32) {
    (width(ctx), (2.0 * PAD + HEAD + 14.0 + tile(ctx) * 9.0 / 16.0 + NAME).ceil())
}

pub fn draw(ui: &mut Ui) {
    let (st, c, ctx) = (ui.st, ui.c, ui.ctx);
    let Some(now) = st.trial else { return };
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(HEAD);
    a.cut_top(14.0);

    let keep = tr("Use this wallpaper");
    let w = ui.p.measure(keep, 13.0, 600) + 58.0;
    ui.button(head.cut_right(w), Some(g::CHECK), keep, Kind::Primary, Act::KeepWall);
    head.cut_right(8.0);
    let w = ui.p.measure(tr("Cancel"), 13.0, 600) + 36.0;
    ui.button(head.cut_right(w), None, tr("Cancel"), Kind::Normal, Act::Open(What::Settings(Page::Wall)));
    head.cut_right(12.0);
    let place = match st.wall_place().and_then(|n| st.displays.iter().position(|m| m.name == n)) {
        Some(i) => format!("{} · {} {}", tr("Preview"), tr("Display"), i + 1),
        None => tr("Preview").to_string(),
    };
    ui.text(scene_name(now), rect(head.x + 4.0, head.y - 1.0, head.w, 21.0), 15.0, 600, c.text);
    ui.text(&place, rect(head.x + 4.0, head.y + 20.0, head.w, 16.0), 11.5, 400, c.dim);

    let (n, all, page) = (shown(ctx), pages(ctx), st.wall_page.min(pages(ctx) - 1));
    let high = tile(ctx) * 9.0 / 16.0;
    for (r, glyph, label, to) in [(a.cut_left(ARROW), g::LEFT, tr("Previous"), page + all - 1), (a.cut_right(ARROW), g::RIGHT, tr("Next"), page + 1)] {
        ui.icon_button(rect(r.x, r.y, r.w, high).center(28.0, 44.0), glyph, label, Act::WallPage(to % all));
    }
    for (i, s) in Scene::ALL.iter().skip(page * n).take(n).enumerate() {
        let r = rect(a.x + i as f32 * (tile(ctx) + GAP), a.y, tile(ctx), high + NAME);
        let (on, shot) = (*s == now, rect(r.x, r.y, r.w, high));
        match if *s == Scene::Off { st.wallpaper.clone() } else { Some(small(st, *s)) } {
            Some(b) => ui.p.image(&b, shot, 10.0, 1.0),
            None => ui.p.fill(shot, 10.0, c.card),
        }
        ui.p.stroke(shot, 10.0, 1.0, c.line);
        if on {
            ui.out.ring = Some((shot.inset(-3.0, -3.0), 13.0));
        }
        ui.center(scene_name(*s), rect(r.x, r.bottom() - NAME + 6.0, r.w, 18.0), 11.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        ui.spot(shot, scene_name(*s), 10.0, Act::TryWall(*s)).role = Role::Radio(on);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_wallpaper_is_on_one_page_and_fits() {
        for w in [500.0, 800.0, 1366.0, 2560.0] {
            let ctx = Ctx { apps: 0, monitor: 0, w, h: 800.0 };
            assert!(size(ctx).0 < w && size(ctx).1 < 240.0, "{w}: {:?}", size(ctx));
            assert!(Scene::ALL.iter().all(|s| page_of(ctx, *s) < pages(ctx)));
            assert_eq!(page_of(ctx, Scene::ALL[shown(ctx)]), 1);
        }
        let (first, last) = (Scene::ALL[0], Scene::ALL[Scene::ALL.len() - 1]);
        assert_eq!((beside(first, -1), beside(last, 1)), (last, first));
    }
}
