//! The file of a saved game and what is refused (specs/saved-games.md, section 4). That a match goes on as it would have is
//! `tests/made_data.rs`.
use super::present::{MatchPlayer, MatchRecord};
use super::savegame::*;
use serde_json::{json, Value};
use std::path::PathBuf;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let f = std::env::temp_dir().join(format!("btm-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&f);
        std::fs::create_dir_all(&f).unwrap();
        Folder(f)
    }

    fn path(&self) -> &str {
        self.0.to_str().unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn record() -> MatchRecord {
    let mut players = vec![MatchPlayer::default(); 10];
    players[0] = MatchPlayer { controller: 2, side: Some("ARM".into()), team: 5, color: 3, metal: 1000, energy: 2000 };
    players[2] = MatchPlayer { controller: 1, side: None, team: 5, color: 1, metal: 3000, energy: 4000 };
    MatchRecord { game_type: 2, map: Some("Two \u{e9}les".into()), difficulty: 1, line_of_sight: 1, player_slots: 4, players, ..Default::default() }
}

/// A saved game with a state of one run at `at`.
fn saved_at(at: u32) -> Saved {
    let mut run = [at.to_le_bytes(), 8u32.to_le_bytes()].concat();
    run.extend([1, 2, 3, 4, 5, 6, 7, 8]);
    let head = json!({ "tick": 5400, "load": "00000000000000ff", "hash": "fedcba9876543210", "regions": [64, 128], "left": 4 }).to_string();
    let state = [&(head.len() as u32).to_le_bytes()[..], head.as_bytes(), &miniz_oxide::deflate::compress_to_vec_zlib(&run, 3)].concat();
    let start = Start { text: "ticks 9\n".into(), game_seed: 7, streams: (8, 9), words: [10, 11, 12] };
    let summary = Summary { side: "ARM".into(), mission: "Two \u{e9}les".into(), map: "Two \u{e9}les".into() };
    Saved { rec: record(), summary, game: State::of_bytes(&state).map(|s| (start, s)), camera: (-5, 900), kept: vec![0, 255, 16] }
}

/// The file with its header changed.
fn with_header(file: &[u8], change: impl Fn(&mut Value)) -> Vec<u8> {
    let (mut v, body) = Saved::header(file).unwrap();
    change(&mut v);
    let head = v.to_string().into_bytes();
    [b"btmsave1", &(head.len() as u32).to_le_bytes()[..], &head, body].concat()
}

fn code(r: Result<Saved, Refusal>) -> i32 {
    r.err().map_or(0, |e| e.0)
}

const BLOCK: u32 = 1 << 20;

#[test]
fn a_saved_game_comes_back_from_its_file() {
    let game = Folder::new("save-file");
    let file = saved_at(BLOCK).to_file(game.path(), &Set::default());
    let Ok(back) = Saved::of_file(&file, game.path(), &Set::default()) else { panic!("a saved game") };
    assert_eq!((back.rec, back.summary, back.camera, back.kept), (record(), saved_at(BLOCK).summary, (-5, 900), vec![0, 255, 16]));
    let (start, state) = back.game.expect("a state");
    let (was, state_was) = saved_at(BLOCK).game.unwrap();
    assert_eq!((start, state.tick), (was, 5400));
    assert_eq!(state.to_bytes(), state_was.to_bytes());

    // a mission still to start has no state, and no other build or change of the game's files keeps it from starting
    let mission = Saved { game: None, ..saved_at(BLOCK) }.to_file(game.path(), &Set::default());
    let other = with_header(&mission, |v| (v["build"], v["data"], v["mods"]) = (json!("0"), json!("0"), json!("00")));
    assert!(Saved::of_file(&other, game.path(), &Set::default()).is_ok_and(|s| s.game.is_none()));
}

#[test]
fn a_file_that_is_no_saved_game_is_refused() {
    let game = Folder::new("save-refused");
    let file = saved_at(BLOCK).to_file(game.path(), &Set::default());
    let load = |f: &[u8]| code(Saved::of_file(f, game.path(), &Set::default()));
    assert_eq!(load(&file), 0);
    // cut short anywhere, or changed in its state
    for n in (0..file.len()).step_by(7).chain([file.len() - 1]) {
        assert_eq!(load(&file[..n]), NOT_A_SAVE, "cut at {n} of {}", file.len());
    }
    let mut changed = file.clone();
    *changed.last_mut().unwrap() ^= 1;
    assert_eq!(load(&changed), NOT_A_SAVE);
    let long = [b"btmsave1", &u32::MAX.to_le_bytes()[..], &file[12..]].concat();
    assert_eq!(load(&long), NOT_A_SAVE);
    // values no match has
    let bad: [fn(&mut Value); 8] = [
        |v| v["match"]["values"][0] = json!(3),
        |v| v["match"]["values"][7] = json!(11),
        |v| v["match"]["values"][8] = json!(-1),
        |v| v["match"]["values"][1] = json!(1i64 << 40),
        |v| _ = v["match"]["players"].as_array_mut().unwrap().pop(),
        |v| v["kept"] = json!("0"),
        |v| v["kept"] = json!("00".repeat(1025)),
        |v| v["start"]["words"] = json!([1, 2]),
    ];
    for (i, change) in bad.into_iter().enumerate() {
        assert_eq!(load(&with_header(&file, change)), NOT_A_SAVE, "case {i}");
    }
    // a state may not write the presentation's memory, the host's scratch area or the load region
    for at in [688_128, 688_124, 720_896, BLOCK - 8, 269_484_032, u32::MAX - 4] {
        assert!(saved_at(at).game.is_none(), "{at}");
    }
}

#[test]
fn a_state_of_another_build_other_mods_or_other_game_files_is_refused() {
    let game = Folder::new("save-other");
    std::fs::write(game.0.join("TOTALA1.HPI"), [0; 10]).unwrap();
    std::fs::write(game.0.join("notes.txt"), [0; 10]).unwrap();
    let file = saved_at(BLOCK).to_file(game.path(), &Set::default());
    let load = |f: &[u8]| code(Saved::of_file(f, game.path(), &Set::default()));
    std::fs::write(game.0.join("notes.txt"), [0; 11]).unwrap();
    assert_eq!(load(&file), 0, "only the archives count");
    assert_eq!(load(&with_header(&file, |v| v["build"] = json!("0000000000000000"))), OTHER_VERSION);
    assert_eq!(load(&with_header(&file, |v| v["mods"] = json!("0102"))), OTHER_MODS);
    std::fs::write(game.0.join("TOTALA1.HPI"), [0; 11]).unwrap();
    assert_eq!(load(&file), OTHER_VERSION);
}

#[test]
fn a_row_of_the_list_says_what_was_saved() {
    let row = saved_at(BLOCK).row("My game", 5400);
    let int = |at: usize| i32::from_le_bytes(row[at..at + 4].try_into().unwrap());
    assert_eq!((&row[..8], int(32), int(36), int(40), int(44)), (&b"My game\0"[..], 2, 2, 1, 5400));
    let campaign = Saved { rec: MatchRecord { game_type: 1, players: vec![MatchPlayer::default(); 10], ..record() }, ..saved_at(BLOCK) }.row("x", 0);
    assert_eq!(campaign[36], 1, "a campaign's record names no player");
    assert_eq!((&row[48..52], &row[80..89], &row[144..153]), (&b"ARM\0"[..], &b"Two \xe9les\0"[..9], &b"Two \xe9les\0"[..9]));
}

#[test]
fn a_name_stays_in_the_folder() {
    // the folder is the process's: no other test sets it
    let named = |n: &str| file(n.as_bytes()).map_err(|e| e.0);
    assert_eq!(named("My game"), Err(NOT_HERE), "no folder, no saved games");
    let saves = Folder::new("save-names");
    use_folder(Some(saves.0.clone()));
    assert_eq!(named(" It's game_2 "), Ok(saves.0.join("It's game_2.btmsave")));
    assert_eq!(named("commander"), Ok(saves.0.join("commander.btmsave")));
    for bad in ["", "   ", "../up", "a/b", "a\\b", "C:x", "a.b", "nul", "Com1", "LPT9", "caf\u{e9}", "123456789012345678901"] {
        assert_eq!(named(bad), Err(BAD_NAME), "{bad:?}");
    }
    // the list reads each file's header and passes over what is no saved game
    let game = Folder::new("save-names-game");
    std::fs::write(saves.0.join("one.btmsave"), saved_at(BLOCK).to_file(game.path(), &Set::default())).unwrap();
    std::fs::write(saves.0.join("two.btmsave"), b"btmsave1").unwrap();
    std::fs::write(saves.0.join("three.btmsave"), [b"btmsave1", &u32::MAX.to_le_bytes()[..], &[b' '; 40]].concat()).unwrap();
    std::fs::write(saves.0.join("notes.txt"), b"btmsave1").unwrap();
    let rows = list();
    assert_eq!((rows.len(), &rows[..4]), (256, &b"one\0"[..]));
    use_folder(None);
}
