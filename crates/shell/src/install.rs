//! Everything written outside the data folder: starting with Windows, and
//! the installed copy. All of it belongs to the current user and can be undone.
use crate::win::{call, Call};
use smooth_core::i18n::tr;
use smooth_core::APP;
use smooth_platform::{apps, logon, taskbar, util};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use windows::core::{w, Error, HSTRING};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::{CREATE_BREAKAWAY_FROM_JOB, CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, DETACHED_PROCESS};
use windows::Win32::UI::WindowsAndMessaging::*;

type Done = windows::core::Result<()>;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Task Manager's switch for it.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const REMOVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Matrix";

fn exe() -> PathBuf {
    found(std::env::current_exe().unwrap_or_default(), std::process::id())
}
/// Where the program is that was started from there. Somebody may have moved or renamed it since. An update does so too, but
/// puts the new one in its place.
fn found(start: PathBuf, pid: u32) -> PathBuf {
    if start.is_file() {
        return start;
    }
    util::process_path(pid).map_or(start, PathBuf::from)
}
/// Whoever gets a file called "Install-Matrix.exe" only has to open it.
pub fn meant() -> bool {
    exe().file_stem().is_some_and(|n| is_installer(&n.to_string_lossy()))
}
fn is_installer(name: &str) -> bool {
    let n = name.to_lowercase();
    n.starts_with("instalar") || n.starts_with("install")
}
fn wrong(m: impl std::fmt::Display) -> Error {
    Error::new(E_FAIL, m.to_string())
}

/// The program of an entry, if it is still there.
fn starts(entry: &str) -> Option<String> {
    let there = |p: &str| Path::new(p).is_file();
    Some(smooth_core::removal::split(entry, there).0).filter(|p| there(p))
}
/// What stood under `Run` before there was a task, and still does where Windows takes none. `false`: switched off in
/// Task Manager.
fn entry() -> Option<(String, bool)> {
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, APP).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    util::reg_text(HKEY_CURRENT_USER, RUN, APP).map(|e| (e, !off))
}
pub fn autostart() -> bool {
    logon::get(APP).is_some_and(|(exe, on)| on && Path::new(&exe).is_file()) || entry().is_some_and(|(e, on)| on && starts(&e).is_some())
}
/// Start that one with Windows, one way or the other. With both it would be started twice.
fn start_with_windows(exe: &Path) -> Done {
    if logon::set(APP, &exe.to_string_lossy()).is_ok() {
        util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
        return Ok(());
    }
    util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{}\"", exe.display()))
}
/// The copy that was to start with Windows is gone or lies elsewhere now: then it is this one. Another copy that is
/// still there was chosen, and stays. This one moves from `Run` to a task.
pub fn mend_autostart() {
    if let Some((exe, on)) = logon::get(APP) {
        if on && !Path::new(&exe).is_file() {
            let _ = start_with_windows(&self::exe());
        }
        return;
    }
    if let Some((e, true)) = entry() {
        let ours = exe();
        if starts(&e).is_none_or(|p| p.eq_ignore_ascii_case(&ours.to_string_lossy())) {
            let _ = start_with_windows(&ours);
        }
    }
}
pub fn set_autostart(on: bool) -> Done {
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
    if on {
        return start_with_windows(&exe());
    }
    util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
    logon::remove(APP)
}
/// Started by Windows at sign-in, perhaps before there is a desktop. The task ends here: what it starts itself would share
/// its limits, and so would every program that is opened from the bar.
pub fn at_logon() -> Done {
    let since = Instant::now();
    while !taskbar::ready() && since.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(100));
    }
    // Nobody has asked for the settings, which a second copy would open.
    if crate::guard::running() {
        return Ok(());
    }
    launch(&exe())
}
/// Start a copy that does not end with this one.
fn launch(exe: &Path) -> Done {
    let spawn = |flags: u32| Command::new(exe).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(flags).spawn();
    let base = CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0;
    spawn(base | CREATE_BREAKAWAY_FROM_JOB.0).or_else(|_| spawn(base)).map(drop).map_err(wrong)
}

fn folder(var: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(rest)
}
fn home() -> PathBuf {
    folder("LOCALAPPDATA", r"Programs\Matrix")
}
fn shortcut() -> PathBuf {
    folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs\Matrix.lnk")
}

