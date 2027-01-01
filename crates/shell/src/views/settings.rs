//! Settings. Each page is a list of rows; every change applies at once.
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_compose::Bitmap;
use smooth_core::config::*;
use smooth_core::date::minutes;
use smooth_core::i18n::tr;
use smooth_core::release::Version;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 1000.0;
pub const H: f32 = 620.0;
const NAV: f32 = 240.0;
/// Rows have nothing behind them. What lights up under the pointer reaches this far beyond their words.
const ROW_PAD: f32 = 12.0;
const ROW_RADIUS: f32 = 14.0;

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Wall => (g::PICTURE, tr("Wallpaper")),
        Page::Bar => (g::APPS, tr("Bar")),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Feeds => (g::GLOBE, tr("Weather and calendars")),
        Page::Links => (g::LINK, tr("Connections")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    nav.cut_top(6.0);
    for x in Page::ALL {
        let r = nav.cut_top(40.0).inset(0.0, 1.5);
        let on = x == p;
        let (gl, name) = page(x);
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        ui.spot(r, name, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(gl, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
        if x == Page::About && ui.st.update.newer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.text(page(p).1, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    let a = a.inset(-ROW_PAD, 0.0);
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true };
        rows(&mut l, p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    rows(&mut List { ui, a, dry: false }, p);
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    fn section(&mut self, s: &str) {
        self.a.cut_top(8.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(&s.to_uppercase(), r.inset(ROW_PAD, 0.0), 12.0, 600, self.ui.c.dim);
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire row.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.line(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn line(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        let r = self.a.cut_top(if sub.is_empty() { 50.0 } else { 62.0 }).inset(0.0, 3.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        let q = r.inset(ROW_PAD, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.faint);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.line(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        self.choose(title, sub, &items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect::<Vec<_>>());
    }
    fn choose(&mut self, title: &str, sub: &str, items: &[(String, bool, Act)]) {
        let w = items.iter().map(|i| self.ui.p.measure(&i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 2.0 * ROW_PAD) * 0.62);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let from = self.ui.out.spots.len();
        self.ui.segments(r, items);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// A choice among many, which opens as a menu under the pointer.
    fn select(&mut self, title: &str, sub: &str, label: &str, widest: f32, menu: Menu) {
        let w = (widest + 52.0).min((self.a.w - 2.0 * ROW_PAD) * 0.5);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        self.ui.p.icon(g::DOWN, rect(r.right() - 30.0, r.y, 20.0, r.h), 12.0, self.ui.c.dim);
        self.ui.button(r.inset(0.0, 0.0), None, label, Kind::Normal, Act::Open(What::Menu(menu))).detail = title.into();
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + if act.leaves() { 54.0 } else { 32.0 };
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        let w = self.a.w - 2.0 * ROW_PAD;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + ROW_PAD, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Music => tr("Music"),
        Island::Timer => tr("Timer"),
        Island::Clipboard => tr("Clipboard"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Github => "GitHub",
        Island::Discord => "Discord",
        Island::ScreenTime => tr("Screen time"),
        Island::ShowDesktop => tr("Show desktop"),
        Island::Search => tr("Search"),
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section(tr("Basics"));
            let all = smooth_core::i18n::locales();
            let label = smooth_core::i18n::find(&cfg.general.language).map_or(tr("Auto"), |l| l.name());
            let widest = all.iter().map(|l| l.name()).chain([tr("Auto")]).map(|n| l.ui.p.measure(n, 13.0, 600)).fold(0.0, f32::max);
            l.select(tr("Language"), "", label, widest, Menu::Language);
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Join windows"), tr("Drop one beside another. Shift keeps them apart, Alt takes one off"), cfg.general.glue, |c| c.general.glue ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides the bar in full-screen games. Win and Alt+Tab follow your shortcut settings"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Look => {
            l.section(tr("Glass"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
            }
            accent(l);
            let font = super::menu::font(st, l.ui.p.shared());
            l.select(tr("Typeface"), "", if font.is_empty() { tr("Automatic") } else { &font }, 190.0, Menu::Fonts);
            l.toggle(tr("Icons without colour"), "", cfg.look.grey_icons, |c| c.look.grey_icons ^= true);
            l.section(tr("Motion"));
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows."));
            }
        }
        Page::Wall => scenes(l),
        Page::Bar => {
            l.section(tr("Position"));
            l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
            l.pick(tr("Bar style"), tr("In islands, or from side to side like the one of Windows"), picks!(cfg.bar.full, bar.full; tr("Floating") => false, tr("Full width") => true));
            l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
            if cfg.bar.all_screens {
                l.pick(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                );
            }
            if !cfg.bar.full {
                l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
            }
            l.pick(
                tr("Hide by itself"),
                tr("Touch the screen edge to bring it back"),
                picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
            );
            if cfg.bar.hide == Hide::Never {
                l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true);
            }
            l.section(tr("Islands"));
            l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
            for i in Island::ALL.iter().copied().filter(|i| !i.fixed() && *i != Island::Tray) {
                let on = cfg.bar.order.contains(&i);
                l.switch(island_name(i), "", on, Act::Set(Rc::new(move |c| c.bar.toggle(i))));
            }
            if cfg.bar.order.contains(&Island::Disk) {
                l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            }
            l.section(tr("Apps"));
            l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
            if let Some(q) = l.row(tr("App icon size"), "", 250.0) {
                let size = cfg.bar.icon_size;
                let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
                l.ui.slider(slider, (size - Bar::ICON_SIZE_MIN) / range, None, tr("App icon size"), Slide::IconSize);
                let color = l.ui.c.text;
                l.ui.right(&format!("{} px", size as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
            }
            l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
            l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Home => {
            l.section(tr("Home panel"));
            if !st.music_apart() {
                l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            }
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
        }
        Page::Search => {
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.section(tr("Start"));
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle(tr("Show in the pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Windows settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Windows settings"), Act::Url("ms-settings:notifications".into()));
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+N, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + N", tr("Notifications")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Win + Ctrl + V", tr("Sound")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
        }
        Page::Links => {
            use smooth_platform::{discord, spotify};
            l.section("Spotify");
            account(l, cfg.accounts.spotify().is_some(), &cfg.accounts.spotify, Field::SpotifyId, spotify::DASHBOARD, spotify::BACK, tr("Tick Web API; it takes Spotify Premium"));
            if cfg.accounts.spotify().is_some() {
                match st.music.access {
                    spotify::Access::Given => l.button(tr("Connected"), &st.music.who, tr("Disconnect"), Act::Spotify(spotify::Cmd::Disconnect)),
                    spotify::Access::Asking => l.button(tr("Allow it in the browser"), "", tr("Connect"), Act::Spotify(spotify::Cmd::Connect)),
                    spotify::Access::Needed => l.button(tr("Not connected yet"), "", tr("Connect"), Act::Spotify(spotify::Cmd::Connect)),
                }
            }
            l.section("Discord");
            account(l, cfg.accounts.discord().is_some(), &cfg.accounts.discord, Field::DiscordId, discord::DASHBOARD, discord::BACK, tr("Under OAuth2, switch on Public Client"));
            if cfg.accounts.discord().is_some() {
                l.toggle(tr("Show on the bar"), "", cfg.bar.order.contains(&Island::Discord), |c| c.bar.toggle(Island::Discord));
            }
            l.section("GitHub");
            l.field(tr("User name"), tr("Shows public contributions of this user"), Field::Github, "");
        }
        Page::Privacy => {
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
            l.note(tr("No account and no tracking. Everything is kept on this PC, and only what you switch on goes online."));
        }
        Page::About => {
            l.section(smooth_core::APP);
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), Version::own());
            let last = || u.looked.map_or(String::new(), |t| tr("looked at {}").replace("{}", &st.clock(minutes(t))));
            match (&u.stage, u.newer()) {
                (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                (_, Some(r)) => l.button(&title, &tr("Matrix {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
                (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
            }
            l.toggle(tr("Look for new versions"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
            l.note("Based on Smooth by fursonek and contributors: github.com/fursonek/smooth");
            l.note(tr("Free software, GPL 3.0 licence"));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

/// The registration of the user with somebody: how to get one until it is there, and then only which one it is.
fn account(l: &mut List, there: bool, id: &str, f: Field, page: &str, back: &str, hint: &str) {
    if !there {
        l.button(tr("Create your app"), hint, tr("Open"), Act::Url(page.into()));
        l.button(tr("Redirect address"), back, tr("Copy"), Act::Copy(back.into()));
    }
    l.field("Client ID", if there || id.is_empty() { "" } else { tr("That is not a Client ID") }, f, "");
}

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 352.0) else { return };
    let c = l.ui.c;
    let choices = ["", "windows", smooth_core::config::SIGNAL, "#f4f3ef", "#a0a0a0", "#facc15", "#4ade80", "#2dd4bf", "#7aa2f7", "#f472b6"];
    let mut x = q.right();
    // The last one is whatever one likes.
    let own = smooth_core::color::Color::parse(&cur).filter(|_| !choices.contains(&cur.as_str()));
    let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
    x -= 31.0;
    let hues: Vec<_> = (0..=6).map(|i| (i as f32 / 6.0, smooth_core::color::Color::from_hsv(i as f32 * 60.0, 0.8, 1.0))).collect();
    l.ui.p.fill_gradient(r.inset(3.0, 3.0), 10.0, &hues, true);
    if let Some(own) = own {
        l.ui.p.circle(r.cx(), r.cy(), 7.5, own);
        l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
    }
    l.ui.spot(r, tr("Another colour"), 13.0, Act::Open(What::Menu(Menu::Accent))).role = Role::Radio(own.is_some());
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let own = st.look.accent.filter(|_| *hex == "windows").map(|c| smooth_core::color::readable(smooth_core::color::rgb(c)));
        let col = own.or(smooth_core::color::Color::parse(hex)).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if !letter.is_empty() {
            l.ui.center(letter, r, 11.0, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}

pub fn scene_name(s: Scene) -> &'static str {
    match s {
        Scene::Off => tr("Like Windows"),
        Scene::Greeting => tr("Greeting"),
        Scene::Clock => tr("Clock"),
        Scene::Dial => tr("Analogue clock"),
        Scene::Record => tr("Record player"),
        Scene::Year => tr("Year"),
        Scene::Waves => tr("Waves"),
        Scene::Rain => tr("Rain"),
        Scene::Code => tr("Code rain"),
        Scene::Earth => tr("Earth"),
        Scene::Moon => tr("Moon"),
        Scene::Mars => tr("Mars"),
        Scene::Sagrada => tr("Sagrada Familia"),
        Scene::Fuji => tr("Mount Fuji"),
        Scene::Bridge => tr("Bridge"),
        Scene::Cyberpunk => tr("Cyberpunk"),
        Scene::Lighthouse => tr("Lighthouse"),
        Scene::Contours => tr("Contours"),
    }
}

/// The wallpapers to choose from, each as a small picture of itself.
fn scenes(l: &mut List) {
    const TITLE: f32 = 26.0;
    let st = l.ui.st;
    l.a.cut_top(4.0);
    // A screen that is gone is not chosen any more.
    let place = st.wall_place().map(str::to_string);
    if st.displays.len() > 1 {
        let r = l.a.cut_top(44.0).inset(ROW_PAD, 0.0);
        let word = if st.displays.len() < 4 { format!("{} ", tr("Display")) } else { String::new() };
        let mut items =
            vec![(tr("On every screen").to_string(), place.is_none() && !st.across(), Act::WallOn(Place::Each)), (tr("Across all screens").to_string(), st.across(), Act::WallOn(Place::Across))];
        items.extend(st.displays.iter().enumerate().map(|(i, m)| (format!("{word}{} · {}×{}", i + 1, m.w, m.h), place.as_ref() == Some(&m.name), Act::WallOn(Place::On(m.name.clone())))));
        if !l.dry {
            l.ui.segments(rect(r.x, r.y, r.w, 34.0), &items);
        }
    }
    // With several screens that differ, none is the one of all.
    let now = match &place {
        _ if st.across() != st.cfg.look.wide && st.displays.len() > 1 => None,
        Some(n) => Some(st.cfg.look.scene_on(n)),
        None => {
            let mut all = st.displays.iter().map(|m| st.cfg.look.scene_on(&m.name));
            let first = all.next().unwrap_or(st.cfg.look.scene);
            all.all(|s| s == first).then_some(first)
        }
    };
    let across = st.across();
    let cols = if across { 2 } else { 5 };
    let tile = (l.a.w - 2.0 * ROW_PAD - 10.0 * (cols - 1) as f32) / cols as f32 * super::walls::ratio(st);
    for row in super::walls::choices(st).chunks(cols) {
        let line = l.a.cut_top(tile + TITLE + 8.0).inset(ROW_PAD, 0.0);
        if l.dry {
            continue;
        }
        for (s, r) in row.iter().zip(line.columns(cols, 10.0)) {
            let (on, c) = (now == Some(*s), l.ui.c);
            let r = rect(r.x, r.y, r.w, r.h - 8.0);
            let shot = rect(r.x, r.y, r.w, tile);
            match if *s == Scene::Off { st.wallpaper.clone() } else { Some(if across { wide_small(st, *s) } else { small(st, *s) }) } {
                Some(b) => l.ui.p.image(&b, shot, 12.0, 1.0),
                None => l.ui.p.fill(shot, 12.0, c.card),
            }
            if on || !across {
                l.ui.p.stroke(shot, 12.0, if on { 2.0 } else { 1.0 }, if on { c.accent } else { c.line });
            }
            l.ui.center(scene_name(*s), rect(r.x, r.bottom() - TITLE + 3.0, r.w, 20.0), 12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
            l.ui.spot(r, scene_name(*s), 12.0, Act::TryWall(*s)).role = Role::Radio(on);
        }
    }
    l.button(tr("Windows settings"), "", tr("Personalisation"), Act::Url("ms-settings:personalization-background".into()));
}

pub fn small(st: &State, s: Scene) -> Rc<Bitmap> {
    pictures(st, &mut st.scenes.borrow_mut(), Scene::ALL, s, |s, c, f| crate::wall::picture(s, c, f, 568, 320, 6.0))
}
/// The same as it goes across all screens, with a gap where one ends.
pub fn wide_small(st: &State, s: Scene) -> Rc<Bitmap> {
    let now: Vec<_> = st.displays.iter().map(|m| (m.x, m.y, m.w, m.h)).collect();
    let mut kept = st.wide_scenes.borrow_mut();
    if kept.0 != now {
        *kept = (now, None);
    }
    pictures(st, &mut kept.1, super::walls::choices(st), s, |s, c, f| crate::wall::panorama(s, c, f, &st.displays, 900))
}
fn pictures(st: &State, kept: &mut Scenes, of: &[Scene], s: Scene, make: impl Fn(Scene, crate::wall::Colors, &crate::wall::Facts) -> smooth_platform::image::Pixels) -> Rc<Bitmap> {
    let key = (crate::wall::Colors::of(&st.pal), minutes(st.now) / 60, smooth_core::i18n::language_code(), st.facts().home);
    if kept.as_ref().is_none_or(|k| k.0 != key) {
        // A record that plays, whatever is on now.
        let facts = crate::wall::Facts { track: Some(crate::wall::sample()), ..st.facts() };
        let all = of.iter().map(|s| make(*s, key.0, &facts)).map(|p| Bitmap::new(p.w, p.h, p.bgra)).collect();
        *kept = Some((key, all));
    }
    let n = of.iter().position(|x| *x == s).unwrap_or(0);
    kept.as_ref().map(|k| k.1[n].clone()).unwrap_or_else(|| Bitmap::new(1, 1, vec![0; 4]))
}
