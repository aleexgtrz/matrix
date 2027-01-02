//! The games of Steam that can be played now, by their pictures. The latest one stands on top.
use crate::icons::CASE;
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, Bitmap, TextStyle};
use smooth_core::i18n::tr;
use smooth_core::steam::Game;
use smooth_core::{rect, Rect};
use std::rc::Rc;

const PAD: f32 = 18.0;
const TITLE: f32 = 36.0;
const ACROSS: usize = 4;
const GAP: f32 = 12.0;
/// A picture, as Steam has them: two to three.
const COVER: (f32, f32) = (82.0, 123.0);
const ROW: f32 = COVER.1 + 48.0;
/// Half a row says that there is more.
const ROWS: f32 = 1.5;
/// The latest one, and what lies between it and the others.
const FIRST: (f32, f32) = (112.0, 168.0);
const BELOW: f32 = 20.0;

pub fn game(st: &State, id: u32) -> Option<&Game> {
    st.steam.as_ref()?.as_ref()?.games.iter().find(|g| g.id == id)
}
pub fn cover(st: &State, id: u32) -> Option<Rc<Bitmap>> {
    st.icon(&format!("{CASE}{}", game(st, id)?.cover.as_ref()?))
}
/// The one that runs or ran last, and the others. What is not installed is in the library of Steam.
fn games(st: &State) -> (Option<&Game>, Vec<&Game>) {
    let mut all: Vec<&Game> = st.steam.iter().flatten().flat_map(|l| &l.games).filter(|g| g.installed).collect();
    let first = st.playing().and_then(|(id, _)| all.iter().position(|g| g.id == id)).unwrap_or(0);
    let first = (!all.is_empty()).then(|| all.remove(first));
    (first, all)
}
fn height(others: usize) -> f32 {
    others.div_ceil(ACROSS) as f32 * ROW
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let (first, others) = games(st);
    let inside = match first {
        // While it is still looking it is as tall as it will mostly be.
        None if st.steam.is_none() => FIRST.1 + BELOW + ROWS * ROW,
        None => ROW,
        Some(_) if others.is_empty() => FIRST.1 + PAD - 6.0,
        Some(_) => FIRST.1 + BELOW + height(others.len()).min(ROWS * ROW),
    };
    (2.0 * PAD + ACROSS as f32 * (COVER.0 + GAP) - GAP, (PAD + TITLE + inside + 6.0).min(ctx.h - 90.0))
}

/// Steam counts in hours, and so do those who play.
fn hours(minutes: i64) -> String {
    match minutes {
        ..=0 => String::new(),
        1..60 => smooth_core::i18n::span(minutes * 60),
        m => smooth_core::i18n::hours(m / 60),
    }
}
fn play(game: &Game) -> Act {
    Act::Url(format!("steam://rungameid/{}", game.id))
}
/// Without a picture there is at least the name.
fn picture(ui: &Ui, game: &Game, r: Rect, radius: f32) {
    match cover(ui.st, game.id) {
        Some(b) => ui.p.image(&b, r, radius, 1.0),
        None => {
            ui.p.fill(r, radius, ui.c.track);
            ui.p.icon(g::GAMEPAD, r, 20.0, ui.c.faint);
        }
    }
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, 0.0);
    a.cut_top(PAD);
    let mut h = a.cut_top(TITLE);
    h.h = 24.0;
    a.cut_bottom(6.0);
    ui.text("STEAM", h, 13.5, 600, c.text);
    match &st.steam {
        None => return,
        Some(None) => return ui.empty(a, g::GAMEPAD, tr("Steam is not installed"), ""),
        Some(Some(_)) => {}
    }
    ui.icon_button(rect(h.right() - 26.0, h.y - 3.0, 30.0, 30.0), g::APPS, tr("Library"), Act::Url("steam://open/games".into()));
    let (first, others) = games(st);
    let Some(game) = first else { return ui.empty(a, g::GAMEPAD, tr("Nothing here yet"), "") };
    let top = a.cut_top(FIRST.1);
    picture(ui, game, rect(top.x, top.y, FIRST.0, FIRST.1), 10.0);
    let x = top.x + FIRST.0 + 18.0;
    let side = rect(x, top.y, top.right() - x, top.h);
    let style = TextStyle { size: 17.0, weight: 600, align: Align::Left, color: c.text, wrap: true };
    // Two lines of it, and no half of a third.
    let tall = ui.p.shared().measure(&game.name, 17.0, 600, Some(side.w)).1.min(46.0);
    ui.p.text(&game.name, rect(side.x, side.y + 4.0, side.w, tall + 1.0), style);
    let under = rect(side.x, side.y + tall + 10.0, side.w, 18.0);
    if !hours(game.minutes).is_empty() {
        ui.text(&tr("{} played").replace("{}", &hours(game.minutes)), under, 12.5, 400, c.dim);
    }
    match st.playing().filter(|(id, _)| *id == game.id) {
        Some((_, since)) => {
            let r = rect(side.x, side.bottom() - 26.0, side.w, 20.0);
            ui.p.circle(r.x + 4.0, r.cy(), 3.5, c.accent);
            ui.text(&format!("{} · {}", tr("Playing"), st.played(since)), rect(r.x + 16.0, r.y, r.w - 16.0, r.h), 13.0, 600, c.text);
        }
        None => {
            let r = rect(side.x, side.bottom() - 36.0, 128.0_f32.min(side.w), 34.0);
            ui.button(r, Some(g::PLAY), tr("Play now"), Kind::Primary, play(game)).detail = game.name.clone();
        }
    }
    if !others.is_empty() {
        a.cut_top(BELOW);
        ui.out.body = Some((a.inset(-4.0, 0.0), height(others.len())));
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let a = ui.p.area().inset(4.0, 0.0);
    for (n, game) in games(st).1.into_iter().enumerate() {
        let r = rect(a.x + (n % ACROSS) as f32 * (COVER.0 + GAP), a.y + (n / ACROSS) as f32 * ROW, COVER.0, COVER.1);
        let played = hours(game.minutes);
        let s = ui.spot(r.inset(-4.0, -4.0), &game.name, 12.0, play(game));
        s.detail = played.clone();
        // Most names are longer than their picture is wide.
        s.tip = Some(game.name.clone());
        if !ui.p.sees(Rect { h: ROW, ..r }) {
            continue;
        }
        picture(ui, game, r, 8.0);
        ui.text(&game.name, rect(r.x, r.bottom() + 6.0, r.w, 16.0), 11.5, 400, c.text);
        ui.text(&played, rect(r.x, r.bottom() + 21.0, r.w, 16.0), 11.5, 400, c.dim);
    }
}
