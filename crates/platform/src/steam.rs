//! Where Steam is and what it has written down. Nothing of it is changed, and nobody is asked over the network.
use crate::util::{self, read, reg_text, reg_u32};
use smooth_core::games::{self, Start, Store};
use smooth_core::steam;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use windows::core::HSTRING;
use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::System::Registry::{RegCloseKey, RegNotifyChangeKeyValue, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};

const KEY: &str = r"Software\Valve\Steam";

/// The game that runs. Without Steam nobody takes it back, so that alone does not say much.
fn running(key: &str) -> Option<u32> {
    let id = reg_u32(HKEY_CURRENT_USER, key, "RunningAppID").filter(|id| *id != 0)?;
    reg_u32(HKEY_CURRENT_USER, &format!(r"{key}\ActiveProcess"), "pid").and_then(util::started).map(|_| id)
}
/// Since when something runs out of the folder of a game. Right after the click there is nothing yet, so then it is now.
fn since(dir: &str) -> i64 {
    let now = util::local_now();
    if dir.is_empty() {
        return now;
    }
    let its = util::processes().into_iter().filter(|p| util::process_path(*p).is_some_and(|p| p.to_lowercase().starts_with(dir)));
    let first = its.filter_map(util::started).min().and_then(|t| t.elapsed().ok());
    now - first.map_or(0, |d| d.as_secs() as i64)
}
/// Says when a game starts or ends, also if one runs already.
pub fn watch(tell: impl Fn() + Send + 'static) {
    watch_at(KEY, move |_| tell());
}
fn watch_at(key: &'static str, tell: impl Fn(Option<u32>) + Send + 'static) {
    let mut k = HKEY::default();
    // No Steam, nothing to wait for.
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(key), None, KEY_NOTIFY, &mut k) }.is_err() {
        return;
    }
    let k = k.0 as isize;
    util::thread("games", move || unsafe {
        let k = HKEY(k as _);
        let Ok(changed) = CreateEventW(None, false, false, None) else { return };
        let mut was = None;
        // First the watching and then the look, or what changes in between would be missed.
        while RegNotifyChangeKeyValue(k, false, REG_NOTIFY_CHANGE_LAST_SET, Some(changed), true).is_ok() {
            let now = running(key);
            if now != was {
                was = now;
                tell(now);
            }
            if WaitForSingleObject(changed, INFINITE) != WAIT_OBJECT_0 {
                break;
            }
        }
        let _ = CloseHandle(changed);
        let _ = RegCloseKey(k);
    });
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

/// The names of games that are not installed. They hardly change, so each is looked for once.
fn names(home: &Path, wanted: HashSet<u32>) -> HashMap<u32, String> {
    type Known = (HashSet<u32>, HashMap<u32, String>);
    static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let (asked, found) = known.get_or_insert_default();
    let new: HashSet<u32> = wanted.difference(asked).copied().collect();
    if !new.is_empty() {
        let dir = home.join("appcache");
        let parts = std::fs::read_dir(dir.join("appinfo")).into_iter().flatten().flatten().map(|f| f.path());
        for f in std::iter::once(dir.join("appinfo.vdf")).chain(parts).filter(|p| p.extension().is_some_and(|e| e == "vdf")) {
            found.extend(std::fs::read(f).map(|b| steam::names(&b, &new)).unwrap_or_default());
        }
        asked.extend(new);
    }
    found.clone()
}

/// What there is, and which of it runs since when. Slow.
pub fn library() -> (Vec<games::Game>, Option<(String, i64)>) {
    let Some(home) = home() else { return Default::default() };
    let mut here = vec![];
    for lib in crate::apps::steam_libs() {
        let files = std::fs::read_dir(lib.join("steamapps")).into_iter().flatten().flatten().map(|e| e.path());
        for mut g in files.filter(|p| p.extension().is_some_and(|e| e == "acf")).filter_map(|p| steam::installed(&read(p)?)) {
            if !g.dir.is_empty() {
                g.dir = lib.join(r"steamapps\common").join(&g.dir).to_string_lossy().into_owned();
            }
            here.push(g);
        }
    }
    let played = account(&home).and_then(read).map(|t| steam::played(&t)).unwrap_or_default();
    let name = |id: u32| reg_text(HKEY_CURRENT_USER, &format!(r"{KEY}\Apps\{id}"), "Name").filter(|n| !n.is_empty());
    let shop = {
        let here: std::collections::HashSet<u32> = here.iter().map(|g: &steam::Game| g.id).collect();
        names(&home, played.keys().copied().filter(|id| !here.contains(id)).collect())
    };
    let name = |id: u32| name(id).or_else(|| shop.get(&id).cloned());
    let (mut all, mut runs) = (vec![], None);
    let now = running(KEY);
    for g in steam::library(here, &played, name, |id| cover(&home, id)) {
        let link = format!("steam://rungameid/{}", g.id);
        let game = games::Game {
            key: link.clone(),
            installed: g.installed,
            last: g.last,
            minutes: g.minutes,
            cover: g.cover,
            ..games::Game::new(Store::Steam, &g.name, &g.dir, &link, Start::Link(link.clone()))
        };
        if now == Some(g.id) {
            runs = Some((link, since(&game.dir)));
        }
        all.push(game);
    }
    (all, runs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hears_of_a_game_that_starts_and_ends() {
        const AT: &str = r"Software\Matrix test games";
        let game = |id| util::reg_set_u32(HKEY_CURRENT_USER, AT, "RunningAppID", id).unwrap();
        game(7);
        let (tx, rx) = std::sync::mpsc::channel();
        watch_at(AT, move |id| {
            let _ = tx.send(id);
        });
        let next = || rx.recv_timeout(std::time::Duration::from_millis(500)).ok();
        // Left behind by a Steam that is gone.
        let stale = next();
        util::reg_set_u32(HKEY_CURRENT_USER, &format!(r"{AT}\ActiveProcess"), "pid", std::process::id()).unwrap();
        game(8);
        let begun = next();
        game(0);
        let ended = next();
        util::reg_delete_tree(HKEY_CURRENT_USER, AT);
        assert_eq!((stale, begun, ended), (None, Some(Some(8)), Some(None)));
    }
}
