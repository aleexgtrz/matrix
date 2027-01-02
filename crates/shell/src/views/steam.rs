//! The games of Steam, by their pictures. A click plays one.
use crate::icons::CASE;
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::steam::Game;
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
const TITLE: f32 = 36.0;
const ACROSS: usize = 4;
const GAP: f32 = 12.0;
/// A picture, as Steam has them: two to three.
const COVER: (f32, f32) = (82.0, 123.0);
const ROW: f32 = COVER.1 + 32.0;
/// Half a row says that there is more.
const ROWS: f32 = 2.5;

fn games(st: &State) -> &[Game] {
    st.steam.as_ref().and_then(|l| l.as_ref()).map_or(&[], |l| &l.games)
}
fn height(st: &State) -> f32 {
    games(st).len().div_ceil(ACROSS) as f32 * ROW
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    // While it is still looking it is as tall as it will mostly be.
    let list = if st.steam.is_none() { ROWS * ROW } else { height(st).clamp(ROW, ROWS * ROW) };
    (2.0 * PAD + ACROSS as f32 * (COVER.0 + GAP) - GAP, (PAD + TITLE + list + 6.0).min(ctx.h - 90.0))
}

pub fn draw(ui: &mut Ui) {
    let c = ui.c;
    let mut a = ui.p.area().inset(PAD, 0.0);
    a.cut_top(PAD);
    let mut h = a.cut_top(TITLE);
    h.h = 24.0;
    a.cut_bottom(6.0);
    ui.text("STEAM", h, 13.5, 600, c.text);
    match &ui.st.steam {
        None => return,
        Some(None) => return ui.empty(a, g::GAMEPAD, tr("Steam is not installed"), ""),
        Some(Some(l)) if l.games.is_empty() => ui.empty(a, g::GAMEPAD, tr("Nothing here yet"), ""),
        Some(Some(_)) => ui.out.body = Some((a.inset(-4.0, 0.0), height(ui.st))),
    }
    ui.icon_button(rect(h.right() - 26.0, h.y - 3.0, 30.0, 30.0), g::APPS, tr("Library"), Act::Url("steam://open/games".into()));
}

/// Steam counts in hours, and so do those who play.
fn hours(minutes: i64) -> String {
    match minutes {
        ..=0 => String::new(),
        1..60 => smooth_core::i18n::span(minutes * 60),
        m => smooth_core::i18n::hours(m / 60),
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let running = st.steam.iter().flatten().find_map(|l| l.running);
    let a = ui.p.area().inset(4.0, 0.0);
    for (n, game) in games(st).iter().enumerate() {
        let r = rect(a.x + (n % ACROSS) as f32 * (COVER.0 + GAP), a.y + (n / ACROSS) as f32 * ROW, COVER.0, COVER.1);
        let under = rect(r.x, r.bottom() + 5.0, r.w, 16.0);
        let played = hours(game.minutes);
        // Some that are no longer here have left only their picture, which says the name.
        let label = if game.name.is_empty() { "Steam" } else { &game.name };
        let s = ui.spot(r.inset(-4.0, -4.0), label, 12.0, Act::Url(format!("steam://rungameid/{}", game.id)));
        s.detail = if game.installed { played.clone() } else { format!("{played} · {}", tr("Not installed")).trim_start_matches(" · ").into() };
        s.tip = (!game.name.is_empty()).then(|| game.name.clone());
        if !ui.p.sees(Rect { h: ROW, ..r }) {
            continue;
        }
        let much = if game.installed { 1.0 } else { 0.4 };
        match game.cover.as_ref().and_then(|p| st.icon(&format!("{CASE}{p}"))) {
            Some(b) => ui.p.image(&b, r, 8.0, much),
            None => {
                ui.p.fill(r, 8.0, c.track);
                ui.center(&game.name, r.inset(6.0, 0.0), 11.5, 600, if game.installed { c.text } else { c.faint });
            }
        }
        if running == Some(game.id) {
            ui.p.circle(under.x + 4.0, under.cy(), 3.0, c.accent);
            ui.text(&played, rect(under.x + 12.0, under.y, under.w - 12.0, under.h), 11.5, 400, c.text);
        } else {
            ui.text(&played, under, 11.5, 400, if game.installed { c.dim } else { c.faint });
        }
    }
}
