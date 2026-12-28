//! A machine that is behind plays the same match (`specs/engine-play.md`, 4.11 "A machine that is behind"): a match recorded at the
//! usual pace and handed out in one go to a newcomer, and to a machine that only watches, gives the same sync hashes. On made game
//! data (`made-data`), with two computer players; the ignored test measures the same on the game's own data.
#![cfg(feature = "jit")]
use engine_core::play::frame_types::FInput;
use engine_core::play::lockstep_hook::{Cmd, Command, Gate, Lockstep};
use engine_core::play::session::live;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// How the hook hands out the ticks.
#[derive(Clone, Copy, PartialEq)]
enum Pace {
    /// One a frame, as they come from a host.
    Usual,
    /// All at once to a newcomer, which is live for the last `LIVE_FOR` ticks.
    Newcomer,
    /// All at once to a machine that only watches.
    Watcher,
}

const LIVE_FOR: u32 = 90;

#[derive(Default)]
struct Seen {
    hashes: Vec<(u32, u64)>,
    /// The last tick the hook has given out.
    given: u32,
    submitted: usize,
    said: usize,
    /// The most ticks between two frames of a newcomer's catch-up.
    most_steps: u32,
    /// The sound lines of the frames of a newcomer's ticks.
    heard_behind: Vec<String>,
    /// When the first and the last tick were given out.
    first: Option<Instant>,
    last: Option<Instant>,
}

struct Hook {
    pace: Pace,
    ticks: u32,
    waited: bool,
    seen: Arc<Mutex<Seen>>,
}

impl Lockstep for Hook {
    fn submit(&mut self, _cmd: Command) {
        self.seen.lock().unwrap().submitted += 1;
    }
    fn say(&mut self, _to: u16, _line: &[u8]) {
        self.seen.lock().unwrap().said += 1;
    }
    fn gate(&mut self, next_tick: u32) -> Gate {
        if next_tick > self.ticks {
            return Gate::Ended("the record ends".to_string());
        }
        if self.pace == Pace::Usual {
            self.waited = !self.waited;
            if !self.waited {
                return Gate::Wait;
            }
        }
        let mut seen = self.seen.lock().unwrap();
        let now = Instant::now();
        seen.first.get_or_insert(now);
        (seen.last, seen.given) = (Some(now), next_tick);
        // what the players of the recorded match did: a change of speed, and at the end the second one leaves
        let cmd = match next_tick {
            40 => Some(Command { slot: 0, cmd: Cmd::Speed(12) }),
            n if n + LIVE_FOR / 2 == self.ticks => Some(Command { slot: 1, cmd: Cmd::Leave }),
            _ => None,
        };
        Gate::Ready(cmd.into_iter().collect())
    }
    fn hash(&mut self, tick: u32, sync: u64) {
        self.seen.lock().unwrap().hashes.push((tick, sync));
    }
    fn held(&self) -> u32 {
        match self.pace {
            Pace::Usual => 0,
            _ => self.ticks - self.seen.lock().unwrap().given,
        }
    }
    fn catching_up(&self) -> Option<(u32, u32)> {
        let given = self.seen.lock().unwrap().given;
        (self.pace == Pace::Newcomer && given + LIVE_FOR < self.ticks).then_some((given, self.ticks))
    }
    fn watching(&self) -> bool {
        self.pace == Pace::Watcher
    }
}

struct Front {
    pace: Pace,
    ticks: u32,
    last_tick: u32,
    seen: Arc<Mutex<Seen>>,
}

impl live::Front for Front {
    fn input(&mut self, _frame: u32, _battle: bool) -> Vec<FInput> {
        Vec::new()
    }
    fn present(&mut self, p: live::Packet) -> bool {
        let mut seen = self.seen.lock().unwrap();
        if self.pace == Pace::Newcomer && p.tick > 0 && p.tick + LIVE_FOR < self.ticks {
            seen.most_steps = seen.most_steps.max(p.tick - self.last_tick);
            seen.heard_behind.extend(p.sounds);
        }
        self.last_tick = p.tick;
        // a few frames after the end of a match that was decided
        p.frame < 100_000
    }
    fn wait_active(&mut self) -> bool {
        true
    }
    fn realtime(&self) -> bool {
        self.pace != Pace::Usual
    }
}

