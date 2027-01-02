//! Starting with Windows, as a task. What is under `Run` has to wait until Explorer comes to it, one program after
//! another, and that can take a minute; a task starts at once. It belongs to the user and needs no administrator.
use windows::core::{Error, Result, BSTR};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::TaskScheduler::{ITaskFolder, ITaskService, TaskScheduler, TASK_CREATE_OR_UPDATE, TASK_LOGON_INTERACTIVE_TOKEN};
use windows::Win32::System::Variant::VARIANT;

/// What the program is told when the task starts it.
pub const ARG: &str = "--logon";

/// Tasks of all users lie in the same folder.
fn name(app: &str) -> String {
    format!("{app} ({})", std::env::var("USERNAME").unwrap_or_default())
}
fn user() -> String {
    let var = |k| std::env::var(k).unwrap_or_default();
    format!("{}\\{}", var("USERDOMAIN"), var("USERNAME"))
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
fn plain(s: &str) -> String {
    s.replace("&quot;", "\"").replace("&apos;", "'").replace("&gt;", ">").replace("&lt;", "<").replace("&amp;", "&")
}
/// Without the settings Windows would end it after three days, leave it out on battery and give it a low priority.
fn task(exe: &str, user: &str) -> String {
    let (exe, user) = (escape(exe), escape(user));
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <IdleSettings><StopOnIdleEnd>false</StopOnIdleEnd><RestartOnIdle>false</RestartOnIdle></IdleSettings>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>"{exe}"</Command><Arguments>{ARG}</Arguments></Exec></Actions>
</Task>"#
    )
}
/// The program a task starts.
fn command(xml: &str) -> Option<String> {
    let (_, rest) = xml.split_once("<Command>")?;
    Some(plain(rest.split_once("</Command>")?.0).trim_matches('"').into())
}

/// On a thread of its own, so that it does not matter how the caller uses COM.
fn ask<T: Send + 'static>(f: impl FnOnce(&ITaskFolder) -> Result<T> + Send + 'static) -> Result<T> {
    let run = move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let none = VARIANT::default();
        s.Connect(&none, &none, &none, &none)?;
        f(&s.GetFolder(&BSTR::from("\\"))?)
    };
    std::thread::spawn(run).join().unwrap_or_else(|_| Err(Error::from_hresult(E_FAIL)))
}

/// The program that starts at sign-in, and whether that is switched on.
pub fn get(app: &str) -> Option<(String, bool)> {
    let name = name(app);
    ask(move |f| unsafe {
        let t = f.GetTask(&name.as_str().into())?;
        Ok((command(&t.Xml()?.to_string()).unwrap_or_default(), t.Enabled()?.as_bool()))
    })
    .ok()
}
pub fn set(app: &str, exe: &str) -> Result<()> {
    let (name, xml) = (name(app), task(exe, &user()));
    ask(move |f| unsafe {
        let none = VARIANT::default();
        f.RegisterTask(&name.as_str().into(), &xml.as_str().into(), TASK_CREATE_OR_UPDATE.0, &none, &none, TASK_LOGON_INTERACTIVE_TOKEN, &none).map(drop)
    })
}
pub fn remove(app: &str) -> Result<()> {
    let name = name(app);
    ask(move |f| unsafe {
        if f.GetTask(&name.as_str().into()).is_ok() {
            f.DeleteTask(&name.as_str().into(), 0)
        } else {
            Ok(())
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_comes_back_as_it_was() {
        for exe in [r"C:\Users\Ada & Bo\matrix.exe", r"C:\Łódź\it's <1>\matrix.exe"] {
            assert_eq!(command(&task(exe, r"PC\Ada & Bo")).as_deref(), Some(exe));
        }
        assert_eq!(command("<Task/>"), None);
    }
    #[test]
    #[ignore = "writes a task and takes it away again"]
    fn windows_takes_the_task() {
        let app = "Matrix test";
        let exe = r"C:\Nowhere & else\matrix.exe";
        set(app, exe).unwrap();
        let got = get(app);
        remove(app).unwrap();
        assert_eq!((got, get(app)), (Some((exe.into(), true)), None));
        remove(app).unwrap();
    }
}
