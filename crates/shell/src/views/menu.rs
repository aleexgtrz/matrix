//! Right-click menus.
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
}
const ROW: f32 = 34.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';
/// Leaves the place of the icon empty.
const NONE: char = '\0';
/// The picker for the accent, and how many typefaces show at a time.
const PICKER: (f32, f32) = (272.0, 262.0);
const FONTS: (f32, f32) = (290.0, 13.0);

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
fn items(st: &State, monitor: isize, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true });
    match m {
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = vec![];
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Bar => {
            let mut v = vec![];
            if st.update.newer().is_some() {
                v = vec![i(g::DOWNLOAD, tr("Update Matrix"), Act::Open(What::Update)), None];
            }
            v.extend([
                i(g::SETTINGS, tr("Matrix settings"), Act::Open(What::Settings(Page::General))),
                i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Bar))),
                None,
                i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
                i(g::CLOSE, tr("Quit"), Act::Quit),
            ]);
            v
        }
        Menu::Language => {
            let now = st.cfg.general.language.as_str();
            let line = |code: &str, label: &str| {
                let chosen = code.to_string();
                let act = Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.general.language = chosen.clone()));
                i(if now == code { g::CHECK } else { NONE }, label, act)
            };
            let mut v = vec![line(smooth_core::i18n::AUTO, tr("Auto"))];
            v.extend(smooth_core::i18n::locales().iter().map(|l| line(l.code, l.name())));
            v
        }
        // These two are more than a list of things to do.
        Menu::Fonts | Menu::Accent => vec![],
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
        ],
        Menu::Tray(pid, key) => {
            let (glyph, label) = if st.cfg.bar.tray_pins.contains(key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![i(glyph, label, super::quick::toggle_pin(key.clone()))];
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    match m {
        Menu::Accent => return PICKER,
        Menu::Fonts => return (FONTS.0, (ROW * FONTS.1.min(sh.families().len() as f32 + 1.0) + 14.0).min(ctx.h - 90.0)),
        _ => {}
    }
    let v = items(st, ctx.monitor, m);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let w = w.fold(120.0, f32::max).min(320.0);
    (w.ceil() + 68.0, v.iter().map(|i| if i.is_some() { ROW } else { GAP }).sum::<f32>() + 14.0)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    let mut a = ui.p.area().inset(7.0, 7.0);
    match m {
        Menu::Accent => return picker(ui),
        Menu::Fonts => {
            ui.out.body = Some((a, ROW * (ui.p.shared().families().len() as f32 + 1.0)));
            return;
        }
        _ => {}
    }
    for i in items(ui.st, ui.ctx.monitor, m) {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(ROW);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        ui.spot(r, &i.label, 11.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        let place = q.cut_left(16.0);
        if i.glyph != NONE {
            ui.p.icon(i.glyph, place, 14.0, if i.bad { c.bad } else { c.dim });
        }
        q.cut_left(12.0);
        ui.text(&i.label, q, 13.0, 400, col);
    }
}

/// The installed typefaces, each in its own hand.
pub fn fonts(ui: &mut Ui) {
    let c = ui.c;
    let mut a = ui.p.area();
    let all = ui.p.shared().families();
    let now = font(ui.st, ui.p.shared());
    for name in std::iter::once("").chain(all.iter().map(|n| n.as_str())) {
        let r = a.cut_top(ROW);
        let label = if name.is_empty() { tr("Automatic") } else { name };
        let on = name.eq_ignore_ascii_case(&now);
        if on {
            ui.out.ring = Some((r.inset(2.0, 1.0), 10.0));
        }
        let own = name.to_string();
        ui.spot(r, label, 11.0, Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.look.font = own.clone()))).role = Role::Radio(on);
        let q = r.inset(14.0, 0.0);
        if name.is_empty() {
            ui.text(label, q, 13.0, 400, c.text);
        } else {
            ui.p.specimen(label, name, q, 14.0, c.text);
        }
    }
}
/// The typeface that was chosen, or nothing when it is not there.
pub fn font(st: &State, sh: &Shared) -> String {
    Some(st.cfg.look.font.trim()).filter(|f| !f.is_empty() && sh.has_family(f)).unwrap_or_default().into()
}

/// Every colour there is: a field of shades, the hues, and the number.
fn picker(ui: &mut Ui) {
    use smooth_core::color::Color;
    let (c, (hue, sat, val)) = (ui.c, ui.st.mix);
    let mut a = ui.p.area().inset(14.0, 14.0);
    let handle = |ui: &Ui, x: f32, y: f32, col: Color| {
        ui.p.circle(x, y, 9.0, Color::BLACK.alpha(0.35));
        ui.p.circle(x, y, 8.0, Color::WHITE);
        ui.p.circle(x, y, 5.5, col);
    };
    let r = a.cut_top(150.0);
    ui.p.fill_gradient(r, 9.0, &[(0.0, Color::WHITE), (1.0, Color::from_hsv(hue, 1.0, 1.0))], true);
    ui.p.fill_gradient(r.inset(-0.5, -0.5), 9.0, &[(0.0, Color::BLACK.alpha(0.0)), (1.0, Color::BLACK)], false);
    let inside = |v: f32, from: f32, room: f32| (from + v * room).clamp(from + 9.0, from + room - 9.0);
    handle(ui, inside(sat, r.x, r.w), inside(1.0 - val, r.y, r.h), Color::from_hsv(hue, sat, val));
    let s = ui.spot(r, tr("Shade"), 9.0, Act::Slide(Slide::Shade));
    (s.role, s.glow, s.value) = (Role::Slider, None, sat);
    a.cut_top(10.0);
    let r = a.cut_top(24.0);
    let stops: Vec<_> = (0..=6).map(|i| (i as f32 / 6.0, Color::from_hsv(i as f32 * 60.0, 1.0, 1.0))).collect();
    ui.p.fill_gradient(r.inset(0.0, 6.0), 6.0, &stops, true);
    handle(ui, inside(hue / 360.0, r.x, r.w), r.cy(), Color::from_hsv(hue, 1.0, 1.0));
    let s = ui.spot(r, tr("Hue"), 9.0, Act::Slide(Slide::Hue));
    (s.role, s.glow, s.value) = (Role::Slider, None, hue / 360.0);
    a.cut_top(14.0);
    let mut r = a.cut_top(34.0);
    ui.p.circle(r.x + 15.0, r.cy(), 13.0, Color::from_hsv(hue, sat, val));
    r.cut_left(40.0);
    ui.icon_button(r.cut_right(34.0).center(32.0, 32.0), g::PICKER, tr("Colour picker"), Act::TakeAccent);
    r.cut_right(8.0);
    ui.p.fill(r, 10.0, c.card);
    ui.bare_field(r, Field::Accent, "#rrggbb", None, 13.0);
}
