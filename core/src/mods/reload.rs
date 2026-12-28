//! Mod folders during a match (`specs/mods.md`, section 4.20): seeing that a file changed, and the session with the folders read anew.
use super::folder::{Folder, Stamp};
use super::input::LaunchArgs;
use super::manifest::{Manifest, Part};
use super::resolve::Mod;
use super::session::{self, Change, ScriptMod, Session};
use std::time::{Duration, Instant};

/// Between two looks at the folders' files. A change counts once two looks have seen the same: an editor may write in steps.
const BETWEEN: Duration = Duration::from_millis(250);

/// Looks at the files of the launch arguments' folders now and then.
#[derive(Default)]
pub struct Watch {
    next: Option<Instant>,
    seen: Vec<Stamp>,
    /// The files as they were when a change was last told, so that a folder that can't be read is told of once.
    told: Vec<Stamp>,
}

impl Watch {
    /// Whether a file has changed since the folders were read, and stays as it is.
    pub fn changed(&mut self, folders: &[Folder]) -> bool {
        let looked: Vec<Stamp> = folders.iter().map(Folder::look).collect();
        let still = std::mem::replace(&mut self.seen, looked) == self.seen;
        let new = self.seen.iter().zip(folders).any(|(s, f)| s != f.stamp()) && self.seen != self.told;
        if still && new {
            self.told = self.seen.clone();
        }
        still && new
    }

    /// `changed`, when it is time for another look.
    pub fn poll(&mut self) -> bool {
        let now = Instant::now();
        if self.next.is_some_and(|t| now < t) {
            return false;
        }
        self.next = Some(now + BETWEEN);
        let folders = session::launch().folders;
        !folders.is_empty() && self.changed(&folders)
    }
}

/// A session with its folders as they are now, not active yet.
pub struct Renewed {
    pub args: LaunchArgs,
    pub session: Session,
    /// The match text with the lines of the new set, when there was one.
    pub text: Option<String>,
}

/// Reads the folders anew and resolves the session with them. The player's own switches and settings go on.
pub fn renew(text: Option<&str>) -> Result<Renewed, String> {
    let was = session::launch();
    let args = was.reread()?;
    let text = match text {
        Some(t) => {
            let mut t = if args.mod_set.is_some() { without_set(t) } else { t.to_string() };
            let lines = session::host_lines(&args, Some(&t))?;
            t.push_str(&lines);
            Some(t)
        }
        None => None,
    };
    let mut new = session::start(&args, text.as_deref(), None)?;
    let old = session::active_session().unwrap_or_default().script_mods;
    keep_choices(&mut new.script_mods, &old, &was.folders, &args.folders);
    Ok(Renewed { args, session: new, text })
}

/// Gives the mods what the player chose for them in the mod menu: `folders` are those at the places of `was`, read anew.
fn keep_choices(new: &mut [ScriptMod], old: &[ScriptMod], was: &[Folder], folders: &[Folder]) {
    for m in new {
        session::recall(m);
        let place = folders.iter().position(|f| f.digest == m.digest);
        let before = place.and_then(|i| old.iter().find(|o| o.digest == was[i].digest));
        if let Some(o) = before.filter(|o| o.digest != m.digest && session::is_chosen(&o.digest)) {
            let mut o = o.clone();
            session::recall(&mut o);
            follow(&o, m);
            session::choose(m);
        }
    }
}

/// Gives a mod the switch of the one it takes the place of, and the settings that are still there.
fn follow(old: &ScriptMod, new: &mut ScriptMod) {
    new.on = old.on;
    for s in new.settings.iter_mut().filter(|s| s.change == Change::Any) {
        if let Some(o) = old.settings.iter().find(|o| (&o.name, &o.kind) == (&s.name, &s.kind)) {
            s.word = o.word;
        }
    }
}

/// Client scripts that start anew while the match runs read the match's settings as it was loaded with them: those keep the
/// words they had, whatever the folder's manifest says now.
pub fn keep_match(old: &[ScriptMod], new: &mut [ScriptMod]) {
    for m in new {
        let Some(o) = old.iter().find(|o| o.name == m.name) else { continue };
        for s in m.settings.iter_mut().filter(|s| s.change != Change::Any) {
            if let Some(was) = o.settings.iter().find(|w| (&w.name, &w.kind) == (&s.name, &s.kind)) {
                s.word = was.word;
            }
        }
    }
}

/// A match text without the lines that name its mod set.
fn without_set(text: &str) -> String {
    let names = |l: &&str| !matches!(l.split_whitespace().next(), Some("mod" | "mod_setting" | "mod_set"));
    text.lines().filter(names).map(|l| format!("{l}\n")).collect()
}