/// Ask the running copy to leave, and wait until its file is free.
fn stop(file: &Path) -> Done {
    call(Call::Quit);
    for _ in 0..60 {
        if !file.exists() || std::fs::OpenOptions::new().write(true).open(file).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(wrong(tr("Matrix is still running")))
}

/// Whether this is the installed copy, and not one that runs from where it was downloaded to.
pub fn installed() -> bool {
    exe() == home().join("matrix.exe")
}
/// Install from inside the running program. A second process does it, as this one has to leave for the installed copy.
pub fn begin() -> Done {
    Command::new(exe()).arg("--install").spawn().map(drop).map_err(wrong)
}
/// Copy this program to the user's programs, with a shortcut and an entry in Installed apps.
pub fn install() -> Done {
    // Shortcuts are written by a COM object.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let (from, to) = (exe(), home().join("matrix.exe"));
    if from != to {
        stop(&to)?;
        std::fs::create_dir_all(home()).map_err(wrong)?;
        std::fs::copy(&from, &to).map_err(wrong)?;
    }
    let path = to.to_string_lossy();
    apps::write_link(&shortcut(), &path, "", tr("A shell for Windows 11"))?;
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    for (k, v) in [
        ("DisplayName", APP),
        ("DisplayVersion", env!("CARGO_PKG_VERSION")),
        ("Publisher", APP),
        ("DisplayIcon", &path),
        ("InstallLocation", &home().to_string_lossy()),
        ("UninstallString", &format!("\"{path}\" --uninstall")),
    ] {
        util::reg_set_text(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    for (k, v) in [("EstimatedSize", size), ("NoModify", 1), ("NoRepair", 1)] {
        util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    if from != to {
        // From now on Windows starts the installed copy, not the downloaded one.
        if autostart() {
            start_with_windows(&to)?;
        }
        launch(&to)?;
    }
    Ok(())
}

/// After an update: *Installed apps* in Windows should show the version that is there now.
pub fn refresh() {
    let to = home().join("matrix.exe");
    if exe() != to || util::reg_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion").is_none() {
        return;
    }
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    let _ = util::reg_set_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion", env!("CARGO_PKG_VERSION"));
    let _ = util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, "EstimatedSize", size);
}

/// Undo all of it. Settings and lists are deleted only when the user says so.
pub fn uninstall() -> Done {
    let ask = |text: &str, kind| unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(APP), kind | MB_SETFOREGROUND) };
    if ask(tr("Remove Matrix from this computer?"), MB_YESNO | MB_ICONQUESTION) != IDYES {
        return Ok(());
    }
    let to = home().join("matrix.exe");
    call(Call::Quit);
    std::thread::sleep(Duration::from_millis(1500));
    taskbar::restore();
    let _ = set_autostart(false);
    let _ = std::fs::remove_file(shortcut());
    crate::update::clean_beside(&to);
    util::reg_delete_tree(HKEY_CURRENT_USER, REMOVE);
    // A folder chosen by a variable may hold more than our files.
    let ours = std::env::var_os("MATRIX_HOME").is_none() && util::data_dir().exists();
    if ours && ask(tr("Delete your settings, notes and lists too?"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES {
        let _ = std::fs::remove_dir_all(util::data_dir());
    } else if ours {
        smooth_core::store::forget(&util::data_dir());
    }
    ask(tr("Matrix has been removed."), MB_OK | MB_ICONINFORMATION);
    if exe() == to {
        // A running program cannot delete itself, so a command does it a moment later:
        // this one file, and its folder if nothing else is in it.
        let line = format!("/C ping -n 4 127.0.0.1 >nul & del /q \"{}\" & rmdir \"{}\"", to.display(), home().display());
        Command::new(util::system("cmd.exe")).raw_arg(line).current_dir(std::env::temp_dir()).creation_flags(CREATE_NO_WINDOW.0).spawn().map_err(wrong)?;
    } else {
        let _ = std::fs::remove_file(&to);
        let _ = std::fs::remove_dir(home());
    }
    Ok(())
}

pub fn failed(e: &Error) {
    if std::env::var_os("MATRIX_TEST").is_some() {
        return eprintln!("{e}");
    }
    unsafe {
        MessageBoxW(None, &HSTRING::from(e.message()), w!("Matrix"), MB_OK | MB_ICONERROR);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_says_what_it_is_for() {
        for n in ["Instalar Matrix", "Instalar Matrix (1)", "install-matrix"] {
            assert!(super::is_installer(n), "{n}");
        }
        for n in ["matrix", "matrix (1)", ""] {
            assert!(!super::is_installer(n), "{n}");
        }
    }
    #[test]
    fn finds_a_program_that_was_moved_while_it_runs() {
        let dir = std::env::temp_dir().join(format!("matrix-moved-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Programs")).unwrap();
        let (start, moved) = (dir.join("a.exe"), dir.join("Programs").join("b (1).exe"));
        std::fs::copy(util::system("ping.exe"), &start).unwrap();
        let mut running = Command::new(&start).args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn().unwrap();
        let at_first = found(start.clone(), running.id());
        std::fs::rename(&start, &moved).unwrap();
        let later = found(start.clone(), running.id());
        // An update puts another file there.
        std::fs::write(&start, "new").unwrap();
        let updated = found(start.clone(), running.id());
        let _ = running.kill();
        let _ = running.wait();
        let same = later.canonicalize().ok() == moved.canonicalize().ok();
        let _ = std::fs::remove_dir_all(dir);
        assert_eq!((at_first, updated), (start.clone(), start));
        assert!(same, "{later:?}");
    }
    #[test]
    fn notices_that_the_copy_to_start_is_gone() {
        let here = std::env::current_exe().unwrap().display().to_string();
        for there in [format!("\"{here}\""), here.clone(), format!("\"{here}\" --later")] {
            assert_eq!(starts(&there).as_ref(), Some(&here));
        }
        for gone in [format!("\"{here}.gone.exe\""), String::new(), r#""C:\Nowhere\matrix.exe"#.into()] {
            assert!(starts(&gone).is_none(), "{gone}");
        }
    }
}
