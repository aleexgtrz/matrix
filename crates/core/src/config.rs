//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($(#[$a:meta])* $v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($(#[$a])* $v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(
    /// What moves behind the icons of the desktop. `Off`: the wallpaper of Windows.
    Scene { Off, Greeting, Clock, #[serde(alias = "alarm")] Dial, Record, Year, Waves, Rain, Code, Earth, Moon, Mars, Sagrada, Fuji, Bridge, Cyberpunk, #[serde(alias = "turtle")] Lighthouse, Contours }
);
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    /// What is playing. Without it on the bar, the pill says so.
    Music,
    Memory,
    Cpu,
    Disk,
    Network,
    Github,
    ScreenTime,
    Tray,
    ShowDesktop,
    /// A field that opens the search, as on the taskbar of Windows.
    Search,
    /// Without it on the bar, the pill says how long a timer still runs.
    Timer,
    /// What was copied.
    Clipboard,
    /// The microphone and the headphones of Discord, while it runs.
    Discord,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Search,
        Island::Music,
        Island::Timer,
        Island::Clipboard,
        Island::Discord,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Github,
        Island::ScreenTime,
        Island::Tray,
        Island::ShowDesktop,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub accounts: Accounts,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
    /// Windows dropped beside each other stick together.
    pub glue: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
    /// The pictures of apps without their colours.
    pub grey_icons: bool,
    pub scene: Scene,
    /// Screens with another one than that, by what Windows calls them.
    pub scenes: BTreeMap<String, Scene>,
    /// One picture that goes across all the screens.
    pub wide: bool,
}

/// The one colour of the interface, unless another is chosen.
pub const SIGNAL: &str = "#ff3d14";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    /// From one side of the screen to the other and right at its edge, not as islands that float.
    pub full: bool,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
}

impl Bar {
    /// Put an island on the bar, or take it away. The search goes next to the apps, the others to the end.
    pub fn toggle(&mut self, i: Island) {
        if self.order.contains(&i) {
            self.order.retain(|x| *x != i);
        } else {
            let apps = self.order.iter().position(|x| *x == Island::Apps).filter(|_| i == Island::Search);
            self.order.insert(apps.unwrap_or(self.order.len()), i);
        }
    }
    /// Do panels open beside the bar? Nothing can grow out of one that is in one piece.
    pub fn panels_float(&self) -> bool {
        self.floating_panels || self.full
    }
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

/// The registrations of the user with others. Each has their own: nobody has to be let in by us.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Accounts {
    pub spotify: String,
    pub discord: String,
}
impl Accounts {
    /// What Spotify calls a Client ID: 32 hexadecimal digits.
    pub fn spotify(&self) -> Option<&str> {
        Some(self.spotify.as_str()).filter(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    }
    /// What Discord calls one: a long number.
    pub fn discord(&self) -> Option<&str> {
        Some(self.discord.as_str()).filter(|s| (17..=20).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit()))
    }
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            updates: false,
            glue: true,
        }
    }
}
impl Look {
    pub fn scene_on(&self, screen: &str) -> Scene {
        self.scenes.get(screen).copied().unwrap_or(self.scene)
    }
    /// For one screen, or the same on each of them.
    pub fn set_scene(&mut self, screen: Option<&str>, s: Scene) {
        self.wide = false;
        match screen {
            Some(n) if s == self.scene => drop(self.scenes.remove(n)),
            Some(n) => drop(self.scenes.insert(n.into(), s)),
            None => {
                self.scenes.clear();
                self.scene = s;
            }
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            glass: Glass::Solid,
            tint: 0.95,
            accent: SIGNAL.into(),
            grey_icons: true,
            scene: Scene::Off,
            scenes: BTreeMap::new(),
            wide: false,
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: false,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            full: false,
            order: vec![Disk, Memory, Cpu, Clipboard, Timer, Status, Pill, Music, Apps],
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            reserve_space: true,
            icon_size: 26.0,
            magnify: true,
            middle_click_closes: false,
            labels: true,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, todo: true, notifications: true, calendar: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: false, codes: true, seconds: 6, shots: true, muted: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true }
    }
}

impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            let fits = |key: &str, val: toml::Value| toml::Value::Table([(key.to_string(), val)].into_iter().collect()).try_into::<T>().is_ok();
            for (key, val) in v.as_table().into_iter().flatten() {
                if fits(key, val.clone()) {
                    good.insert(key.clone(), val.clone());
                } else if let Some(list) = val.as_array() {
                    // An island that is gone must not take the order of the others with it.
                    let some: Vec<_> = list.iter().filter(|x| fits(key, vec![(*x).clone()].into())).cloned().collect();
                    good.insert(key.clone(), some.into());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            accounts: section(&t, "accounts"),
        };
        // Both were parts of the home panel once. Whoever had them there finds them next to the clock.
        for (was, i) in [("stash", Island::Clipboard), ("timer", Island::Timer)] {
            let had = t.get("home").and_then(|h| h.get(was)).and_then(|v| v.as_bool()) == Some(true);
            if had && !c.bar.order.contains(&i) {
                let at = c.bar.order.iter().position(|x| *x == Island::Status).unwrap_or(c.bar.order.len());
                c.bar.order.insert(at, i);
            }
        }
        c.repair();
        c
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_registration_looks_like_one() {
        let a = |s: &str, d: &str| Accounts { spotify: s.into(), discord: d.into() };
        assert!(a("0123456789abcdef0123456789ABCDEF", "").spotify().is_some() && a("", "158781420678125984").discord().is_some());
        for bad in ["", "abc", "0123456789abcdef0123456789abcde&", "https://discord.com/1587814206"] {
            assert!(a(bad, "").spotify().is_none() && a("", bad).discord().is_none(), "{bad}");
        }
        let saved = Config::parse("[accounts]\ndiscord = \"158781420678125984\"");
        assert_eq!(saved.accounts.discord(), Some("158781420678125984"));
    }
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn an_island_that_is_gone_leaves_the_others_in_order() {
        let c = Config::parse("[bar]\norder = [\"pill\", \"tray\", \"wallpaper\", \"apps\", \"status\"]\nlabels = true");
        assert_eq!(c.bar.order, [Island::Pill, Island::Tray, Island::Apps, Island::Status]);
        assert_eq!(Config::parse("[bar]\norder = 7").bar.order, Bar::default().order);
    }

    #[test]
    fn one_wallpaper_across_all_screens_ends_with_the_next_choice() {
        let mut c = Config::default();
        c.look.set_scene(None, Scene::Bridge);
        c.look.wide = true;
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.look.set_scene(Some("B"), Scene::Moon);
        assert_eq!((c.look.wide, c.look.scene_on("A"), c.look.scene_on("B")), (false, Scene::Bridge, Scene::Moon));
    }

    #[test]
    fn the_alarm_clock_became_the_dial() {
        let c = Config::parse("[look]\nscene = \"alarm\"\n[look.scenes]\nA = \"alarm\"\nB = \"mars\"");
        assert_eq!(["A", "B", "C"].map(|s| c.look.scene_on(s)), [Scene::Dial, Scene::Mars, Scene::Dial]);
    }

    #[test]
    fn timer_and_clipboard_moved_from_the_panel_to_the_bar() {
        let old = Config::parse("[bar]\norder = [\"pill\", \"apps\", \"status\"]\n[home]\ntimer = true\nstash = true");
        assert_eq!(old.bar.order, [Island::Pill, Island::Apps, Island::Clipboard, Island::Timer, Island::Status]);
        let mut new = old.clone();
        new.bar.toggle(Island::Timer);
        // Only once: what is taken off the bar stays off.
        assert_eq!(Config::parse(&toml::to_string_pretty(&new).unwrap()), new);
        assert!(!Config::parse("[bar]\norder = [\"apps\"]\n[home]\ntimer = false").bar.order.contains(&Island::Timer));
    }
    #[test]
    fn the_search_goes_next_to_the_apps() {
        let mut c = Config::default();
        let before = c.bar.order.clone();
        assert!(!before.contains(&Island::Search));
        c.bar.toggle(Island::Search);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Search, Island::Apps]));
        c.bar.toggle(Island::Search);
        assert_eq!(c.bar.order, before);
        c.bar.toggle(Island::ShowDesktop);
        assert_eq!(c.bar.order.last(), Some(&Island::ShowDesktop));
    }
    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn every_screen_can_have_its_own_wallpaper() {
        let mut c = Config::default();
        c.look.set_scene(None, Scene::Greeting);
        c.look.set_scene(Some("B"), Scene::Rain);
        let mut c = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!((c.look.scene_on("A"), c.look.scene_on("B")), (Scene::Greeting, Scene::Rain));
        c.look.set_scene(Some("B"), Scene::Greeting);
        assert!(c.look.scenes.is_empty());
        c.look.set_scene(Some("B"), Scene::Off);
        c.look.set_scene(None, Scene::Waves);
        assert_eq!(c.look.scene_on("B"), Scene::Waves);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.95, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
}
