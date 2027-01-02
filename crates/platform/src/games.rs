//! The games on this computer, from what their launchers and Windows have written down. Nobody is asked over the network.
use crate::util::{read, reg_bytes, reg_keys, reg_text};
use crate::{apps, steam};
use smooth_core::games::{self, Game, Start, Store};
use std::path::Path;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Library {
    pub games: Vec<Game>,
    /// The one that Steam says runs, and since when, in local seconds.
    pub running: Option<(String, i64)>,
}

/// Those of GOG have a list of their own. What is added to a game depends on it.
fn gog() -> Vec<Game> {
    const LIST: &str = r"SOFTWARE\WOW6432Node\GOG.com\Games";
    let one = |id: String| {
        let t = |k| reg_text(HKEY_LOCAL_MACHINE, &format!("{LIST}\\{id}"), k).filter(|t| !t.is_empty());
        let (name, dir, exe) = (t("gameName")?, t("path")?, t("exe")?);
        let start = Start::Program(exe.clone(), t("launchParam").unwrap_or_default());
        t("dependsOn").is_none().then(|| Game::new(Store::Gog, &name, &dir, &exe, start))
    };
    reg_keys(HKEY_LOCAL_MACHINE, LIST).into_iter().filter_map(one).collect()
}
fn epic() -> Vec<Game> {
    let dir = Path::new(&std::env::var_os("ProgramData").unwrap_or_default()).join(r"Epic\EpicGamesLauncher\Data\Manifests");
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "item"));
    files.filter_map(|p| games::epic(&read(p)?)).collect()
}
/// A game from the Store says so with a file.
fn xbox(apps: Vec<apps::App>) -> Vec<Game> {
    let game = |a: &apps::App| a.id.contains('!') && !a.place.is_empty() && Path::new(&a.place).join("MicrosoftGame.config").is_file();
    apps.into_iter().filter(game).map(|a| Game::new(Store::Xbox, &a.name, &a.place, &a.id, Start::App(a.id.clone()))).collect()
}
/// When Windows last saw a game run, in Unix seconds, by its program.
fn seen() -> Vec<(String, i64)> {
    const LIST: &str = r"System\GameConfigStore\Children";
    let one = |k: String| {
        let at = format!("{LIST}\\{k}");
        let when = u64::from_le_bytes(reg_bytes(HKEY_CURRENT_USER, &at, "LastAccessed")?.try_into().ok()?);
        Some((reg_text(HKEY_CURRENT_USER, &at, "MatchedExeFullPath")?.to_lowercase(), (when / 10_000_000) as i64 - 11_644_473_600))
    };
    reg_keys(HKEY_CURRENT_USER, LIST).into_iter().filter_map(one).collect()
}

/// Slow. `apps` is what Windows lists.
pub fn library(apps: Vec<apps::App>) -> Library {
    let (mut all, running) = steam::library();
    let mut others = epic();
    others.extend(apps::entries().iter().filter_map(games::listed));
    others.extend(gog());
    // A game that was only deleted stays in the lists.
    others.retain(|g| !g.dir.is_empty() && Path::new(&g.dir).is_dir());
    others.extend(xbox(apps));
    let seen = seen();
    for g in &mut others {
        g.last = seen.iter().filter(|s| s.0.starts_with(&g.dir)).map(|s| s.1).max().unwrap_or(0);
    }
    all.extend(others);
    Library { games: games::sorted(all), running }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "looks at the games of this computer"]
    fn finds_the_games() {
        let t = std::time::Instant::now();
        let l = super::library(crate::apps::installed());
        println!("{} games in {:?}, {:?} runs", l.games.len(), t.elapsed(), l.running);
        println!(
            "without a name {}, without a picture {:?}",
            l.games.iter().filter(|g| g.name.is_empty()).count(),
            l.games.iter().filter(|g| !g.installed && g.cover.is_none()).map(|g| &g.name).collect::<Vec<_>>()
        );
        for g in l.games.iter().filter(|g| g.installed) {
            println!("{:?} {} last {} {} min cover {} icon {} {:?}", g.store, g.name, g.last, g.minutes, g.cover.is_some(), g.icon, g.start);
        }
    }
}
