//! The microphone and the headphones of Discord, through the pipe its app listens on.
//!
//! Discord asks its user once whether we may. What it gives us then is kept encrypted for this Windows account.
//! Nothing but the picture and the permission goes over the network, and only to Discord.
use crate::image::{self, Pixels};
use crate::{util, web, Post};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Pipes::PeekNamedPipe;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::*;

/// Our own registration with Discord. It is no secret.
const CLIENT: &str = "1587814206781259849";
const TOKEN: &str = "https://discord.com/api/oauth2/token";
/// It has to be one of those in the registration, though nothing ever goes there.
const BACK: &str = "http://127.0.0.1";
/// How often to look whether Discord has been started.
const AGAIN: Duration = Duration::from_secs(5);
/// No message of theirs is anywhere near as long.
const LONGEST: usize = 4 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// Its user has not allowed it, or not yet been asked.
    Needed,
    /// Discord is asking right now.
    Asking,
    Given,
}
/// Whoever is signed in to the Discord that is running.
#[derive(Clone, Debug)]
pub struct Me {
    pub name: String,
    pub picture: Option<Arc<Pixels>>,
    pub access: Access,
    pub muted: bool,
    /// Hears nothing, and is not heard either.
    pub deaf: bool,
    /// In a voice channel or a call. Only there Discord knows whether one speaks.
    pub room: bool,
    /// The others hear something right now.
    pub talking: bool,
}
impl Me {
    pub fn silent(&self) -> bool {
        self.muted || self.deaf
    }
}
impl PartialEq for Me {
    fn eq(&self, o: &Self) -> bool {
        let same = match (&self.picture, &o.picture) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        same && (&self.name, self.access, self.muted, self.deaf, self.room, self.talking) == (&o.name, o.access, o.muted, o.deaf, o.room, o.talking)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    /// Have Discord ask for the permission.
    Ask,
    Mute,
    Deafen,
}

struct Bell(HANDLE);
unsafe impl Send for Bell {}
unsafe impl Sync for Bell {}
impl Bell {
    fn new(manual: bool) -> Result<Bell> {
        unsafe { CreateEventW(None, manual, false, None).map(Bell) }
    }
    fn ring(&self) {
        unsafe {
            let _ = SetEvent(self.0);
        }
    }
}
impl Drop for Bell {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// While there is one, a thread stays in touch with Discord.
pub struct Remote {
    to: Option<Sender<Cmd>>,
    bell: Arc<Bell>,
}
impl Remote {
    pub fn send(&self, c: Cmd) {
        if let Some(to) = &self.to {
            let _ = to.send(c);
            self.bell.ring();
        }
    }
}
impl Drop for Remote {
    fn drop(&mut self) {
        self.to = None;
        self.bell.ring();
    }
}

/// The open pipe. A read is always under way, so that nobody has to look every now and then.
struct Pipe {
    h: HANDLE,
    done: Bell,
    over: Box<OVERLAPPED>,
    buf: Box<[u8; 8192]>,
    inbox: Vec<u8>,
    pending: bool,
}
enum Heard {
    Message(u32, Vec<u8>),
    Bell,
    Gone,
}
impl Pipe {
    fn open() -> Option<Pipe> {
        for n in 0..10 {
            let name = HSTRING::from(format!(r"\\.\pipe\discord-ipc-{n}"));
            // Whoever is at the other end may know who we are, but not act for us.
            let flags = FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION;
            let Ok(h) = (unsafe { CreateFileW(&name, GENERIC_READ.0 | GENERIC_WRITE.0, FILE_SHARE_NONE, None, OPEN_EXISTING, flags, None) }) else { continue };
            let Ok(done) = Bell::new(true) else {
                unsafe {
                    let _ = CloseHandle(h);
                }
                return None;
            };
            return Some(Pipe { h, done, over: Default::default(), buf: Box::new([0; 8192]), inbox: vec![], pending: false });
        }
        None
    }
    fn send(&self, op: u32, body: &[u8]) -> bool {
        let mut b = op.to_le_bytes().to_vec();
        b.extend((body.len() as u32).to_le_bytes());
        b.extend(body);
        let Ok(done) = Bell::new(true) else { return false };
        let mut over = OVERLAPPED { hEvent: done.0, ..Default::default() };
        let mut n = 0;
        unsafe {
            match WriteFile(self.h, Some(&b), None, Some(&mut over)) {
                Err(e) if e.code() != ERROR_IO_PENDING.to_hresult() => return false,
                _ => {}
            }
            // One that hangs must not take us with it.
            if WaitForSingleObject(done.0, 3000) != WAIT_OBJECT_0 {
                let _ = CancelIoEx(self.h, Some(&over));
            }
            GetOverlappedResult(self.h, &over, &mut n, true).is_ok() && n as usize == b.len()
        }
    }
    fn call(&self, v: Value) -> bool {
        self.send(1, v.to_string().as_bytes())
    }
    /// Wait for a message or for the bell.
    fn hear(&mut self, bell: &Bell) -> Heard {
        loop {
            match frame(&mut self.inbox) {
                Ok(Some((op, body))) => return Heard::Message(op, body),
                Ok(None) => {}
                Err(()) => return Heard::Gone,
            }
            unsafe {
                if !self.pending {
                    *self.over = OVERLAPPED { hEvent: self.done.0, ..Default::default() };
                    match ReadFile(self.h, Some(&mut self.buf[..]), None, Some(&mut *self.over)) {
                        Err(e) if e.code() != ERROR_IO_PENDING.to_hresult() => return Heard::Gone,
                        _ => self.pending = true,
                    }
                }
                match WaitForMultipleObjects(&[self.done.0, bell.0], false, INFINITE) {
                    WAIT_OBJECT_0 => {
                        let mut n = 0;
                        let ok = GetOverlappedResult(self.h, &*self.over, &mut n, true).is_ok();
                        self.pending = false;
                        if !ok || n == 0 {
                            return Heard::Gone;
                        }
                        self.inbox.extend_from_slice(&self.buf[..n as usize]);
                    }
                    e if e.0 == WAIT_OBJECT_0.0 + 1 => return Heard::Bell,
                    _ => return Heard::Gone,
                }
            }
        }
    }
    fn alive(&self) -> bool {
        unsafe { PeekNamedPipe(self.h, None, 0, None, None, None) }.is_ok()
    }
}
impl Drop for Pipe {
    fn drop(&mut self) {
        unsafe {
            if self.pending {
                // Windows writes into the buffer until it says that it has stopped.
                let _ = CancelIoEx(self.h, Some(&*self.over));
                let mut n = 0;
                let _ = GetOverlappedResult(self.h, &*self.over, &mut n, true);
            }
            let _ = CloseHandle(self.h);
        }
    }
}

/// Take the first whole message out of what has arrived: what kind it is, its length, and then itself.
fn frame(b: &mut Vec<u8>) -> std::result::Result<Option<(u32, Vec<u8>)>, ()> {
    let word = |at: usize| b.get(at..at + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    let (Some(op), Some(n)) = (word(0), word(4)) else { return Ok(None) };
    let n = n as usize;
    if n > LONGEST {
        return Err(());
    }
    if b.len() < 8 + n {
        return Ok(None);
    }
    let rest = b.split_off(8 + n);
    let body = std::mem::replace(b, rest).split_off(8);
    Ok(Some((op, body)))
}

/// What Discord gave us instead of a password.
#[derive(Clone, Debug, PartialEq)]
struct Keys {
    access: String,
    refresh: String,
    until: i64,
}
fn kept() -> PathBuf {
    util::data_dir().join("discord.key")
}
fn crypt(b: &[u8], lock: bool) -> Option<Vec<u8>> {
    let from = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as _ };
    let mut to = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if lock {
            CryptProtectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?;
        } else {
            CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?;
        }
        let out = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(to.pbData as _)));
        Some(out)
    }
}
impl Keys {
    fn load() -> Option<Keys> {
        let v: Value = serde_json::from_slice(&crypt(&std::fs::read(kept()).ok()?, false)?).ok()?;
        Some(Keys { access: v["access"].as_str()?.into(), refresh: v["refresh"].as_str()?.into(), until: v["until"].as_i64()? })
    }
    fn save(&self) {
        let v = json!({"access": self.access, "refresh": self.refresh, "until": self.until}).to_string();
        if let Some(b) = crypt(v.as_bytes(), true) {
            let _ = std::fs::write(kept(), b);
        }
    }
    fn read(answer: &str, now: i64) -> Option<Keys> {
        let v: Value = serde_json::from_str(answer).ok()?;
        Some(Keys { access: v["access_token"].as_str()?.into(), refresh: v["refresh_token"].as_str()?.into(), until: now + v["expires_in"].as_i64()? })
    }
    /// `None` if Discord says no; an error if it could not be asked.
    fn ask(form: &str) -> Result<Option<Keys>> {
        match web::post(TOKEN, form) {
            Ok(b) => {
                let k = Keys::read(&b, util::now());
                if let Some(k) = &k {
                    k.save();
                }
                Ok(k)
            }
            Err(e) if web::refused(&e) => Ok(None),
            Err(e) => Err(e),
        }
    }
    fn renew(&self) -> Result<Option<Keys>> {
        Keys::ask(&format!("client_id={CLIENT}&grant_type=refresh_token&refresh_token={}", smooth_core::search::encode(&self.refresh)))
    }
}