/// The mods of the match whose synced side is another than the one that is played, by name: a match can't take them while it runs.
pub fn waiting(new: &Session) -> Vec<String> {
    let old = session::active();
    let (old, new) = (old.as_ref().map_or(&[][..], |r| &r.mods), new.set.as_ref().map_or(&[][..], |r| &r.mods));
    let synced = |m: &Mod| {
        let mut own: Manifest = m.manifest.clone();
        own.parts.retain(Part::synced);
        (own, m.values.clone())
    };
    old.iter().zip(new).filter(|(o, n)| o.digest != n.digest && synced(o) != synced(n)).map(|(_, n)| n.manifest.name.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::super::folder::tests::{TestFolder, CLIENT};
    use super::super::session::Setting;
    use super::super::manifest::SettingKind;
    use super::*;

    #[test]
    fn a_change_counts_once_it_stays() {
        let t = TestFolder::new("watch", &[("mod.json", CLIENT), ("main.lua", "")]);
        let mut read = [t.read().unwrap()];
        let mut w = Watch::default();
        assert!(!w.changed(&read) && !w.changed(&read));
        t.write("main.lua", "x");
        assert!(!w.changed(&read), "it may still be written to");
        t.write("main.lua", "x = 1");
        assert!(!w.changed(&read));
        assert!(w.changed(&read));
        assert!(!w.changed(&read), "it is told of once");
        read[0] = t.read().unwrap();
        assert!(!w.changed(&read));
        // a file that is gone, and there again
        std::fs::remove_file(t.0.join("main.lua")).unwrap();
        assert!(!w.changed(&read));
        assert!(w.changed(&read));
        t.write("main.lua", "x = 100");
        assert!(!w.changed(&read));
        assert!(w.changed(&read));
    }

    #[test]
    fn a_part_named_by_a_new_manifest_is_waited_for() {
        let t = TestFolder::new("added", &[("mod.json", CLIENT), ("main.lua", "")]);
        let read = [t.read().unwrap()];
        let mut w = Watch::default();
        assert!(!w.changed(&read));
        // saved before the new file is there: told of, and the folder can't be read
        t.write("mod.json", &CLIENT.replace("\"parts\": [", "\"parts\": [{\"kind\": \"lua\", \"name\": \"new.lua\", \"synced\": false}, "));
        assert!(!w.changed(&read));
        assert!(w.changed(&read));
        assert!(t.read().is_err());
        t.write("new.lua", "");
        assert!(!w.changed(&read));
        assert!(w.changed(&read), "the file is there now");
        assert!(t.read().is_ok());
    }

    #[test]
    fn a_mod_keeps_the_players_choices() {
        let int = |max| SettingKind::Int { default: 1, min: 0, max };
        let setting = |name: &str, kind, word, change| Setting { name: name.to_string(), kind, word, change };
        let old = ScriptMod { on: false, settings: vec![setting("a", int(9), 5, Change::Any), setting("b", int(9), 6, Change::Any), setting("c", int(9), 7, Change::BeforeMatch)], ..Default::default() };
        let mut new = ScriptMod { on: true, settings: vec![setting("b", int(9), 1, Change::Any), setting("a", int(8), 1, Change::Any), setting("c", int(9), 1, Change::BeforeMatch)], ..Default::default() };
        follow(&old, &mut new);
        assert!(!new.on);
        assert_eq!(new.settings.iter().map(|s| s.word).collect::<Vec<_>>(), [6, 1, 1], "one with other limits is a new setting, and data is the match's");
    }

    #[test]
    fn a_mod_whose_folder_did_not_change_keeps_them_too() {
        let mod_of = |on| ScriptMod { digest: [0x5c; 32], name: "Other".to_string(), on, ..Default::default() };
        session::choose(&mod_of(false));
        let mut new = [mod_of(true), ScriptMod { digest: [0x5d; 32], on: true, ..Default::default() }];
        keep_choices(&mut new, &[mod_of(false)], &[], &[]);
        assert_eq!(new.map(|m| m.on), [false, true]);
    }

    #[test]
    fn a_match_that_runs_keeps_its_own_settings() {
        let int = SettingKind::Int { default: 1, min: 0, max: 9 };
        let mod_of = |words: [u32; 3]| {
            let changes = [Change::Never, Change::BeforeMatch, Change::Any];
            let settings = changes.iter().zip(words).zip(["rules", "data", "own"]).map(|((c, w), n)| Setting { name: n.to_string(), kind: int.clone(), word: w, change: *c }).collect();
            vec![ScriptMod { name: "M".to_string(), settings, ..Default::default() }]
        };
        let mut new = mod_of([5, 6, 7]);
        keep_match(&mod_of([1, 2, 3]), &mut new);
        assert_eq!(new[0].settings.iter().map(|s| s.word).collect::<Vec<_>>(), [1, 2, 7]);
    }

    #[test]
    fn a_match_text_loses_only_the_lines_of_its_set() {
        assert_eq!(without_set("ticks 9\nmod aa\n mod_setting 1 x 2\nmod_set bb\nspawn 1 mod\nclient_mod 0 cc\n"), "ticks 9\nspawn 1 mod\nclient_mod 0 cc\n");
    }
}
