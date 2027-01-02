//! The games on this computer, by their pictures. The latest one stands on top, what is not installed below the others.
use crate::icons::CASE;
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_core::games::{Game, Start, Store};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
const TITLE: f32 = 36.0;
const WIDE: f32 = ACROSS as f32 * (COVER.0 + GAP) - GAP;
const TAB: f32 = 30.0;
const ACROSS: usize = 4;
const GAP: f32 = 12.0;
/// A picture, as Steam has them: two to three.
const COVER: (f32, f32) = (82.0, 123.0);
const ROW: f32 = COVER.1 + 48.0;
/// Half a row says that there is more.
const ROWS: f32 = 1.5;
/// The words over what is not installed.
const HEAD: f32 = 32.0;
/// The latest one, and what lies between it and the others.
const FIRST: (f32, f32) = (112.0, 168.0);
const BELOW: f32 = 20.0;

pub fn game<'a>(st: &'a State, key: &str) -> Option<&'a Game> {
    st.games.as_ref()?.games.iter().find(|g| g.key == key)
}
/// The launchers that have a game here.
fn stores(st: &State) -> Vec<Store> {
    let has = |s: &Store| st.games.iter().flat_map(|l| &l.games).any(|g| g.store == *s);
    Store::ALL.into_iter().filter(has).collect()
}
/// The chosen launcher, as long as it has a game.
fn shop(st: &State, stores: &[Store]) -> Option<Store> {
    st.shop.filter(|s| stores.len() > 1 && stores.contains(s))
}

struct Shown<'a> {
    stores: Vec<Store>,
    /// The one that runs or ran last.
    first: Option<&'a Game>,
    others: Vec<&'a Game>,
    missing: Vec<&'a Game>,
}
impl<'a> Shown<'a> {
    fn new(st: &'a State) -> Self {
        Self::found(st, &st.query(Field::Games))
    }
    /// What goes by something like `q`, the best first. In a search none stands out.
    fn found(st: &'a State, q: &str) -> Self {
        let stores = stores(st);
        let shop = shop(st, &stores);
        let all = st.games.iter().flat_map(|l| &l.games).filter(|g| shop.is_none_or(|s| g.store == s));
        let (mut others, missing): (Vec<_>, Vec<_>) = all.partition(|g| g.installed);
        if !q.trim().is_empty() {
            let find = |all: Vec<&'a Game>| {
                let mut all: Vec<_> = all.into_iter().filter_map(|g| Some((smooth_core::search::score(q, &g.name)?, g))).collect();
                all.sort_by_key(|g| std::cmp::Reverse(g.0));
                all.into_iter().map(|g| g.1).collect()
            };
            return Shown { stores, first: None, others: find(others), missing: find(missing) };
        }
        let first = st.playing.as_ref().and_then(|(key, _)| others.iter().position(|g| g.key == *key)).unwrap_or(0);
        let first = (!others.is_empty()).then(|| others.remove(first));
        Shown { stores, first, others, missing }
    }
    fn empty(&self) -> bool {
        self.first.is_none() && self.others.is_empty() && self.missing.is_empty()
    }
    /// Where those begin that are not installed.
    fn here(&self) -> f32 {
        self.others.len().div_ceil(ACROSS) as f32 * ROW
    }
    fn height(&self) -> f32 {
        let head = if self.missing.is_empty() { 0.0 } else { HEAD };
        self.here() + head + self.missing.len().div_ceil(ACROSS) as f32 * ROW
    }
    /// What can be seen of them at once.
    fn window(&self) -> f32 {
        let head = if self.others.is_empty() { HEAD } else { 0.0 };
        let top = if self.first.is_none() { FIRST.1 + BELOW } else { 0.0 };
        self.height().min(ROWS * ROW + head + top)
    }
}

/// What Enter plays: the best of a search, if it can be played at once.
pub fn best(st: &State) -> Option<Act> {
    (!st.query(Field::Games).trim().is_empty()).then(|| Shown::new(st).others.first().map(|g| play(g)))?
}

