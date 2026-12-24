//! The order cursor over a radar contact on the minimap (specs/presentation-interface.md, 4.7, "A contact"): the enemy has no row in the
//! view's units, and the pointer still says what a click there orders. On made game data (`made-data`), as `made_data.rs`.
#![cfg(feature = "jit")]
use engine_core::play::frame_types::FInput;
use engine_core::play::lockstep_hook::{Command, Gate, Lockstep};
use engine_core::play::session::{live, parse_input};
use std::collections::HashMap;

const FRAMES: u32 = 110;

#[derive(Default)]
struct Front {
    /// What the player does: the frame of each `input` line.
    script: Vec<(u32, String)>,
    /// The cursor's name by frame.
    cursors: HashMap<u32, String>,
}

impl live::Front for Front {
    fn input(&mut self, frame: u32, _battle: bool) -> Vec<FInput> {
        self.script.iter().filter(|(f, _)| *f == frame).map(|(_, l)| parse_input(l).expect("an input line")).collect()
    }
    fn present(&mut self, p: live::Packet) -> bool {
        let name = p.cursor.split(' ').nth(1).and_then(|n| n.rsplit(':').next()).unwrap_or_default();
        self.cursors.insert(p.frame, name.to_string());
        p.frame < FRAMES
    }
    fn wait_active(&mut self) -> bool {
        true
    }
    fn realtime(&self) -> bool {
        false
    }
}

/// One player's match at a tick a frame.
#[derive(Default)]
struct Hook {
    played: bool,
    given: Vec<Command>,
}

impl Lockstep for Hook {
    fn submit(&mut self, cmd: Command) {
        self.given.push(cmd);
    }
    fn gate(&mut self, _next_tick: u32) -> Gate {
        self.played = !self.played;
        if self.played {
            Gate::Ready(std::mem::take(&mut self.given))
        } else {
            Gate::Wait
        }
    }
    fn hash(&mut self, _tick: u32, _sync: u64) {}
}

#[test]
fn the_cursor_over_a_contact_is_that_of_its_order() {
    let dir = std::env::temp_dir().join(format!("btm-radar-cursor-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // the made game has no radar: RED's tower gets one
    let mut files = btm_made_data::files();
    let (_, post) = files.iter_mut().find(|(path, _)| path == "units/REDPOST.fbi").unwrap();
    *post = String::from_utf8_lossy(post).replacen("SightDistance=", "RadarDistance=900;\n\tSightDistance=", 1).into_bytes();
    btm_made_data::write_files(&dir, &files).unwrap();
    let game = dir.to_string_lossy().into_owned();
    let [(red, _), (blue, _)] = btm_made_data::SIDES;
    let scenario = format!(
        "game_type 2\nmap {}\ngame_seed 7\ncrt_seed 9\nview_seed 5\nticks 100000\nstart_positions fixed\nmapping 0\nline_of_sight 1\n\
        player0.controller human\nplayer0.side {red}\nplayer1.controller human\nplayer1.side {blue}\n\
        spawn 5 0 REDPOST 500 900\nspawn 5 0 REDHAND 300 1150\nspawn 5 1 BLUGEN 1024 400\n",
        btm_made_data::MAP
    );
    // each unit of RED's in turn is selected by a click in the view, then the pointer goes to the minimap: to the BLUGEN's dot, which only
    // the REDPOST's radar has, and to where BLUE's commander stands, which nothing of RED's detects
    let (contact, undetected) = ((64, 25), (103, 63));
    let steps = [
        (30, (384, 190), contact, "cursorattack"),
        (50, (384, 190), undetected, "cursormove"),
        (70, (480, 68), contact, "cursortoofar"),
        (90, (284, 316), contact, "cursorreclamate"),
    ];
    let mut script = Vec::new();
    for (at, (x, y), (mx, my), _) in steps {
        script.push((at, format!("mouse move {x} {y}")));
        script.push((at + 1, format!("mouse left down {x} {y}")));
        script.push((at + 2, format!("mouse left up {x} {y}")));
        script.push((at + 10, format!("mouse move {mx} {my}")));
    }
    let run = std::thread::Builder::new().stack_size(1 << 28).spawn(move || {
        let mut front = Front { script, ..Default::default() };
        let m = live::NetMatch { scenario, player_colors: Default::default(), hash_every: 0, dump_dir: None };
        live::run_match(&game, &mut front, &m, &mut Hook::default()).unwrap();
        front.cursors
    });
    let done = run.unwrap().join();
    let _ = std::fs::remove_dir_all(&dir);
    let cursors = done.unwrap();
    for (at, unit, place, cursor) in steps {
        assert_eq!(cursors[&(at + 8)], "cursorselect", "over the unit at {unit:?}");
        assert_eq!(cursors[&(at + 15)], cursor, "the unit at {unit:?} selected, the pointer at {place:?}");
    }
}
