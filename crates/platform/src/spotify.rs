//! The lists, the library and the search of Spotify, and starting to play something of theirs.
//!
//! Spotify asks its user once, in the browser, whether we may. Nothing is asked of it until somebody wants to see
//! something, and nothing goes to anybody else.
use crate::login::{self, Desk, Keys};
use crate::{util, web, Post};
use serde_json::{json, Value};
use smooth_core::search::encode;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

const API: &str = "https://api.spotify.com/v1";
const SCOPES: &str = "playlist-read-private user-library-read user-read-playback-state user-modify-playback-state";
const PORT: u16 = 8888;
/// It has to be in the registration just like this.
pub const BACK: &str = "http://127.0.0.1:8888/callback";
/// Where registrations are made.
pub const DASHBOARD: &str = "https://developer.spotify.com/dashboard";
/// How long somebody may take to say yes in the browser.
const PATIENCE: Duration = Duration::from_secs(300);
/// How long what was fetched is good enough to be shown again.
const FRESH: Duration = Duration::from_secs(300);
/// As many as Spotify gives at once, and as many as it gives in a search.
const MANY: usize = 50;
const FOUND: usize = 10;

/// Is this the app of Spotify, by what Windows calls whoever plays?
pub fn plays(app: &str) -> bool {
    app.to_lowercase().contains("spotify")
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Access {
    #[default]
    Needed,
    /// The browser is asking right now.
    Asking,
    Given,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Song,
    Album,
    List,
    /// The songs somebody has saved, which are not a list of their own.
    Liked,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub kind: Kind,
    /// Empty only for the saved songs.
    pub uri: String,
    pub name: String,
    /// Who made it.
    pub about: String,
    pub picture: Option<String>,
    /// How long a song is.
    pub seconds: i64,
}
impl Item {
    pub fn liked() -> Item {
        Item { kind: Kind::Liked, uri: String::new(), name: String::new(), about: String::new(), picture: None, seconds: 0 }
    }
    /// The last part of its address, if it is one that can go into another address.
    fn id(&self) -> Option<&str> {
        self.uri.rsplit(':').next().filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_alphanumeric()))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Lists,
    Library,
    Inside(Item),
    Search(String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    Offline,
    /// It wants to be left alone for a while.
    Busy,
    /// Not for us, as the songs of lists that Spotify itself has made.
    Closed,
    Premium,
    /// There is nowhere to play.
    Silent,
    /// The permission is gone.
    Out,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub ask: Ask,
    pub items: Vec<Item>,
    /// There are more, from this one on.
    pub next: Option<usize>,
    pub trouble: Option<Trouble>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Connect,
    Disconnect,
    Open(Ask),
    /// What follows on the page opened last.
    More,
    /// All of an album or a list, from one of its songs on if one is named.
    Play(String, Option<String>),
    /// These songs, one after the other.
    Songs(Vec<String>),
}
pub enum News {
    /// Whether we may, and whose account it is.
    Access(Access, String),
    Page(Page),
    /// It does not play.
    Trouble(Trouble),
}

type Answer<T> = std::result::Result<T, Trouble>;

struct Work {
    desk: Desk,
    post: Post<News>,
    rx: Receiver<Cmd>,
    keys: Option<Keys>,
    /// What was fetched lately, and when. The last one is the page being looked at.
    pages: Vec<(Instant, Page)>,
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().into()
}
/// The smallest picture that is still sharp in a list, and only from where Spotify keeps them.
fn picture(v: &Value) -> Option<String> {
    let all = v.as_array()?;
    let small = all.iter().filter(|i| i["width"].as_u64().is_some_and(|w| w >= 120)).min_by_key(|i| i["width"].as_u64());
    small.or(all.first()).and_then(|i| i["url"].as_str()).filter(|u| is_picture(u)).map(Into::into)
}
pub fn is_picture(url: &str) -> bool {
    let host = url.strip_prefix("https://").and_then(|u| u.split('/').next()).unwrap_or_default();
    [".scdn.co", ".spotifycdn.com"].iter().any(|d| host.ends_with(d)) && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}
/// One thing as Spotify describes it. Songs from the disk of somebody cannot be played by address, so they are left out.
fn item(v: &Value, around: Option<&Item>) -> Option<Item> {
    let kind = match v["type"].as_str()? {
        "track" | "episode" => Kind::Song,
        "album" => Kind::Album,
        "playlist" => Kind::List,
        _ => return None,
    };
    if v["is_local"].as_bool() == Some(true) {
        return None;
    }
    let artists = v["artists"].as_array().map(|a| a.iter().filter_map(|x| x["name"].as_str()).collect::<Vec<_>>().join(", "));
    let about = artists.or_else(|| v["owner"]["display_name"].as_str().or(v["show"]["name"].as_str()).map(Into::into)).unwrap_or_default();
    let own = [&v["images"], &v["album"]["images"], &v["show"]["images"]].into_iter().find_map(picture);
    Some(Item {
        kind,
        uri: v["uri"].as_str().filter(|u| u.starts_with("spotify:"))?.into(),
        name: text(&v["name"]),
        about,
        picture: own.or_else(|| around.and_then(|a| a.picture.clone())),
        seconds: v["duration_ms"].as_i64().unwrap_or(0) / 1000,
    })
}
/// A part of something long: its things, and where the next part begins. Some are wrapped up once more.
fn part(v: &Value, wrap: &[&str], from: usize, around: Option<&Item>) -> (Vec<Item>, Option<usize>) {
    let Some(all) = v["items"].as_array() else { return (vec![], None) };
    let open = |x: &Value| wrap.iter().find_map(|w| item(&x[*w], around)).or_else(|| item(x, around));
    (all.iter().filter_map(open).collect(), (v["next"].is_string() && !all.is_empty()).then_some(from + all.len()))
}
/// What an answer that is not a good one means.
fn trouble(code: u32, body: &str) -> Trouble {
    match code {
        401 => Trouble::Out,
        403 if body.contains("PREMIUM") => Trouble::Premium,
        404 if body.contains("DEVICE") => Trouble::Silent,
        403 | 404 => Trouble::Closed,
        429 => Trouble::Busy,
        _ => Trouble::Offline,
    }
}

impl Work {
    fn tell(&self, a: Access) {
        (self.post)(News::Access(a, self.keys.as_ref().map_or(String::new(), |k| k.who.clone())));
    }
    fn forget(&mut self) {
        self.desk.forget();
        self.keys = None;
        self.pages.clear();
        self.tell(Access::Needed);
    }
    fn renew(&mut self) -> Answer<()> {
        let Some(k) = &self.keys else { return Err(Trouble::Out) };
        match k.renew(&self.desk) {
            Ok(Some(k)) => {
                self.keys = Some(k);
                Ok(())
            }
            Ok(None) => {
                self.forget();
                Err(Trouble::Out)
            }
            Err(_) => Err(Trouble::Offline),
        }
    }
    fn call(&mut self, verb: &str, path: &str, body: Option<&Value>) -> Answer<Value> {
        let mut renewed = false;
        if self.keys.as_ref().ok_or(Trouble::Out)?.until < util::now() + 60 {
            self.renew()?;
            renewed = true;
        }
        let body = body.map(|b| b.to_string());
        loop {
            let key = self.keys.as_ref().map(|k| k.access.clone()).ok_or(Trouble::Out)?;
            let r = web::call(verb, &format!("{API}{path}"), &key, body.as_deref()).map_err(|_| Trouble::Offline)?;
            match r.code {
                // Some answers say nothing.
                200..=299 => return Ok(serde_json::from_str(&r.body).unwrap_or(Value::Null)),
                401 if !renewed => {
                    self.renew()?;
                    renewed = true;
                }
                c => return Err(trouble(c, &r.body)),
            }
        }
    }

    /// A part of a page, from one of its things on.
    fn fetch(&mut self, ask: &Ask, from: usize) -> Answer<(Vec<Item>, Option<usize>)> {
        let span = format!("limit={MANY}&offset={from}");
        match ask {
            Ask::Lists => Ok(part(&self.call("GET", &format!("/me/playlists?{span}"), None)?, &[], from, None)),
            Ask::Library => {
                let (mut v, next) = part(&self.call("GET", &format!("/me/albums?{span}"), None)?, &["album"], from, None);
                if from == 0 {
                    v.insert(0, Item::liked());
                }
                Ok((v, next))
            }
            Ask::Inside(i) => {
                let id = || i.id().ok_or(Trouble::Closed);
                let (path, wrap) = match i.kind {
                    Kind::Liked => (format!("/me/tracks?{span}"), &["track"][..]),
                    Kind::Album => (format!("/albums/{}/tracks?{span}", id()?), &[][..]),
                    Kind::List => (format!("/playlists/{}/items?{span}", id()?), &["item", "track"][..]),
                    Kind::Song => return Ok((vec![i.clone()], None)),
                };
                Ok(part(&self.call("GET", &path, None)?, wrap, from, Some(i)))
            }
            Ask::Search(q) => {
                let v = self.call("GET", &format!("/search?type=track,album,playlist&limit={FOUND}&q={}", encode(q)), None)?;
                let all = |k: &str, n: usize| part(&v[k], &[], 0, None).0.into_iter().take(n).collect::<Vec<_>>();
                Ok(([all("tracks", FOUND), all("albums", 4), all("playlists", 4)].concat(), None))
            }
        }
    }
    fn open(&mut self, ask: Ask) {
        self.pages.retain(|p| p.0.elapsed() < FRESH && p.1.trouble.is_none());
        let known = self.pages.iter().position(|p| p.1.ask == ask);
        let page = match known {
            Some(n) => self.pages.remove(n),
            None => {
                let (items, next, trouble) = match self.fetch(&ask, 0) {
                    Ok((v, next)) => (v, next, None),
                    Err(t) => (vec![], None, Some(t)),
                };
                (Instant::now(), Page { ask, items, next, trouble })
            }
        };
        (self.post)(News::Page(page.1.clone()));
        self.pages.push(page);
        if self.pages.len() > 20 {
            self.pages.remove(0);
        }
    }
    fn more(&mut self) {
        let Some((at, mut p)) = self.pages.pop() else { return };
        if let Some(from) = p.next {
            p.trouble = None;
            match self.fetch(&p.ask, from) {
                Ok((v, next)) => {
                    p.items.extend(v);
                    p.next = next;
                }
                Err(t) => p.trouble = Some(t),
            }
            (self.post)(News::Page(p.clone()));
            // Saying what went wrong once is enough; what there is stays.
            p.trouble = None;
        }
        self.pages.push((at, p));
    }

    fn play(&mut self, body: Value) {
        let mut r = self.call("PUT", "/me/player/play", Some(&body));
        if r == Err(Trouble::Silent) {
            // It has been quiet for long. Wake up the Spotify of this computer.
            r = self.device().and_then(|d| self.call("PUT", &format!("/me/player/play?device_id={}", encode(&d)), Some(&body)));
        }
        if let Err(t) = r {
            (self.post)(News::Trouble(t));
        }
    }
    fn device(&mut self) -> Answer<String> {
        let v = self.call("GET", "/me/player/devices", None)?;
        pick(&v, &std::env::var("COMPUTERNAME").unwrap_or_default()).ok_or(Trouble::Silent)
    }

    /// Have the browser ask. An error when nobody needs us any more.
    fn connect(&mut self) -> std::result::Result<(), ()> {
        let port = TcpListener::bind((Ipv4Addr::LOCALHOST, PORT)).or_else(|_| TcpListener::bind((Ipv4Addr::LOCALHOST, 0)));
        let Some((door, (proof, shown), (state, _))) = port.ok().zip(login::proof()).zip(login::proof()).map(|((a, b), c)| (a, b, c)) else { return Ok(()) };
        let back = match door.local_addr() {
            Ok(a) => format!("http://127.0.0.1:{}/callback", a.port()),
            Err(_) => return Ok(()),
        };
        let _ = door.set_nonblocking(true);
        let url = format!(
            "https://accounts.spotify.com/authorize?client_id={}&response_type=code&redirect_uri={}&state={state}&scope={}&code_challenge_method=S256&code_challenge={shown}",
            self.desk.client,
            encode(&back),
            encode(SCOPES)
        );
        util::open(&url);
        self.tell(Access::Asking);
        let from = Instant::now();
        while from.elapsed() < PATIENCE {
            match self.rx.try_recv() {
                Err(TryRecvError::Disconnected) => return Err(()),
                // The page may have been closed by mistake.
                Ok(Cmd::Connect) => drop(util::open(&url)),
                Ok(Cmd::Disconnect) => break,
                _ => {}
            }
            let Ok((s, _)) = door.accept() else {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            };
            let Some(said) = visitor(&s).as_deref().and_then(|r| said(r, &state)) else {
                answer(s, "404 Not Found", "");
                continue;
            };
            let keys = said.and_then(|code| Keys::first(&self.desk, &code, &proof, &back).ok().flatten());
            self.keys = keys;
            if self.keys.is_some() {
                self.pages.clear();
                let who = self.call("GET", "/me", None).map(|v| text(&v["display_name"])).unwrap_or_default();
                if let Some(k) = &mut self.keys {
                    k.who = who;
                    k.save(&self.desk);
                }
            }
            use smooth_core::i18n::tr;
            answer(s, "200 OK", if self.keys.is_some() { tr("Connected. You can close this page.") } else { tr("Spotify is not connected. You can close this page.") });
            break;
        }
        self.tell(if self.keys.is_some() { Access::Given } else { Access::Needed });
        Ok(())
    }

    fn run(mut self) {
        self.tell(if self.keys.is_some() { Access::Given } else { Access::Needed });
        while let Ok(first) = self.rx.recv() {
            let mut all = vec![first];
            all.extend(self.rx.try_iter());
            // Of several pages asked for meanwhile, only the last one is still wanted.
            let last = all.iter().rposition(|c| matches!(c, Cmd::Open(_))).unwrap_or(0);
            for (n, c) in all.into_iter().enumerate() {
                match c {
                    Cmd::Open(_) | Cmd::More if n < last => {}
                    Cmd::Open(a) => self.open(a),
                    Cmd::More => self.more(),
                    Cmd::Play(all, from) => self.play(match from {
                        Some(s) => json!({"context_uri": all, "offset": {"uri": s}}),
                        None => json!({"context_uri": all}),
                    }),
                    Cmd::Songs(v) => self.play(json!({"uris": v})),
                    Cmd::Disconnect => self.forget(),
                    Cmd::Connect => {
                        if self.connect().is_err() {
                            return;
                        }
                    }
                }
            }
        }
    }
}

/// Where to play: here if possible, or else on any computer, or wherever there is.
fn pick(v: &Value, here: &str) -> Option<String> {
    let all: Vec<&Value> = v["devices"].as_array()?.iter().filter(|d| d["is_restricted"].as_bool() != Some(true) && d["id"].is_string()).collect();
    let named = all.iter().find(|d| d["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(here)));
    named.or_else(|| all.iter().find(|d| d["type"] == "Computer")).or(all.first()).map(|d| text(&d["id"]))
}

/// The first line of what a browser asks for.
fn visitor(mut s: &TcpStream) -> Option<String> {
    s.set_nonblocking(false).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let (mut all, mut b) = (vec![], [0u8; 2048]);
    while !all.windows(4).any(|w| w == b"\r\n\r\n") && all.len() < 32 << 10 {
        match s.read(&mut b) {
            Ok(n) if n > 0 => all.extend_from_slice(&b[..n]),
            _ => break,
        }
    }
    String::from_utf8_lossy(&all).lines().next().map(Into::into)
}
/// The code in an answer to what we asked; `Some(None)` if they said no, and nothing if it is about something else.
fn said(line: &str, state: &str) -> Option<Option<String>> {
    let q = line.strip_prefix("GET /callback?")?.split(' ').next()?;
    let of = |k: &str| q.split('&').find_map(|p| p.strip_prefix(k)?.strip_prefix('='));
    if of("state") != Some(state) {
        return None;
    }
    // It goes on into a form just as it came.
    let fine = |c: &&str| !c.is_empty() && c.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.~%".contains(&b));
    Some(of("code").filter(fine).map(Into::into))
}
fn answer(mut s: TcpStream, status: &str, words: &str) {
    let page = format!(
        "<!doctype html><meta charset=utf-8><title>Matrix</title><body style=\"margin:0;height:100vh;display:grid;place-items:center;background:#0b0b0c;color:#f4f3ef;font:16px 'Segoe UI',sans-serif\">{words}"
    );
    let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{page}", page.len());
}

/// `client`: the registration of the user.
pub fn start(client: String, post: Post<News>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    util::thread("spotify", move || {
        let desk = Desk { file: "spotify.key", token: "https://accounts.spotify.com/api/token", client };
        let keys = Keys::load(&desk);
        Work { desk, post, rx, keys, pages: vec![] }.run()
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    fn song(n: u32) -> Value {
        json!({"type": "track", "uri": format!("spotify:track:{n}"), "name": format!("Song {n}"), "duration_ms": 214_900,
            "artists": [{"name": "Ada"}, {"name": "Bo"}],
            "album": {"images": [{"url": "https://i.scdn.co/image/big", "width": 640}, {"url": "https://i.scdn.co/image/mid", "width": 300}, {"url": "https://i.scdn.co/image/tiny", "width": 64}]}})
    }
    #[test]
    fn songs_of_a_list_are_wrapped_up() {
        let mut local = song(3);
        local["is_local"] = json!(true);
        let v = json!({"next": "https://x", "items": [{"item": song(1)}, {"track": song(2)}, {"item": null}, {"item": local}]});
        let (all, next) = part(&v, &["item", "track"], 50, None);
        assert_eq!(all.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["Song 1", "Song 2"]);
        // Counted as Spotify counts them, with those that were left out.
        assert_eq!(next, Some(54));
        assert_eq!((all[0].about.as_str(), all[0].seconds, all[0].picture.as_deref()), ("Ada, Bo", 214, Some("https://i.scdn.co/image/mid")));
    }
    #[test]
    fn songs_of_an_album_have_its_picture() {
        let album = Item { kind: Kind::Album, uri: "spotify:album:a1".into(), picture: Some("p".into()), ..Item::liked() };
        let v = json!({"next": null, "items": [{"type": "track", "uri": "spotify:track:1", "name": "x", "artists": []}]});
        let (all, next) = part(&v, &[], 0, Some(&album));
        assert_eq!((all[0].picture.as_deref(), next), (Some("p"), None));
        assert_eq!(album.id(), Some("a1"));
        assert_eq!(Item { uri: "spotify:album:../me".into(), ..album }.id(), None);
    }
    #[test]
    fn pictures_come_only_from_spotify() {
        assert!(is_picture("https://i.scdn.co/image/ab") && is_picture("https://image-cdn-ak.spotifycdn.com/image/ab"));
        for bad in ["http://i.scdn.co/a", "https://scdn.co.example.com/a", "https://example.com/.scdn.co", "https://x@evil.com:1/.scdn.co", "file:///c:/a"] {
            assert!(!is_picture(bad), "{bad}");
        }
    }
    #[test]
    fn a_browser_gets_its_answer() {
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let at = door.local_addr().unwrap();
        let t = std::thread::spawn(move || {
            let mut s = TcpStream::connect(at).unwrap();
            s.write_all(b"GET /callback?code=AB&state=s1 HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
            let mut all = String::new();
            s.read_to_string(&mut all).unwrap();
            all
        });
        let s = door.accept().unwrap().0;
        assert_eq!(said(&visitor(&s).unwrap(), "s1"), Some(Some("AB".into())));
        answer(s, "200 OK", "Conexión hecha");
        let all = t.join().unwrap();
        assert!(all.starts_with("HTTP/1.1 200 OK") && all.ends_with("Conexión hecha"));
    }
    #[test]
    #[ignore = "asks Spotify"]
    fn spotify_says_no_to_strangers() {
        let songs = json!({"uris": []}).to_string();
        for (verb, path, body) in [("GET", "/me/playlists?limit=50&offset=0", None), ("PUT", "/me/player/play", Some(songs.as_str()))] {
            let r = web::call(verb, &format!("{API}{path}"), "nobody", body).unwrap();
            assert_eq!(r.code, 401, "{verb} {}", r.body);
        }
        let desk = Desk { file: "nothing.key", token: "https://accounts.spotify.com/api/token", client: "0".repeat(32) };
        assert!(Keys::first(&desk, "AB", "x", BACK).unwrap().is_none());
    }
    #[test]
    fn only_the_answer_to_our_question_counts() {
        assert_eq!(said("GET /callback?code=A-b_1&state=s1 HTTP/1.1", "s1"), Some(Some("A-b_1".into())));
        assert_eq!(said("GET /callback?error=access_denied&state=s1 HTTP/1.1", "s1"), Some(None));
        assert_eq!(said("GET /callback?code=A&state=other HTTP/1.1", "s1"), None);
        assert_eq!(said("GET /favicon.ico HTTP/1.1", "s1"), None);
        assert_eq!(said("POST /callback?code=A&state=s1 HTTP/1.1", "s1"), None);
    }
    #[test]
    fn it_plays_here_if_it_can() {
        let d = |id: &str, name: &str, kind: &str| json!({"id": id, "name": name, "type": kind, "is_restricted": false});
        let v = json!({"devices": [d("1", "Phone", "Smartphone"), d("2", "LAPTOP", "Computer"), d("3", "DESK", "Computer")]});
        assert_eq!(pick(&v, "desk").as_deref(), Some("3"));
        assert_eq!(pick(&v, "x").as_deref(), Some("2"));
        assert_eq!(pick(&json!({"devices": []}), "x"), None);
    }
    #[test]
    fn what_went_wrong() {
        assert_eq!(trouble(404, r#"{"error":{"reason":"NO_ACTIVE_DEVICE"}}"#), Trouble::Silent);
        assert_eq!(trouble(403, r#"{"error":{"reason":"PREMIUM_REQUIRED"}}"#), Trouble::Premium);
        assert_eq!([403, 429, 500].map(|c| trouble(c, "")), [Trouble::Closed, Trouble::Busy, Trouble::Offline]);
    }
    #[test]
    fn it_is_known_by_either_name() {
        assert!(plays("Spotify.exe") && plays("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify") && !plays("MSEdge"));
    }
}