/// As tall as without a search, or it would jump with every letter.
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let s = Shown::found(st, "");
    let inside = if st.games.is_none() {
        // While it is still looking it is as tall as it will mostly be.
        FIRST.1 + BELOW + ROWS * ROW
    } else if s.empty() {
        ROW
    } else {
        let first = if s.first.is_some() { FIRST.1 } else { 0.0 };
        let list = s.window();
        first + if list == 0.0 { PAD - 6.0 } else { list + if first > 0.0 { BELOW } else { 0.0 } }
    };
    let rows = if s.stores.len() > 1 { TAB + 8.0 } else { 0.0 };
    (2.0 * PAD + WIDE, (PAD + TITLE + rows + inside + 6.0).min(ctx.h - 90.0))
}
/// All, and each launcher. With a single one there is nothing to choose.
fn tabs(ui: &mut Ui, stores: &[Store], a: Rect) {
    let chosen = shop(ui.st, stores);
    let all: Vec<Option<Store>> = std::iter::once(None).chain(stores.iter().copied().map(Some)).collect();
    // Somebody with all of them has to do with smaller words.
    let size = if all.len() > 7 { 11.0 } else { 13.0 };
    let wide: Vec<f32> = all.iter().map(|s| ui.p.measure(label(*s), size, 600).ceil()).collect();
    let pad = ((a.w + 20.0 - wide.iter().sum::<f32>()) / all.len() as f32).clamp(4.0, 20.0);
    // The words, not their buttons, stand below the title.
    let mut line = rect(a.x - pad / 2.0, a.y - 4.0, a.w + pad, TAB);
    for (s, w) in all.into_iter().zip(wide) {
        let (r, on) = (line.cut_left(w + pad), s == chosen);
        ui.center(label(s), r, size, if on { 600 } else { 400 }, if on { ui.c.text } else { ui.c.dim });
        ui.spot(r, label(s), 10.0, Act::Shop(s)).role = Role::Radio(on);
    }
}
fn label(s: Option<Store>) -> &'static str {
    s.map_or(tr("All"), Store::name)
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
    match &game.start {
        Start::Link(to) => Act::Url(to.clone()),
        Start::Program(exe, args) => Act::Jump(exe.clone(), args.clone()),
        Start::App(id) => Act::Launch(id.clone()),
    }
}
/// Its picture, or else its icon on a card of the same shape.
pub fn picture(ui: &Ui, game: &Game, r: Rect, radius: f32, much: f32) {
    if let Some(p) = &game.cover {
        match ui.st.icon(&format!("{CASE}{p}")) {
            Some(b) => ui.p.image(&b, r, radius, much),
            None => ui.p.fill(r, radius, ui.c.track),
        }
        return;
    }
    let side = (r.w * 0.55).round();
    match ui.st.icon(&game.icon).filter(|_| !game.icon.is_empty()) {
        Some(b) => {
            let rgba: Vec<u8> = b.bgra.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
            ui.p.fill(r, radius, smooth_core::color::accent(&rgba).map_or(ui.c.track, |t| t.alpha(0.25 * much)));
            ui.p.image_fit(&b, r.center(side, side), much);
        }
        None => {
            ui.p.fill(r, radius, ui.c.track);
            ui.p.icon(g::GAMEPAD, r, 20.0, ui.c.faint);
        }
    }
}

