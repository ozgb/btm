//! `share_sight` (`specs/engine-play.md`, 4.2, item 5; `specs/los_radar.md`, "Shared sight") in matches of the made game data.
#![cfg(all(feature = "mods", feature = "jit"))]
mod common;
use common::*;
use engine_core::play::layout_gen as L;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Dir {
    /// The made game with a third start position, and with radar on RED's post.
    fn new(name: &str) -> Dir {
        let dir = Dir(std::env::temp_dir().join(format!("btm-{name}-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&dir.0);
        let mut files = btm_made_data::files();
        let mut put = |path: &str, after: &str, text: &str| {
            let f = files.iter_mut().find(|(p, _)| p.eq_ignore_ascii_case(path)).unwrap_or_else(|| panic!("no {path}"));
            let old = String::from_utf8(f.1.clone()).unwrap();
            let at = old.find(after).unwrap_or_else(|| panic!("no {after}: {old}")) + after.len();
            f.1 = format!("{}{text}{}", &old[..at], &old[at..]).into_bytes();
        };
        put(&format!("maps/{}.ota", btm_made_data::MAP), "XPos=1648;", "ZPos=1024;}\n[special2]\n{specialwhat=StartPos3;XPos=1024;");
        put("units/REDPOST.fbi", "SightDistance=350;", "RadarDistance=600;");
        btm_made_data::write_files(&dir.0.join("game"), &files).unwrap();
        dir
    }

    /// Plays the scenario with `keys` added: the state after each of `ticks`, and the sync hash of every tick.
    fn play(&self, tag: &str, keys: &str, ticks: &[u32]) -> (Vec<State>, String) {
        let (file, out) = (self.0.join(format!("{tag}.txt")), self.0.join(tag));
        std::fs::write(&file, format!("{SCENARIO}{keys}")).unwrap();
        let sync = self.0.join(format!("{tag}.sync"));
        let done = Command::new(env!("CARGO_BIN_EXE_core"))
            .args(["play", "--game"])
            .arg(self.0.join("game"))
            .arg(&file)
            .arg("--out")
            .arg(&out)
            .env("CORE_NOPRES", "1")
            .env("CORE_VIEWER", "follow")
            .env("CORE_SYNC", &sync)
            .env("CORE_STATEDUMP_DIR", &out)
            .env("CORE_STATEDUMP_TICKS", ticks.iter().map(u32::to_string).collect::<Vec<_>>().join(","))
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&done.stderr);
        assert!(said.contains("reached tick") && !said.contains("dropped"), "{said}");
        (ticks.iter().map(|t| State::read(&out, *t)).collect(), std::fs::read_to_string(sync).unwrap())
    }
}

/// Players 0 and 1 are a team against player 2. Beside player 1, and far from player 0, are three of player 2's generators: one in
/// sight of player 1's commander, one that only the radar of player 1's post reaches, and one out of the reach of both.
const SCENARIO: &str = "ticks 400\ngame_type 2\nmap Made Field\ngame_seed 7\ncrt_seed 9\nstart_positions fixed\n\
player0.controller human\nplayer0.side RED\nplayer0.team 1\nplayer1.controller human\nplayer1.side RED\nplayer1.team 1\n\
player2.controller human\nplayer2.side BLUE\nplayer2.team 2\n\
spawn 5 1 REDPOST 1700 1700\nspawn 5 1 REDCART 1800 700\nspawn 5 1 REDCART 1800 500\n\
spawn 5 2 BLUGEN 1648 1424\nspawn 5 2 BLUGEN 1200 1750\nspawn 5 2 BLUGEN 400 1800\n\
order 60 1:REDCART:1 move 1300 700\norder 100 1:REDCART:2 selfdestruct\n";
const GENERATORS: [(i32, i32); 3] = [(1648, 1424), (1200, 1750), (400, 1800)];

struct State {
    bytes: Vec<u8>,
    index: String,
}

impl State {
    fn read(dir: &Path, tick: u32) -> State {
        State { bytes: std::fs::read(dir.join(format!("state-{tick}.bin"))).unwrap(), index: std::fs::read_to_string(dir.join(format!("state-{tick}.txt"))).unwrap() }
    }

    fn at(&self, key: &str) -> usize {
        self.index.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(' ')).unwrap().parse().unwrap()
    }

    fn word(&self, at: usize) -> usize {
        word(&self.bytes, at) as usize
    }

    /// How many sights of the player's explored map cover each cell.
    fn sights(&self, player: usize) -> &[u8] {
        let p = self.at("players") + L::Player::SIZE as usize * player;
        let at = self.at("block_base") + self.word(p + L::Player::explored as usize);
        &self.bytes[at..at + self.word(p + L::Player::exploredSize as usize)]
    }

    /// The players who have ever seen each cell, as bits.
    fn seen(&self) -> Vec<u16> {
        let at = self.at("block_base") + self.word(self.at("game") + L::Game::visibilityMask as usize);
        self.bytes[at..at + 2 * self.sights(0).len()].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect()
    }

    /// Whether each of the generators is on the local player's radar picture.
    fn on_radar(&self) -> [bool; 3] {
        GENERATORS.map(|(x, z)| {
            let half = |a: usize| i16::from_le_bytes([self.bytes[a], self.bytes[a + 1]]) as i32;
            let u = (1..self.at("pool"))
                .map(|k| self.at("units") + L::Unit::SIZE as usize * k)
                .find(|u| {
                    let near = |a: u32, v: i32| (half(u + a as usize) - v).abs() < 40;
                    half(u + L::Unit::unitDefIndex as usize) != 0 && self.bytes[u + L::Unit::playerIndex as usize] == 2 && near(L::Unit::xWhole, x) && near(L::Unit::zWhole, z)
                })
                .unwrap_or_else(|| panic!("no generator at {x} {z}"));
            self.word(u + L::Unit::flags as usize) & 0x100 != 0
        })
    }
}

const TICKS: [u32; 6] = [50, 90, 130, 200, 300, 390];

#[test]
fn a_team_sees_what_each_of_its_players_sees() {
    let dir = Dir::new("shared-sight");
    // the true and the circular line of sight
    for los in [1, 0] {
        let (apart, _) = dir.play("apart", &format!("los_type {los}\nlocal_player 0\n"), &TICKS);
        assert_eq!(apart[0].on_radar(), [false; 3], "without the key an ally shows nothing");
        assert!(apart.iter().all(|s| s.sights(0) != s.sights(1)));
        let (shared, _) = dir.play("shared", &format!("los_type {los}\nlocal_player 0\nshare_sight 1\n"), &TICKS);
        assert_eq!(shared[0].on_radar(), [true, true, false], "the ally's sight and the ally's radar");
        for (s, t) in shared.iter().zip(TICKS) {
            // each sight is put on and taken off both maps, whatever moved or died since
            assert!(s.sights(0) == s.sights(1), "tick {t}: the team's sights differ");
            assert!(s.sights(0).iter().zip(s.sights(2)).any(|(a, b)| (*a != 0) != (*b != 0)), "tick {t}: the enemy sees the same");
            assert!(s.seen().iter().all(|m| (m & 1 != 0) == (m & 2 != 0)), "tick {t}: the team's explored maps differ");
        }
        // the enemy's sight is as it was
        assert!(apart.iter().zip(&shared).all(|(a, b)| a.sights(2) == b.sights(2)));
        // the team has the sights of both, and no more
        for (a, b) in apart.iter().zip(&shared) {
            let both: Vec<u8> = a.sights(0).iter().zip(a.sights(1)).map(|(x, y)| x + y).collect();
            assert!(b.sights(0) == both);
        }
    }
}

#[test]
fn a_cell_more_than_255_units_see_stays_seen() {
    let dir = Dir::new("shared-sight-crowd");
    // 140 units of each player of the team, all in sight of one place; then half of player 1's die
    let mut crowd = String::new();
    for k in 0..140 {
        for p in 0..2 {
            crowd += &format!("spawn 5 {p} REDCART {} {}\n", 800 + 24 * (k % 14) + 12 * p, 800 + 24 * (k / 14));
        }
    }
    for k in 1..=70 {
        crowd += &format!("order 40 1:REDCART:{} selfdestruct\n", k + 2);
    }
    // the circular line of sight: a unit counts once for a cell, so that no player's own count wraps
    let play = |tag, key| dir.play(tag, &format!("{crowd}los_type 0\nlocal_player 0\n{key}"), &[30, 390]).0;
    let (apart, shared) = (play("apart", ""), play("shared", "share_sight 1\n"));
    let mut most = [0; 2];
    for (t, (a, b)) in apart.iter().zip(&shared).enumerate() {
        let both: Vec<u32> = a.sights(0).iter().zip(a.sights(1)).map(|(x, y)| *x as u32 + *y as u32).collect();
        most[t] = *both.iter().max().unwrap();
        for p in [0, 1] {
            assert!(b.sights(p).iter().zip(&both).all(|(n, m)| *n as u32 == (*m).min(255)), "state {t}, player {p}: most {}", most[t]);
        }
    }
    assert!(most[0] > 255, "the crowd is too small: {most:?}");
    assert!(most[1] < most[0], "nobody died: {most:?}");
}

#[test]
fn every_machine_computes_the_same_match() {
    let dir = Dir::new("shared-sight-sync");
    let hashes = [0, 1, 2].map(|p| dir.play(&format!("p{p}"), &format!("local_player {p}\nshare_sight 1\n"), &[]).1);
    assert!(hashes[0].lines().count() >= 400);
    assert!(hashes.iter().all(|h| *h == hashes[0]), "the players' machines differ");
}
