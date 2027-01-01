//! Play-tests from the menus on made game data (`made-data`), which need neither the game's own data nor the kit. README.md, "Tests on
//! made game data", says how to add one.
//!
//! Only with the compiled runtime, as `core/tests/made_data.rs`.
#![cfg(feature = "jit")]
use std::path::PathBuf;
use std::process::Command;

/// The middle of the buttons a script clicks, as `made-data/src/screens.rs` places them. The exit menu and the question are centered on
/// the battle view.
const SINGLE: (i32, i32) = (308, 210);
const SKIRMISH: (i32, i32) = (320, 220);
const START: (i32, i32) = (540, 410);
const OPTIONS_EXIT: (i32, i32) = (64, 258);
const OPTIONS_SAVE: (i32, i32) = (64, 318);
const OPTIONS_LOAD: (i32, i32) = (64, 348);
const SINGLE_LOAD: (i32, i32) = (320, 280);
const NEW_CAMPAIGN: (i32, i32) = (320, 190);
/// The new campaign screen's Start, where the briefing's is too. Its keyboard is on the missions: the arrow moves there.
const NEW_GAME_START: (i32, i32) = (534, 426);
const DOWN: u32 = 40;
/// `SaveGame` of the end mission screen.
const END_SAVE: (i32, i32) = (80, 360);
/// `DELETE` of the save screen.
const DELETE: (i32, i32) = (496, 244);
const EXIT_TO_MENU: (i32, i32) = (384, 192);
const YES: (i32, i32) = (292, 260);
const MAIN_MENU: (i32, i32) = (320, 426);
/// A match's size other than the menus', and how much further right and down it has what is centered on its battle view.
const LARGER: (i32, i32) = (1024, 768);
const LARGER_BY: (i32, i32) = ((LARGER.0 - 640) / 2, (LARGER.1 - 480) / 2);
const CTRL: u32 = 0x11;
const F2: u32 = 0x71;
const ENTER: u32 = 0xd;
const ESC: u32 = 0x1b;

/// A script for `--headless`: every step takes some frames, a tick each in a match.
#[derive(Default)]
struct Script {
    text: String,
    frame: u32,
}

impl Script {
    fn line(&mut self, what: &str) {
        self.frame += 2;
        self.text += &format!("{} {what}\n", self.frame);
    }

    fn wait(&mut self, frames: u32) {
        self.frame += frames;
    }

    fn click(&mut self, (x, y): (i32, i32)) {
        for what in ["move", "left down", "left up"] {
            self.line(&format!("mouse {what} {x} {y}"));
        }
        self.wait(6);
    }

    fn key(&mut self, code: u32) {
        self.line(&format!("key down {code}"));
        self.line(&format!("key up {code}"));
        self.wait(6);
    }

    /// A key that comes as a character, as Enter and Esc do.
    fn typed(&mut self, code: u32) {
        self.line(&format!("char {code}"));
        self.wait(6);
    }

    /// Ctrl with a letter.
    fn ctrl(&mut self, letter: char) {
        self.line(&format!("key down {CTRL}"));
        self.key(letter as u32);
        self.line(&format!("key up {CTRL}"));
    }

    /// From the main menu into a skirmish, some way into it.
    fn skirmish(&mut self) {
        self.click(SINGLE);
        self.click(SKIRMISH);
        self.click(START);
        self.wait(60);
        self.shot();
    }

    /// Has the run say the tick of this frame.
    fn shot(&mut self) {
        self.line("shot");
    }

    /// Plays the script on fresh made data: the matches that were loaded, the tick and the picture's size at each shot, and all the output.
    fn play(self, name: &str) -> Played {
        self.play_with(name, |_, _| {})
    }

    /// As `play`, with the matches at `size`.
    fn play_at(self, name: &str, size: (i32, i32)) -> Played {
        self.play_with(name, |run, _| {
            run.args(["--size", &format!("{}x{}", size.0, size.1)]);
        })
    }