pub fn draw(ui: &mut Ui) {
    let st = ui.st;
    let mut a = ui.p.area().inset(PAD, 0.0);
    a.cut_top(PAD);
    let mut h = a.cut_top(TITLE);
    h.h = 24.0;
    a.cut_bottom(6.0);
    if st.games.is_none() {
        return;
    }
    let s = Shown::new(st);
    if shop(st, &s.stores).or((s.stores.len() == 1).then(|| s.stores[0])) == Some(Store::Steam) {
        ui.icon_button(h.cut_right(30.0).offset(4.0, 0.0).center(30.0, 30.0), g::APPS, tr("Library"), Act::Url("steam://open/games".into()));
    }
    // The sign, not the field, stands above the rest.
    ui.bare_field(rect(h.x - 15.0, h.y - 4.0, h.w + 15.0, 32.0), Field::Games, tr("Search your games"), Some(g::SEARCH), 14.0);
    if s.stores.len() > 1 {
        let row = a.cut_top(TAB + 8.0);
        tabs(ui, &s.stores, row);
    }
    if s.empty() {
        let q = st.query(Field::Games);
        return if q.trim().is_empty() { ui.empty(a, g::GAMEPAD, tr("Nothing here yet"), "") } else { ui.empty(a, g::SEARCH, tr("Nothing found"), &q) };
    }
    if let Some(game) = s.first {
        first(ui, game, a.cut_top(FIRST.1));
        a.cut_top(BELOW);
    }
    if s.height() > 0.0 {
        ui.out.body = Some((a.inset(-4.0, 0.0), s.height()));
    }
}
fn first(ui: &mut Ui, game: &Game, top: Rect) {
    let (st, c) = (ui.st, ui.c);
    picture(ui, game, rect(top.x, top.y, FIRST.0, FIRST.1), 10.0, 1.0);
    let x = top.x + FIRST.0 + 18.0;
    let side = rect(x, top.y, top.right() - x, top.h);
    let style = TextStyle { size: 17.0, weight: 600, align: Align::Left, color: c.text, wrap: true };
    // Two lines of it, and no half of a third.
    let tall = ui.p.shared().measure(&game.name, 17.0, 600, Some(side.w)).1.min(46.0);
    ui.p.text(&game.name, rect(side.x, side.y + 4.0, side.w, tall + 1.0), style);
    let played = Some(hours(game.minutes)).filter(|h| !h.is_empty()).map(|h| tr("{} played").replace("{}", &h));
    let about = [Some(game.store.name().to_string()), played].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    ui.text(&about, rect(side.x, side.y + tall + 10.0, side.w, 18.0), 12.5, 400, c.dim);
    match st.playing.as_ref().filter(|(key, _)| *key == game.key) {
        Some((_, since)) => {
            let r = rect(side.x, side.bottom() - 26.0, side.w, 20.0);
            ui.p.circle(r.x + 4.0, r.cy(), 3.5, c.accent);
            ui.text(&format!("{} · {}", tr("Playing"), st.played(*since)), rect(r.x + 16.0, r.y, r.w - 16.0, r.h), 13.0, 600, c.text);
        }
        None => {
            let r = rect(side.x, side.bottom() - 36.0, 128.0_f32.min(side.w), 34.0);
            ui.button(r, Some(g::PLAY), tr("Play now"), Kind::Primary, play(game)).detail = game.name.clone();
        }
    }
}

pub fn body(ui: &mut Ui) {
    let c = ui.c;
    let a = ui.p.area().inset(4.0, 0.0);
    let s = Shown::new(ui.st);
    let here = s.here();
    grid(ui, &s.others, a);
    if !s.missing.is_empty() {
        ui.text(tr("Not installed"), rect(a.x, a.y + here, a.w, 20.0), 12.5, 600, c.dim);
        grid(ui, &s.missing, rect(a.x, a.y + here + HEAD, a.w, a.h));
    }
}
fn grid(ui: &mut Ui, games: &[&Game], a: Rect) {
    let c = ui.c;
    for (n, game) in games.iter().enumerate() {
        let r = rect(a.x + (n % ACROSS) as f32 * (COVER.0 + GAP), a.y + (n / ACROSS) as f32 * ROW, COVER.0, COVER.1);
        let played = hours(game.minutes);
        // Some that are no longer here have left only their picture, which says the name.
        let name = if game.name.is_empty() { game.store.name() } else { &game.name };
        let s = ui.spot(r.inset(-4.0, -4.0), name, 12.0, play(game));
        s.detail = [played.as_str(), if game.installed { "" } else { tr("Not installed") }].join(" · ").trim_matches([' ', '·']).into();
        // Most names are longer than their picture is wide.
        s.tip = (!game.name.is_empty()).then(|| game.name.clone());
        if !ui.p.sees(Rect { h: ROW, ..r }) {
            continue;
        }
        picture(ui, game, r, 8.0, if game.installed { 1.0 } else { 0.45 });
        let mut under = rect(r.x, r.bottom() + 6.0, r.w, 16.0);
        if !game.name.is_empty() {
            ui.text(&game.name, under, 11.5, 400, if game.installed { c.text } else { c.dim });
            under.y += 15.0;
        }
        ui.text(if played.is_empty() { game.store.name() } else { &played }, under, 11.5, 400, if game.installed { c.dim } else { c.faint });
    }
}
