//! What Spotify has, under the player: the lists, the library and a search.
use crate::icons::ART;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::Island;
use smooth_core::date::countdown;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::spotify::{Access, Cmd, Item, Kind as Sort, Trouble};

const PAD: f32 = 18.0;
/// The line with the three names, and what it stands apart from the keys.
const TABS: f32 = 34.0;
const GAP: f32 = 8.0;
/// The line under it: the field, or the name of what is open.
const HEAD: f32 = 44.0;
const ROW: f32 = 48.0;
const ROWS: f32 = 6.0;
const COVER_SIDE: f32 = 36.0;
/// The words of the song, in place of all that.
const WORDS: f32 = 238.0;

/// How tall the player is, without anything of Spotify.
pub fn player_height(st: &State) -> f32 {
    if st.track.as_ref().is_some_and(|t| t.duration > 0.0) {
        188.0
    } else {
        154.0
    }
}
/// Is there anything to offer? Only while Spotify plays, but what is open does not vanish between two songs.
fn here(st: &State) -> bool {
    st.music.shelf.is_some() || st.spotify_plays()
}
fn has_head(st: &State) -> bool {
    st.music.inside.is_some() || st.music.shelf == Some(Shelf::Search)
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let mut h = player_height(st);
    if super::home::reads(st) {
        return (420.0, (h + GAP + WORDS).min(ctx.h - 90.0));
    }
    if here(st) {
        h += GAP + TABS;
    }
    if st.music.shelf.is_some() {
        h += GAP + if has_head(st) { HEAD } else { 0.0 } + ROWS * ROW;
    }
    (420.0, h.min(ctx.h - 90.0))
}

/// The picture that belongs to something, whole and as it is.
fn art(ui: &Ui, i: &Item, r: Rect) {
    if !ui.p.sees(r) {
        return;
    }
    match i.picture.as_ref().and_then(|p| ui.st.icon(&format!("{ART}{p}"))) {
        Some(b) => {
            let k = (r.w / b.w as f32).min(r.h / b.h as f32);
            ui.p.image(&b, r.center(b.w as f32 * k, b.h as f32 * k), 4.0, 1.0);
        }
        None => {
            ui.p.fill(r, 4.0, ui.c.track);
            if i.kind == Sort::Liked {
                ui.p.icon(g::HEART, r, 15.0, ui.c.accent);
            }
        }
    }
}
fn name(i: &Item) -> &str {
    if i.kind == Sort::Liked {
        tr("Liked songs")
    } else {
        &i.name
    }
}
pub fn trouble(t: Trouble) -> &'static str {
    match t {
        Trouble::Offline => tr("Spotify does not answer"),
        Trouble::Busy => tr("Spotify asks to wait a moment"),
        Trouble::Closed => tr("Spotify does not share this"),
        Trouble::Premium => tr("That takes Spotify Premium"),
        Trouble::Silent => tr("Open Spotify first"),
        Trouble::Out => tr("Connect Spotify again"),
    }
}

/// Everything under the player. `a` is what is left of the panel.
pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, 0.0);
    a.cut_top(player_height(st) - PAD + GAP);
    a.cut_bottom(PAD - 6.0);
    if super::home::reads(st) {
        match super::home::words_height(st) {
            h if h > 0.0 => ui.out.body = Some((a, h)),
            _ => super::home::no_words(ui, a),
        }
        return;
    }
    if !here(st) {
        return;
    }
    let mut line = a.cut_top(TABS);
    // Theirs, and as they have drawn it: that is what they ask for.
    let sign = line.cut_left(24.0).center(22.0, 22.0);
    let app = st.apps.iter().find(|a| a.name == "Spotify").map(|a| a.id.clone()).or_else(|| st.track.as_ref().filter(|_| st.spotify_plays()).map(|t| t.app.clone()));
    if let Some(app) = app {
        if let Some(b) = st.icon(&app) {
            ui.p.image_fit(&b, sign, 1.0);
        }
        let s = ui.spot(sign, "Spotify", 11.0, Act::App(app));
        s.glow = None;
        s.tip = Some("Spotify".into());
    }
    line.cut_left(6.0);
    if st.music.access != Access::Given {
        let asking = st.music.access == Access::Asking;
        ui.text("Spotify", line.cut_left(ui.p.measure("Spotify", 13.0, 400) + 4.0), 13.0, 400, c.dim);
        let words = if asking { tr("Allow it in the browser") } else { tr("Connect") };
        let w = ui.p.measure(words, 13.0, 600) + 20.0;
        let r = line.cut_left(w);
        ui.center(words, r, 13.0, if asking { 400 } else { 600 }, if asking { c.dim } else { c.text });
        // Without a registration there is nobody to ask yet.
        let act = if st.cfg.accounts.spotify().is_some() { Act::Spotify(Cmd::Connect) } else { Act::Open(What::Settings(Page::Links)) };
        ui.spot(r, words, 10.0, act).detail = "Spotify".into();
        return;
    }
    for (shelf, words) in [(Shelf::Lists, tr("Lists")), (Shelf::Library, tr("Library")), (Shelf::Search, tr("Search"))] {
        let on = st.music.shelf == Some(shelf);
        let r = line.cut_left(ui.p.measure(words, 13.0, 600) + 20.0);
        ui.center(words, r, 13.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        ui.spot(r, words, 10.0, Act::Shelf(shelf)).role = Role::Radio(on);
    }
    if st.music.shelf.is_none() {
        return;
    }
    a.cut_top(GAP);
    if let Some(i) = &st.music.inside {
        let mut h = a.cut_top(HEAD);
        ui.icon_button(h.cut_left(32.0).center(32.0, 32.0), g::BACK, tr("Back"), Act::Inside(None));
        h.cut_left(6.0);
        if let Some(act) = all(st, i) {
            let r = h.cut_right(34.0).center(32.0, 32.0);
            ui.p.icon(g::PLAY, r, 17.0, c.accent);
            ui.spot(r, tr("Play"), 16.0, act).detail = name(i).into();
        }
        ui.text(name(i), h, 14.0, 600, c.text);
    } else if st.music.shelf == Some(Shelf::Search) {
        let h = a.cut_top(HEAD);
        ui.bare_field(rect(h.x - 12.0, h.y, h.w + 12.0, h.h), Field::Songs, tr("Songs, albums and lists"), Some(g::SEARCH), 14.0);
    }
    let a = a.inset(-8.0, 0.0);
    let Some(page) = &st.music.page else {
        if st.music.asked {
            ui.center(tr("One moment…"), a, 12.5, 400, c.faint);
        }
        return;
    };
    match (page.items.is_empty(), page.trouble) {
        (true, Some(t)) => ui.empty(a, g::HEADPHONES, trouble(t), ""),
        (true, None) => ui.empty(a, g::HEADPHONES, if st.music.shelf == Some(Shelf::Search) { tr("Nothing found") } else { tr("Nothing here yet") }, ""),
        _ => ui.out.body = Some((a, (page.items.len() + page.next.is_some() as usize) as f32 * ROW)),
    }
}

