//! What was copied: the list under Win+V, and the card of a screenshot that was just taken.
use super::home::ago;
use crate::icons::BIG;
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::{pair, plural, tr};
use smooth_core::stash::{StashItem, StashKind};
use smooth_core::{rect, Rect};

const PAD: f32 = 14.0;
const TOP: f32 = 40.0;
const ROW: f32 = 52.0;
const HEAD: f32 = 28.0;
/// How many rows are in view, which is how far Page Up and Page Down go.
pub const PAGE: usize = 8;

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    // By all there is, so that it stays as it is during a search.
    let rows = st.stash.items.len().clamp(4, PAGE) as f32;
    (400.0f32.min(ctx.w - 24.0), (2.0 * PAD + TOP + 8.0 + rows * ROW).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let st = ui.st;
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut top = a.cut_top(TOP);
    // What is kept for good stays, so there has to be something else to clear.
    if st.clips.iter().any(|id| st.stash.get(*id).is_some_and(|i| !i.pinned)) {
        let clear = tr("Clear everything");
        // Without words on it, it says them when pointed at.
        ui.icon_button(top.cut_right(TOP).center(32.0, 32.0), g::DELETE, clear, Act::StashClear).tip = Some(clear.to_string());
    }
    ui.bare_field(rect(top.x - 6.0, top.y, top.w + 6.0, top.h), Field::Clips, tr("Search what you copied"), Some(g::SEARCH), 14.0);
    a.cut_top(8.0);
    if st.clips.is_empty() {
        let q = st.query(Field::Clips);
        if !q.trim().is_empty() {
            return ui.empty(a, g::SEARCH, tr("Nothing found"), &q);
        }
        if !st.cfg.feeds.clipboard {
            ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::STASH, tr("What you copy is not remembered"), tr("You decide that in the settings, under Privacy"));
            ui.button(a.cut_bottom(32.0).center(240.0, 32.0), Some(g::SETTINGS), tr("Matrix settings"), Kind::Normal, Act::Open(What::Settings(Page::Privacy)));
            return;
        }
        return ui.empty(a, g::STASH, tr("Nothing here yet"), tr("What you copy waits here for you"));
    }
    let pins = pins(st);
    ui.out.body = Some((a, st.clips.len() as f32 * ROW + if pins > 0 { HEAD * if pins < st.clips.len() { 2.0 } else { 1.0 } } else { 0.0 }));
}

/// How many of those in the list are kept for good; they come first.
fn pins(st: &State) -> usize {
    st.clips.iter().take_while(|id| st.stash.get(**id).is_some_and(|i| i.pinned)).count()
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let pins = pins(st);
    let mut chosen = None;
    for (n, id) in st.clips.iter().enumerate() {
        if pins > 0 && (n == 0 || n == pins) {
            ui.text(if n == 0 { tr("Kept") } else { tr("Recent") }, a.cut_top(HEAD).inset(12.0, 0.0), 12.0, 600, c.faint);
        }
        let r = a.cut_top(ROW);
        if let Some(i) = st.stash.get(*id) {
            row(ui, i, r, n);
            if n == st.selected {
                chosen = Some((i, r));
            }
        }
    }
    // After all rows, so that no row changes its place among the others when the pointer chooses another one.
    if let Some((i, r)) = chosen {
        actions(ui, i, r.inset(2.0, 1.5));
    }
}

/// Room at the end of the chosen row for what can be done with it.
const ACTIONS: f32 = 2.0 * 32.0;
/// The two things done most, besides pasting. All the others are a right click away.
fn actions(ui: &mut Ui, i: &StashItem, q: Rect) {
    let mut r = q.inset(8.0, 0.0);
    let pin = if i.pinned { (g::UNPIN, tr("Unpin")) } else { (g::PIN, tr("Keep")) };
    for (glyph, label, act) in [(g::DELETE, tr("Delete"), Act::StashDelete(i.id)), (pin.0, pin.1, Act::StashPin(i.id))] {
        ui.icon_button(r.cut_right(32.0).center(30.0, 30.0), glyph, label, act).tip = Some(label.into());
    }
}

