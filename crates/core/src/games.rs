//! The games on this computer, whoever they came from.
use crate::removal::Entry;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Store {
    Steam,
    Epic,
    Riot,
    Blizzard,
    Ea,
    Ubisoft,
    Gog,
    Xbox,
}
impl Store {
    pub const ALL: [Store; 8] = [Store::Steam, Store::Epic, Store::Riot, Store::Blizzard, Store::Ea, Store::Ubisoft, Store::Gog, Store::Xbox];
    pub fn name(self) -> &'static str {
        match self {
            Store::Steam => "Steam",
            Store::Epic => "Epic",
            Store::Riot => "Riot",
            Store::Blizzard => "Battle.net",
            Store::Ea => "EA",
            Store::Ubisoft => "Ubisoft",
            Store::Gog => "GOG",
            Store::Xbox => "Xbox",
        }
    }
}

/// How a game is begun.
#[derive(Clone, Debug, PartialEq)]
pub enum Start {
    Link(String),
    /// A program and what it is given.
    Program(String, String),
    /// An app that Windows knows.
    App(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    pub store: Store,
    /// Tells it from all others.
    pub key: String,
    pub name: String,
    pub installed: bool,
    /// Unix seconds, 0 for never.
    pub last: i64,
    /// Only Steam keeps count.
    pub minutes: i64,
    /// An upright picture of it on the disk.
    pub cover: Option<String>,
    /// What its icon is asked for by.
    pub icon: String,
    /// Where it lies, as `place` has it.
    pub dir: String,
    pub start: Start,
}
impl Game {
    pub fn new(store: Store, name: &str, dir: &str, icon: &str, start: Start) -> Game {
        let dir = place(dir);
        let key = format!("{}:{}", store.name(), if dir.is_empty() { name } else { &dir });
        Game { store, key, name: name.trim().into(), installed: true, last: 0, minutes: 0, cover: None, icon: icon.into(), dir, start }
    }
}

/// A folder in small letters and with a backslash at the end, so that what lies in it begins with it.
pub fn place(dir: &str) -> String {
    let dir = dir.trim().trim_matches('"').replace('/', "\\").to_lowercase();
    let dir = dir.trim_end_matches('\\');
    // A whole drive is nobody's folder.
    if dir.len() < 4 {
        return String::new();
    }
    format!("{dir}\\")
}
/// The file of `"C:\a\b.exe",0`.
fn file(icon: &str) -> String {
    let icon = icon.trim();
    let bare = icon.rsplit_once(',').filter(|(_, n)| n.trim().parse::<i32>().is_ok()).map_or(icon, |i| i.0);
    bare.trim().trim_matches('"').replace('/', "\\")
}
/// What stands between `from` and the next space or quote.
fn after<'a>(text: &'a str, from: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(from)?;
    Some(rest.split(['"', ' ']).next().unwrap_or(rest)).filter(|t| !t.is_empty())
}

