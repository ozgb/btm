//! The hooks `GameStart`, `PlayerDefeated` and `FeatureDestroyed` (`specs/hooks.md`, section 4.9) in matches of the game's own data.
//! The tests need `TA_DIR` and do nothing without it.
#![cfg(feature = "mods")]
mod common;
use common::*;
use engine_core::play::layout_gen as L;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const HEAD: &str = "game_type 2\ngame_seed 7\ncrt_seed 9\nstart_positions fixed\ndebug_keys 1\n";

struct Match {
    dir: PathBuf,
    game: String,
    set: Vec<String>,
}

impl Match {
    /// A folder of its own with a mod of one script that has a handler on each of `hooks`. None without the game's data.
    fn new(name: &str, script: &str, hooks: &[&str]) -> Option<Match> {
        let Some(game) = std::env::var("TA_DIR").ok().filter(|d| Path::new(d).is_dir()) else {
            eprintln!("TA_DIR names no game data: nothing is played");
            return None;
        };
        let dir = std::env::temp_dir().join(format!("btm-match-events-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = dir.join("store");
        let part = put(&store, script.as_bytes());
        let hooks: Vec<String> = hooks.iter().map(|h| format!(r#"{{"hook": "{h}", "part": "main.lua"}}"#)).collect();
        let manifest = format!(
            r#"{{"format": 1, "name": "Log", "version": "1", "requires": {{"hooks": 1, "lua": 1}}, "parts": [{{"kind": "lua", "digest": "{part}", "name": "main.lua"}}], "hooks": [{}]}}"#,
            hooks.join(", ")
        );
        let set = put(&store, manifest.as_bytes());
        let set = ["--mod-store", &store.display().to_string(), "--mod-set", &set].map(String::from).to_vec();
        Some(Match { dir, game, set })
    }

    fn play(&self, tag: &str, scenario: &str, lockstep: &str, args: &[String], dumps: &[u32]) -> Run {
        std::fs::write(self.dir.join("scenario.txt"), scenario).unwrap();
        let ticks: Vec<String> = dumps.iter().map(u32::to_string).collect();
        let env = [("CORE_STATEDUMP_DIR", self.dir.join("dumps").display().to_string()), ("CORE_STATEDUMP_TICKS", ticks.join(","))];
        play_env(Path::new(env!("CARGO_BIN_EXE_core")), &self.game, &self.dir, tag, lockstep, args, &env)
    }

    /// Plays `scenario` with the mod: what the script logged. The match must be the one the base set plays, and its record must replay.
    fn heard(&self, scenario: &str, dumps: &[u32]) -> Vec<String> {
        let base = self.play("base", scenario, "", &[], &[]);
        let heard = self.play("heard", scenario, "", &self.set, dumps);
        assert!(!base.trace.is_empty() && heard.trace == base.trace && heard.events == base.events, "listening changed the match: {}", heard.said);
        let replay = self.play("replay", scenario, &format!("replay:{}", self.dir.join("heard.btmrec").display()), &self.set[..2], &[]);
        assert!(replay.said.contains("sync hashes equal to the record's"), "{}", replay.said);
        assert!(!heard.said.contains("dropped") && heard.said.matches("mods: Log:").count() == heard.said.matches("log: ").count(), "{}", heard.said);
        let last = heard.said.lines().rfind(|l| l.contains("log: ")).unwrap_or_else(|| panic!("nothing is logged: {}", heard.said));
        last.split("log: ").nth(1).unwrap().split("; ").map(String::from).collect()
    }
}

impl Drop for Match {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A failed Event handler's error is shown and has no other effect, so a script tells of what it heard with one.
const LOG: &str = r#"
local log = {}
local function say(...)
  log[#log + 1] = table.concat({...}, " ")
  error("log: " .. table.concat(log, "; "), 0)
end
"#;

#[test]
fn a_mod_hears_the_start_and_each_defeat() {
    let script = LOG.to_string()
        + r#"
local created, last, framed = 0
Mod.on("UnitCreated", function() created = created + 1 end)
Mod.on("GameFrame", function() framed = true end)
Mod.on("GameStart", function(kind, more)
  assert(more == nil and not framed and created == #Unit.all())
  say("start", kind, Game.tick(), created)
end)
Mod.on("UnitDestroyed", function(u, ty, player, attacker, cause) last = {Game.tick(), player, cause} end)
Mod.on("PlayerDefeated", function(p, more)
  assert(more == nil and #Unit.all(p) == 0 and last[1] == Game.tick() and last[2] == p)
  say("defeat", p, last[3], Game.tick())
end, {subjects = {0, 2, 3}})
"#;
    let hooks = ["UnitCreated", "GameFrame", "GameStart", "UnitDestroyed", "PlayerDefeated"];
    let Some(m) = Match::new("defeat", &script, &hooks) else { return };
    // player 2 loses its commander, and then the only unit it is given to a capture; player 1 loses one unit of two, and then is
    // defeated unheard, since the handler's filter leaves it out; player 3 loses all of several at one tick
    let players: String = (0..4).map(|p| format!("player{p}.controller human\nplayer{p}.side {}\n", if p % 2 == 0 { "ARM" } else { "CORE" })).collect();
    let text = format!(
        "ticks 1200\nmap Painted Desert\n{HEAD}{players}spawn 5 1 CORSTORM 1500 1100\nspawn 5 3 CORSTORM 7000 1000\nspawn 5 3 CORSTORM 7100 1000\n\
         console 100 +kill 2\nspawn 200 2 ARMSOLAR 1700 1000\norder 210 0:ARMCOM:1 capture 2:ARMSOLAR:1\norder 300 1:CORSTORM:1 selfdestruct\n\
         console 1000 +kill 3\nconsole 1010 +kill 1\n"
    );
    let log = m.heard(&text, &[]);
    assert_eq!(log[0], "start 2 1 4");
    let defeats: Vec<Vec<u32>> = log[1..].iter().map(|l| l.split(' ').skip(1).map(|w| w.parse().unwrap()).collect()).collect();
    let [killed, captured, several] = &defeats[..] else { panic!("{log:?}") };
    assert!(killed[0] == 2 && (100..110).contains(&killed[2]), "{log:?}");
    assert!(captured[..2] == [2, 4] && (211..1000).contains(&captured[2]), "a captured unit dies with kill type 4: {log:?}");
    assert!(several[0] == 3 && (1000..1010).contains(&several[2]), "{log:?}");
}

/// The map's cells in a state dump.
struct Cells {
    b: Vec<u8>,
    game: usize,
    base: usize,
}

impl Cells {
    fn read(dir: &Path, tick: u32) -> Cells {
        let index = std::fs::read_to_string(dir.join(format!("dumps/state-{tick}.txt"))).unwrap();
        let at = |k: &str| index.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(' ')).unwrap().parse().unwrap();
        Cells { b: std::fs::read(dir.join(format!("dumps/state-{tick}.bin"))).unwrap(), game: at("game"), base: at("block_base") }
    }

    fn of_game(&self, field: u32) -> usize {
        word(&self.b, self.game + field as usize) as usize
    }

    fn half(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.b[at], self.b[at + 1]])
    }

    fn feature_type(&self, t: u16) -> usize {
        self.base + self.of_game(L::Game::features) + (L::Feature::SIZE * t as u32) as usize
    }

    /// Each feature: its origin's position and its type.
    fn features(&self) -> HashMap<(i32, i32), u16> {
        let (w, h, cells) = (self.of_game(L::Game::width), self.of_game(L::Game::height), self.base + self.of_game(L::Game::cells));
        let feature = |i: usize| self.half(cells + i * L::Cell::SIZE as usize + L::Cell::feature as usize);
        (0..w * h).filter(|i| feature(*i) < 0xfffb).map(|i| (((i % w) as i32, (i / w) as i32), feature(i))).collect()
    }
}

#[test]
fn a_mod_hears_each_feature_destroyed_once() {
    let script = LOG.to_string()
        + r#"
Mod.on("FeatureDestroyed", function(kind, x, z, cause, weapon, unit, more)
  assert(more == nil)
  say(kind, x, z, cause, weapon >= 0 and Weapon.name(weapon):gsub(" ", "_") or "-", unit >= 0 and Unit.typeName(Unit.type(unit)) or "-", Game.tick())
end)
"#;
    let Some(m) = Match::new("feature", &script, &["FeatureDestroyed"]) else { return };
    let at = |(x, z): (i32, i32)| (16 * x + 8, 16 * z + 8);
    // three trees with room around them, and the wreck of a solar collector that the console puts at the cell (40, 16)
    let (shot, burnt, taken, wreck) = ((47, 23), (43, 14), (12, 8), (40, 16));
    let mut text = format!(
        "ticks 1500\nmap The Pass\n{HEAD}player0.controller human\nplayer0.side ARM\nplayer1.controller human\nplayer1.side CORE\n\
         console 10 +feature CORSOLAR_DEAD\norder 60 0:ARMSTUMP:1 stop\norder 300 0:CORPYRO:1 stop\norder 300 0:ARMBULL:1 stop\n"
    );
    for (unit, order, cell) in [("ARMSTUMP", "attack", shot), ("CORPYRO", "attack", burnt), ("ARMCK", "reclaim", taken), ("ARMBULL", "attack", wreck)] {
        let (x, z) = at(cell);
        text += &format!("spawn 5 0 {unit} {} {}\norder 20 0:{unit}:1 {order} {x} {z}\n", x + 60, z + 60);
    }
    let log = m.heard(&text, &[15, 1500]);
    let (first, last) = (Cells::read(&m.dir, 15), Cells::read(&m.dir, 1500));
    // each call names the feature that stands there; what its type leaves behind then stands there, and nothing else changes
    let mut standing = first.features();
    let mut heard: HashMap<(i32, i32), Vec<(String, String)>> = HashMap::new();
    for l in &log {
        let w: Vec<&str> = l.split(' ').collect();
        let (kind, cell) = (w[0].parse().unwrap(), (w[1].parse().unwrap(), w[2].parse().unwrap()));
        assert_eq!(standing.remove(&cell), Some(kind), "{l}");
        let left = [L::Feature::dead, L::Feature::burnt, L::Feature::reclamate][w[3].parse::<usize>().unwrap()];
        let left = first.half(first.feature_type(kind) + left as usize);
        if left != 0xffff {
            standing.insert(cell, left);
        }
        heard.entry(cell).or_default().push((w[3].into(), w[4..6].join(" ")));
    }
    assert_eq!(standing, last.features(), "{log:?}");
    let begins = |cell, cause: &str, by: &str| assert_eq!(heard[&cell][0], (cause.to_string(), by.to_string()), "{log:?}");
    begins(shot, "0", "ARM_LIGHTCANNON -");
    begins(burnt, "1", "- -");
    begins(taken, "2", "- ARMCK");
    begins(wreck, "0", "ARM_BULL -");
}
