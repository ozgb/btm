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
const EXIT_TO_MENU: (i32, i32) = (384, 192);
const YES: (i32, i32) = (292, 260);
const MAIN_MENU: (i32, i32) = (320, 426);
/// A match's size other than the menus', and how much further right and down it has what is centered on its battle view.
const LARGER: (i32, i32) = (1024, 768);
const LARGER_BY: (i32, i32) = ((LARGER.0 - 640) / 2, (LARGER.1 - 480) / 2);
const CTRL: u32 = 0x11;
const F2: u32 = 0x71;

const OPTIONS: (i32, i32) = (320, 250);
const DIFFICULTY: (i32, i32) = (540, 270);
const SPEEDS: (i32, i32) = (68, 70);
const OPTIONS_OK: (i32, i32) = (68, 100);
const OPTIONS_CANCEL: (i32, i32) = (68, 130);
const LEFT_CLICK: (i32, i32) = (360, 110);

const NEW_CAMPAIGN: (i32, i32) = (320, 190);
/// The new campaign screen's buttons, where the briefing's Start is too. Its keyboard is on the missions: the arrows move there.
const UP: u32 = 38;
const DOWN: u32 = 40;
const NEW_GAME_PREVIOUS: (i32, i32) = (520, 382);
const NEW_GAME_START: (i32, i32) = (534, 426);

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

/// From the main menu into the options: the interface type changed or not, then OK or Cancel.
fn options(change: bool, leave: (i32, i32)) -> Script {
    let mut s = Script::default();
    s.wait(6);
    s.click(SINGLE);
    s.click(OPTIONS);
    s.wait(10);
    if change {
        s.click(SPEEDS);
        s.wait(10);
        s.click(LEFT_CLICK);
    }
    s.click(leave);
    s.wait(10);
    s
}

/// Plays `script` with the menus' settings kept in `file`.
fn kept(script: Script, name: &str, file: &std::path::Path) -> Played {
    script.play_with(name, |run, _| {
        run.arg("--player-settings").arg(file);
    })
}

