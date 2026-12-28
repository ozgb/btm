//! The input list of a mod set (`specs/mods.md`, section 4.1): the launch arguments and the match text's keys.
use super::folder::Folder;
use super::manifest::Manifest;
use super::resolve::{self, Value};
use super::store::Store;
use super::{label, unhex32, Digest};

/// One mod of the input list, with the settings the list gives it as text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub digest: Digest,
    pub settings: Vec<(String, String)>,
}

/// The host's `client_mod_policy` (section 4.16).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Policy {
    #[default]
    Any,
    None,
    Only(Vec<Digest>),
}

/// The mod arguments of a launch (section 4.1).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LaunchArgs {
    pub mod_set: Option<Vec<Digest>>,
    settings: Vec<(usize, String, String)>,
    pub store: Option<String>,
    pub client_mods: Vec<Digest>,
    pub unsynced_off: Vec<usize>,
    /// The player's values of its mods' settings of scope `client`: the mod, the name and the value.
    pub client_settings: Vec<(Digest, String, String)>,
    /// The mod folders, as they were when last read. The digest of each is in `mod_set`, or in `client_mods` for a client mod.
    pub folders: Vec<Folder>,
}

/// The mod keys of a match text (section 4.1).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MatchKeys {
    pub list: Vec<Entry>,
    pub mod_set: Option<Digest>,
    /// Every player's declared client mods: the player's index in the match text and the mod.
    pub client_mods: Vec<(u8, Digest)>,
    pub policy: Policy,
    pub computers: Vec<Assigned>,
}

/// A `playerP.computer` line: the player, the place of the mod from 1 and the name of its AI.
#[derive(Clone, Debug, PartialEq)]
pub struct Assigned {
    pub line: usize,
    pub player: u8,
    pub place: usize,
    pub name: String,
}

fn digest_arg(flag: &str, s: &str) -> Result<Digest, String> {
    unhex32(s).ok_or_else(|| format!("{flag}: {s:?} is not a digest of 64 hexadecimal digits"))
}

fn position(flag: &str, s: &str) -> Result<usize, String> {
    match s.parse::<usize>() {
        Ok(n) if n >= 1 => Ok(n),
        _ => Err(format!("{flag}: {s:?} is not a position counted from 1")),
    }
}

