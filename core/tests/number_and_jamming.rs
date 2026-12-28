//! The options `unit_number_delay` (`specs/units.md`, "The unit number delay") and `no_allied_jamming` (`specs/los_radar.md`,
//! pass 3) in matches of the game's own data, each with the option and without. The tests need `TA_DIR` and do nothing without it.
#![cfg(feature = "mods")]
mod common;
use common::*;
use engine_core::play::layout_gen as L;
use std::path::{Path, PathBuf};

const HEAD: &str = "map Painted Desert\ngame_type 2\ngame_seed 7\ncrt_seed 9\nstart_positions fixed\n";

struct Match {
    dir: PathBuf,
    game: String,
}

impl Match {
    fn new(name: &str) -> Option<Match> {
        let Some(game) = std::env::var("TA_DIR").ok().filter(|d| Path::new(d).is_dir()) else {
            eprintln!("TA_DIR names no game data: nothing is played");
            return None;
        };
        let dir = std::env::temp_dir().join(format!("btm-number-jam-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Some(Match { dir, game })
    }

    /// Plays `scenario` with a mod of the manifest's `options` and, unless empty, a script with handlers on `hooks`, and checks
    /// that its record replays with equal sync hashes.
    fn play(&self, tag: &str, scenario: &str, options: &str, script: &str, hooks: &[&str], dumps: &str) -> Run {
        let store = self.dir.join("store");
        let lua = if script.is_empty() {
            r#""parts": []"#.to_string()
        } else {
            let part = put(&store, script.as_bytes());
            let hooks: Vec<String> = hooks.iter().map(|h| format!(r#"{{"hook": "{h}", "part": "main.lua"}}"#)).collect();
            format!(r#""parts": [{{"kind": "lua", "digest": "{part}", "name": "main.lua"}}], "hooks": [{}]"#, hooks.join(", "))
        };
        let manifest = format!(r#"{{"format": 1, "name": "Rules", "version": "1", "requires": {{"hooks": 1, "lua": 1, "options": 1}}, {lua}, "options": {{{options}}}}}"#);
        let set = put(&store, manifest.as_bytes());
        let args = ["--mod-store", &store.display().to_string(), "--mod-set", &set].map(String::from).to_vec();
        std::fs::write(self.dir.join("scenario.txt"), scenario).unwrap();
        let core = Path::new(env!("CARGO_BIN_EXE_core"));
        let env = [("CORE_STATEDUMP_DIR", self.dir.join(format!("{tag}-dumps")).display().to_string()), ("CORE_STATEDUMP_TICKS", dumps.to_string())];
        let run = play_env(core, &self.game, &self.dir, tag, "", &args, &env);
        assert!(run.said.contains("reached tick") && !run.said.contains("dropped"), "{}", run.said);
        let replay = play(core, &self.game, &self.dir, &format!("{tag}-replay"), &format!("replay:{}", self.dir.join(format!("{tag}.btmrec")).display()), &args[..2]);
        assert!(replay.said.contains("sync hashes equal to the record's"), "{}", replay.said);
        run
    }
}

impl Drop for Match {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn last_log(run: &Run) -> Vec<String> {
    let last = run.said.lines().rfind(|l| l.contains("log: ")).unwrap_or_else(|| panic!("nothing is logged: {}", run.said));
    last.split("log: ").nth(1).unwrap().split("; ").map(String::from).collect()
}

/// Tells of each unit made or destroyed after the scenario's first spawns: what, its number, the tick. A failed Event
/// handler's error is shown and has no other effect, so a script tells of what it heard with one.
const NUMBERS: &str = r#"
local log = {}
local function say(what, u)
  if Game.tick() <= 5 then return end
  log[#log + 1] = what .. " " .. u .. " " .. Game.tick()
  error("log: " .. table.concat(log, "; "), 0)
end
Mod.on("UnitCreated", function(u) say("made", u) end)
Mod.on("UnitDestroyed", function(u) say("died", u) end)
"#;

/// The numbers and ticks of the `what` lines.
fn lines(log: &[String], what: &str) -> Vec<(u32, u32)> {
    log.iter().filter_map(|l| l.strip_prefix(what)).map(|l| l.trim().split_once(' ').map(|(u, t)| (u.parse().unwrap(), t.parse().unwrap())).unwrap()).collect()
}

const PEOPLE: &str = "player0.controller human\nplayer0.side ARM\nplayer1.controller human\nplayer1.side CORE\n";

#[test]
fn a_dead_units_number_waits_for_the_delay() {
    let Some(m) = Match::new("reuse") else { return };
    let text = format!(
        "ticks 800\n{HEAD}{PEOPLE}spawn 5 0 ARMSOLAR 1500 1100\nspawn 5 0 ARMSOLAR 1800 1100\nspawn 5 0 ARMSOLAR 2100 1100\n\
         order 10 0:ARMSOLAR:2 selfdestruct\nspawn 260 0 ARMSOLAR 2400 1100\nspawn 600 0 ARMSOLAR 2700 1100\n"
    );
    let play = |tag: &str, delay: u32| {
        let log = last_log(&m.play(tag, &text, &format!(r#""unit_number_delay": {delay}"#), NUMBERS, &["UnitCreated", "UnitDestroyed"], ""));
        let (died, made) = (lines(&log, "died"), lines(&log, "made"));
        assert_eq!((died.len(), made.len()), (1, 2), "{log:?}");
        eprintln!("delay {delay}: died {died:?}, made {made:?}");
        assert!(died[0].1 < 260 && 260 < died[0].1 + 200 && 600 >= died[0].1 + 200, "{log:?}");
        (died[0].0, made[0].0, made[1].0)
    };
    let (dead, soon, later) = play("plain", 0);
    assert!(soon == dead && later != dead, "without the rule the number is taken at once: {dead} {soon} {later}");
    let (dead, soon, later) = play("held", 200);
    assert!(soon != dead && later == dead, "with it, only after the delay: {dead} {soon} {later}");
}

#[test]
fn a_full_slice_takes_the_number_that_has_been_free_longest() {
    let Some(m) = Match::new("full") else { return };
    // the commander and 249 units are the 250 of player 0's slice; the higher number dies first
    let army: String = (0..249).map(|i| format!("spawn 5 0 ARMPW {} {}\n", 1000 + 90 * (i % 16), 1000 + 90 * (i / 16))).collect();
    let text = format!("ticks 600\n{HEAD}{PEOPLE}{army}order 10 0:ARMPW:200 selfdestruct\norder 100 0:ARMPW:60 selfdestruct\nspawn 450 0 ARMPW 3000 1000\nspawn 460 0 ARMPW 3100 1000\n");
    let play = |tag: &str, delay: u32| {
        let log = last_log(&m.play(tag, &text, &format!(r#""unit_number_delay": {delay}"#), NUMBERS, &["UnitCreated", "UnitDestroyed"], ""));
        let (died, made) = (lines(&log, "died"), lines(&log, "made"));
        eprintln!("delay {delay}: died {died:?}, made {made:?}");
        assert!(died.len() == 2 && made.len() == 2 && died[0].1 < died[1].1 && died[1].1 < 450 && died[0].0 > died[1].0, "{log:?}");
        ([died[0].0, died[1].0], [made[0].0, made[1].0])
    };
    let (dead, made) = play("plain", 0);
    assert_eq!(made, [dead[1], dead[0]], "without the rule, the first free number");
    let (dead, made) = play("held", 18000);
    assert_eq!(made, dead, "with every free number held, the longest free");
}

/// Computer players fight and build for some thousands of ticks. The script counts the numbers taken again and those taken
/// before the delay was over.
#[test]
fn computer_players_play_on_with_the_delay_and_their_record_replays() {
    let Some(m) = Match::new("ai") else { return };
    let army: String = (0..40)
        .map(|i| {
            let (x, z) = (2000 + 60 * (i % 8), 2000 + 60 * (i / 8));
            format!("spawn 5 0 ARMHAM {x} {z}\nspawn 5 1 CORTHUD {} {z}\n", x + 900)
        })
        .collect();
    let text = format!("ticks 6030\n{HEAD}player0.controller ai\nplayer0.side ARM\nplayer1.controller ai\nplayer1.side CORE\ndifficulty 2\n{army}");
    let script = r#"
local dead, again, early, deaths = {}, 0, 0, 0
Mod.on("UnitDestroyed", function(u) dead[u] = Game.tick() deaths = deaths + 1 end)
Mod.on("UnitCreated", function(u)
  if dead[u] then
    again = again + 1
    if Game.tick() - dead[u] < 900 then early = early + 1 end
    dead[u] = nil
  end
end)
Mod.on("GameFrame", function()
  if Game.tick() == 6000 then error("log: " .. deaths .. "; " .. again .. "; " .. early, 0) end
end, {subjects = {0}})
"#;
    let play = |tag: &str, delay: u32| {
        let run = m.play(tag, &text, &format!(r#""unit_number_delay": {delay}"#), script, &["UnitCreated", "UnitDestroyed", "GameFrame"], "");
        let n: Vec<u32> = last_log(&run).iter().map(|s| s.parse().unwrap()).collect();
        eprintln!("delay {delay}: {} deaths, {} numbers taken again, {} within 900 ticks; {} sync hashes", n[0], n[1], n[2], hashes(&run.record).len());
        (n[0], n[1], n[2])
    };
    let (_, _, early) = play("plain", 0);
    assert!(early > 0, "without the rule some numbers are taken at once");
    let (deaths, again, early) = play("held", 900);
    assert!(deaths > 20 && again > 0 && early == 0, "{deaths} deaths, {again} again, {early} early");
}

#[test]
fn an_allys_jammer_hides_nothing_with_the_option() {
    let Some(m) = Match::new("jam") else { return };
    // Player 0 views. Player 1 is its ally, player 2 the enemy. Four enemy solar collectors in player 0's radar and out of
    // its sight: one beside the ally's jammer, one beside player 0's own, one beside an enemy jammer and one beside none.
    let people = "player0.controller human\nplayer0.side ARM\nplayer0.team 1\nplayer1.controller human\nplayer1.side ARM\nplayer1.team 1\n\
                  player2.controller human\nplayer2.side CORE\nplayer2.team 2\n";
    const AT: [(&str, i32, i32); 4] = [("ally", 3900, 2400), ("own", 3900, 3600), ("enemy", 2600, 3900), ("none", 2000, 2400)];
    let mut units = "spawn 5 0 ARMRAD 3000 3000\n".to_string();
    for (name, x, z) in AT {
        units += &format!("spawn 5 2 CORSOLAR {x} {z}\n");
        if let Some((player, jammer)) = [("ally", (1, "ARMJAM")), ("own", (0, "ARMJAM")), ("enemy", (2, "CORETER"))].iter().find(|(n, _)| *n == name).map(|(_, j)| *j) {
            units += &format!("spawn 5 {player} {jammer} {} {z}\n", x + 80);
        }
    }
    let text = format!("ticks 200\n{HEAD}{people}{units}");
    let seen = |tag: &str, options: &str| -> Vec<bool> {
        m.play(tag, &text, options, "", &[], "150");
        let dumps = m.dir.join(format!("{tag}-dumps"));
        let index = std::fs::read_to_string(dumps.join("state-150.txt")).unwrap();
        let at = |k: &str| index.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(' ')).unwrap().parse::<u32>().unwrap();
        let b = std::fs::read(dumps.join("state-150.bin")).unwrap();
        AT.iter()
            .map(|(name, x, z)| {
                let u = (0..at("pool"))
                    .map(|k| (at("units") + L::Unit::SIZE * k) as usize)
                    .find(|u| {
                        let r16 = |a: u32| i16::from_le_bytes([b[u + a as usize], b[u + a as usize + 1]]) as i32;
                        r16(L::Unit::unitDefIndex) != 0 && b[u + L::Unit::playerIndex as usize] == 2 && (r16(L::Unit::xWhole) - x).abs() < 40 && (r16(L::Unit::zWhole) - z).abs() < 40
                    })
                    .unwrap_or_else(|| panic!("no solar collector beside {name}"));
                word(&b, u + L::Unit::flags as usize) & 0x100 != 0
            })
            .collect()
    };
    let plain = seen("plain", "");
    let rule = seen("rule", r#""no_allied_jamming": 1"#);
    eprintln!("on radar, beside the jammer of ally, own, enemy, none: {plain:?} without the option, {rule:?} with it");
    assert_eq!(plain, [false, true, false, true]);
    assert_eq!(rule, [true, true, false, true]);
}