    /// As `play`, with what `more` adds to the run, which is given a directory for its files.
    fn play_with(mut self, name: &str, more: impl FnOnce(&mut Command, &std::path::Path)) -> Played {
        self.wait(2);
        let dir = Dir(std::env::temp_dir().join(format!("btm-playtest-{name}-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&dir.0);
        let (game, shots, script) = (dir.0.join("game"), dir.0.join("shots"), dir.0.join("script.txt"));
        btm_made_data::write(&game).unwrap();
        std::fs::create_dir_all(&shots).unwrap();
        std::fs::write(&script, &self.text).unwrap();
        let mut run = Command::new(env!("CARGO_BIN_EXE_btm-playtest"));
        run.arg("--headless").arg("--game").arg(&game).arg("--script").arg(&script).arg("--shots").arg(&shots);
        more(&mut run, &dir.0);
        let done = run.args(["--tick-ms", "1", "--frames", &self.frame.to_string()]).output().unwrap();
        let text = String::from_utf8_lossy(&done.stdout).into_owned() + &String::from_utf8_lossy(&done.stderr);
        assert!(done.status.success(), "{text}");
        let matches = text.lines().filter_map(|l| l.strip_prefix("match: ")).map(str::to_string).collect();
        let ticks = text.lines().filter(|l| l.starts_with("shot of frame ")).map(|l| l.rsplit(' ').next().unwrap().parse().unwrap()).collect();
        let mut files: Vec<PathBuf> = std::fs::read_dir(&shots).unwrap().map(|f| f.unwrap().path()).collect();
        files.sort();
        let pictures = files.iter().map(|f| std::fs::read(f).unwrap()).collect();
        Played { matches, ticks, pictures, sizes: files.iter().map(|f| png_size(f)).collect(), text }
    }
}

/// The width and the height in a PNG's header.
fn png_size(file: &std::path::Path) -> (i32, i32) {
    let b = std::fs::read(file).unwrap();
    let at = |i: usize| i32::from_be_bytes(b[i..i + 4].try_into().unwrap());
    (at(16), at(20))
}

struct Played {
    matches: Vec<String>,
    ticks: Vec<i32>,
    /// The shots' files.
    pictures: Vec<Vec<u8>>,
    sizes: Vec<(i32, i32)>,
    text: String,
}

impl Played {
    /// Two matches were loaded, and the second was as far at its shot as the first at its own.
    fn two_new_matches(&self) {
        assert_eq!(self.matches.len(), 2, "{}", self.text);
        let [first, second] = self.ticks[..] else { panic!("{}", self.text) };
        assert!(first > 0 && first == second, "ticks {first} and {second}: {}", self.text);
    }
}

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// #319: the match left for the menus came back when another was started.
#[test]
fn a_skirmish_after_one_that_was_left_is_a_new_match() {
    let mut s = Script::default();
    s.wait(6);
    s.skirmish();
    s.key(F2);
    s.click(OPTIONS_EXIT);
    s.click(EXIT_TO_MENU);
    s.click(YES);
    s.wait(10);
    s.skirmish();
    s.play("left-match").two_new_matches();
}

#[test]
fn a_lost_skirmish_ends_on_its_screen_and_another_can_be_played() {
    let mut s = Script::default();
    s.wait(6);
    s.skirmish();
    // the commander selected and destroyed, whose loss ends the match; then the count of five, the fade and the end screen
    s.ctrl('C');
    s.ctrl('D');
    s.wait(500);
    s.click(MAIN_MENU);
    s.wait(10);
    s.skirmish();
    s.play("lost-match").two_new_matches();
}

/// #402 and #403: after a match at another size the menus and the end screen kept it, small in its top left corner.
#[test]
fn the_menus_after_a_match_at_another_size_are_640_by_480() {
    let by = |(x, y): (i32, i32)| (x + LARGER_BY.0, y + LARGER_BY.1);
    let mut s = Script::default();
    s.wait(6);
    s.shot();
    s.skirmish();
    s.key(F2);
    s.click(OPTIONS_EXIT);
    s.click(by(EXIT_TO_MENU));
    s.click(by(YES));
    s.wait(10);
    s.shot();
    s.skirmish();
    s.ctrl('C');
    s.ctrl('D');
    s.wait(500);
    s.shot();
    s.click(MAIN_MENU);
    s.wait(10);
    s.shot();
    let p = s.play_at("menus-size", LARGER);
    let menus = (640, 480);
    assert_eq!(p.sizes, [menus, LARGER, menus, LARGER, menus, menus], "{}", p.text);
}

/// A mod doubles the interface of a screen of 1280 by 960, so that its buttons are where they are at 640 by 480.
#[cfg(feature = "mods")]
#[test]
fn a_match_after_one_left_at_another_scale_is_played() {
    let mut s = Script::default();
    s.wait(6);
    s.skirmish();
    s.key(F2);
    s.click(OPTIONS_EXIT);
    s.click(EXIT_TO_MENU);
    s.click(YES);
    s.wait(10);
    s.skirmish();
    let played = s.play_with("scaled-match", |run, dir| {
        let store = dir.join("store");
        let put = |bytes: &[u8]| {
            let digest = engine_core::mods::hex(&engine_core::mods::sha256(bytes));
            let at = store.join("blobs").join(&digest[..2]);
            std::fs::create_dir_all(&at).unwrap();
            std::fs::write(at.join(&digest), bytes).unwrap();
            digest
        };
        let part = put(b"UI.scale(2) Client.on('drawscreen', function() local s = UI.state() if s.screenW ~= 640 and Client.tick() > 5 then error('not scaled', 0) end end)");
        let manifest = format!(r#"{{"format": 1, "name": "T", "version": "1", "requires": {{"client_lua": 1}}, "parts": [{{"kind": "lua", "name": "main.lua", "digest": "{part}", "synced": false}}]}}"#);
        run.args(["--size", "1280x960", "--client-mod", &put(manifest.as_bytes())]).arg("--mod-store").arg(&store);
    });
    assert!(!played.text.contains("not scaled"), "{}", played.text);
    played.two_new_matches();
}

/// Ctrl+F12 in a skirmish from the menus, with a mod from its folder: the same match from its first tick, and the menus after it.
#[cfg(feature = "mods")]
#[test]
fn a_skirmish_that_starts_again_is_the_same_match() {
    const F12: u32 = 0x7b;
    let mut s = Script::default();
    s.wait(6);
    s.skirmish();
    (0..20).for_each(|_| s.shot());
    s.line(&format!("key down {CTRL}"));
    s.key(F12);
    s.line(&format!("key up {CTRL}"));
    s.wait(50);
    (0..30).for_each(|_| s.shot());
    s.key(F2);
    s.click(OPTIONS_EXIT);
    s.click(EXIT_TO_MENU);
    s.click(YES);
    s.wait(10);
    s.skirmish();
    let p = s.play_with("again", |run, dir| {
        let folder = dir.join("own");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("mod.json"), r#"{"format": 1, "name": "Own", "version": "1", "requires": {"hooks": 1, "lua": 1}, "parts": [{"kind": "lua", "name": "main.lua"}], "hooks": [{"hook": "GameFrame", "part": "main.lua"}]}"#).unwrap();
        std::fs::write(folder.join("main.lua"), "Mod.on('GameFrame', function(t) if t == 9 then Mod.log(math.random(1000000)) end end)").unwrap();
        run.arg("--mod-dir").arg(folder);
    });
    assert_eq!(p.matches.len(), 3, "{}", p.text);
    assert_eq!(p.matches[0], p.matches[1]);
    let drawn: Vec<&str> = p.text.lines().filter(|l| l.starts_with("Own: tick 9: ")).collect();
    assert!(drawn.len() == 3 && drawn[0] == drawn[1], "the seeds are the same, and new for another match: {drawn:?}");
    let shots: Vec<_> = p.ticks.iter().zip(&p.pictures).collect();
    let (first, second) = (&shots[..21], &shots[21..51]);
    let same: Vec<bool> = second.iter().filter_map(|(tick, a)| Some(*a == first.iter().find(|(t, _)| t == tick)?.1)).collect();
    assert!(same.len() > 8 && same.iter().all(|s| *s), "{same:?}: {}", p.text);
}

/// #388: the sparks behind the main menu were worked out and never drawn. Nothing else on it moves.
#[test]
fn the_sparks_of_the_main_menu_move() {
    let mut s = Script::default();
    s.wait(40);
    s.shot();
    s.shot();
    let played = s.play("sparks");
    let [first, second] = &played.pictures[..] else { panic!("{}", played.text) };
    assert!(first != second, "{}", played.text);
}

/// A folder of saved games that a test keeps over its runs.
struct SaveFolder(Dir);

impl SaveFolder {
    fn new(name: &str) -> SaveFolder {
        let dir = std::env::temp_dir().join(format!("btm-playtest-saves-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        SaveFolder(Dir(dir))
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0 .0.join(format!("{name}.btmsave"))
    }

    fn files(&self) -> usize {
        std::fs::read_dir(&self.0 .0).unwrap().count()
    }

    fn play(&self, script: Script, name: &str) -> Played {
        script.play_with(name, |run, _| {
            run.arg("--saves").arg(&self.0 .0);
        })
    }
}

impl Script {
    /// A skirmish with its save screen open over it: the F2 menu's `Save Game`.
    fn save_screen(&mut self) {
        self.key(F2);
        self.click(OPTIONS_SAVE);
    }

    /// Saves under the name the screen has, after `typed` is added to it, and leaves the F2 menu.
    fn save(&mut self, typed: &str) {
        self.save_screen();
        for c in typed.chars() {
            self.line(&format!("char {c}"));
        }
        self.typed(ENTER);
        self.typed(ESC);
    }

    /// From the main menu: the load screen's newest game, loaded.
    fn load_from_menus(&mut self) {
        self.wait(6);
        self.click(SINGLE);
        self.click(SINGLE_LOAD);
        self.typed(ENTER);
        self.wait(30);
    }
}

#[test]
fn a_saved_skirmish_goes_on_in_a_new_run() {
    let saves = SaveFolder::new("new-run");
    let mut s = Script::default();
    s.wait(6);
    s.skirmish();
    s.wait(100);
    s.key(F2);
    // the F2 menu stands the match still: the tick that is saved
    s.shot();
    s.click(OPTIONS_SAVE);
    for c in "one".chars() {
        s.line(&format!("char {c}"));
    }
    s.typed(ENTER);
    let p = saves.play(s, "save-new-run");
    let saved = p.ticks[1];
    assert!(saves.file("one").is_file(), "{}", p.text);

    let mut s = Script::default();
    s.load_from_menus();
    s.shot();
    let p = saves.play(s, "load-new-run");
    let at = p.ticks[0];
    assert!(at > saved && at < saved + 60, "saved at {saved}, at {at} after the load: {}", p.text);
}

#[test]
fn a_load_inside_a_match_goes_back_to_the_save() {
    let saves = SaveFolder::new("in-match");
    let mut s = Script::default();
    s.wait(6);
    s.skirmish();
    s.save("one");
    s.shot();
    s.wait(200);
    s.shot();
    s.key(F2);
    s.click(OPTIONS_LOAD);
    s.typed(ENTER);
    s.wait(30);
    s.shot();
    let p = saves.play(s, "load-in-match");
    let [_, saved, later, again] = p.ticks[..] else { panic!("{}", p.text) };
    assert!(later > saved + 150 && again >= saved - 20 && again < later - 100, "{:?}: {}", p.ticks, p.text);
}

#[test]
fn a_save_under_a_name_that_is_there_takes_its_place_and_delete_removes_it() {
    let saves = SaveFolder::new("replace");
    let mut s = Script::default();
    s.wait(6);
    s.skirmish();
    s.save("one");
    s.wait(200);
    // the screen has the name of the selected game
    s.save("");
    s.shot();
    let p = saves.play(s, "replace");
    let second = p.ticks[1];
    assert_eq!(saves.files(), 1, "{}", p.text);
    let mut s = Script::default();
    s.load_from_menus();
    s.shot();
    let p = saves.play(s, "replaced");
    assert!(p.ticks[0] + 60 > second && p.ticks[0] > 200, "saved again by {second}, at {}: {}", p.ticks[0], p.text);

    let mut s = Script::default();
    s.wait(6);
    s.skirmish();
    s.save_screen();
    s.click(DELETE);
    s.shot();
    let p = saves.play(s, "delete");
    assert_eq!(saves.files(), 0, "{}", p.text);
}

/// A save that is accepted and then cannot be restored leaves the session at the main menu, which says why.
#[test]
fn a_saved_game_that_cannot_be_restored_leaves_the_menus() {
    let saves = SaveFolder::new("not-restored");
    let mut s = Script::default();
    s.wait(6);
    s.skirmish();
    s.save("one");
    let p = saves.play(s, "not-restored-save");
    let file = saves.file("one");
    let mut bytes = std::fs::read(&file).unwrap_or_else(|e| panic!("{e}: {}", p.text));
    // the header's hash of the match as it loads: another one is not what the load gives
    let key = b"\"load\":\"";
    let at = bytes.windows(key.len()).position(|w| w == key).expect("the header") + key.len();
    bytes[at..at + 16].iter_mut().for_each(|c| *c = if *c == b'0' { b'1' } else { b'0' });
    std::fs::write(&file, &bytes).unwrap();

    let mut s = Script::default();
    s.load_from_menus();
    s.wait(30);
    // the box closes, and a skirmish starts from the menus
    s.typed(ENTER);
    s.skirmish();
    let p = saves.play(s, "not-restored-load");
    assert!(p.text.contains("saved games: "), "{}", p.text);
    assert!(p.ticks[0] > 0, "{:?}: {}", p.ticks, p.text);
}

/// The end mission screen's `Save Game` keeps the start of the mission selected in its list: after a lost second mission, the second.
#[test]
fn a_save_after_a_mission_starts_that_mission_in_a_new_run() {
    let saves = SaveFolder::new("mission");
    let mut s = Script::default();
    s.wait(6);
    s.click(SINGLE);
    s.click(NEW_CAMPAIGN);
    s.wait(10);
    // the second mission, the new game screen's Start, then the briefing's
    s.key(DOWN);
    s.click(NEW_GAME_START);
    s.wait(30);
    s.click(NEW_GAME_START);
    s.wait(60);
    s.shot();
    s.ctrl('C');
    s.ctrl('D');
    s.wait(500);
    s.shot();
    s.click(END_SAVE);
    for c in "next".chars() {
        s.line(&format!("char {c}"));
    }
    s.typed(ENTER);
    s.shot();
    let p = saves.play(s, "mission-save");
    let second = format!("{:?}", btm_made_data::MISSIONS[1]);
    assert!(p.matches.len() == 1 && p.matches[0].contains(&second), "{}", p.text);
    assert!(saves.file("next").is_file(), "{}", p.text);

    let mut s = Script::default();
    s.load_from_menus();
    s.wait(30);
    s.shot();
    let p = saves.play(s, "mission-load");
    assert!(p.ticks[0] > 0 && p.ticks[0] < 80, "{:?}: {}", p.ticks, p.text);
    assert!(p.matches.len() == 1 && p.matches[0].contains(&second), "{}", p.text);
}
