//! The chat of a match between people (specs/presentation-battle.md, 4.A.7), on made game data and with the multiplayer build of the
//! presentation module.
#![cfg(feature = "jit")]
use engine_core::play::frame_types::FInput;
use engine_core::play::lockstep_hook::{self, Gate, Lockstep};
use engine_core::play::machine;
use engine_core::play::present::display::LiveOp;
use engine_core::play::session::live;
use std::sync::{Arc, Mutex};

/// The chat dialog: the input for the line, and nothing else.
const TALK: &str = "[GADGET0]\n{\n[COMMON]\n{\nid=0;\nname=TALK.GUI;\nxpos=128;\nypos=447;\nwidth=512;\nheight=33;\nactive=1;\n}\ntotalgadgets=1;\n}\n\
    [GADGET1]\n{\n[COMMON]\n{\nid=3;\nname=TALK;\nxpos=16;\nypos=7;\nwidth=350;\nheight=19;\nactive=1;\n}\nmaxchars=60;\n}\n";

/// The frame the dialog is opened in; a character is typed in every second frame after it.
const OPENED: u32 = 20;
const TYPED: &[&str] = &["hello all", "1: hello blue", "a: hello team", "e: hello foe"];

/// The text of the message log in each frame that had one, without its spaces, which draw nothing.
type Seen = Arc<Mutex<Vec<String>>>;

struct Front(Seen);

impl live::Front for Front {
    fn input(&mut self, frame: u32, _battle: bool) -> Vec<FInput> {
        let keys: Vec<u8> = TYPED.iter().flat_map(|l| format!("\r{l}\r").into_bytes()).collect();
        let at = frame.checked_sub(OPENED).filter(|f| f % 2 == 0).map(|f| f as usize / 2);
        at.and_then(|i| keys.get(i)).map(|c| FInput { kind: 3, a: *c as i32, b: 0 }).into_iter().collect()
    }
    fn present(&mut self, p: live::Packet) -> bool {
        // the log's glyphs, which are drawn on the screen and not on the dialog
        let glyph = |op: &LiveOp| {
            let LiveOp::Line(l) = op else { return None };
            let (_, name) = l.strip_prefix("sprite screen ")?.split_once("hattfont12.gaf:Haettenschweiler%20(120):")?;
            name.split(':').next()?.parse::<u8>().ok().map(char::from)
        };
        let text: String = p.ops.iter().filter_map(glyph).collect();
        if !text.is_empty() {
            self.0.lock().unwrap().push(text);
        }
        true
    }
    fn wait_active(&mut self) -> bool {
        true
    }
    fn realtime(&self) -> bool {
        false
    }
}

/// Keeps what the player says, and has the other player say something once.
struct Hook {
    tick: bool,
    said: Vec<(u16, String)>,
    asked: u32,
}

impl Lockstep for Hook {
    fn submit(&mut self, _cmd: lockstep_hook::Command) {}
    fn gate(&mut self, next_tick: u32) -> Gate {
        self.tick = !self.tick;
        match self.tick {
            _ if next_tick > 200 => Gate::Ended("the host is gone".into()),
            true => Gate::Ready(Vec::new()),
            false => Gate::Wait,
        }
    }
    fn hash(&mut self, _tick: u32, _sync: u64) {}
    fn say(&mut self, to: u16, line: &[u8]) {
        self.said.push((to, String::from_utf8_lossy(line).into_owned()));
    }
    fn heard(&mut self) -> Vec<(u8, Vec<u8>)> {
        self.asked += 1;
        if self.asked == 10 { vec![(1, b"hi red".to_vec())] } else { Vec::new() }
    }
}

/// The machine's builds and the session are the process's own, so the matches are played one at a time.
static ONE: Mutex<()> = Mutex::new(());