/// Letters for bytes, as they may stand in an address.
fn letters(b: &[u8]) -> String {
    const ALL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for c in b.chunks(3) {
        let v = (0..3).fold(0u32, |v, i| v << 8 | *c.get(i).unwrap_or(&0) as u32);
        (0..=c.len()).for_each(|i| out.push(ALL[(v >> (18 - 6 * i) & 63) as usize] as char));
    }
    out
}
fn sum(b: &[u8]) -> Option<[u8; 32]> {
    let mut sum = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut sum) }.is_ok().then_some(sum)
}

/// Where the picture of a user is. Those without one have one of six that Discord draws.
fn picture_of(user: &Value) -> Option<String> {
    let id = user["id"].as_str()?.parse::<u64>().ok()?;
    let own = user["avatar"].as_str().filter(|a| !a.is_empty() && a.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'));
    Some(match own {
        Some(a) => format!("https://cdn.discordapp.com/avatars/{id}/{a}.png?size=128"),
        None => format!("https://cdn.discordapp.com/embed/avatars/{}.png", (id >> 22) % 6),
    })
}

/// Take over what a message says about the microphone and the headphones. Did it say anything?
fn heard(me: &mut Me, data: &Value) -> bool {
    let (mute, deaf) = (data["mute"].as_bool(), data["deaf"].as_bool());
    me.muted = mute.unwrap_or(me.muted);
    me.deaf = deaf.unwrap_or(me.deaf);
    me.talking &= !me.silent();
    mute.is_some() || deaf.is_some()
}
/// What to ask for. As in Discord itself, whoever wants to speak wants to hear again, too.
fn wanted(me: &Me, c: Cmd) -> Option<Value> {
    match c {
        Cmd::Mute if me.silent() => Some(json!({"mute": false, "deaf": false})),
        Cmd::Mute => Some(json!({"mute": true})),
        Cmd::Deafen => Some(json!({"deaf": !me.deaf})),
        Cmd::Ask => None,
    }
}

/// Hear from Discord when somebody in this channel begins or stops to speak, or no longer.
fn follow(pipe: &Pipe, room: &str, on: bool) {
    for evt in ["SPEAKING_START", "SPEAKING_STOP"] {
        pipe.call(json!({"nonce": "talk", "cmd": if on { "SUBSCRIBE" } else { "UNSUBSCRIBE" }, "evt": evt, "args": {"channel_id": room}}));
    }
}

struct Talk {
    post: Post<Option<Me>>,
    rx: Receiver<Cmd>,
    bell: Arc<Bell>,
    /// Ask for the permission as soon as there is somebody to ask.
    ask: bool,
    /// The picture, and where it came from.
    picture: Option<(String, Arc<Pixels>)>,
}
impl Talk {
    /// What has been asked for since the last time, or an error when nobody needs us any more.
    fn asked(&self) -> std::result::Result<Vec<Cmd>, ()> {
        let mut all = vec![];
        loop {
            match self.rx.try_recv() {
                Ok(c) => all.push(c),
                Err(TryRecvError::Empty) => return Ok(all),
                Err(TryRecvError::Disconnected) => return Err(()),
            }
        }
    }
    /// From the first word until Discord closes. An error when nobody needs us any more.
    fn talk(&mut self, mut pipe: Pipe) -> std::result::Result<(), ()> {
        let mut me: Option<Me> = None;
        let mut told: Option<Me> = None;
        let mut proof = String::new();
        let mut keys = Keys::load();
        let mut renewed = false;
        let mut own = String::new();
        let mut room: Option<String> = None;
        if !pipe.send(0, json!({"v": 1, "client_id": CLIENT}).to_string().as_bytes()) {
            return Ok(());
        }
        let hello = |pipe: &Pipe, k: &Keys| pipe.call(json!({"nonce": "in", "cmd": "AUTHENTICATE", "args": {"access_token": k.access}}));
        loop {
            // May we, or do we have to ask?
            let mut beg = false;
            match pipe.hear(&self.bell) {
                Heard::Gone => return Ok(()),
                Heard::Bell => {
                    for c in self.asked()? {
                        match (&me, c) {
                            (Some(m), Cmd::Ask) => beg = m.access == Access::Needed,
                            (None, Cmd::Ask) => self.ask = true,
                            (Some(m), c) if m.access == Access::Given => {
                                if let Some(args) = wanted(m, c) {
                                    pipe.call(json!({"nonce": "set", "cmd": "SET_VOICE_SETTINGS", "args": args}));
                                }
                            }
                            _ => {}
                        }
                    }
                }
                Heard::Message(3, body) => {
                    pipe.send(4, &body);
                }
                Heard::Message(1, body) => {
                    let Ok(v) = serde_json::from_slice::<Value>(&body) else { continue };
                    let (cmd, evt, data) = (v["cmd"].as_str().unwrap_or(""), v["evt"].as_str().unwrap_or(""), &v["data"]);
                    let wrong = evt == "ERROR";
                    match (cmd, evt) {
                        (_, "READY") => {
                            let user = &data["user"];
                            own = user["id"].as_str().unwrap_or_default().into();
                            let name = user["global_name"].as_str().or(user["username"].as_str()).unwrap_or("Discord");
                            let url = picture_of(user);
                            if self.picture.as_ref().map(|p| &p.0) != url.as_ref() {
                                self.picture = url.and_then(|u| Some((u.clone(), Arc::new(image::decode(&web::fetch(&u, 2 << 20, |_| {}).ok()?, 128).ok()?))));
                            }
                            me = Some(Me { name: name.into(), picture: self.picture.as_ref().map(|p| p.1.clone()), access: Access::Needed, muted: false, deaf: false, room: false, talking: false });
                            // A day before it ends is a good time for a new one.
                            if let Some(k) = keys.clone().filter(|k| k.until < util::now() + 86_400) {
                                match k.renew() {
                                    Ok(new) => (keys, renewed) = (new, true),
                                    Err(_) if k.until > util::now() => {}
                                    Err(_) => return Ok(()),
                                }
                            }
                            match &keys {
                                // Say nothing until it is known: it takes no time.
                                Some(k) => {
                                    hello(&pipe, k);
                                    continue;
                                }
                                None => beg = std::mem::take(&mut self.ask),
                            }
                        }
                        ("AUTHORIZE", _) => {
                            let code = data["code"].as_str().filter(|_| !wrong);
                            let form = code.map(|c| {
                                format!(
                                    "client_id={CLIENT}&grant_type=authorization_code&code={}&code_verifier={proof}&redirect_uri={}",
                                    smooth_core::search::encode(c),
                                    smooth_core::search::encode(BACK)
                                )
                            });
                            keys = form.and_then(|f| Keys::ask(&f).ok().flatten());
                            match &keys {
                                Some(k) => {
                                    renewed = true;
                                    hello(&pipe, k);
                                }
                                None => me.iter_mut().for_each(|m| m.access = Access::Needed),
                            }
                        }
                        ("AUTHENTICATE", _) if wrong => {
                            // It may have been taken back, or only be too old.
                            let new = keys.take().filter(|_| !renewed).map(|k| k.renew());
                            renewed = true;
                            match new {
                                Some(Ok(Some(k))) => {
                                    hello(&pipe, &k);
                                    keys = Some(k);
                                    continue;
                                }
                                Some(Err(_)) => return Ok(()),
                                _ => {
                                    let _ = std::fs::remove_file(kept());
                                }
                            }
                        }
                        ("AUTHENTICATE", _) => {
                            self.ask = false;
                            pipe.call(json!({"nonce": "sub", "cmd": "SUBSCRIBE", "evt": "VOICE_SETTINGS_UPDATE", "args": {}}));
                            pipe.call(json!({"nonce": "get", "cmd": "GET_VOICE_SETTINGS", "args": {}}));
                            pipe.call(json!({"nonce": "sub", "cmd": "SUBSCRIBE", "evt": "VOICE_CHANNEL_SELECT", "args": {}}));
                            pipe.call(json!({"nonce": "room", "cmd": "GET_SELECTED_VOICE_CHANNEL", "args": {}}));
                            continue;
                        }
                        ("GET_VOICE_SETTINGS" | "SET_VOICE_SETTINGS", _) | (_, "VOICE_SETTINGS_UPDATE") if !wrong => {
                            if let Some(m) = &mut me {
                                if heard(m, data) {
                                    m.access = Access::Given;
                                }
                            }
                        }
                        ("GET_SELECTED_VOICE_CHANNEL", _) | (_, "VOICE_CHANNEL_SELECT") if !wrong => {
                            let now = data["id"].as_str().or(data["channel_id"].as_str()).map(String::from);
                            if now != room {
                                room.iter().for_each(|r| follow(&pipe, r, false));
                                now.iter().for_each(|r| follow(&pipe, r, true));
                                room = now;
                                me.iter_mut().for_each(|m| (m.room, m.talking) = (room.is_some(), false));
                            }
                        }
                        (_, "SPEAKING_START" | "SPEAKING_STOP") if cmd == "DISPATCH" && data["user_id"].as_str() == Some(&own) => {
                            me.iter_mut().for_each(|m| m.talking = evt == "SPEAKING_START" && m.room && !m.silent());
                        }
                        _ => {}
                    }
                }
                // It says goodbye, and why.
                Heard::Message(..) => return Ok(()),
            }
            if beg {
                let mut b = [0u8; 48];
                let ok = unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_ok();
                proof = letters(&b);
                if let Some(sum) = sum(proof.as_bytes()).filter(|_| ok) {
                    let args = json!({"client_id": CLIENT, "scopes": ["rpc", "rpc.voice.read", "rpc.voice.write"], "code_challenge": letters(&sum), "code_challenge_method": "S256"});
                    if pipe.call(json!({"nonce": "ask", "cmd": "AUTHORIZE", "args": args})) {
                        me.iter_mut().for_each(|m| m.access = Access::Asking);
                    }
                }
            }
            if me != told {
                told = me.clone();
                (self.post)(me.clone());
            }
        }
    }
}

/// `ask`: have Discord ask its user for the permission, if there is none yet.
pub fn start(post: Post<Option<Me>>, ask: bool) -> Option<Remote> {
    let bell = Arc::new(Bell::new(false).ok()?);
    let (tx, rx) = channel();
    let mut t = Talk { post, rx, bell: bell.clone(), ask, picture: None };
    util::thread("discord", move || loop {
        if let Some(p) = Pipe::open().filter(|p| p.alive()) {
            let over = t.talk(p).is_err();
            (t.post)(None);
            if over {
                return;
            }
        }
        // Discord is not there. The bell rings only when we are to stop, or for a button that is about to go.
        unsafe { WaitForSingleObject(t.bell.0, AGAIN.as_millis() as u32) };
        match t.asked() {
            Ok(all) => t.ask |= all.contains(&Cmd::Ask),
            Err(()) => return,
        }
    });
    Some(Remote { to: Some(tx), bell })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn me(muted: bool, deaf: bool) -> Me {
        Me { name: "Ada".into(), picture: None, access: Access::Given, muted, deaf, room: true, talking: false }
    }
    #[test]
    fn messages_come_in_pieces() {
        let whole: Vec<u8> = [1u32.to_le_bytes().as_slice(), &2u32.to_le_bytes(), b"{}", &3u32.to_le_bytes(), &1u32.to_le_bytes(), b"x"].concat();
        let mut b = vec![];
        let mut out = vec![];
        for x in whole {
            b.push(x);
            out.extend(frame(&mut b).unwrap());
        }
        assert_eq!(out, [(1, b"{}".to_vec()), (3, b"x".to_vec())]);
        assert!(b.is_empty());
        assert!(frame(&mut [1u32.to_le_bytes(), u32::MAX.to_le_bytes()].concat()).is_err());
    }
    #[test]
    fn whoever_wants_to_speak_hears_again() {
        assert_eq!(wanted(&me(false, false), Cmd::Mute), Some(json!({"mute": true})));
        for (m, d) in [(true, false), (false, true), (true, true)] {
            assert_eq!(wanted(&me(m, d), Cmd::Mute), Some(json!({"mute": false, "deaf": false})));
        }
        assert_eq!(wanted(&me(true, false), Cmd::Deafen), Some(json!({"deaf": true})));
        assert_eq!(wanted(&me(false, true), Cmd::Deafen), Some(json!({"deaf": false})));
    }
    #[test]
    fn only_what_is_said_changes() {
        let mut m = me(true, false);
        assert!(heard(&mut m, &json!({"deaf": true})));
        assert!(m.muted && m.deaf);
        assert!(!heard(&mut m, &json!({"input": {}})));
        let mut m = Me { talking: true, ..me(false, false) };
        heard(&mut m, &json!({"mute": false}));
        assert!(m.talking);
        heard(&mut m, &json!({"mute": true}));
        assert!(!m.talking, "nobody hears a microphone that is off");
    }
    #[test]
    fn the_proof_is_written_as_discord_reads_it() {
        // The example of RFC 7636.
        assert_eq!(letters(&sum(b"dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk").unwrap()), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_eq!(letters(&[0; 48]).len(), 64);
    }
    #[test]
    fn pictures_come_only_from_discord() {
        assert_eq!(picture_of(&json!({"id": "80351110224678912", "avatar": "a_12f"})).unwrap(), "https://cdn.discordapp.com/avatars/80351110224678912/a_12f.png?size=128");
        assert!(picture_of(&json!({"id": "80351110224678912", "avatar": "../../x"})).unwrap().contains("/embed/avatars/"));
        assert!(picture_of(&json!({"id": "x"})).is_none());
    }
    #[test]
    fn what_is_kept_cannot_be_read_as_it_is() {
        let b = crypt(b"secret", true).unwrap();
        assert!(!b.windows(6).any(|w| w == b"secret"));
        assert_eq!(crypt(&b, false).unwrap(), b"secret");
        let k = Keys::read(r#"{"access_token":"a","refresh_token":"b","expires_in":10}"#, 5).unwrap();
        assert_eq!(k, Keys { access: "a".into(), refresh: "b".into(), until: 15 });
    }
}