/// A game, from the list of installed programs. The way a launcher takes it away tells whose it is, and how to begin it.
pub fn listed(e: &Entry) -> Option<Game> {
    let icon = file(&e.icon);
    let game = |store, start| Some(Game::new(store, &e.name, &e.place, &icon, start));
    if let Some(app) = after(&e.command, "com.epicgames.launcher://apps/") {
        let app = app.split('?').next()?;
        return game(Store::Epic, Start::Link(format!("com.epicgames.launcher://apps/{app}?action=launch&silent=true")));
    }
    if let (Some(product), Some(line)) = (after(&e.command, "--uninstall-product="), after(&e.command, "--uninstall-patchline=")) {
        let client = e.command.trim().strip_prefix('"')?.split('"').next()?;
        return game(Store::Riot, Start::Program(client.into(), format!("--launch-product={product} --launch-patchline={line}")));
    }
    if let Some(id) = after(&e.command, "uplay://uninstall/") {
        return game(Store::Ubisoft, Start::Link(format!("uplay://launch/{id}/0")));
    }
    // These two are begun by their program, which calls its launcher by itself.
    let own = icon.to_lowercase().ends_with(".exe") && !place(&e.place).is_empty() && icon.to_lowercase().starts_with(&place(&e.place));
    let store = match after(&e.command, "--uid=") {
        Some("battle.net") => return None,
        Some(_) if e.command.contains("Blizzard Uninstaller") => Store::Blizzard,
        _ if e.command.contains("\\EAInstaller\\") => Store::Ea,
        _ => return None,
    };
    own.then(|| game(store, Start::Program(icon.clone(), String::new())))?
}
/// A game of Epic, from a file in its `Manifests`.
pub fn epic(text: &str) -> Option<Game> {
    let v: Value = serde_json::from_str(text).ok()?;
    let t = |k: &str| v[k].as_str().filter(|t| !t.is_empty());
    // The Unreal Engine and what is added to a game come the same way.
    let kinds = v["AppCategories"].as_array().map_or(vec![], |a| a.iter().filter_map(Value::as_str).collect());
    let app = t("AppName")?;
    if v["bIsIncompleteInstall"] == true || !kinds.is_empty() && !kinds.contains(&"games") || t("MainGameAppName").is_some_and(|m| m != app) {
        return None;
    }
    let id = match (t("CatalogNamespace"), t("CatalogItemId")) {
        (Some(space), Some(item)) => format!("{space}%3A{item}%3A{app}"),
        _ => app.into(),
    };
    let dir = t("InstallLocation")?;
    let icon = t("LaunchExecutable").map_or(String::new(), |e| file(&format!("{}\\{e}", dir.trim_end_matches(['/', '\\']))));
    Some(Game::new(Store::Epic, t("DisplayName")?, dir, &icon, Start::Link(format!("com.epicgames.launcher://apps/{id}?action=launch&silent=true"))))
}

/// Each once, those that can be played now first, and then by when they were played.
pub fn sorted(all: Vec<Game>) -> Vec<Game> {
    let mut out: Vec<Game> = vec![];
    for g in all {
        if !out.iter().any(|o| o.key == g.key || !g.dir.is_empty() && o.dir == g.dir) {
            out.push(g);
        }
    }
    out.sort_by_cached_key(|g| (!g.installed, std::cmp::Reverse(g.last), g.name.to_lowercase()));
    out
}