fn play(game: &str, scenario: &str, ticks: u32, pace: Pace) -> Seen {
    let seen = Arc::new(Mutex::new(Seen::default()));
    let (game, scenario, shared) = (game.to_string(), scenario.to_string(), seen.clone());
    // the core's modules call each other deeply
    let run = std::thread::Builder::new().stack_size(1 << 28).spawn(move || {
        let mut front = Front { pace, ticks, last_tick: 0, seen: shared.clone() };
        let mut hook = Hook { pace, ticks, waited: false, seen: shared };
        let m = live::NetMatch { scenario, player_colors: Default::default(), hash_every: 30, dump_dir: None };
        live::run_match(&game, &mut front, &m, &mut hook).unwrap()
    });
    let why = run.unwrap().join().unwrap();
    assert_eq!(why, "the record ends");
    let seen = std::mem::take(&mut *seen.lock().unwrap());
    seen
}

fn scenario(map: &str, sides: [&str; 2]) -> String {
    format!(
        "game_type 2\nmap {map}\ngame_seed 7\ncrt_seed 9\nview_seed 5\nticks 1000000\nstart_positions fixed\ndifficulty 2\n\
        player0.controller ai\nplayer0.side {}\nplayer1.controller ai\nplayer1.side {}\n",
        sides[0], sides[1]
    )
}

#[test]
fn a_match_caught_up_is_the_match_played() {
    const TICKS: u32 = 2400;
    let dir = std::env::temp_dir().join(format!("btm-catch-up-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    btm_made_data::write(&dir).unwrap();
    let game = dir.to_string_lossy().into_owned();
    let [(red, _), (blue, _)] = btm_made_data::SIDES;
    let text = scenario(btm_made_data::MAP, [red, blue]);
    let usual = play(&game, &text, TICKS, Pace::Usual);
    let newcomer = play(&game, &text, TICKS, Pace::Newcomer);
    let watcher = play(&game, &text, TICKS, Pace::Watcher);
    let _ = std::fs::remove_dir_all(&dir);
    // ticks 0 and 1, then every 30th
    assert_eq!(usual.hashes.len() as u32, 2 + TICKS / 30);
    assert_eq!(newcomer.hashes, usual.hashes);
    assert_eq!(watcher.hashes, usual.hashes);
    assert!(newcomer.most_steps > 5, "the catch-up ran {} ticks a frame at most", newcomer.most_steps);
    let heard: Vec<_> = newcomer.heard_behind.iter().filter(|l| !l.split(' ').nth(1).is_some_and(|k| k.starts_with("stop"))).collect();
    assert!(heard.is_empty(), "heard while catching up: {heard:?}");
    assert_eq!((watcher.submitted, watcher.said), (0, 0));
}

/// The measurement, on the game's own data: `TA_DIR=... cargo test --release --test catch_up -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, which needs the game's data"]
fn how_fast_a_match_is_caught_up() {
    let Ok(game) = std::env::var("TA_DIR") else {
        eprintln!("skipped: TA_DIR isn't set");
        return;
    };
    let ticks = std::env::var("CATCH_UP_TICKS").ok().and_then(|v| v.parse().ok()).unwrap_or(18_000);
    let text = scenario("Painted Desert", ["ARM", "CORE"]);
    let usual = play(&game, &text, ticks, Pace::Usual);
    let newcomer = play(&game, &text, ticks, Pace::Newcomer);
    assert_eq!(newcomer.hashes, usual.hashes);
    let secs = (newcomer.last.unwrap() - newcomer.first.unwrap()).as_secs_f64();
    println!("caught up {ticks} ticks in {secs:.1} s: {:.0} ticks a second, at most {} a frame", ticks as f64 / secs, newcomer.most_steps);
}
