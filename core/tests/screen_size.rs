//! The size of the host's `screen` that the presentation module asks for in `Load` (specs/presentation-interface.md, 4.11), on made game
//! data (`made-data`), as `made_data.rs`.
#![cfg(feature = "jit")]
use engine_core::play::frame_types::FInput;
use engine_core::play::lockstep_hook::{Command, Gate, Lockstep};
use engine_core::play::present::display::LiveOp;
use engine_core::play::session::live;

/// Quits after the first frame, which carries what the module and the host did before it.
struct Front {
    size: (i32, i32),
    screens: Vec<(i32, i32)>,
}

impl live::Front for Front {
    fn input(&mut self, _frame: u32, _battle: bool) -> Vec<FInput> {
        Vec::new()
    }
    fn present(&mut self, p: live::Packet) -> bool {
        self.screens.extend(p.ops.iter().filter_map(|o| if let LiveOp::Screen(w, h) = o { Some((*w, *h)) } else { None }));
        false
    }
    fn wait_active(&mut self) -> bool {
        true
    }
    fn realtime(&self) -> bool {
        false
    }
    fn display_size(&self) -> (i32, i32) {
        self.size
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

/// The sizes `screen` was given up to the first frame of a session at the menus, and of a match, both with `size` in the load record.
fn screens(game: &str, size: (i32, i32)) -> [Vec<(i32, i32)>; 2] {
    let mut menus = Front { size, screens: Vec::new() };
    live::run(game, &mut menus).unwrap();
    let [(red, _), (blue, _)] = btm_made_data::SIDES;
    let scenario = format!(
        "game_type 2\nmap {}\ngame_seed 7\ncrt_seed 9\nview_seed 5\nticks 100000\nstart_positions fixed\n\
        player0.controller human\nplayer0.side {red}\nplayer1.controller human\nplayer1.side {blue}\n",
        btm_made_data::MAP
    );
    let mut battle = Front { size, screens: Vec::new() };
    let m = live::NetMatch { scenario, player_colors: Default::default(), hash_every: 0, dump_dir: None };
    live::run_match(game, &mut battle, &m, &mut Hook).unwrap();
    [menus.screens, battle.screens]
}

#[test]
fn the_module_makes_a_screen_of_at_least_640_by_480() {
    let dir = std::env::temp_dir().join(format!("btm-screen-size-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    btm_made_data::write(&dir).unwrap();
    let game = dir.to_string_lossy().into_owned();
    // the core's modules call each other deeply
    let run = std::thread::Builder::new().stack_size(1 << 28).spawn(move || {
        [(640, 480), (1024, 768), (320, 200), (640, 400), (320, 480), (320, 600)].map(|size| (size, screens(&game, size)))
    });
    let done = run.unwrap().join();
    let _ = std::fs::remove_dir_all(&dir);
    // the last of a match's is the live host's own, after `Load`
    let least = (640, 480);
    let expected = [
        ((640, 480), [vec![], vec![least]]),
        ((1024, 768), [vec![], vec![least, (1024, 768)]]),
        ((320, 200), [vec![least], vec![least, least]]),
        ((640, 400), [vec![least], vec![least, least]]),
        ((320, 480), [vec![least], vec![least, least]]),
        ((320, 600), [vec![least], vec![least, (640, 600)]]),
    ];
    assert_eq!(done.unwrap(), expected);
}
