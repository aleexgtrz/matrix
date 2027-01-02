//! Where Steam is and what it has written down. Nothing of it is changed, and nobody is asked over the network.
use crate::util::{read, reg_text, reg_u32};
use smooth_core::steam::{self, Game};
use std::path::{Path, PathBuf};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

const KEY: &str = r"Software\Valve\Steam";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Library {
    pub games: Vec<Game>,
    /// The one that runs.
    pub running: Option<u32>,
}

fn home() -> Option<PathBuf> {
    reg_text(HKEY_CURRENT_USER, KEY, "SteamPath").filter(|p| !p.is_empty()).map(|p| PathBuf::from(p.replace('/', "\\"))).filter(|p| p.is_dir())
}
/// The settings of whoever is signed in, or else of whoever was last.
fn account(home: &Path) -> Option<PathBuf> {
    let file = |id: String| home.join("userdata").join(id).join(r"config\localconfig.vdf");
    let now = reg_u32(HKEY_CURRENT_USER, &format!(r"{KEY}\ActiveProcess"), "ActiveUser").filter(|id| *id != 0).map(|id| file(id.to_string())).filter(|p| p.is_file());
    now.or_else(|| {
        let all = std::fs::read_dir(home.join("userdata")).ok()?.flatten().map(|e| file(e.file_name().to_string_lossy().into_owned()));
        all.filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p))).max().map(|p| p.1)
    })
}
/// The upright picture of a game. Newer ones lie in a folder of their own each.
fn cover(home: &Path, id: u32) -> Option<String> {
    let dir = home.join(r"appcache\librarycache").join(id.to_string());
    let inside = || std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir());
    let places: Vec<PathBuf> = std::iter::once(dir.clone()).chain(inside()).collect();
    ["library_600x900.jpg", "library_capsule.jpg"].iter().find_map(|n| places.iter().map(|p| p.join(n)).find(|p| p.is_file())).map(|p| p.to_string_lossy().into_owned())
}

/// Slow. `None`: there is no Steam here.
pub fn library() -> Option<Library> {
    let home = home()?;
    let manifests = crate::apps::steam_libs().into_iter().flat_map(|l| std::fs::read_dir(l.join("steamapps")).into_iter().flatten().flatten()).map(|e| e.path());
    let here = manifests.filter(|p| p.extension().is_some_and(|e| e == "acf")).filter_map(|p| steam::installed(&read(p)?)).collect();
    let played = account(&home).and_then(read).map(|t| steam::played(&t)).unwrap_or_default();
    let name = |id: u32| reg_text(HKEY_CURRENT_USER, &format!(r"{KEY}\Apps\{id}"), "Name").filter(|n| !n.is_empty());
    let games = steam::library(here, &played, name, |id| cover(&home, id));
    Some(Library { games, running: reg_u32(HKEY_CURRENT_USER, KEY, "RunningAppID").filter(|id| *id != 0) })
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "looks at the Steam of this computer"]
    fn finds_the_games() {
        let t = std::time::Instant::now();
        let l = super::library().unwrap();
        println!("{} games in {:?}, {:?} runs", l.games.len(), t.elapsed(), l.running);
        for g in l.games.iter().take(8) {
            println!("{} {:?} {} {} min {}", g.id, g.name, g.installed, g.minutes, g.cover.is_some());
        }
    }
}
