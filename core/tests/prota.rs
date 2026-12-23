//! The ProTA rules mod of mods/prota (`specs/hooks.md`, `specs/lua.md`): it resolves as the repository has it, and each of its rules
//! changes a match of the game's own data. ProTA's data isn't in the repository, so nothing here plays it. The match tests need
//! `TA_DIR` and do nothing without it.
#![cfg(feature = "mods")]
mod common;
use common::*;
use engine_core::play::layout_gen as L;
use std::path::{Path, PathBuf};

fn game() -> Option<String> {
    let g = std::env::var("TA_DIR").ok().filter(|d| Path::new(d).is_dir());
    if g.is_none() {
        eprintln!("TA_DIR names no game data: nothing is played");
    }
    g
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("btm-prota-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn put_rules(store: &Path) -> String {
    files::vfs::import_folder(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../mods/prota"), store).unwrap()
}

/// Plays `scenario` with `set`, checks that its record replays with equal sync hashes, and gives the state dump after `tick` with its
/// index.
fn dump(dir: &Path, game: &str, scenario: &str, set: &[&String], tick: u32) -> (Vec<u8>, std::collections::HashMap<String, u32>) {
    let core = PathBuf::from(env!("CARGO_BIN_EXE_core"));
    std::fs::write(dir.join("scenario.txt"), scenario).unwrap();
    let list: Vec<&str> = set.iter().map(|s| s.as_str()).collect();
    let store = ["--mod-store".to_string(), dir.join("store").display().to_string()];
    let args = [store.as_slice(), &["--mod-set".to_string(), list.join(",")]].concat();
    let env = [("CORE_STATEDUMP_DIR", dir.join("dumps").display().to_string()), ("CORE_STATEDUMP_TICKS", tick.to_string())];
    let run = play_env(&core, game, dir, "run", "", &args, &env);
    assert!(run.said.contains("reached tick") && !run.said.contains("mods: "), "{}", run.said);
    let replay = play(&core, game, dir, "replay", &format!("replay:{}", dir.join("run.btmrec").display()), &store);
    assert!(replay.said.contains("sync hashes equal to the record's"), "{}", replay.said);
    let index = std::fs::read_to_string(dir.join(format!("dumps/state-{tick}.txt"))).unwrap();
    let index = index.lines().filter_map(|l| l.split_once(' ').map(|(k, v)| (k.to_string(), v.parse().unwrap_or(0)))).collect();
    (std::fs::read(dir.join(format!("dumps/state-{tick}.bin"))).unwrap(), index)
}

const HEAD: &str = "map Painted Desert\ngame_type 2\ngame_seed 7\ncrt_seed 9\nstart_positions fixed\nplayer0.controller human\nplayer0.side ARM\nplayer1.side CORE\n";

#[test]
fn the_rules_mod_resolves() {
    use engine_core::mods::*;
    let dir = scratch("resolve");
    let m = put_rules(&dir);
    let set = resolve::resolve(&[input::Entry { digest: unhex32(&m).unwrap(), settings: Vec::new() }], &store::Store::at(&dir), &resolve::build_base(), None).unwrap();
    assert_eq!(set.mods[0].manifest.name, "ProTA rules");
    assert_eq!(set.handlers.len(), 2, "one handler for each rule");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The shots of a commander that builds a lab beside an enemy it can shoot.
#[test]
fn a_unit_fires_while_it_builds() {
    let Some(game) = game() else { return };
    let text = format!("ticks 900\n{HEAD}player1.controller human\nspawn 5 0 ARMCOM 3000 3000\nspawn 5 1 CORLLT 3000 3120\norder 40 0:ARMCOM:2 build ARMLAB 3000 2900\n");
    let count = r#"
local shots = 0
Mod.on("WeaponFired", function(unit)
  if Unit.typeName(Unit.type(unit)) == "ARMCOM" then shots = shots + 1 end
  Store.write(0, string.pack("<i4", shots))
end)
"#;
    let run = |rules: bool| {
        let dir = scratch(if rules { "rules" } else { "plain" });
        let store = dir.join("store");
        let script = put(&store, count.as_bytes());
        let probe = put(
            &store,
            format!(r#"{{"format": 1, "name": "Probe", "version": "1", "requires": {{"hooks": 1, "lua": 1}}, "parts": [{{"kind": "lua", "digest": "{script}", "name": "shots.lua"}}], "hooks": [{{"hook": "WeaponFired", "part": "shots.lua"}}], "store": 4, "lua_memory": 1048576}}"#).as_bytes(),
        );
        let mod_ = put_rules(&store);
        let set = if rules { vec![&mod_, &probe] } else { vec![&probe] };
        let (b, at) = dump(&dir, &game, &text, &set, 300);
        let labs = (0..at["pool"])
            .map(|k| (at["units"] + L::Unit::SIZE * k) as usize)
            .filter(|u| {
                let r16 = |a: u32| i16::from_le_bytes([b[u + a as usize], b[u + a as usize + 1]]) as i32;
                r16(L::Unit::unitDefIndex) != 0 && (r16(L::Unit::xWhole) - 3000).abs() < 40 && (r16(L::Unit::zWhole) - 2900).abs() < 40 && f32::from_bits(word(&b, u + L::Unit::buildLeft as usize)) > 0.0
            })
            .count();
        assert_eq!(labs, 1, "the lab is still being built");
        let region = std::fs::read(dir.join("dumps/region-300.bin")).unwrap();
        use engine_core::mods::*;
        let entries: Vec<input::Entry> = set.iter().map(|d| input::Entry { digest: unhex32(d).unwrap(), settings: Vec::new() }).collect();
        let r = resolve::resolve(&entries, &store::Store::at(&store), &resolve::build_base(), None).unwrap();
        let shots = word(&region, region::Region::new(&r, 689569792, 32768, 560).unwrap().layout.mods[set.len() - 1].store as usize);
        let _ = std::fs::remove_dir_all(&dir);
        shots
    };
    let (plain, rules) = (run(false), run(true));
    eprintln!("shots by tick 300: {rules}, {plain} without the rule");
    assert!(rules > plain + 3, "{rules} shots, {plain} without the rule");
}

#[test]
fn a_computer_players_income_follows_the_settings() {
    let Some(game) = game() else { return };
    let income = |difficulty: u32, rules: bool| {
        let dir = scratch(&format!("income-{difficulty}-{rules}"));
        let store = dir.join("store");
        let none = put(&store, br#"{"format": 1, "name": "None", "version": "1", "parts": []}"#);
        let mod_ = put_rules(&store);
        let text = format!("ticks 100\n{HEAD}player1.controller ai\ndifficulty {difficulty}\n");
        let (b, at) = dump(&dir, &game, &text, &[if rules { &mod_ } else { &none }], 95);
        let _ = std::fs::remove_dir_all(&dir);
        [0, 1].map(|p| f32::from_bits(word(&b, (at["game"] + L::Game::players + L::Player::SIZE * p + L::Player::energyIncome) as usize)))
    };
    let [human, full] = income(2, false);
    assert!(human > 0.0 && full > 0.0);
    for (difficulty, plain, rate) in [(0, 0.5, 0.5), (1, 0.7, 1.0), (2, 1.0, 4.0)] {
        let near = |a: f32, b: f32| (a - b).abs() < 0.01 * b;
        let (without, with) = (income(difficulty, false), income(difficulty, true));
        eprintln!("difficulty {difficulty}: {without:?} {with:?}");
        assert!(near(without[1], full * plain) && near(with[1], full * rate), "difficulty {difficulty}: {without:?} {with:?}");
        assert!(near(without[0], human) && near(with[0], human), "a person's income stays");
    }
}