/// Play all of it. The saved songs are not a list to Spotify, so they are named one by one.
fn all(st: &State, i: &Item) -> Option<Act> {
    match i.kind {
        Sort::Liked => songs(st, 0),
        _ => Some(Act::Spotify(Cmd::Play(i.uri.clone(), None))),
    }
}
fn songs(st: &State, from: usize) -> Option<Act> {
    let v: Vec<_> = st.music.page.iter().flat_map(|p| &p.items).skip(from).filter(|i| i.kind == Sort::Song).take(50).map(|i| i.uri.clone()).collect();
    (!v.is_empty()).then_some(Act::Spotify(Cmd::Songs(v)))
}
/// What a click on one of them does: a song plays, with what comes after it, and everything else opens.
fn click(st: &State, i: &Item, n: usize) -> Act {
    match (&i.kind, &st.music.inside) {
        (Sort::Song, Some(l)) if l.kind == Sort::Liked => songs(st, n).unwrap_or(Act::None),
        (Sort::Song, Some(l)) => Act::Spotify(Cmd::Play(l.uri.clone(), Some(i.uri.clone()))),
        (Sort::Song, None) => Act::Spotify(Cmd::Songs(vec![i.uri.clone()])),
        _ => Act::Inside(Some(i.clone())),
    }
}

pub fn body(ui: &mut Ui) {
    if super::home::reads(ui.st) {
        return super::home::words(ui);
    }
    let (st, c) = (ui.st, ui.c);
    let Some(page) = &st.music.page else { return };
    let mut a = ui.p.area();
    let now = st.track.as_ref().filter(|_| st.spotify_plays()).map(|t| t.title.as_str());
    for (n, i) in page.items.iter().enumerate() {
        let r = a.cut_top(ROW);
        let s = ui.spot(r.inset(0.0, 1.0), name(i), 10.0, click(st, i, n));
        s.detail = i.about.clone();
        let mut q = r.inset(8.0, 0.0);
        art(ui, i, q.cut_left(COVER_SIDE).center(COVER_SIDE, COVER_SIDE));
        q.cut_left(12.0);
        if i.kind == Sort::Song {
            ui.right(&countdown(i.seconds), q.cut_right(44.0), 11.5, 400, c.faint);
        } else if i.kind != Sort::Liked {
            let b = q.cut_right(32.0).center(32.0, 32.0);
            ui.p.icon(g::PLAY, b, 14.0, c.dim);
            ui.spot(b, tr("Play"), 16.0, Act::Spotify(Cmd::Play(i.uri.clone(), None))).detail = name(i).into();
        }
        q.cut_right(8.0);
        if !ui.p.sees(r) {
            continue;
        }
        let col = if i.kind == Sort::Song && now == Some(i.name.as_str()) { c.accent } else { c.text };
        if i.about.is_empty() {
            ui.text(name(i), q, 13.0, 400, col);
        } else {
            ui.text(name(i), rect(q.x, q.cy() - 18.0, q.w, 18.0), 13.0, 400, col);
            ui.text(&i.about, rect(q.x, q.cy() + 1.0, q.w, 16.0), 11.5, 400, c.dim);
        }
    }
    if page.next.is_some() {
        let r = a.cut_top(ROW);
        let words = page.trouble.map_or(tr("Show more"), trouble);
        ui.center(words, r, 12.5, 600, c.dim);
        ui.spot(r.inset(0.0, 4.0), words, 10.0, Act::Spotify(Cmd::More));
    }
}

/// Is this where the lists are?
pub fn is(w: &What) -> bool {
    *w == What::Widget(Island::Music)
}
