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

    /// Plays the script on fresh made data, the matches at 640 by 480.
    fn play(self, name: &str) -> Played {
        self.play_at(name, (640, 480))
    }

    /// Plays the script on fresh made data: the matches that were loaded, the tick and the picture's size at each shot, and all the output.
    fn play_at(mut self, name: &str, size: (i32, i32)) -> Played {
        self.wait(2);
        let dir = Dir(std::env::temp_dir().join(format!("btm-playtest-{name}-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&dir.0);
        let (game, shots, script) = (dir.0.join("game"), dir.0.join("shots"), dir.0.join("script.txt"));
        btm_made_data::write(&game).unwrap();
        std::fs::create_dir_all(&shots).unwrap();
        std::fs::write(&script, &self.text).unwrap();
        let mut run = Command::new(env!("CARGO_BIN_EXE_btm-playtest"));
        run.arg("--headless").arg("--game").arg(&game).arg("--script").arg(&script).arg("--shots").arg(&shots);
        run.args(["--size", &format!("{}x{}", size.0, size.1)]);
        let done = run.args(["--tick-ms", "1", "--frames", &self.frame.to_string()]).output().unwrap();
        let text = String::from_utf8_lossy(&done.stdout).into_owned() + &String::from_utf8_lossy(&done.stderr);
        assert!(done.status.success(), "{text}");
        let matches = text.lines().filter_map(|l| l.strip_prefix("match: ")).map(str::to_string).collect();
        let ticks = text.lines().filter(|l| l.starts_with("shot of frame ")).map(|l| l.rsplit(' ').next().unwrap().parse().unwrap()).collect();
        let mut files: Vec<PathBuf> = std::fs::read_dir(&shots).unwrap().map(|f| f.unwrap().path()).collect();
        files.sort();
        Played { matches, ticks, sizes: files.iter().map(|f| png_size(f)).collect(), text }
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