impl LaunchArgs {
    /// The mod arguments' names: each takes a value.
    pub const FLAGS: [&'static str; 7] = ["--mod-set", "--mod-setting", "--mod-store", "--client-mod", "--mod-unsynced-off", "--client-setting", "--mod-dir"];

    /// Takes one argument and its value: `Ok(false)` when `flag` is not a mod argument.
    pub fn take(&mut self, flag: &str, value: Option<&str>) -> Result<bool, String> {
        if !Self::FLAGS.contains(&flag) {
            return Ok(false);
        }
        let v = value.ok_or_else(|| format!("{flag} needs a value"))?;
        match flag {
            "--mod-set" => {
                let list = v.split(',').map(|d| digest_arg(flag, d.trim())).collect::<Result<Vec<_>, _>>()?;
                if list.len() > 64 {
                    return Err("--mod-set: more than 64 mods".to_string());
                }
                // the last --mod-set counts, and the folders given before it stay before it
                let mut set = self.mod_set.take().unwrap_or_default();
                set.retain(|d| self.folders.iter().any(|f| f.digest == *d));
                set.extend(list);
                self.mod_set = Some(set);
            }
            "--mod-dir" => {
                let f = Folder::read(v)?;
                if self.folders.iter().any(|o| o.digest == f.digest) {
                    return Err(format!("--mod-dir: {v} is given twice"));
                }
                if f.client {
                    self.client_mods.push(f.digest);
                } else {
                    self.mod_set.get_or_insert_default().push(f.digest);
                }
                self.folders.push(f);
            }
            "--mod-setting" => {
                let (n, rest) = v.split_once(':').ok_or_else(|| format!("--mod-setting: {v:?} is not N:NAME=VALUE"))?;
                let (name, value) = rest.split_once('=').ok_or_else(|| format!("--mod-setting: {v:?} is not N:NAME=VALUE"))?;
                self.settings.push((position(flag, n)?, name.to_string(), value.to_string()));
            }
            "--client-setting" => {
                let bad = || format!("--client-setting: {v:?} is not D:NAME=VALUE");
                let of_folder = |f: &Folder| Some((f.digest, v.strip_prefix(f.path.as_str())?.strip_prefix(':')?));
                let (digest, rest) = match self.folders.iter().find_map(of_folder) {
                    Some(found) => found,
                    None => {
                        let (d, rest) = v.split_once(':').ok_or_else(bad)?;
                        (digest_arg(flag, d)?, rest)
                    }
                };
                let (name, value) = rest.split_once('=').ok_or_else(bad)?;
                self.client_settings.push((digest, name.to_string(), value.to_string()));
            }
            "--mod-store" => self.store = Some(v.to_string()),
            "--client-mod" => self.client_mods.push(digest_arg(flag, v)?),
            _ => self.unsynced_off.push(position(flag, v)?),
        }
        Ok(true)
    }

    /// The list the arguments give, once every argument is taken; an argument error when a setting names no mod of it.
    pub fn list(&self) -> Result<Vec<Entry>, String> {
        let mods = self.mod_set.clone().unwrap_or_default();
        let mut out: Vec<Entry> = mods.iter().map(|d| Entry { digest: *d, settings: Vec::new() }).collect();
        for (n, name, value) in &self.settings {
            if self.mod_set.is_none() {
                return Err("--mod-setting needs --mod-set or --mod-dir".to_string());
            }
            let e = out.get_mut(n - 1).ok_or_else(|| format!("--mod-setting: {n} is not a position of the list of mods"))?;
            e.settings.push((name.clone(), value.clone()));
        }
        for n in &self.unsynced_off {
            if *n > mods.len() {
                return Err(format!("--mod-unsynced-off: {n} is not a position of the list of mods"));
            }
        }
        if self.client_mods.len() > 16 {
            return Err("--client-mod: more than 16 client mods".to_string());
        }
        for (i, d) in self.client_mods.iter().enumerate() {
            if self.client_mods[..i].contains(d) {
                return Err(format!("--client-mod: {} is given twice", super::hex(d)));
            }
        }
        Ok(out)
    }

    /// The values this player gives a mod's client settings.
    pub fn client_values(&self, digest: &Digest, m: &Manifest) -> Result<Vec<Value>, String> {
        let given: Vec<(&str, &str)> = self.client_settings.iter().filter(|(d, ..)| d == digest).map(|(_, n, v)| (n.as_str(), v.as_str())).collect();
        resolve::client_values(&label(digest, Some((&m.name, &m.version))), m, &given)
    }

    pub fn is_empty(&self) -> bool {
        *self == LaunchArgs::default()
    }

    /// The store, with the files of the mod folders.
    pub fn open_store(&self) -> Store {
        Store { folders: self.folders.iter().map(|f| f.files.clone()).collect(), ..Store::locate(self.store.as_deref()) }
    }

    /// The same arguments with the mod folders read anew: each has its place, and its settings, under its new digest.
    pub fn reread(&self) -> Result<LaunchArgs, String> {
        let mut a = self.clone();
        for (i, was) in self.folders.iter().enumerate() {
            let now = Folder::read(&was.path)?;
            if now.client != was.client {
                return Err(format!("mods: {} is now {}: start btm again", was.path, if now.client { "a client mod" } else { "a mod for the match" }));
            }
            if a.folders[..i].iter().any(|f| f.digest == now.digest) {
                return Err(format!("mods: {} is the same mod as another folder", was.path));
            }
            a.folders[i] = now;
        }
        for d in a.mod_set.iter_mut().flatten().chain(&mut a.client_mods).chain(a.client_settings.iter_mut().map(|(d, ..)| d)) {
            if let Some(i) = self.folders.iter().position(|f| f.digest == *d) {
                *d = a.folders[i].digest;
            }
        }
        Ok(a)
    }

    /// The arguments again, to hand to another program of btm.
    pub fn to_args(&self) -> Vec<String> {
        let mut v = Vec::new();
        // the digests of --mod-set are together, between the folders given before it and those after it
        let mut digests: Vec<String> = Vec::new();
        for d in self.mod_set.iter().flatten().chain(&self.client_mods) {
            if let Some(f) = self.folders.iter().find(|f| f.digest == *d) {
                if !digests.is_empty() {
                    v.extend(["--mod-set".to_string(), std::mem::take(&mut digests).join(",")]);
                }
                v.extend(["--mod-dir".to_string(), f.path.clone()]);
            } else if self.client_mods.contains(d) {
                v.extend(["--client-mod".to_string(), super::hex(d)]);
            } else {
                digests.push(super::hex(d));
            }
        }
        if !digests.is_empty() {
            v.extend(["--mod-set".to_string(), digests.join(",")]);
        }
        for (n, name, value) in &self.settings {
            v.push("--mod-setting".to_string());
            v.push(format!("{n}:{name}={value}"));
        }
        if let Some(s) = &self.store {
            v.push("--mod-store".to_string());
            v.push(s.clone());
        }
        for n in &self.unsynced_off {
            v.push("--mod-unsynced-off".to_string());
            v.push(n.to_string());
        }
        for (d, name, value) in &self.client_settings {
            v.push("--client-setting".to_string());
            v.push(format!("{}:{name}={value}", super::hex(d)));
        }
        v
    }
}

/// The match text's keys that name mods. Lines are read whole: a `mod_setting` value is every byte after the one space that
/// follows its name.
pub fn match_keys(text: &str) -> Result<MatchKeys, String> {
    let mut k = MatchKeys::default();
    let mut settings: Vec<(usize, usize, String, String)> = Vec::new();
    // as the scenario's reader: a slot with a key of its own is a computer player's unless it says otherwise
    let (mut ai, mut said) = ([false; 10], [false; 10]);
    for (i, raw) in text.lines().enumerate() {
        let ln = i + 1;
        let line = raw.trim_start();
        let (key, rest) = match line.split_once(|c: char| c == ' ' || c == '\t') {
            Some((a, b)) => (a, b),
            None if line.starts_with("player") => (line, ""),
            None => continue,
        };
        let bad = |what: &str| format!("mods: match text line {ln}: {key} {what}");
        match key {
            "mod" => k.list.push(Entry { digest: unhex32(rest.trim()).ok_or_else(|| bad("is not a digest"))?, settings: Vec::new() }),
            "mod_setting" => {
                let mut it = rest.splitn(3, ' ');
                let n = it.next().and_then(|n| n.parse::<usize>().ok()).filter(|n| *n >= 1).ok_or_else(|| bad("has no mod position"))?;
                let name = it.next().filter(|s| !s.is_empty()).ok_or_else(|| bad("has no setting name"))?;
                let value = it.next().ok_or_else(|| bad("has no value"))?;
                settings.push((ln, n, name.to_string(), value.to_string()));
            }
            "mod_set" => k.mod_set = Some(unhex32(rest.trim()).ok_or_else(|| bad("is not a digest"))?),
            "client_mod" => {
                let mut w = rest.split_whitespace();
                let p = w.next().and_then(|p| p.parse::<u8>().ok()).filter(|p| *p <= 9).ok_or_else(|| bad("has no player 0 to 9"))?;
                let d = w.next().and_then(unhex32).ok_or_else(|| bad("has no digest"))?;
                k.client_mods.push((p, d));
            }
            "client_mod_policy" => {
                let v = rest.trim();
                k.policy = match v {
                    "any" => Policy::Any,
                    "none" => Policy::None,
                    _ => {
                        let list = v.strip_prefix("only ").ok_or_else(|| bad("is not any, none or only D1,D2,..."))?;
                        Policy::Only(list.split(',').map(|d| unhex32(d.trim()).ok_or_else(|| bad("names a digest that is not one"))).collect::<Result<_, _>>()?)
                    }
                };
            }
            _ => {
                let Some((p, sub)) = key.strip_prefix("player").and_then(|k| k.split_once('.')) else { continue };
                let p = p.parse::<u8>().ok().filter(|p| *p <= 9);
                match (sub, p) {
                    ("computer", _) => {
                        let player = p.ok_or_else(|| bad("has no player 0 to 9"))?;
                        let mut w = rest.split_whitespace();
                        let place = w.next().and_then(|n| n.parse::<usize>().ok()).filter(|n| *n >= 1).ok_or_else(|| bad("has no mod position"))?;
                        let name = w.next().ok_or_else(|| bad("has no name of an AI"))?.to_string();
                        if w.next().is_some() {
                            return Err(bad("has more than a mod position and a name"));
                        }
                        k.computers.retain(|a| a.player != player);
                        k.computers.push(Assigned { line: ln, player, place, name });
                    }
                    ("controller", Some(p)) => (ai[p as usize], said[p as usize]) = (rest.trim() == "ai", true),
                    ("name", _) | (_, None) => {}
                    (_, Some(p)) => ai[p as usize] |= !said[p as usize],
                }
            }
        }
    }
    if let Some(a) = k.computers.iter().find(|a| !ai[a.player as usize]) {
        return Err(format!("mods: match text line {}: player{}.computer is given, and the player's controller isn't ai", a.line, a.player));
    }
    for (ln, n, name, value) in settings {
        let e = k.list.get_mut(n - 1).ok_or_else(|| format!("mods: match text line {ln}: mod_setting {n} is not a position of the mod lines"))?;
        e.settings.push((name, value));
    }
    Ok(k)
}

impl Policy {
    pub fn allows(&self, d: &Digest) -> bool {
        match self {
            Policy::Any => true,
            Policy::None => false,
            Policy::Only(list) => list.contains(d),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::sha256;
    use super::*;

    const A: &str = "9c1e05a7b3f2000000000000000000000000000000000000000000000000000a";
    const B: &str = "3F2A91C0D4BE000000000000000000000000000000000000000000000000000B";

    #[test]
    fn the_launch_arguments_make_a_list() {
        let mut a = LaunchArgs::default();
        assert!(!a.take("--game", Some("x")).unwrap());
        assert!(a.take("--mod-set", Some(&format!("{A},{B}"))).unwrap());
        assert!(a.take("--mod-setting", Some("2:range_bonus=25")).unwrap());
        assert!(a.take("--mod-setting", Some("2:label=a=b")).unwrap());
        let l = a.list().unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(l[1].digest, unhex32(B).unwrap());
        assert_eq!(l[1].settings, [("range_bonus".to_string(), "25".to_string()), ("label".to_string(), "a=b".to_string())]);
        let mut b = LaunchArgs::default();
        b.take("--mod-setting", Some("1:x=1")).unwrap();
        assert_eq!(b.list().unwrap_err(), "--mod-setting needs --mod-set or --mod-dir");
        a.take("--mod-setting", Some("3:x=1")).unwrap();
        assert!(a.list().is_err());
        assert!(LaunchArgs::default().take("--mod-set", Some("abc")).is_err());
        assert!(LaunchArgs::default().take("--mod-set", None).is_err());
    }

    #[test]
    fn the_arguments_round_trip() {
        let mut a = LaunchArgs::default();
        for (f, v) in [("--mod-set", A), ("--mod-setting", "1:x=1"), ("--mod-store", "/s"), ("--client-mod", B), ("--mod-unsynced-off", "1"), ("--client-setting", &format!("{B}:snow=0"))] {
            a.take(f, Some(v)).unwrap();
        }
        let args = a.to_args();
        let mut b = LaunchArgs::default();
        for p in args.chunks(2) {
            b.take(&p[0], Some(&p[1])).unwrap();
        }
        assert_eq!(a, b);
    }

    #[test]
    fn folders_stand_in_the_list_where_they_are_given() {
        use super::super::folder::tests::{TestFolder, CLIENT};
        let set = |name: &str| format!(r#"{{"format": 1, "name": "{name}", "version": "1", "parts": []}}"#);
        let (one, two) = (TestFolder::new("one", &[("mod.json", &set("one"))]), TestFolder::new("two", &[("mod.json", &set("two"))]));
        let own = TestFolder::new("own", &[("mod.json", CLIENT), ("main.lua", "")]);
        let mut a = LaunchArgs::default();
        let given = [("--mod-dir", one.path()), ("--mod-dir", own.path()), ("--mod-set", A), ("--mod-dir", two.path()), ("--client-mod", B), ("--mod-set", B), ("--mod-setting", "3:x=1")];
        for (f, v) in given {
            assert!(a.take(f, Some(v)).unwrap());
        }
        a.take("--client-setting", Some(&format!("{}:snow=a:b", own.path()))).unwrap();
        let digest = |t: &TestFolder| t.read().unwrap().digest;
        // the last --mod-set counts, after the folders before it
        assert_eq!(a.mod_set, Some(vec![digest(&one), digest(&two), unhex32(B).unwrap()]));
        assert_eq!(a.client_mods, [digest(&own), unhex32(B).unwrap()]);
        assert_eq!(a.client_settings, [(digest(&own), "snow".to_string(), "a:b".to_string())]);
        assert_eq!(a.list().unwrap()[2].settings.len(), 1);
        assert!(a.take("--mod-dir", Some(one.path())).unwrap_err().contains("given twice"));
        assert!(a.take("--mod-dir", Some("no such folder")).is_err());
        // the store has the folders' files
        assert!(a.open_store().read(&digest(&one)).is_ok());
        assert!(a.open_store().read(&sha256(b"")).is_ok(), "main.lua");

        // read anew, a folder keeps its place and its settings under its new digest
        assert_eq!(a.reread().unwrap(), a);
        two.write("mod.json", &set("other"));
        own.write("main.lua", "x = 1");
        let b = a.reread().unwrap();
        assert_ne!(b, a);
        assert_eq!(b.mod_set, Some(vec![digest(&one), digest(&two), unhex32(B).unwrap()]));
        assert_eq!((b.client_mods[0], b.client_settings[0].0), (digest(&own), digest(&own)));
        two.write("mod.json", &set("one"));
        assert!(a.reread().unwrap_err().contains("the same mod as another folder"));
        two.write("mod.json", CLIENT);
        two.write("main.lua", "");
        assert!(a.reread().unwrap_err().contains("is now a client mod: start btm again"));
    }

    #[test]
    fn folders_round_trip_in_their_places() {
        use super::super::folder::tests::{TestFolder, CLIENT};
        let one = TestFolder::new("trip", &[("mod.json", r#"{"format": 1, "name": "one", "version": "1", "parts": []}"#)]);
        let own = TestFolder::new("trip", &[("mod.json", CLIENT), ("main.lua", "")]);
        for order in [[("--mod-set", A), ("--mod-dir", one.path())], [("--mod-dir", one.path()), ("--mod-set", A)]] {
            let mut a = LaunchArgs::default();
            for (f, v) in order.into_iter().chain([("--client-mod", B), ("--mod-dir", own.path())]) {
                a.take(f, Some(v)).unwrap();
            }
            let mut b = LaunchArgs::default();
            for p in a.to_args().chunks(2) {
                b.take(&p[0], Some(&p[1])).unwrap();
            }
            assert_eq!(a, b);
        }
    }

    #[test]
    fn the_match_text_keys() {
        let t = format!("ticks 10\nmod {A}\nmod {B}\nmod_setting 2 mode b c \nmod_set {A}\nclient_mod 3 {B}\nclient_mod_policy only {A},{B}\n");
        let k = match_keys(&t).unwrap();
        assert_eq!(k.list.len(), 2);
        assert_eq!(k.list[1].settings, [("mode".to_string(), "b c ".to_string())]);
        assert_eq!(k.mod_set, unhex32(A));
        assert_eq!(k.client_mods, [(3, unhex32(B).unwrap())]);
        assert!(k.policy.allows(&unhex32(B).unwrap()));
        assert!(!Policy::None.allows(&unhex32(B).unwrap()));
        assert!(match_keys("mod_setting 1 x 1\n").is_err());
        assert_eq!(match_keys("ticks 1\n").unwrap(), MatchKeys::default());
    }

    #[test]
    fn a_computer_line_is_for_a_player_the_computer_plays() {
        let of = |t: &str| match_keys(t).map(|k| k.computers.into_iter().map(|a| (a.line, a.player, a.place, a.name)).collect::<Vec<_>>());
        assert_eq!(of("player1.computer 2 hard\nplayer1.controller ai\n"), Ok(vec![(1, 1, 2, "hard".to_string())]));
        // a slot with a side and no controller is the computer's, and a later line takes the place of an earlier one
        assert_eq!(of("player3.side ARM\nplayer3.computer 1 a\nplayer3.computer 1 b\n"), Ok(vec![(3, 3, 1, "b".to_string())]));
        let not_ai = "mods: match text line 1: player1.computer is given, and the player's controller isn't ai";
        for text in ["", "player1.controller human\n", "player1.side ARM\nplayer1.controller human\n", "player1.controller human\nplayer1.side ARM\n", "player1.name Ann\n"] {
            assert_eq!(of(&format!("player1.computer 1 a\n{text}")).unwrap_err(), not_ai, "{text}");
        }
        for (line, why) in [("player1.computer", "has no mod position"), ("player1.computer 0 a", "has no mod position"), ("player1.computer 1", "has no name of an AI"), ("player1.computer 1 a b", "has more than a mod position and a name"), ("player10.computer 1 a", "has no player 0 to 9")] {
            let e = of(&format!("player1.controller ai\n{line}\n")).unwrap_err();
            assert!(e.starts_with("mods: match text line 2: ") && e.ends_with(why), "{e}");
        }
    }
}
