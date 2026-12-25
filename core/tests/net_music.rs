//! The music of a match between people (specs/host-display.md, 4.8, "A match between people"), on made game data and with the multiplayer
//! build of the presentation module. One test, as the build and the menus' options are the process's.
#![cfg(feature = "jit")]
use engine_core::play::frame_types::FInput;
use engine_core::play::lockstep_hook::{self, Gate, Lockstep};
use engine_core::play::present::MusicPlayer;
use engine_core::play::session::live;
use engine_core::play::{machine, netlobby};
use std::sync::{Arc, Mutex};

/// A music player of 18 tracks that keeps what it is asked for.
#[derive(Clone, Default)]
struct Music(Arc<Mutex<Vec<String>>>);

impl Music {
    fn asked(&self, what: String) {
        self.0.lock().unwrap().push(what);
    }
}

impl MusicPlayer for Music {
    fn track_count(&mut self) -> i32 {
        18
    }
    fn playing(&mut self) -> bool {
        self.0.lock().unwrap().last().is_some_and(|l| l.starts_with("track"))
    }
    fn set_category(&mut self, category: i32, _fade: bool) {
        self.asked(format!("category {category}"));
    }
    fn play_track(&mut self, track: i32) {
        self.asked(format!("track {track}"));
    }
    fn start_narration(&mut self, _path: &str) {}
    fn cancel_narration(&mut self) {}
    fn stop(&mut self) {
        self.asked("stop".into());
    }
    fn pause(&mut self) {}
    fn resume(&mut self) {}
    fn set_volume(&mut self, _volume: i32) {}
    fn take_ends(&mut self) -> Vec<i32> {
        Vec::new()
    }
}

struct Front {
    music: Music,
    frames: u32,
}

impl live::Front for Front {
    fn input(&mut self, _frame: u32, _battle: bool) -> Vec<FInput> {
        Vec::new()
    }
    fn present(&mut self, p: live::Packet) -> bool {
        p.frame < self.frames
    }
    fn wait_active(&mut self) -> bool {
        true
    }
    fn realtime(&self) -> bool {
        false
    }
    fn music(&mut self) -> Option<Box<dyn MusicPlayer>> {
        Some(Box::new(self.music.clone()))
    }
}

/// Gives a tick to every other frame, and loses its host after 60.
#[derive(Default)]
struct Hook(bool);

impl Lockstep for Hook {
    fn submit(&mut self, _cmd: lockstep_hook::Command) {}
    fn gate(&mut self, next_tick: u32) -> Gate {
        self.0 = !self.0;
        match self.0 {
            _ if next_tick > 60 => Gate::Ended("the host is gone".into()),
            true => Gate::Ready(Vec::new()),
            false => Gate::Wait,
        }
    }
    fn hash(&mut self, _tick: u32, _sync: u64) {}
}

/// Runs on a thread of its own, as the core's modules call each other deeply.
fn deep<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> R {
    std::thread::Builder::new().stack_size(1 << 28).spawn(f).unwrap().join().unwrap()
}

/// What a match asks of the player.
fn play(game: &str) -> Vec<String> {
    let [(red, _), (blue, _)] = btm_made_data::SIDES;
    let scenario = format!(
        "game_type 2\nmap {}\ngame_seed 7\ncrt_seed 9\nview_seed 5\nticks 1000\nstart_positions fixed\nplayer0.controller human\nplayer0.side {red}\nplayer1.controller human\nplayer1.side {blue}\n",
        btm_made_data::MAP
    );
    let (game, music) = (game.to_string(), Music::default());
    let mut front = Front { music: music.clone(), frames: u32::MAX };
    let why = deep(move || {
        let m = live::NetMatch { scenario, player_colors: Default::default(), hash_every: 1, dump_dir: None };
        live::run_match(&game, &mut front, &m, &mut Hook::default()).unwrap()
    });
    assert_eq!(why, "the host is gone");
    let asked = music.0.lock().unwrap().clone();
    assert_eq!(asked.first().map(String::as_str), Some("stop"), "{asked:?}");
    assert_eq!(asked.last().map(String::as_str), Some("stop"), "{asked:?}");
    asked
}

#[test]
fn a_match_between_people_plays_music_unless_it_is_off() {
    let dir = std::env::temp_dir().join(format!("btm-net-music-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    btm_made_data::write(&dir).unwrap();
    let game = dir.to_string_lossy().into_owned();
    machine::use_presentation_mp(true);
    let tracks = |asked: &[String]| asked.iter().filter(|l| l.starts_with("track ")).count();

    let asked = play(&game);
    assert!(tracks(&asked) > 0, "no track was played: {asked:?}");
    let mut options = netlobby::music_options();
    // the volume, the option and the player's switch, the play order twice and the locked track, then the tracks' categories
    let words: Vec<i32> = options[..24].chunks_exact(4).map(|w| i32::from_le_bytes(w.try_into().unwrap())).collect();
    assert_eq!((words, options.len()), (vec![32, 1, 1, 4, 4, 1], 128));

    // music turned off in the match stays off in the menus, and in the next match
    options[4] = 0;
    options[8] = 0;
    netlobby::keep_music_options(options.clone());
    let (menus, mut front) = (game.clone(), Front { music: Music::default(), frames: 4 });
    deep(move || live::run(&menus, &mut front).unwrap());
    assert_eq!(netlobby::music_options(), options);
    let asked = play(&game);
    assert_eq!(tracks(&asked), 0, "music is off: {asked:?}");
    assert_eq!(netlobby::music_options(), options);
    let _ = std::fs::remove_dir_all(&dir);
}