/// The game a program belongs to. What only leads to a game is not playing yet.
pub fn played_by<'a>(games: &'a [Game], exe: &str) -> Option<&'a Game> {
    let exe = exe.to_lowercase();
    let name = exe.rsplit('\\').next()?.trim_end_matches(".exe");
    if name.ends_with("launcher") || name.starts_with("leagueclient") || name.contains("crash") {
        return None;
    }
    games.iter().filter(|g| g.installed && !g.dir.is_empty() && exe.starts_with(&g.dir)).max_by_key(|g| g.dir.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, place: &str, icon: &str, command: &str) -> Entry {
        Entry { key: "0x".into(), name: name.into(), place: place.into(), icon: icon.into(), command: command.into() }
    }
    fn begins(e: Entry) -> Option<(Store, Start)> {
        listed(&e).map(|g| (g.store, g.start))
    }

    #[test]
    fn knows_whose_a_game_is() {
        let link = |t: &str| Start::Link(t.into());
        let epic = entry("Fortnite", r"D:\Epic\Fortnite", r"D:\Epic\Fortnite\Boot.exe,0", r#""C:\Epic\EpicGamesLauncher.exe" "com.epicgames.launcher://apps/fn:4f:Fortnite?action=uninstall""#);
        assert_eq!(listed(&epic).unwrap().icon, r"D:\Epic\Fortnite\Boot.exe");
        assert_eq!(begins(epic), Some((Store::Epic, link("com.epicgames.launcher://apps/fn:4f:Fortnite?action=launch&silent=true"))));
        let riot = |product: &str, line: &str| {
            entry("League", "C:/Riot Games/League", "C:/x/league.ico", &format!(r#""C:\Riot Games\Riot Client\RiotClientServices.exe" --uninstall-product={product} --uninstall-patchline={line}"#))
        };
        let start = Start::Program(r"C:\Riot Games\Riot Client\RiotClientServices.exe".into(), "--launch-product=league_of_legends --launch-patchline=live".into());
        assert_eq!(begins(riot("league_of_legends", "live")), Some((Store::Riot, start)));
        assert_eq!(begins(riot("Riot_Client", "")), None, "the launcher is no game");
        let ubisoft = entry("Anno", r"D:\Anno", "", r#""C:\Ubisoft\UbisoftConnect.exe" uplay://uninstall/4553"#);
        assert_eq!(begins(ubisoft), Some((Store::Ubisoft, link("uplay://launch/4553/0"))));
        let blizzard = |uid: &str| entry("Diablo", r"D:\Diablo", r"D:\Diablo\Diablo Launcher.exe", &format!(r#""C:\Agent\Blizzard Uninstaller.exe" --lang=enUS --uid={uid} --displayname="Diablo""#));
        assert_eq!(begins(blizzard("fenris")), Some((Store::Blizzard, Start::Program(r"D:\Diablo\Diablo Launcher.exe".into(), String::new()))));
        assert_eq!(begins(blizzard("battle.net")), None);
        let ea = |icon: &str| entry("Racer", r"D:\EA\Racer", icon, r#""C:\Program Files\Common Files\EAInstaller\{1}\Cleanup.exe" uninstall_game"#);
        assert_eq!(begins(ea(r"D:\EA\Racer\racer.exe")).map(|g| g.0), Some(Store::Ea));
        assert_eq!(begins(ea(r"C:\elsewhere\setup.exe")), None, "nothing to begin it with");
        assert_eq!(begins(entry("7-Zip", r"C:\7-Zip", r"C:\7-Zip\7zFM.exe", r#""C:\7-Zip\Uninstall.exe""#)), None);
    }
    #[test]
    fn reads_what_epic_writes() {
        let item = |kind: &str, main: &str| {
            format!(
                r#"{{"DisplayName":"Hades","AppName":"Min","MainGameAppName":"{main}","CatalogNamespace":"ns","CatalogItemId":"it","InstallLocation":"D:\\Epic\\Hades","LaunchExecutable":"x64/Hades.exe","bIsIncompleteInstall":false,"AppCategories":["public","{kind}"]}}"#
            )
        };
        let g = epic(&item("games", "Min")).unwrap();
        assert_eq!((&g.name[..], &g.dir[..], &g.icon[..]), ("Hades", r"d:\epic\hades\", r"D:\Epic\Hades\x64\Hades.exe"));
        assert_eq!(g.start, Start::Link("com.epicgames.launcher://apps/ns%3Ait%3AMin?action=launch&silent=true".into()));
        assert!(epic(&item("engines", "Min")).is_none() && epic(&item("games", "Other")).is_none() && epic("{").is_none());
    }
    #[test]
    fn a_folder_is_a_folder() {
        assert_eq!([place("C:/Games/A/"), place(r"C:\"), place("")], [r"c:\games\a\", "", ""]);
    }
    #[test]
    fn what_was_played_last_comes_first() {
        let game = |name: &str, dir: &str, last, installed| Game { last, installed, ..Game::new(Store::Epic, name, dir, "", Start::App(String::new())) };
        let all = sorted(vec![game("Old", r"D:\Old", 1, true), game("Gone", "", 9, false), game("New", r"D:\New", 5, true), game("New again", "D:/New", 7, true)]);
        assert_eq!(all.iter().map(|g| &g.name[..]).collect::<Vec<_>>(), ["New", "Old", "Gone"]);
        let by = |exe: &str| played_by(&all, exe).map(|g| &g.name[..]);
        assert_eq!(by(r"D:\New\Bin\new.exe"), Some("New"));
        for not in [r"D:\Newer\a.exe", r"D:\New\New Launcher.exe", r"D:\New\LeagueClientUx.exe", ""] {
            assert_eq!(by(not), None, "{not}");
        }
    }
}
