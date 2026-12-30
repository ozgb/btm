//! Matches on made game data (`made-data`), which need neither the game's own data nor the kit. They show that btm plays, not that it
//! plays as 3.1c does. Only with the compiled runtime: in a debug build the interpreter takes some native stack for every instruction.
#![cfg(feature = "jit")]
use std::path::{Path, PathBuf};
use std::process::Command;

struct Dir(PathBuf);

impl Dir {
    /// A folder of its own with the made game in `game`.
    fn new(name: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("btm-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        btm_made_data::write(&dir.join("game")).unwrap();
        Dir(dir)
    }

    /// Plays a match of the two sides on the made map: what the core says, and its output files by name. Every run's scenario has the
    /// same path, which the trace names.
    fn play(&self, run: &str, scenario: &str, env: &[(&str, &str)]) -> (String, Vec<(String, Vec<u8>)>) {
        let [(red, _), (blue, _)] = btm_made_data::SIDES;
        let head = format!("game_type 2\nmap {}\ngame_seed 7\ncrt_seed 9\nstart_positions fixed\nplayer0.side {red}\nplayer1.side {blue}\n", btm_made_data::MAP);
        let (file, out) = (self.0.join("scenario.txt"), self.0.join(run));
        std::fs::write(&file, head + scenario).unwrap();
        let core = Path::new(env!("CARGO_BIN_EXE_core"));
        let done = Command::new(core).args(["play", "--game"]).arg(self.0.join("game")).arg(&file).arg("--out").arg(&out).envs(env.iter().copied()).output().unwrap();
        let mut files: Vec<(String, Vec<u8>)> = std::fs::read_dir(&out)
            .unwrap_or_else(|e| panic!("no output: {e}: {}", String::from_utf8_lossy(&done.stderr)))
            .map(|f| f.unwrap().path())
            .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read(&p).unwrap()))
            .collect();
        files.sort();
        (String::from_utf8_lossy(&done.stderr).into_owned(), files)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_match_is_decided_and_plays_the_same_again() {
    let dir = Dir::new("made-duel");
    // six of RED's tanks beside BLUE's commander, whose loss ends the match
    let mut duel = String::from("ticks 3000\ncommander_death 1\nplayer0.controller human\nplayer1.controller human\n");
    for i in 0..6 {
        duel += &format!("spawn 5 0 REDCART {} {}\n", 1360 + 40 * (i % 2), 960 + 40 * (i / 2));
        duel += &format!("order 30 0:REDCART:{} attack 1:BLUBOSS:1\n", i + 1);
    }
    let (said, files) = dir.play("first", &duel, &[]);
    assert!(said.contains("testmode: game over at tick"), "{said}");
    assert!(files.iter().any(|(name, bytes)| name == "trace.txt" && !bytes.is_empty()));
    let again = dir.play("again", &duel, &[]);
    assert!(again == (said, files), "the same match played differently");
}

#[test]
fn computer_players_build_a_factory_and_units() {
    let dir = Dir::new("made-ai");
    let scenario = "ticks 9000\nplayer0.controller ai\nplayer1.controller ai\n";
    let (said, _) = dir.play("ai", scenario, &[("CORE_DUMP", "9000"), ("CORE_NOPRES", "1")]);
    assert!(said.contains("testmode: reached tick 9000"), "{said}");
    let units = said.lines().find(|l| l.starts_with("DUMP tick 9000:")).expect("the units");
    for (_, prefix) in btm_made_data::SIDES {
        for unit in ["PIT", "SHOP", "HAND", "CART"] {
            assert!(units.contains(&format!("{prefix}{unit}\"")), "no {prefix}{unit}: {units}");
        }
    }
}

/// The state of a match, saved after a tick and restored in another process, gives the hashes of every later tick that the match itself
/// gave (specs/saved-games.md, section 2).
#[test]
fn a_saved_match_goes_on_as_it_would_have() {
    let dir = Dir::new("made-save");
    let scenario = "ticks 4000\nplayer0.controller ai\nplayer1.controller ai\n";
    let file = dir.0.join("state");
    let hashes = |files: &[(String, Vec<u8>)]| -> Vec<String> {
        let trace = &files.iter().find(|(name, _)| name == "trace.txt").expect("a trace").1;
        String::from_utf8_lossy(trace).lines().filter(|l| l.contains(" tick ")).map(str::to_string).collect()
    };
    for at in [1, 2500] {
        let (said, whole) = dir.play("whole", scenario, &[("CORE_NOPRES", "1"), ("CORE_SAVE", &format!("{at}:{}", file.display()))]);
        assert!(said.contains(&format!("saved tick {at}:")), "{said}");
        let (said, rest) = dir.play("rest", scenario, &[("CORE_NOPRES", "1"), ("CORE_LOAD", file.to_str().unwrap())]);
        assert!(said.contains("testmode: reached tick 4000"), "{said}");
        let (whole, rest) = (hashes(&whole), hashes(&rest));
        assert_eq!((whole.len(), rest.len()), (4000, 4000 - at));
        assert!(whole[at..] == rest, "the match went on another way after tick {at}");
    }
    // a file that is cut short is refused
    let bytes = std::fs::read(&file).unwrap();
    std::fs::write(&file, &bytes[..bytes.len() / 2]).unwrap();
    let core = Command::new(env!("CARGO_BIN_EXE_core")).args(["play", "--game"]).arg(dir.0.join("game")).arg(dir.0.join("scenario.txt")).arg("--out").arg(dir.0.join("cut")).env("CORE_NOPRES", "1").env("CORE_LOAD", &file).output().unwrap();
    assert!(String::from_utf8_lossy(&core.stderr).contains("the state is damaged"), "{core:?}");
}

/// The gate's host logs a leave and does not act on it, and its answer about the graphics opens the main menu's warning.
#[test]
fn a_leave_under_the_gate_is_logged() {
    let dir = Dir::new("made-leave");
    // F2 stops the ticks, so the frames after tick 11 take the rest: the clicks are on the options menu's Exit, Exit to Menu, the
    // question's Yes and the main menu's Exit, where `made-data/src/screens.rs` places them, and Enter closes the warning before the last
    let mut leave = String::from("ticks 80\nplayer0.controller human\nplayer1.controller human\ninput 10 key down f2\ninput 11 key up f2\ninput 11.45 char 13\n");
    for (frame, (x, y)) in [(10, (64, 258)), (20, (384, 192)), (30, (292, 260)), (50, (308, 300))] {
        for (i, what) in ["move", "left down", "left up"].iter().enumerate() {
            leave += &format!("input 11.{} mouse {what} {x} {y}\n", frame + i);
        }
    }
    let list = dir.0.join("list.txt");
    let (said, _) = dir.play("leave", &leave, &[("CORE_DISPLAYLIST", list.to_str().unwrap())]);
    assert_eq!(said.lines().filter(|l| *l == "testpresent: LeaveMatch").count(), 1, "{said}");
    let list = std::fs::read_to_string(list).unwrap();
    let menu = list.find("MAINMENU.GUI").expect("the main menu");
    assert!(list[menu..].contains("MSGBOX.GUI"), "no warning");
}