/// #229: what is set in the menus is there in the next run (specs/presentation-frontend.md, 4.D.11, which gives the offsets read here).
#[test]
fn what_the_menus_set_is_kept_for_the_next_run() {
    let dir = Dir(std::env::temp_dir().join(format!("btm-playtest-kept-files-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&dir.0);
    let file = dir.0.join("player-settings.bin");
    let block = || std::fs::read(&file).unwrap();
    let word = |b: &[u8], at: usize| i32::from_le_bytes(b[at..at + 4].try_into().unwrap());
    let (interface_type, difficulty) = (12, 252);

    kept(options(false, OPTIONS_OK), "kept-defaults", &file);
    let defaults = block();
    assert_eq!((defaults.len(), word(&defaults, 0), word(&defaults, 4)), (860, 1, 3));

    // an option, then a setting of the skirmish screen, which its Start stores
    let mut s = options(true, OPTIONS_OK);
    s.click(SKIRMISH);
    s.click(DIFFICULTY);
    s.click(START);
    s.wait(60);
    kept(s, "kept-set", &file);
    let set = block();
    assert_ne!(word(&set, interface_type), word(&defaults, interface_type));
    assert_ne!(word(&set, difficulty), word(&defaults, difficulty));

    // the next run has them: its OK writes what it holds
    kept(options(false, OPTIONS_OK), "kept-again", &file);
    assert_eq!(block(), set);
    kept(options(true, OPTIONS_CANCEL), "kept-cancel", &file);
    assert_eq!(block(), set, "Cancel keeps nothing");

    // a broken file, one cut short and one of another version give the defaults
    let mut other_version = set.clone();
    other_version[0] = 2;
    for (name, broken) in [("kept-broken", vec![0xa5; 860]), ("kept-short", set[..100].to_vec()), ("kept-version", other_version)] {
        std::fs::write(&file, broken).unwrap();
        kept(options(false, OPTIONS_OK), name, &file);
        assert_eq!(block(), defaults, "{name}");
    }
}

#[test]
fn a_scripted_run_keeps_no_settings_unless_told_where() {
    let dir = Dir(std::env::temp_dir().join(format!("btm-playtest-unkept-home-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&dir.0);
    std::fs::create_dir_all(&dir.0).unwrap();
    options(true, OPTIONS_OK).play_with("unkept", |run, _| {
        for user_directory in ["APPDATA", "HOME", "XDG_CONFIG_HOME"] {
            run.env(user_directory, &dir.0);
        }
    });
    // the run may write other things there, such as its module cache
    let mut directories = vec![dir.0.clone()];
    while let Some(d) = directories.pop() {
        for entry in std::fs::read_dir(d).unwrap().map(Result::unwrap) {
            assert!(!entry.file_name().to_string_lossy().starts_with("player-settings"), "{:?}", entry.path());
            if entry.file_type().unwrap().is_dir() {
                directories.push(entry.path());
            }
        }
    }
}

/// From the single player menu to a new campaign's screen.
fn new_campaign(s: &mut Script) {
    s.click(NEW_CAMPAIGN);
    s.wait(10);
}

/// From that screen through the briefing into the mission.
fn mission(s: &mut Script) {
    s.click(NEW_GAME_START);
    s.wait(30);
    s.click(NEW_GAME_START);
    s.wait(60);
}

/// The commander destroyed, then the end screen left for the single player menu.
fn lose(s: &mut Script) {
    s.ctrl('C');
    s.ctrl('D');
    s.wait(500);
    s.click(MAIN_MENU);
    s.wait(10);
    s.click(SINGLE);
}

/// The missions of the campaign matches a run loaded.
fn missions(p: &Played) -> Vec<&str> {
    p.matches.iter().filter_map(|m| m.split('"').nth(3)).collect()
}

/// The new campaign screen goes on with the mission of the kept progress (specs/presentation-frontend.md, 4.D.11).
#[test]
fn a_campaign_goes_on_where_it_was_left() {
    let dir = Dir(std::env::temp_dir().join(format!("btm-playtest-campaign-files-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&dir.0);
    let file = dir.0.join("player-settings.bin");
    let second = btm_made_data::MISSIONS[1];

    let mut s = Script::default();
    s.wait(6);
    s.click(SINGLE);
    new_campaign(&mut s);
    s.key(DOWN);
    mission(&mut s);
    lose(&mut s);
    // opened again in the same run
    new_campaign(&mut s);
    mission(&mut s);
    lose(&mut s);
    // left without a start, with another mission selected, and opened again
    new_campaign(&mut s);
    s.key(UP);
    s.click(NEW_GAME_PREVIOUS);
    s.wait(10);
    new_campaign(&mut s);
    mission(&mut s);
    let played = kept(s, "campaign", &file);
    assert_eq!(missions(&played), [second; 3], "{}", played.text);
    let block = std::fs::read(&file).unwrap();
    // the mission to go on with and the marks
    assert_eq!((block[764], &block[832..834]), (1, &b"UL"[..]));

    let mut s = Script::default();
    s.wait(6);
    s.click(SINGLE);
    new_campaign(&mut s);
    mission(&mut s);
    let played = kept(s, "campaign-again", &file);
    assert_eq!(missions(&played), [second], "{}", played.text);
}

/// A kept size of 640 by 480 in the place of a larger one of btm's own: the host is told, in a match with no menus as after them.
#[test]
fn a_kept_small_size_is_the_size_of_the_screen() {
    let dir = Dir(std::env::temp_dir().join(format!("btm-playtest-size-files-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&dir.0);
    let file = dir.0.join("player-settings.bin");
    kept(options(false, OPTIONS_OK), "size-defaults", &file);
    // the display size and the host's beside it (4.D.11)
    let mut block = std::fs::read(&file).unwrap();
    for (i, v) in [640i32, 480, LARGER.0, LARGER.1].into_iter().enumerate() {
        block[108 + 4 * i..][..4].copy_from_slice(&v.to_le_bytes());
    }
    std::fs::write(&file, block).unwrap();

    let mut s = Script::default();
    s.wait(60);
    s.shot();
    let [(red, _), (blue, _)] = btm_made_data::SIDES;
    let scenario = format!("map {}\ngame_seed 7\nticks 100000\nstart_positions fixed\nplayer0.controller human\nplayer0.side {red}\nplayer1.controller human\nplayer1.side {blue}\n", btm_made_data::MAP);
    let played = s.play_with("size-alone", |run, dir| {
        let at = dir.join("scenario.txt");
        std::fs::write(&at, scenario).unwrap();
        run.args(["--size", &format!("{}x{}", LARGER.0, LARGER.1), "--scenario"]).arg(at).arg("--player-settings").arg(&file);
    });
    assert_eq!(played.sizes, [(640, 480)], "{}", played.text);

    let mut s = Script::default();
    s.wait(6);
    s.skirmish();
    let played = s.play_with("size-menus", |run, _| {
        run.args(["--size", &format!("{}x{}", LARGER.0, LARGER.1), "--player-settings"]).arg(&file);
    });
    assert_eq!(played.sizes, [(640, 480)], "{}", played.text);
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
