//! The colours that the host of a match shows its players in reach the window's packets (docs/multiplayer-implementation.md), on made
//! game data (`made-data`), as `made_data.rs`.
#![cfg(feature = "jit")]
use engine_core::play::frame_types::FInput;
use engine_core::play::lockstep_hook::{Command, Gate, Lockstep};
use engine_core::play::session::live;

/// Quits after the first frame.
#[derive(Default)]
struct Front {
    colours: Vec<[Option<[u8; 3]>; 10]>,
}

impl live::Front for Front {
    fn input(&mut self, _frame: u32, _battle: bool) -> Vec<FInput> {
        Vec::new()
    }
    fn present(&mut self, p: live::Packet) -> bool {
        self.colours.push(p.player_colors);
        false
    }
    fn wait_active(&mut self) -> bool {
        true
    }
    fn realtime(&self) -> bool {
        false
    }
    fn display_size(&self) -> (i32, i32) {
        (640, 480)
    }
}

struct Hook;

impl Lockstep for Hook {
    fn submit(&mut self, _cmd: Command) {}
    fn gate(&mut self, _next_tick: u32) -> Gate {
        Gate::Wait
    }
    fn hash(&mut self, _tick: u32, _sync: u64) {}
}

#[test]
fn the_hosts_player_colours_are_in_the_packets() {
    let dir = std::env::temp_dir().join(format!("btm-host-colours-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    btm_made_data::write(&dir).unwrap();
    let game = dir.to_string_lossy().into_owned();
    // the core's modules call each other deeply
    let run = std::thread::Builder::new().stack_size(1 << 28).spawn(move || {
        let [(red, _), (blue, _)] = btm_made_data::SIDES;
        let scenario = format!(
            "game_type 2\nmap {}\ngame_seed 7\ncrt_seed 9\nview_seed 5\nticks 100000\nstart_positions fixed\n\
            player0.controller human\nplayer0.side {red}\nplayer1.controller human\nplayer1.side {blue}\n",
            btm_made_data::MAP
        );
        let mut given = [None; 10];
        given[1] = Some([212, 255, 30]);
        let mut front = Front::default();
        let m = live::NetMatch { scenario, player_colors: given, hash_every: 0, dump_dir: None };
        live::run_match(&game, &mut front, &m, &mut Hook).unwrap();
        (given, front.colours)
    });
    let done = run.unwrap().join();
    let _ = std::fs::remove_dir_all(&dir);
    let (given, colours) = done.unwrap();
    // by the players' colours, which here are their slots
    assert!(!colours.is_empty() && colours.iter().all(|c| *c == given), "{colours:?}");
}