/// Plays the match, and gives what the player said and the message log's frames.
fn play(name: &str) -> (Vec<(u16, String)>, Vec<String>) {
    let dir = std::env::temp_dir().join(format!("btm-net-chat-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut files = btm_made_data::files();
    files.push(("guis/TALK.GUI".into(), TALK.into()));
    btm_made_data::write_files(&dir, &files).unwrap();
    let [(red, _), (blue, _)] = btm_made_data::SIDES;
    let mut scenario = format!("game_type 2\nmap {}\ngame_seed 7\ncrt_seed 9\nview_seed 5\nticks 1000\nstart_positions fixed\n", btm_made_data::MAP);
    for (slot, side, name) in [(0, red, "Ann"), (1, blue, "Bob")] {
        scenario += &format!("player{slot}.controller human\nplayer{slot}.side {side}\nplayer{slot}.name {name}\n");
    }
    machine::use_presentation_mp(true);
    let (game, seen) = (dir.to_string_lossy().into_owned(), Seen::default());
    let mut front = Front(seen.clone());
    // a thread of its own, as the core's modules call each other deeply
    let play = move || {
        let m = live::NetMatch { scenario, player_colors: Default::default(), hash_every: 30, dump_dir: None };
        let mut hook = Hook { tick: false, said: Vec::new(), asked: 0 };
        live::run_match(&game, &mut front, &m, &mut hook).unwrap();
        hook.said
    };
    let said = std::thread::Builder::new().stack_size(1 << 28).spawn(play).unwrap().join().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let seen = std::mem::take(&mut *seen.lock().unwrap());
    (said, seen)
}

#[test]
fn a_typed_line_goes_to_the_others_and_theirs_is_shown() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (said, seen) = play("plain");
    let others = 0x3fe;
    let want = [(others, TYPED[0]), (1 << 1, TYPED[1]), (0, TYPED[2]), (others, TYPED[3])].map(|(to, l)| (to, l.to_string()));
    assert_eq!(said, want, "{:?}", seen.last());
    for line in ["<Bob>hired", "<Ann>helloall", "<Ann->Bob>helloblue", "<Ann->Allies>helloteam", "<Ann->Enemies>hellofoe"] {
        assert!(seen.iter().any(|t| t.contains(line)), "{line} is not in the log: {:?}", seen.last());
    }
}

/// A client script (specs/client-lua.md, section 4.17.5) is told of the lines for everyone, typed here and received, and adds its own.
#[cfg(feature = "mods")]
#[test]
fn a_script_hears_the_lines_for_everyone_and_answers() {
    use engine_core::mods::{hex, input::LaunchArgs, session, sha256};
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let store = std::env::temp_dir().join(format!("btm-net-chat-store-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&store);
    let put = |bytes: &[u8]| {
        let digest = hex(&sha256(bytes));
        let at = store.join("blobs").join(&digest[..2]);
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(at.join(&digest), bytes).unwrap();
        digest
    };
    let script = put(b"Client.on('chat', function(c) Client.message('[' .. c.player .. ':' .. c.text .. ']', 1) end)");
    let echo = put(format!(r#"{{"format": 1, "name": "Echo", "version": "1", "requires": {{"client_lua": 1}}, "parts": [{{"kind": "lua", "name": "main.lua", "digest": "{script}", "synced": false}}]}}"#).as_bytes());
    let mut args = LaunchArgs::default();
    args.take("--mod-store", Some(store.to_str().unwrap())).unwrap();
    args.take("--client-mod", Some(&echo)).unwrap();
    session::set_launch(args);
    let (said, seen) = play("script");
    session::set_launch(LaunchArgs::default());
    let _ = std::fs::remove_dir_all(&store);
    // what a script adds is not sent
    assert_eq!(said.len(), TYPED.len(), "{said:?}");
    let log = seen.concat();
    for line in ["<Bob>hired", "[1:hired]", "<Ann>helloall", "[0:helloall]", "<Ann->Allies>helloteam"] {
        assert!(log.contains(line), "{line} is not in the log: {:?}", seen.last());
    }
    // the addressed lines are told to no script, and neither is what it added itself
    assert_eq!(log.matches('[').count(), log.matches("[1:hired]").count() + log.matches("[0:helloall]").count());
}
