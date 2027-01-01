//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{AppsOn, Config, Island};
use smooth_core::date::{minutes, Date};
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::release::{Release, Version};
use smooth_core::stash::Stash;
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Start,
    /// What was found for the words typed on the bar itself. Nothing to see before the first one.
    Find,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
    /// The strip to try wallpapers with.
    Walls,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    Power,
    /// The languages to choose from.
    Language,
    /// The typefaces to choose from.
    Fonts,
    /// An accent of one's own.
    Accent,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Wall,
    Bar,
    Home,
    Search,
    Alerts,
    Keys,
    Feeds,
    /// Accounts with others.
    Links,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 12] = [Page::General, Page::Look, Page::Wall, Page::Bar, Page::Home, Page::Search, Page::Alerts, Page::Keys, Page::Feeds, Page::Links, Page::Privacy, Page::About];
}

/// Where the screens are: left, top, width and height.
pub type Spots = Vec<(i32, i32, i32, i32)>;

/// What wallpapers are chosen for: the same on each screen, one picture across all of them, or one screen.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Each,
    Across,
    On(String),
}

/// The colours, the hour and the language of the small pictures of the wallpapers, and those pictures.
pub type Scenes = Option<((crate::wall::Colors, i64, &'static str, Option<u8>), Vec<Rc<Bitmap>>)>;

/// The three parts of Spotify.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shelf {
    Lists,
    Library,
    Search,
}
/// What is shown of Spotify under the player.
#[derive(Clone, Debug, Default)]
pub struct Music {
    pub access: os::spotify::Access,
    /// Whose account it is.
    pub who: String,
    pub shelf: Option<Shelf>,
    /// The list or the album being looked into.
    pub inside: Option<os::spotify::Item>,
    pub page: Option<os::spotify::Page>,
    /// An answer is on its way.
    pub asked: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    Name,
    /// The accent, as a number.
    Accent,
    Filter,
    /// The search in what was copied.
    Clips,
    /// The search in Spotify.
    Songs,
    SpotifyId,
    DiscordId,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    IconSize,
    /// The accent being mixed: how strong and how light it is, in one field, and its hue.
    Shade,
    Hue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

impl Act {
    /// Opens the settings of Windows, which are not ours: such a button says so with a sign.
    pub fn leaves(&self) -> bool {
        matches!(self, Act::Url(u) if u.starts_with("ms-settings"))
    }
}
/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    ShowDesktop,
    CloseWindow(isize),
    Media(os::media::Cmd),
    Discord(os::discord::Cmd),
    Spotify(os::spotify::Cmd),
    /// Show one of the three parts of Spotify, or put it away again.
    Shelf(Shelf),
    /// Look into a list or an album, or leave it.
    Inside(Option<os::spotify::Item>),
    /// So many seconds on, or back, in what is playing.
    Skip(i32),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    Day(Date),
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    /// Which screens the wallpapers in the settings are chosen for.
    WallOn(Place),
    /// Show a wallpaper without choosing it yet, and then choose it.
    TryWall(smooth_core::config::Scene),
    WallPage(usize),
    KeepWall,
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    ColorPicker,
    /// The same, for the accent.
    TakeAccent,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    Update,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    Volume,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    /// When it starts, and its title.
    Next(i64, String),
    Idle,
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Hue, saturation and value of the accent being mixed. A grey has no hue to go back to.
    pub mix: (f32, f32, f32),
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    /// Whoever is signed in to Discord, while it runs, and their picture.
    pub discord: Option<(os::discord::Me, Option<Rc<Bitmap>>)>,
    /// What is shown of Spotify.
    pub music: Music,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    /// Every screen there is, and those a wallpaper is chosen for, if that was said.
    pub displays: Vec<os::util::Monitor>,
    pub wall_on: Option<Place>,
    /// The wallpaper that is being tried on there, and the page of the strip.
    pub trial: Option<smooth_core::config::Scene>,
    pub wall_page: usize,
    /// Small pictures of our own wallpapers, and what they were made for.
    pub scenes: RefCell<Scenes>,
    /// The same across the screens as they are arranged.
    pub wide_scenes: RefCell<(Spots, Scenes)>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// The screen on whose bar somebody is typing.
    pub finding: Option<isize>,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub autostart: bool,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = Color::parse(smooth_core::config::SIGNAL).unwrap_or(Color::WHITE);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            mix: accent.hsv(),
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            players: vec![],
            cover: None,
            discord: None,
            music: Music::default(),
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            code: None,
            shot: None,
            volume_until: None,
            tray: vec![],
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            displays: vec![],
            wall_on: None,
            trial: None,
            wall_page: 0,
            scenes: Default::default(),
            wide_scenes: Default::default(),
            recent: vec![],
            timer: None,
            tab: Tab::Todo,
            day: Date::of(now),
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            finding: None,
            main: 0,
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    /// The screen wallpapers are chosen for, `None` for all. One that is gone is not chosen any more.
    pub fn wall_place(&self) -> Option<&str> {
        let Some(Place::On(n)) = &self.wall_on else { return None };
        self.displays.iter().find(|m| m.name == *n).map(|m| m.name.as_str())
    }
    /// Are they chosen for one picture across all screens? Until something else is said, whatever there is now.
    pub fn across(&self) -> bool {
        self.displays.len() > 1
            && match &self.wall_on {
                Some(Place::Across) => true,
                Some(Place::Each) => false,
                _ => self.wall_place().is_none() && self.cfg.look.wide,
            }
    }
    /// Is there one picture across all screens, on trial or for good?
    pub fn wide(&self) -> bool {
        if self.trial.is_some() {
            self.across()
        } else {
            self.cfg.look.wide
        }
    }
    /// The wallpaper to be seen on a screen: the one being tried on, or the chosen one.
    pub fn scene_on(&self, screen: &str) -> smooth_core::config::Scene {
        self.trial.filter(|_| self.wall_place().is_none_or(|p| p == screen)).unwrap_or(self.cfg.look.scene_on(screen))
    }
    /// Does a wallpaper show what is playing?
    pub fn shows_record(&self) -> bool {
        self.displays.iter().any(|m| self.scene_on(&m.name) == smooth_core::config::Scene::Record)
    }
    /// What the wallpapers tell.
    pub fn facts(&self) -> crate::wall::Facts {
        crate::wall::Facts { name: crate::views::bar::first_name(self).into(), h24: self.h24(), now: self.now, track: self.track.clone(), home: self.home() }
    }
    /// The country of the town of the weather, or else the one chosen in Windows.
    fn home(&self) -> Option<u8> {
        use smooth_core::earth::EARTH;
        let town = self.cfg.weather.town.as_ref().and_then(|t| EARTH.near(t.lon as f32, t.lat as f32));
        town.or_else(|| EARTH.coded(&smooth_platform::util::country()))
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    /// Is it Spotify that plays?
    pub fn spotify_plays(&self) -> bool {
        self.track.as_ref().is_some_and(|t| os::spotify::plays(&t.app))
    }
    /// What is to be seen of Spotify now. An empty search asks for nothing.
    pub fn music_ask(&self) -> Option<os::spotify::Ask> {
        use os::spotify::Ask;
        let shelf = self.music.shelf?;
        if let Some(i) = &self.music.inside {
            return Some(Ask::Inside(i.clone()));
        }
        match shelf {
            Shelf::Lists => Some(Ask::Lists),
            Shelf::Library => Some(Ask::Library),
            Shelf::Search => Some(self.draft(Field::Songs).trim()).filter(|q| !q.is_empty()).map(|q| Ask::Search(q.into())),
        }
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    /// The picture of an app as the settings want it: in its colours, or without.
    pub fn plain(&self, b: Rc<Bitmap>) -> Rc<Bitmap> {
        if self.cfg.look.grey_icons {
            b.grey()
        } else {
            b
        }
    }
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    /// Does music have an island of its own? Then the pill and its panel leave it alone.
    pub fn music_apart(&self) -> bool {
        self.cfg.bar.order.contains(&smooth_core::config::Island::Music)
    }
    fn timer_apart(&self) -> bool {
        self.cfg.bar.order.contains(&smooth_core::config::Island::Timer)
    }
    pub fn pill(&self) -> Pill {
        self.passing().unwrap_or_else(|| self.resting())
    }
    /// What comes for a few seconds and goes by itself.
    fn passing(&self) -> Option<Pill> {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_until.is_some_and(|t| t > now) {
            Some(Pill::Volume)
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Some(Pill::Shot)
        } else {
            toast.map(|_| Pill::Toast)
        }
    }
    /// Without a place in the row it shows next to the bar, so that nothing moves under the pointer.
    pub fn pill_floats(&self) -> bool {
        self.passing().is_some() && self.resting() == Pill::Idle
    }
    fn resting(&self) -> Pill {
        let now = Instant::now();
        let track = self.track.as_ref().filter(|_| !self.music_apart());
        if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.timer.is_some() && !self.timer_apart() {
            Pill::Timer
        } else if track.is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some((start, title)) = self.next_event() {
            Pill::Next(start, title.into())
        } else if track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w))
    }
    /// The first event starting within the hour, own ones included.
    fn next_event(&self) -> Option<(i64, &str)> {
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str()));
        // Without a time they are kept at midnight.
        let own = self.own.iter().filter(|e| minutes(e.start) != 0).map(|e| (e.start, e.title.as_str()));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.0)).min_by_key(|e| e.0)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_wallpaper_on_trial_changes_nothing_that_is_kept() {
        use smooth_core::config::Scene;
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let screen = |n: &str| os::util::Monitor { id: 1, name: n.into(), x: 0, y: 0, w: 1920, h: 1080, scale: 1.0, primary: true };
        st.displays = vec![screen("A"), screen("B")];
        st.cfg.look.set_scene(None, Scene::Clock);
        let kept = st.cfg.clone();
        st.trial = Some(Scene::Rain);
        assert_eq!(["A", "B"].map(|n| st.scene_on(n)), [Scene::Rain; 2]);
        st.wall_on = Some(Place::Across);
        assert!(st.wide() && ["A", "B"].map(|n| st.scene_on(n)) == [Scene::Rain; 2]);
        st.wall_on = Some(Place::On("B".into()));
        assert!(!st.wide());
        assert_eq!(["A", "B"].map(|n| st.scene_on(n)), [Scene::Clock, Scene::Rain]);
        st.trial = None;
        assert!(!st.wide());
        assert!(st.scene_on("B") == Scene::Clock && st.cfg == kept);
    }
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.pill(), Pill::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false }];
        assert_eq!(st.pill(), Pill::Next(d.at(14 * 60 + 45), "Call".into()));
        // One without a time is kept at midnight, and does not start then.
        st.now = d.at(23 * 60 + 30);
        st.own = vec![own("Birthday", d.add(1).at(0))];
        assert_eq!(st.next_event(), None);
    }
}
