//! The games of somebody, from the files that Steam keeps on this computer.
use std::collections::HashMap;

/// The text files of Steam: a name in quotes, and then a text or more of the same in braces.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Text(String),
    Group(Vec<(String, Node)>),
}

/// Nothing of Steam goes deeper, and a broken file should not take us with it.
const DEEPEST: usize = 32;

impl Node {
    /// What can be read of it: half a file, as while Steam writes it, gives what stands in front.
    pub fn parse(text: &str) -> Node {
        group(&mut Words(text.trim_start_matches('\u{feff}').chars().peekable()), 0)
    }
    pub fn children(&self) -> &[(String, Node)] {
        match self {
            Node::Group(v) => v,
            Node::Text(_) => &[],
        }
    }
    /// Steam itself is not strict about capitals.
    pub fn get(&self, path: &[&str]) -> Option<&Node> {
        path.iter().try_fold(self, |n, k| n.children().iter().find(|c| c.0.eq_ignore_ascii_case(k)).map(|c| &c.1))
    }
    pub fn text(&self, path: &[&str]) -> Option<&str> {
        match self.get(path)? {
            Node::Text(t) => Some(t),
            Node::Group(_) => None,
        }
    }
    fn number(&self, name: &str) -> i64 {
        self.text(&[name]).and_then(|t| t.parse().ok()).unwrap_or(0)
    }
}

enum Word {
    Text(String),
    Open,
    Close,
}
struct Words<'a>(std::iter::Peekable<std::str::Chars<'a>>);
impl Iterator for Words<'_> {
    type Item = Word;
    fn next(&mut self) -> Option<Word> {
        loop {
            match self.0.next()? {
                '{' => return Some(Word::Open),
                '}' => return Some(Word::Close),
                '/' if self.0.peek() == Some(&'/') => while self.0.next_if(|c| *c != '\n').is_some() {},
                '"' => {
                    let mut t = String::new();
                    loop {
                        match self.0.next()? {
                            '"' => return Some(Word::Text(t)),
                            '\\' => t.push(match self.0.next()? {
                                'n' => '\n',
                                't' => '\t',
                                c => c,
                            }),
                            c => t.push(c),
                        }
                    }
                }
                _ => {}
            }
        }
    }
}
fn group(words: &mut Words, deep: usize) -> Node {
    let mut all = vec![];
    while let Some(Word::Text(name)) = words.next() {
        match words.next() {
            Some(Word::Text(t)) => all.push((name, Node::Text(t))),
            Some(Word::Open) if deep < DEEPEST => all.push((name, group(words, deep + 1))),
            _ => break,
        }
    }
    Node::Group(all)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Game {
    pub id: u32,
    /// Steam keeps it only for what is installed or was not long ago.
    pub name: String,
    pub installed: bool,
    /// Unix seconds, 0 for never.
    pub last: i64,
    pub minutes: i64,
    /// A picture of it on the disk.
    pub cover: Option<String>,
}

/// What other games need, and no game itself.
const SHARED: u32 = 228980;

/// An installed game, from its `appmanifest_….acf`.
pub fn installed(text: &str) -> Option<Game> {
    let all = Node::parse(text);
    let app = all.get(&["AppState"])?;
    let id = app.text(&["appid"])?.parse().ok().filter(|id| *id != SHARED && *id != 0)?;
    // The bit for being all there; without it Steam is still downloading.
    let whole = app.number("StateFlags") & 4 != 0;
    Some(Game { id, name: app.text(&["name"])?.trim().into(), installed: whole, last: app.number("LastPlayed"), ..Default::default() })
}
/// When and for how long everything was played, from the `localconfig.vdf` of an account.
pub fn played(text: &str) -> HashMap<u32, (i64, i64)> {
    let all = Node::parse(text);
    let apps = all.get(&["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"]);
    apps.into_iter().flat_map(|a| a.children()).filter_map(|(id, a)| Some((id.parse().ok()?, (a.number("LastPlayed"), a.number("Playtime"))))).filter(|(_, (l, m))| *l > 0 || *m > 0).collect()
}

/// All of them, those that can be played now first, and then by when they were played.
pub fn library(here: Vec<Game>, played: &HashMap<u32, (i64, i64)>, name: impl Fn(u32) -> Option<String>, cover: impl Fn(u32) -> Option<String>) -> Vec<Game> {
    let mut all: HashMap<u32, Game> = here.into_iter().map(|g| (g.id, g)).collect();
    for (id, (last, minutes)) in played.iter().filter(|p| *p.0 != SHARED) {
        let g = all.entry(*id).or_insert_with(|| Game { id: *id, ..Default::default() });
        (g.last, g.minutes) = (g.last.max(*last), *minutes);
    }
    let mut all: Vec<Game> = all.into_values().collect();
    for g in &mut all {
        g.cover = cover(g.id);
        if g.name.is_empty() {
            g.name = name(g.id).unwrap_or_default();
        }
    }
    // One without a name and a picture could not be told from the others.
    all.retain(|g| !g.name.is_empty() || g.cover.is_some());
    all.sort_by_key(|g| (!g.installed, std::cmp::Reverse(g.last), g.id));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = r#""UserLocalConfigStore" { "Software" { "Valve" { "steam" { "Apps" {
        "10" { "LastPlayed" "500" "Playtime" "90" }
        "20" { "LastPlayed" "900" "Playtime" "3" "cloud" { "x" "y" } }
        "30" { "LastPlayed" "700" }
        "40" { "cloud" { } }
        "228980" { "LastPlayed" "999" }
    } } } } }"#;

    fn manifest(id: u32, name: &str, flags: u32) -> String {
        format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"LastPlayed\"\t\t\"100\"\n}}\n")
    }

    #[test]
    fn reads_what_steam_writes() {
        let g = installed(&manifest(10, "Say \\\"Hi\\\"", 4)).unwrap();
        assert_eq!((g.id, g.name.as_str(), g.installed, g.last), (10, "Say \"Hi\"", true, 100));
        assert!(installed(&manifest(228980, "Steamworks", 4)).is_none());
        assert!(!installed(&manifest(10, "a", 1026)).unwrap().installed, "still downloading");
        let p = played(CONFIG);
        assert_eq!((p.len(), p[&10], p[&30]), (4, (500, 90), (700, 0)));
    }
    #[test]
    fn what_can_be_played_now_comes_first() {
        let here = vec![installed(&manifest(10, "Here", 4)).unwrap(), installed(&manifest(50, "New", 4)).unwrap()];
        let all = library(here, &played(CONFIG), |id| (id == 20).then(|| "Gone".into()), |id| (id == 10).then(|| "c.jpg".into()));
        let seen: Vec<_> = all.iter().map(|g| (g.id, g.name.as_str(), g.minutes, g.installed)).collect();
        assert_eq!(seen, [(10, "Here", 90, true), (50, "New", 0, true), (20, "Gone", 3, false)], "30 has neither a name nor a picture");
        assert_eq!((all[0].last, all[0].cover.as_deref()), (500, Some("c.jpg")));
    }
    #[test]
    fn a_broken_file_does_no_harm() {
        for n in 0..CONFIG.len() {
            played(&CONFIG[..n]);
        }
        for bad in ["", "}", "{", "\"a\"", "\"a\" {", "\"a\" }", "// \"a\" \"b\"", "\"\\"] {
            assert!(installed(bad).is_none() && played(bad).is_empty(), "{bad}");
        }
        Node::parse(&"\"a\" {".repeat(100_000));
    }
}