/// One copied thing: a picture is itself, a text its first line. Beside it only how long ago that was.
fn row(ui: &mut Ui, i: &StashItem, r: Rect, n: usize) {
    let (st, c) = (ui.st, ui.c);
    let q = r.inset(2.0, 1.5);
    let on = n == st.selected;
    if on {
        ui.out.ring = Some((q, 12.0));
    }
    let when = ago(st, i.at);
    let more = [title(i), about(i), when.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
    let s = ui.spot(q, &more, 12.0, Act::Paste(i.id));
    s.role = Role::Radio(on);
    s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
    s.take = Some(i.id);
    if !ui.p.sees(q) {
        return;
    }
    let mut r = q.inset(10.0, 0.0);
    if on {
        r.cut_right(ACTIONS);
    } else {
        let w = ui.p.measure(&when, 11.5, 400) + 4.0;
        ui.right(&when, r.cut_right(w), 11.5, 400, c.faint);
        r.cut_right(10.0);
    }
    if matches!(i.kind, StashKind::Image(_)) {
        match i.face().and_then(|p| st.icon(&format!("preview:{p}"))) {
            Some(b) => {
                let (w, h) = (b.w as f32, b.h as f32);
                let k = (r.w.min(220.0) / w).min((r.h - 11.0) / h).min(1.0);
                let pic = rect(r.x, r.cy() - h * k / 2.0, w * k, h * k);
                let round = 6.0f32.min(pic.h / 4.0);
                ui.p.image(&b, pic, round, 1.0);
                ui.p.stroke(pic, round, 1.0, c.line);
            }
            None => ui.text(&title(i), r, 13.0, 400, c.dim),
        }
        return;
    }
    // Only what says something: a colour, the icon of a file.
    let sign = matches!(i.kind, StashKind::Text(_)).then(|| i.color()).flatten();
    if let Some(col) = sign {
        let s = r.cut_left(20.0).center(20.0, 20.0);
        ui.p.fill(s, 6.0, col);
        ui.p.stroke(s, 6.0, 1.0, c.line);
        r.cut_left(10.0);
    } else if let StashKind::Files(f) = &i.kind {
        ui.picture(&IconRef::File(f.first().cloned().unwrap_or_default()), r.cut_left(26.0).center(26.0, 26.0));
        r.cut_left(10.0);
    }
    ui.p.verbatim(|| ui.text(&title(i), r, 13.0, 400, c.text));
}

fn base(path: &str) -> &str {
    path.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next().unwrap_or(path)
}
/// What a copied thing is called.
pub fn title(i: &StashItem) -> String {
    match &i.kind {
        StashKind::Text(_) => match i.link() {
            Some(l) => l.split_once("://").map_or(l, |x| x.1).trim_start_matches("www.").trim_end_matches('/').to_string(),
            None => i.line(),
        },
        StashKind::Files(f) => {
            let first = f.first().map(|f| base(f)).unwrap_or_default();
            if f.len() > 1 {
                format!("{first} +{}", f.len() - 1)
            } else {
                first.to_string()
            }
        }
        StashKind::Image(_) if i.shot() => tr("Screenshot").into(),
        StashKind::Image(_) => tr("Picture").into(),
        StashKind::Code { code, .. } => super::bar::spaced(code),
    }
}
/// A few words more.
pub fn about(i: &StashItem) -> String {
    match &i.kind {
        StashKind::Image(_) => i.picture.map_or(String::new(), |p| smooth_core::i18n::together(format!("{} × {}", p.w, p.h))),
        StashKind::Code { from, .. } => tr("Code from {}").replace("{}", from),
        StashKind::Text(t) => match t.chars().filter(|c| !c.is_whitespace()).count() {
            n if n > 60 && i.link().is_none() => plural(n as u64, "character", "characters"),
            _ => String::new(),
        },
        StashKind::Files(f) => f.first().and_then(|f| f.rsplit_once(['\\', '/'])).map(|(dir, _)| base(dir).to_string()).unwrap_or_default(),
    }
}
/// What hangs on the pointer when it is dragged: itself, its icon, its colour, or a sign.
pub fn tile(ui: &Ui, i: &StashItem, r: Rect, radius: f32) {
    let c = ui.c;
    if !ui.p.sees(r) {
        return;
    }
    let sign = match &i.kind {
        _ if i.face().is_some() => match i.face().and_then(|p| ui.st.icon(&format!("preview:{p}"))) {
            Some(b) => {
                ui.p.image(&b, r, radius, 1.0);
                return ui.p.stroke(r, radius, 1.0, c.line);
            }
            None => g::PICTURE,
        },
        StashKind::Text(_) if i.link().is_some() => g::LINK,
        StashKind::Text(_) => match i.color() {
            Some(col) => {
                ui.p.fill(r, radius, col);
                return ui.p.stroke(r, radius, 1.0, c.line);
            }
            None => g::TEXT,
        },
        StashKind::Code { .. } => g::KEY,
        StashKind::Files(f) => {
            let s = (r.h * 0.74).min(34.0);
            return ui.picture(&IconRef::File(f.first().cloned().unwrap_or_default()), r.center(s, s));
        }
        StashKind::Image(_) => g::PICTURE,
    };
    ui.plate(r, radius, c.track);
    ui.p.icon(sign, r, (r.h * 0.4).min(22.0), c.dim);
}

const SHOT_W: f32 = 380.0;
const SHOT_PAD: f32 = 10.0;
const SHOT_FOOT: f32 = 40.0;

fn shot_item(st: &State) -> Option<&StashItem> {
    st.stash.get(st.shot?.id)
}
pub fn shot_size(st: &State) -> (f32, f32) {
    let shape = shot_item(st).and_then(|i| i.picture).map_or(0.6, |p| p.h as f32 / p.w.max(1) as f32);
    (SHOT_W, SHOT_PAD + ((SHOT_W - 2.0 * SHOT_PAD) * shape).clamp(96.0, 250.0).round() + 8.0 + SHOT_FOOT + SHOT_PAD)
}
/// The screenshot preview, ready to drag away, draw on, keep or delete.
pub fn shot(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(i) = shot_item(st) else { return };
    let Some(p) = i.face() else { return };
    let mut a = ui.p.area().inset(SHOT_PAD, SHOT_PAD);
    let mut foot = a.cut_bottom(SHOT_FOOT);
    a.cut_bottom(8.0);
    ui.plate(a, 18.0, c.well);
    if let Some(b) = st.icon(&format!("{BIG}{p}")) {
        let (w, h) = (b.w as f32, b.h as f32);
        let k = (a.w / w).min(a.h / h).min(2.0);
        let r = a.center(w * k, h * k);
        ui.p.image(&b, r, if r.h > a.h - 2.0 && r.w > a.w - 2.0 { 18.0 } else { 6.0 }, 1.0);
    }
    let s = ui.spot(a, &pair(tr("Screenshot"), tr("Draw on it")), 18.0, Act::Edit(p.into()));
    s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
    s.take = Some(i.id);
    // Light over it would only dull the picture.
    s.glow = None;
    let keep = if i.pinned { (g::UNPIN, tr("Unpin")) } else { (g::PIN, tr("Keep")) };
    let read = (st.reads == Some(true)).then(|| (g::TEXT, tr("Copy the text in it"), Act::Words(p.into())));
    for (glyph, label, act) in [
        (g::DELETE, tr("Delete"), Act::StashDelete(i.id)),
        (keep.0, keep.1, Act::StashPin(i.id)),
        (g::FOLDER, tr("Show in folder"), Act::Reveal(p.into())),
        (g::EDIT, tr("Draw on it"), Act::Edit(p.into())),
    ]
    .into_iter()
    .chain(read)
    {
        ui.icon_button(foot.cut_right(36.0).center(34.0, 34.0), glyph, label, act);
    }
    foot.cut_left(8.0);
    foot.cut_right(4.0);
    ui.text(tr("Drag it anywhere"), rect(foot.x, foot.y + 3.0, foot.w, 19.0), 13.0, 600, c.text);
    ui.text(&about(i), rect(foot.x, foot.y + 21.0, foot.w, 16.0), 11.5, 400, c.dim);
}
