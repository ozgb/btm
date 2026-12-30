//! btm-playtest: the engine core, its modules and the presentation module in a window, to play by hand.
mod alone;
mod config;
mod draw;
mod fps;
mod frametimes;
#[cfg(feature = "mods")]
mod mods;
mod music;
mod player;
#[cfg(feature = "gpu-renderer")]
mod smooth;
mod sounds;

use draw::{Drawer, Shown};
use fps::Fps;
use engine_core::play::frame_types::FInput;
use engine_core::play::present::MusicPlayer;
use engine_core::play::client_kind;
use engine_core::play::present::display::LiveOp;
use engine_core::play::session::{live, parse_input};
use host_window::display::CursorAt;
use host_window::input as hi;
use host_window::slots::*;
use host_window::state::{audio, lock, now_ms, shared};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const USAGE: &str = "usage: btm-playtest [--game DIR] [--size WxH|native] [--fullscreen] [--whole-steps] [--keep-running] [--fps] [--config FILE] [--player-settings FILE] [--headless --script FILE --shots DIR --frames N [--realtime]]
  --game DIR       the Total Annihilation 3.1c directory (default: $TA_DIR, then the settings file's game_dir)
  --size WxH       the size matches are shown at, 640x480 to 3840x2160 (default: 640x480); native: the monitor's
  --fullscreen     start in full screen; Alt+Enter switches
  --whole-steps    show the menus and 640x480 matches only at whole steps, unfiltered (default: as large as the window allows)
  --keep-running   do not stop the game while the window has no focus
  --fps            start with the frame-rate counter shown; F9 switches
  --graphics-card display|fast  on a PC with two: the one that shows the screen (default), or the fastest, for mods with heavy shaders
                   --no-fullscreen, --no-whole-steps, --no-keep-running and --no-fps turn off what the settings file turns on
 in a build with gpu-renderer:
  --gpu-renderer   draw the game on the graphics adapter; --no-gpu-renderer turns it off
  --sharp-units    with it, draw units at the window's resolution; --no-sharp-units turns it off
  --mod-shaders    with it, run the shaders of the loaded mods; --no-mod-shaders turns it off
  --frame-rate 30|60|display  with it, and in a build with mods: the pictures a second battles are shown at; 30 is the game's own (default)
  -c, --config FILE  the settings file (default: btm/btm-config.toml in the user's config directory, if it is there; --headless
                   reads none unless it is given). A flag overrides its setting
  --player-settings FILE  where what you set in the game's menus, and the campaign's progress, are kept (default:
                   btm/player-settings.bin beside btm-config.toml; --headless keeps none unless it is given)
  --headless       no window: plays --script (lines '<frame> mouse move X Y', '<frame> key down K', '<frame> shot') and writes PNGs
  --scenario FILE  with --headless and no --host: plays that match alone, with no menus
 a match between people (no menus; the match starts when the host starts it and every player has loaded):
  --host --map NAME [--players N] [--sides ARM,CORE,...] [--teams 1,2,...] [--colors 0,1,...] [--ai SLOTS]
         [--player-colors RRGGBB,-,...] [--computers -,M:NAME,...] [--commander-death 0|1]
         [--start-positions fixed|random] [--mapping mapped|unmapped] [--line-of-sight true|circular|permanent]
         [--difficulty easy|medium|hard] [--start-metal N] [--start-energy N]
         host a match, or: --host --scenario FILE. --players counts every seat, computer players too; --sides, --teams (0 is
         none, 1 to 4) and --colors (0 to 9, all different) give a value per seat in slot order; --ai names the computers' slots; --player-colors
         gives each seat the red, green and blue every player sees it in, such as D4FF1E, or - for the game's colour; --computers gives
         a computer's seat the AI NAME of the match's M-th mod (in a build with mods), or - for the game's own AI
         --mapping unmapped (the default) keeps the map black until it is explored; --start-metal and --start-energy are 200 to 10000
         one of --lan (the invite code holds this machine's address on its network), --advertise IP, --stun HOST:PORT, --no-stun
         [--port P] [--secret HEX | --secret -] [--auto-start]: the host's terminal is the lobby: type start to begin (players,
         map NAME, kick SLOT also work); with --auto-start the match starts by itself when every seat that is not a computer's
         has a person. --secret - reads the session's secret from the first line of stdin
        [--rejoin-secs N]: a player whose connection is lost keeps the seat N seconds to come back (default 300; 0: not at all)
        [--watchers N] [--watch-delay SECS]: N may watch (0 to 8, default 0), shown the match SECS behind (default 120)
  --join [CODE] [--port P]   join the host of an invite code; with no code it is asked for, which keeps it out of the
         shell's history
  --join --rejoin     with the same --net-out: come back to the seat a lost connection left
  --join --watch      watch a match that runs, on a host that lets people watch
  --name S, --net-out DIR (the record of the match and a desync's dump; default ./btm-net)
  --version        the program's version (from the release tag) and short commit, on one line
 each of these alone:
  --default-config FILE  write a settings file with the defaults; - prints it
  --check-config [FILE]  print what is wrong with a settings file (default: as --config) and exit with 1, or say it is ok
  --config-schema  print the settings, their types, limits and defaults as JSON
 in a build with mods:
  --mod-set D1,D2,...  the match's mods, by digest, from the mod store (--mod-store DIR); --client-mod D  a client mod of this player's
  --mod-setting N:NAME=VALUE, --client-setting D:NAME=VALUE  a setting of a mod;  --mod-unsynced-off N  its client parts off
  --mod-dir DIR    a mod of either kind from its folder, for its maker: its client scripts and shaders start anew when a file changes, and
                   Ctrl+F12 starts the match again with the folder's files
  --mod-costs      start with the mods' costs shown, and write them when a match ends; Ctrl+F11 switches
  --log-changes    write a line for each change of the match: its tick, its kind, who sent it, the unit and whether it was applied
  --mod-interfaces print what a mod may ask of this btm as JSON
  --check-mods [--mod-store DIR] [--mod-set D1,D2,...] [--mod-dir DIR] [--mod-setting N:NAME=VALUE] ... [--config FILE] [--json]
                   print what a mod set resolves to, or why it is refused, and start no match
 exit status: 0 the match ended (decided, or a player left), 1 an error (with --headless, also one that a mod's script raised),
  2 the match never started, 3 the connection was lost, 4 desync";

/// The game's input waiting for the next frames, delivered as the game reads its own (host-display.md, "Input"): one mouse
/// event and one key press a frame.
#[derive(Default)]
struct Queues {
    /// The size of the frame the mouse events are of.
    size: (u32, u32),
    /// The button events, never a move ("The latest move and the queue").
    mouse: VecDeque<FInput>,
    /// The scroll that the window's picture shows, where it can differ from the game's, and what it was at each of the button events.
    shown: Option<(i32, i32)>,
    saw: VecDeque<Option<(i32, i32)>>,
    /// By button, left, right and middle: the queue has taken its press and not its release.
    held: [bool; 3],
    /// The wheel's steps since the last frame. It takes no place in the queue.
    wheel: i32,
    /// The latest move that the game has not been sent; a move replaces it.
    latest_move: Option<FInput>,
    keys: VecDeque<FInput>,
    /// The keys the game has been sent down and not up, as the queue holds them: the presentation module keeps its own
    /// Shift, Ctrl and Alt from these events (engine-play.md 4.11, "The input").
    down: Vec<i32>,
    /// Ctrl and Alt as the key events sent to the game leave them.
    ctrl: bool,
    alt: bool,
}

/// The mouse event of a frame of one size as an event of another's.
fn of_size(e: FInput, from: (u32, u32), to: (u32, u32)) -> FInput {
    if from == to || from.0 == 0 || from.1 == 0 || to.0 == 0 || to.1 == 0 || !(4..=8).contains(&e.kind) {
        return e;
    }
    let of = |v: i32, from: u32, to: u32| (v as i64 * to as i64 / from as i64).min(to as i64 - 1) as i32;
    FInput { kind: e.kind, a: of(e.a, from.0, to.0), b: of(e.b, from.1, to.1) }
}

impl Queues {
    /// The window's frame takes another size: the waiting events keep their place in proportion.
    fn resize(&mut self, to: (u32, u32)) {
        let from = std::mem::replace(&mut self.size, to);
        for e in self.mouse.iter_mut().chain(self.latest_move.iter_mut()) {
            *e = of_size(*e, from, to);
        }
    }

    fn push(&mut self, kind: i32, a: i32, b: i32) {
        let e = FInput { kind, a, b };
        if kind <= 3 {
            // The release of a key the game holds is never dropped, so a full queue cannot leave a key down for the module. It
            // passes the limit at most once for each key held (the key leaves `down`), so the queue stays bounded.
            let release = kind == 2 && self.down.contains(&a);
            if self.keys.len() < 29 || release {
                self.keys.push_back(e);
                match kind {
                    1 if !self.down.contains(&a) => self.down.push(a),
                    2 => self.down.retain(|&k| k != a),
                    _ => {}
                }
            }
        } else if kind == 4 {
            self.latest_move = Some(e);
        } else if kind == client_kind::WHEEL {
            self.wheel = self.wheel.saturating_add(a);
        } else {
            let (button, down) = match kind {
                5 | 6 => (0, kind == 5),
                7 | 8 => (1, kind == 7),
                _ => (2, kind == client_kind::MIDDLE_DOWN),
            };
            // a release is never dropped, as a key's
            if self.mouse.len() < 19 || !down && self.held[button] {
                self.mouse.push_back(e);
                self.saw.push_back(self.shown);
                self.held[button] = down;
            }
        }
    }

    /// The window lost the focus: the host takes every key as released with no event (host-window.md 4.6), so the game is sent
    /// the key-ups itself. Without them a key held at the loss, the Alt of an Alt+Tab, stays down for the module.
    fn release_keys(&mut self) {
        for k in self.down.clone() {
            self.push(2, k, 0);
        }
    }

    /// The frame's mouse event: the oldest button event, or else the latest move. A move takes no place in the queue, so a
    /// press or a release never waits behind one.
    fn take_mouse(&mut self) -> Option<FInput> {
        self.mouse.pop_front().or_else(|| self.latest_move.take())
    }

    /// The wheel's steps as one event.
    fn take_wheel(&mut self) -> Option<FInput> {
        let a = std::mem::take(&mut self.wheel);
        (a != 0).then_some(FInput { kind: client_kind::WHEEL, a, b: 0 })
    }

    /// The frame's key events: those that make no press (a key-up, a key-down that makes none with the modifiers as they are)
    /// and the first one that makes a press. The game takes one press a frame, and an event that makes none is not one.
    fn take_keys(&mut self) -> Vec<FInput> {
        let mut out = Vec::new();
        while let Some(e) = self.keys.pop_front() {
            if e.kind != 3 {
                let down = e.kind == 1;
                match e.a {
                    17 => self.ctrl = down,
                    18 => self.alt = down,
                    _ => {}
                }
            }
            let press = makes_press(e, self.ctrl, self.alt);
            out.push(e);
            if press {
                break;
            }
        }
        out
    }
}

/// Whether a key event makes a press, by the table of host-display.md, "Key presses" (as the presentation module's
/// `code_of` reads it, with Alt for `sys`): a character always, a key-up never.
fn makes_press(e: FInput, ctrl: bool, alt: bool) -> bool {
    match e.kind {
        3 => true,
        1 => match e.a {
            33..=40 | 45 | 46 | 19 | 112..=123 => true,
            48..=57 | 65..=90 | 186..=192 | 219..=222 => ctrl || alt,
            _ => false,
        },
        _ => false,
    }
}

#[derive(Default)]
struct Link {
    /// Where the pointer is, in the frame's pixels, for the pictures between the game's frames.
    pointer: Arc<Mutex<Option<(i32, i32)>>>,
    queues: Mutex<Queues>,
    /// A new state of a match between people to show in the window's title (the outer Some: it changed).
    status: Mutex<Option<Option<String>>>,
    /// The same state, for the match to draw (`btm_netplay::menu::MatchNotice`); empty when there is none.
    notice: Arc<Mutex<String>>,
    /// The game stands still.
    idle: AtomicBool,
    quit: AtomicBool,
    /// Close requests of the window the game has not taken: a battle's next frame gets them, any other frame ends the session.
    closes: AtomicU32,
    /// The music player, once the game's thread has opened it.
    music: OnceLock<music::Shared>,
}

/// A frame of the game, and when its work started and how long that took.
type Sent = (live::Packet, CursorAt, Work);

#[derive(Clone, Copy)]
struct Work {
    #[cfg_attr(not(feature = "gpu-renderer"), allow(dead_code))]
    from: Instant,
    took: Duration,
    /// When the frame was given to what draws it.
    #[cfg_attr(not(feature = "gpu-renderer"), allow(dead_code))]
    sent: Instant,
}

struct Front {
    link: Arc<Link>,
    tx: SyncSender<Sent>,
    /// When the game's work on the frame started, after its wait.
    work_from: Instant,
    /// The pointer's position as the game was last told it.
    pointer: Option<(i32, i32)>,
    /// The size of the game's own screen, which the window has only when it shows the frame.
    screen: (u32, u32),
    script: Option<Vec<(u32, String)>>,
    realtime: bool,
    size: (u32, u32),
    headless: bool,
}

const TITLE: &str = "TA: Byte Tactics (btm play-test)";

impl live::Front for Front {
    fn input(&mut self, frame: u32, battle: bool) -> Vec<FInput> {
        if let Some(s) = &self.script {
            // a test's script waits for the session of the menus where the network makes it wait (`<frame> wait ...`)
            for (_, t) in s.iter().filter(|(f, t)| *f == frame && t.starts_with("wait ")) {
                wait_for(t);
            }
            // test knob: `<frame> act KIND A B` asks the menus' network side directly, as the module would (to ask for what the
            // room's buttons never ask, such as a colour another seat has)
            for (_, t) in s.iter().filter(|(f, t)| *f == frame && t.starts_with("act ")) {
                let v: Vec<i32> = t.split_whitespace().skip(1).filter_map(|x| x.parse().ok()).collect();
                if let [kind, a, b] = v[..] {
                    let ok = engine_core::play::netlobby::with(|l| l.act(kind, a, b, &[])).unwrap_or(false);
                    println!("act: {kind} {a} {b}: {}", if ok { "sent" } else { "refused" });
                }
            }
            return s.iter().filter(|(f, _)| *f == frame).filter_map(|(_, t)| parse_input(t)).collect();
        }
        let closes = self.link.closes.swap(0, Ordering::SeqCst);
        if closes > 0 && !battle {
            self.link.quit.store(true, Ordering::SeqCst);
        }
        let mut q = self.link.queues.lock().unwrap();
        let from = q.size;
        let saw = q.saw.pop_front().flatten().map(|(a, b)| FInput { kind: client_kind::SHOWN, a, b });
        let (m, w, k) = (q.take_mouse().map(|e| of_size(e, from, self.screen)), q.take_wheel(), q.take_keys());
        if let Some(m) = m.as_ref().filter(|m| (4..=8).contains(&m.kind)) {
            self.pointer = Some((m.a, m.b));
        }
        let close = FInput { kind: 11, a: 0, b: 0 };
        k.into_iter().chain(saw).chain(m).chain(w).chain(std::iter::repeat_n(close, if battle { closes as usize } else { 0 })).collect()
    }
    fn present(&mut self, p: live::Packet) -> bool {
        if let Some((w, h)) = p.ops.iter().rev().find_map(|o| if let LiveOp::Screen(w, h) = o { Some((*w, *h)) } else { None }) {
            self.screen = (w as u32, h as u32);
        }
        #[cfg(feature = "mods")]
        if p.new_files {
            layer_mods();
        }
        let (at, work) = (cursor_at(&p.cursor, self.pointer), Work { from: self.work_from, took: self.work_from.elapsed(), sent: Instant::now() });
        !self.link.quit.load(Ordering::SeqCst) && self.tx.send((p, at, work)).is_ok()
    }
    fn wait_active(&mut self) -> bool {
        // a close request from the taskbar reaches a window with no focus: the game runs a frame to take it
        while self.link.idle.load(Ordering::SeqCst) && !self.link.quit.load(Ordering::SeqCst) && self.link.closes.load(Ordering::SeqCst) == 0 {
            std::thread::sleep(Duration::from_millis(5));
        }
        !self.link.quit.load(Ordering::SeqCst)
    }
    fn realtime(&self) -> bool {
        self.realtime
    }
    fn player(&self) -> bool {
        !self.headless
    }
    fn paced(&mut self) {
        self.work_from = Instant::now();
    }
    fn display_size(&self) -> (i32, i32) {
        (self.size.0 as i32, self.size.1 as i32)
    }
    fn music(&mut self) -> Option<Box<dyn MusicPlayer>> {
        if self.headless {
            return None;
        }
        let m = self.link.music.get_or_init(music::open).clone();
        Some(Box::new(music::Music(m)))
    }
    fn status(&mut self, text: Option<&str>) {
        *self.link.notice.lock().unwrap() = text.unwrap_or_default().to_string();
        if self.headless {
            // with no window, on the standard output, where a test can see it
            println!("status: {}", text.unwrap_or("(none)"));
        } else {
            *self.link.status.lock().unwrap() = Some(text.map(str::to_string));
        }
    }
}

/// A mod's file of the session as the drawing's reader of the game's files takes it.
#[cfg(feature = "mods")]
struct Shared(files::vfs::ModFile);

#[cfg(feature = "mods")]
impl btm_raster::vfs::ModData for Shared {
    fn bytes(self: Arc<Self>) -> Option<Arc<Vec<u8>>> {
        self.0.clone().bytes().map_err(|why| eprintln!("{why}")).ok()
    }
}

/// Gives the drawing the active session's files, for the next mount.
#[cfg(feature = "mods")]
fn layer_mods() {
    btm_raster::vfs::set_mod_files(engine_core::mods::session::view_files().into_iter().map(|(p, f)| (p, Arc::new(Shared(f)) as btm_raster::vfs::ModFile)).collect());
    btm_raster::vfs::set_hidden(engine_core::mods::session::hidden());
}

/// A script's `wait` line: `wait phase N` (the menus' session is in phase N, menu.rs), `wait started` (the match is fixed or
/// played), `wait seats N` (N seats of the lobby are taken by people), `wait computers N` (N by computer players), `wait found N` (Select Connection lists exactly N games of the local network), `wait file PATH` (the file exists), `wait ms N`. It gives up after two minutes; the test then finds what is missing.
fn wait_for(line: &str) {
    let w: Vec<&str> = line.split_whitespace().collect();
    let (what, arg) = (w.get(1).copied().unwrap_or(""), w.get(2..).map(|v| v.join(" ")).unwrap_or_default());
    if what == "ms" {
        std::thread::sleep(Duration::from_millis(arg.parse().unwrap_or(0)));
        return;
    }
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(120) {
        let rec = engine_core::play::netlobby::with(|b| b.state()).unwrap_or_default();
        let done = match what {
            "phase" => rec.get(1).map(|p| p.to_string()) == Some(arg.clone()),
            // the match is fixed: starting, or already in the match
            "started" => matches!(rec.get(1), Some(3) | Some(4)),
            "seats" => btm_netplay::menu::taken_seats(&rec) >= arg.parse().unwrap_or(99),
            "computers" => btm_netplay::menu::seats_of_kind(&rec, true) >= arg.parse().unwrap_or(99),
            // the list of Select Connection holds N games of the local network (exactly N)
            "found" => btm_netplay::menu::found_games(&rec) == arg.parse().unwrap_or(99),
            "file" => std::path::Path::new(&arg).exists(),
            _ => true,
        };
        if done {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    println!("wait: gave up waiting for {what} {arg}");
}

/// The cursor follows the pointer, unless the game has put it somewhere else than the pointer it was told (a mouse-scroll
/// holds it at the centre of the screen).
fn cursor_at(line: &str, pointer: Option<(i32, i32)>) -> CursorAt {
    let mut xy = line.split(' ').skip(2).map(|v| v.parse().unwrap_or(0));
    let (x, y) = (xy.next().unwrap_or(0), xy.next().unwrap_or(0));
    if pointer == Some((x, y)) {
        CursorAt::Pointer
    } else {
        CursorAt::Fixed(x, y)
    }
}

/// The system's clipboard, for the menus' invite and reply codes (a file stands for it when `BTM_CLIPBOARD_FILE` names one).
struct Clip;

impl btm_netplay::menu::Clipboard for Clip {
    fn get(&mut self) -> Option<String> {
        host_window::clipboard::get()
    }
    fn set(&mut self, text: &str) -> bool {
        host_window::clipboard::set(text)
    }
}

const MIN_SIZE: (u32, u32) = (640, 480);
const MAX_SIZE: (u32, u32) = (3840, 2160);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Size {
    Native,
    Pixels(u32, u32),
}

fn parse_size(s: &str) -> Result<Size, String> {
    if s == "native" {
        return Ok(Size::Native);
    }
    let (w, h) = s
        .split_once('x')
        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
        .ok_or("needs WxH or native")?;
    if !(MIN_SIZE.0..=MAX_SIZE.0).contains(&w) || !(MIN_SIZE.1..=MAX_SIZE.1).contains(&h) {
        return Err(format!("{s} is outside 640x480 to 3840x2160"));
    }
    Ok(Size::Pixels(w, h))
}

struct Args {
    game: String,
    size: Size,
    fullscreen: bool,
    whole_steps: bool,
    keep_running: bool,
    fps: bool,
    fast_card: bool,
    #[cfg(feature = "gpu-renderer")]
    gpu_renderer: bool,
    #[cfg(feature = "gpu-renderer")]
    sharp_units: bool,
    #[cfg(feature = "gpu-renderer")]
    mod_shaders: bool,
    /// The least pictures a second that battles are shown with, or 0 for the game's own frames.
    #[cfg(all(feature = "gpu-renderer", feature = "mods"))]
    pictures: u32,
    headless: bool,
    realtime: bool,
    script: Option<String>,
    /// The text of the match a headless run plays alone, with no menus.
    scenario: Option<String>,
    /// The file the game's own settings and the campaign's progress are kept in, if any.
    player_settings: Option<std::path::PathBuf>,
    shots: String,
    frames: u32,
    /// a match between people: `--host` or `--join`
    net: Option<btm_netplay::Args>,
    /// where the record, a desync's dump and the player's name go (`--net-out`)
    net_out: String,
    tick_ms: u64,
    map: Option<String>,
    sides: Vec<String>,
    teams: Vec<u8>,
    colors: Vec<u8>,
    ai: Vec<u8>,
    player_colors: String,
    computers: String,
    commander_death: u32,
    options: btm_netplay::MatchOptions,
    #[cfg(feature = "mods")]
    mods: engine_core::mods::input::LaunchArgs,
    /// Start with the mods' costs shown, and write them when a match ends.
    #[cfg(feature = "mods")]
    mod_costs: bool,
    /// Write a line for each applied change of the match.
    #[cfg(feature = "mods")]
    log_changes: bool,
}

fn args(argv: Vec<String>, default_config: Option<&std::path::Path>) -> Result<Args, String> {
    let mut a = Args {
        game: String::new(),
        size: config::DEFAULT_SIZE,
        fullscreen: false,
        whole_steps: false,
        keep_running: false,
        fps: false,
        fast_card: false,
        #[cfg(feature = "gpu-renderer")]
        gpu_renderer: false,
        #[cfg(feature = "gpu-renderer")]
        sharp_units: false,
        #[cfg(feature = "gpu-renderer")]
        mod_shaders: false,
        #[cfg(all(feature = "gpu-renderer", feature = "mods"))]
        pictures: 0,
        headless: false,
        realtime: false,
        script: None,
        scenario: None,
        player_settings: None,
        shots: ".".into(),
        frames: 600,
        net: None,
        net_out: String::new(),
        tick_ms: 33,
        map: None,
        sides: Vec::new(),
        teams: Vec::new(),
        colors: Vec::new(),
        ai: Vec::new(),
        player_colors: String::new(),
        computers: String::new(),
        commander_death: 1,
        options: Default::default(),
        #[cfg(feature = "mods")]
        mods: Default::default(),
        #[cfg(feature = "mods")]
        mod_costs: false,
        #[cfg(feature = "mods")]
        log_changes: false,
    };
    let mut n = btm_netplay::Args::new();
    n.out = NET_OUT.into();
    // a person at the host's terminal starts the match: the lobby stays open until then
    n.auto_start = false;
    let mut flags = config::Layer::default();
    let mut config_file: Option<String> = None;
    let mut it = argv.into_iter().peekable();
    while let Some(k) = it.next() {
        // `--join` may stand with no code: it is then asked for on the terminal
        if k == "--join" {
            n.join = Some(match it.peek() {
                Some(x) if !x.starts_with("--") && x != "-c" => it.next().unwrap_or_default(),
                _ => String::new(),
            });
            continue;
        }
        #[cfg(feature = "mods")]
        if engine_core::mods::input::LaunchArgs::FLAGS.contains(&k.as_str()) {
            a.mods.take(&k, it.next().as_deref())?;
            continue;
        }
        #[cfg(feature = "mods")]
        if mods::COMMANDS.contains(&k.as_str()) {
            return Err(format!("{k} goes before anything else"));
        }
        if config::COMMANDS.contains(&k.as_str()) {
            return Err(format!("{k} goes alone, before anything else"));
        }
        if flags.take_switch(&k) || flags.take_choice(&k, || it.next())? {
            continue;
        }
        let mut v = || it.next().ok_or(format!("{k} needs a value"));
        let num = |s: String| s.parse::<u64>().map_err(|_| format!("{s} is not a number"));
        match k.as_str() {
            "--host" => n.host = true,
            "--map" => a.map = Some(v()?),
            "--scenario" => n.scenario = Some(v()?),
            "--players" => n.players = num(v()?)? as usize,
            "--sides" => a.sides = v()?.split(',').map(|s| s.trim().to_uppercase()).collect(),
            "--teams" => a.teams = btm_netplay::seat_numbers(&k, &v()?)?,
            "--colors" => a.colors = btm_netplay::seat_numbers(&k, &v()?)?,
            "--ai" => a.ai = btm_netplay::seat_numbers(&k, &v()?)?,
            "--player-colors" => a.player_colors = v()?,
            "--computers" => a.computers = v()?,
            "--commander-death" => a.commander_death = num(v()?)? as u32,
            "--lan" => n.lan = true,
            "--advertise" => n.advertise = Some(v()?.parse().map_err(|_| "--advertise takes an IPv4 address")?),
            "--stun" => n.stun.push(v()?),
            "--no-stun" => n.no_stun = true,
            "--port" => n.port = num(v()?)?.min(65535) as u16,
            "--name" => n.name = v()?,
            "--slot" => n.slot = num(v()?)?.min(200) as u8,
            "--net-out" => n.out = v()?,
            "--secret" => match v()?.as_str() {
                "-" => n.secret_stdin = true,
                s => n.secret = Some(btm_netplay::secret_of(s)?),
            },
            "--tick-ms" => {
                n.tick_ms = num(v()?)?.max(1);
                a.tick_ms = n.tick_ms;
            }
            "--auto-start" => n.auto_start = true,
            "--delay" => n.delay = num(v()?)?.min(60) as u32,
            "--game" => flags.game_dir = Some(v()?),
            "--size" => flags.size = Some(parse_size(&v()?).map_err(|e| format!("--size {e}"))?),
            "-c" | "--config" => config_file = Some(v()?),
            "--headless" => a.headless = true,
            "--player-settings" => a.player_settings = Some(v()?.into()),
            "--realtime" => a.realtime = true,
            "--script" => a.script = Some(v()?),
            "--shots" => a.shots = v()?,
            "--frames" => a.frames = v()?.parse().map_err(|_| "--frames needs a number")?,
            #[cfg(feature = "mods")]
            "--mod-costs" => a.mod_costs = true,
            #[cfg(feature = "mods")]
            "--log-changes" => a.log_changes = true,
            k if btm_netplay::take_session_flag(&mut n, k, &mut v)? => {}
            k if a.options.take(k, &mut v)? => {}
            _ => return Err(format!("unknown argument {k}")),
        }
    }
    btm_netplay::check_session_flags(&n)?;
    flags.game_dir = flags.game_dir.or_else(|| std::env::var("TA_DIR").ok().filter(|d| !d.is_empty()));
    // a scripted run plays the same whatever the user's own settings are
    let default_config = default_config.filter(|_| !a.headless);
    a.player_settings = a.player_settings.take().or_else(|| default_config.map(|p| p.with_file_name(player::NAME)));
    let given_config = config_file.as_deref().map(std::path::Path::new);
    let set = flags.over(config::load(given_config, default_config)?);
    a.game = set.game_dir.ok_or_else(|| {
        let last = given_config.or(default_config).map_or("name a settings file with --config".to_string(), |p| format!("set game_dir in {}", p.display()));
        format!("no game directory given: use --game DIR, set TA_DIR, or {last}")
    })?;
    a.size = set.size.unwrap_or(a.size);
    a.fullscreen = set.fullscreen.unwrap_or(a.fullscreen);
    a.whole_steps = set.whole_steps.unwrap_or(a.whole_steps);
    a.keep_running = set.keep_running.unwrap_or(a.keep_running);
    a.fps = set.fps.unwrap_or(a.fps);
    a.fast_card = set.graphics_card == Some(config::FAST_CARD);
    #[cfg(feature = "gpu-renderer")]
    {
        a.gpu_renderer = set.gpu_renderer.unwrap_or(a.gpu_renderer);
        a.sharp_units = set.sharp_units.unwrap_or(a.sharp_units);
        a.mod_shaders = set.mod_shaders.unwrap_or(a.mod_shaders);
        #[cfg(feature = "mods")]
        if a.gpu_renderer {
            a.pictures = config::pictures(set.frame_rate);
        }
    }
    a.net_out = n.out.clone();
    check_net_flags(&a, &n)?;
    if !std::path::Path::new(&a.game).is_dir() {
        return Err(format!("no game directory {}", a.game));
    }
    if n.host || n.join.is_some() {
        if n.host && n.join.is_some() {
            return Err("--host and --join are two different things".into());
        }
        if n.host && n.scenario.is_none() {
            // the match the host's flags describe: people in the first slots, a side each. The lobby makes it again for the people
            // present when the host starts it
            let map = a.map.clone().ok_or("--host needs --map NAME or --scenario FILE")?;
            let mut g = btm_netplay::Generated::new(&map, n.players, &a.sides, a.commander_death, None)?;
            g.set_seats(&a.teams, &a.colors, &a.ai)?;
            g.set_player_colors(&a.player_colors)?;
            g.set_computers(&a.computers)?;
            g.set_options(&a.options);
            g.check_host_slot(n.slot)?;
            n.scenario_text = Some(g.full_text());
            n.generate = Some(g);
        }
        n.game = a.game.clone();
        #[cfg(feature = "mods")]
        {
            n.mods = a.mods.clone();
        }
        a.net = Some(n);
    } else if let Some(path) = &n.scenario {
        if !a.headless {
            return Err("--scenario is for --host or --headless".into());
        }
        a.scenario = Some(std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?);
    }
    Ok(a)
}

const NET_OUT: &str = "btm-net";

/// The `--net-out` folder of a run with `--host` or `--join`, found before the arguments are parsed so that an argument error
/// still leaves its reason there.
fn net_out_of(argv: &[String]) -> Option<String> {
    if !argv.iter().any(|k| k == "--host" || k == "--join") {
        return None;
    }
    let given = argv.iter().rposition(|k| k == "--net-out").and_then(|i| argv.get(i + 1));
    Some(given.map_or(NET_OUT, |d| d.as_str()).to_string())
}

/// What the flags of a match between people allow together, before anything is read.
fn check_net_flags(a: &Args, n: &btm_netplay::Args) -> Result<(), String> {
    let seats = !(a.teams.is_empty() && a.colors.is_empty() && a.ai.is_empty() && a.player_colors.is_empty() && a.computers.is_empty());
    if seats && (!n.host || a.map.is_none() || n.scenario.is_some()) {
        return Err("--teams, --colors, --ai, --player-colors and --computers are for --host --map".into());
    }
    if !a.options.is_empty() && (!n.host || a.map.is_none() || n.scenario.is_some()) {
        return Err(format!("{} are for --host --map", btm_netplay::MatchOptions::FLAGS));
    }
    if n.secret_stdin && !n.host {
        return Err("--secret - is for --host: a guest reads its invite code from stdin".into());
    }
    if n.host && !(2..=10).contains(&n.players) {
        return Err("--players is 2 to 10".into());
    }
    Ok(())
}

fn read_script(path: &str) -> Result<Vec<(u32, String)>, String> {
    let t = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    t.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let (f, rest) = l.split_once(' ').ok_or(format!("bad script line: {l}"))?;
            Ok((f.parse().map_err(|_| format!("bad script line: {l}"))?, rest.to_string()))
        })
        .collect()
}

/// Writes what a frame's operations show, a line for each layer and thing.
fn scene(dir: &str, frame: u32, p: &live::Packet) -> Result<(), String> {
    use std::fmt::Write as _;
    let mut out = String::new();
    if let Some(s) = &p.scene {
        let _ = writeln!(out, "{:?}", s.view);
        for (l, ops) in &s.layers {
            let _ = writeln!(out, "{l:?} {ops:?}");
            for t in s.things.iter().filter(|t| ops.contains(&t.ops.start)) {
                let [x, y, z] = t.at.map(|c| c as f32 / 65536.0);
                let _ = write!(out, "  {:?} {:?} id {:x} at {x:.1} {y:.1} {z:.1}", t.kind, t.ops, t.id);
                for (name, v) in [("of", t.of), ("unit", t.unit)] {
                    let _ = v.map(|v| write!(out, " {name} {v}"));
                }
                let _ = t.from.map(|f| write!(out, " from {:?}", f.map(|c| c >> 16)));
                let _ = writeln!(out, "{}{}", if t.shadow { " shadow" } else { "" }, if t.seen { "" } else { " unseen" });
            }
        }
    }
    let path = std::path::Path::new(dir).join(format!("scene-{frame:05}.txt"));
    std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&path, out)).map_err(|e| format!("{}: {e}", path.display()))
}

fn shot(dir: &str, frame: u32, (w, h): (u32, u32), rgb: &[u8]) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let f = std::fs::File::create(format!("{dir}/frame-{frame:05}.png")).map_err(|e| e.to_string())?;
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().and_then(|mut w| w.write_image_data(rgb)).map_err(|e| e.to_string())
}

/// Has the frames drawn on the adapter when that is asked for; the rasteriser draws them where the adapter cannot.
#[cfg(feature = "gpu-renderer")]
fn use_gpu(d: &mut Drawer, device: Result<(host_window::render::Adapter, host_window::render::Device, host_window::render::Queue), String>, mod_shaders: bool) {
    use host_window::render::GpuRenderer;
    let made = device.and_then(|(adapter, device, queue)| match GpuRenderer::refusal(&adapter) {
        None => match host_window::gpu::own_errors(|| GpuRenderer::new(device, queue, &d.palette)) {
            (g, None) => Ok((g, adapter)),
            (_, Some(why)) => Err(why),
        },
        Some(why) => Err(match host_window::gpu::faster_than(&adapter) {
            Some(fast) => format!("{why}; --graphics-card fast has btm try {fast}"),
            None => why,
        }),
    });
    match made {
        Ok((mut g, adapter)) => {
            if mod_shaders {
                eprintln!("btm-playtest: the shaders of mods run on {}", adapter.get_info().name);
                if let Some(fast) = host_window::gpu::faster_than(&adapter) {
                    eprintln!("btm-playtest: if they are slow there, --graphics-card fast has btm try {fast}");
                }
                g.allow_shaders();
            }
            d.gpu = Some(g);
        }
        Err(e) => eprintln!("btm-playtest: warning: no GPU renderer: {e}"),
    }
}

fn headless(a: &Args, rx: Receiver<Sent>, script: &[(u32, String)]) -> Result<(), String> {
    let mut d = Drawer::new(&a.game).ok_or("the game directory has no palettes/PALETTE.PAL")?;
    #[cfg(feature = "gpu-renderer")]
    if a.gpu_renderer {
        use_gpu(&mut d, host_window::render::windowless(), a.mod_shaders);
        // no window needs the device
        if let Some(why) = host_window::gpu::take_failure().filter(|_| d.gpu.take().is_some()) {
            eprintln!("btm-playtest: warning: no GPU renderer: {why}");
        }
    }
    // test knob: how many times the frame's size the GPU renderer draws
    #[cfg(feature = "gpu-renderer")]
    let scale = std::env::var("BTM_GPU_SCALE").ok().and_then(|s| s.parse().ok());
    // test knob: how many pictures each frame of a battle is shown in, where the player has more than the game's; the time that each
    // takes until the adapter has finished it is printed, and a shot is taken of each
    #[cfg(feature = "gpu-renderer")]
    let pictures = std::env::var("BTM_SMOOTH").ok().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    #[cfg(feature = "gpu-renderer")]
    let mut took: [Vec<[f64; 2]>; 2] = Default::default();
    let t0 = Instant::now();
    let (mut drawing, mut worst) = (Duration::ZERO, Duration::ZERO);
    let mut n = 0;
    // every frame's times in a file, for measuring (docs/performance.md)
    let mut times = match std::env::var_os("BTM_FRAME_TIMES") {
        Some(path) => {
            let file = std::fs::File::create(&path).map_err(|e| format!("BTM_FRAME_TIMES: {}: {e}", std::path::Path::new(&path).display()))?;
            Some(frametimes::FrameTimes::new(std::io::BufWriter::new(file)))
        }
        None => None,
    };
    while let Ok((mut p, _, work)) = rx.recv() {
        let received = Instant::now();
        #[cfg(feature = "gpu-renderer")]
        let on_adapter = d.gpu.is_some();
        #[cfg(feature = "gpu-renderer")]
        let parts = if p.rate > 0 { pictures } else { 0 };
        let t = Instant::now();
        #[allow(unused_mut)]
        let mut shown = d.draw(
            &mut p,
            #[cfg(feature = "gpu-renderer")]
            draw::OnGpu { scale, left: 1.0 - 1.0 / parts.max(1) as f64, ..Default::default() },
        );
        #[cfg(feature = "gpu-renderer")]
        let own_time = t.elapsed().as_secs_f64() * 1e3;
        #[cfg(feature = "gpu-renderer")]
        for k in 0..parts {
            let t = Instant::now();
            if k > 0 {
                shown = d.again(1.0 - (k + 1) as f64 / parts as f64, None).ok_or("a frame's view can't be drawn again")?;
            }
            let Some(g) = &d.gpu else { break };
            let own = t.elapsed();
            g.poll(true);
            if k > 0 {
                took[1].push([own, t.elapsed()].map(|t| t.as_secs_f64() * 1e3));
            }
            if script.iter().any(|(f, t)| *f == p.frame && t == "shot") {
                if let Shown::Drawn(f) = &shown {
                    let rgb = g.read_shown().chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]).collect::<Vec<_>>();
                    shot(&a.shots, p.frame * 100 + k, (f.texture.width(), f.texture.height()), &rgb)?;
                }
            }
        }
        #[cfg(feature = "gpu-renderer")]
        if parts > 0 {
            took[0].push([own_time, t.elapsed().as_secs_f64() * 1e3 - took[1].iter().rev().take(parts as usize - 1).map(|t| t[1]).sum::<f64>()]);
        }
        drawing += t.elapsed();
        worst = worst.max(t.elapsed());
        if let Some(times) = times.as_mut() {
            times.frame((p.frame, p.tick, p.steps), work.took, t.elapsed(), received, p.ops.len()).map_err(|e| format!("BTM_FRAME_TIMES: {e}"))?;
        }
        // the window's code looks for it when there is a window
        #[cfg(feature = "gpu-renderer")]
        if let Some(why) = host_window::gpu::take_failure().filter(|_| on_adapter) {
            return Err(format!("the graphics adapter is lost: {why}"));
        }
        n = p.frame;
        for s in &p.sounds {
            println!("frame {n} sound {s}");
        }
        if script.iter().any(|(f, t)| *f == n && t == "shot") {
            println!("shot of frame {n}, tick {}", p.tick);
            let (size, rgb) = match &shown {
                Shown::Indexes(pix) => (d.size(), draw::rgb(pix, d.size().0, &d.palette, d.players.as_ref())),
                #[cfg(feature = "gpu-renderer")]
                Shown::Drawn(f) => {
                    let (rgba, error) = host_window::gpu::own_errors(|| d.gpu.as_ref().map(|g| g.read_shown()).unwrap_or_default());
                    if let Some(why) = error.or_else(host_window::gpu::take_failure) {
                        return Err(format!("no shot of frame {n}: {why}"));
                    }
                    ((f.texture.width(), f.texture.height()), rgba.chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]).collect())
                }
            };
            shot(&a.shots, n, size, &rgb)?;
        }
        if script.iter().any(|(f, t)| *f == n && t == "scene") {
            scene(&a.shots, n, &p)?;
        }
        if n >= a.frames {
            break;
        }
    }
    #[cfg(feature = "gpu-renderer")]
    for (of, what) in took.iter_mut().zip(["frames, finished", "pictures between them, sent and finished"]) {
        for (k, name) in ["sent", "finished"].into_iter().enumerate() {
            if of.len() < 2 {
                continue;
            }
            of.sort_by(|a, b| a[k].total_cmp(&b[k]));
            println!("{what}: {name} in {:.2} ms, 1 of 100 over {:.2}, at most {:.2} ({})", of[of.len() / 2][k], of[of.len() * 99 / 100][k], of[of.len() - 1][k], of.len());
        }
    }
    println!("{n} frames in {:?}; drawing {:?}, worst frame {worst:?}", t0.elapsed(), drawing);
    if let Some(times) = times {
        println!("{}", times.finish().map_err(|e| format!("BTM_FRAME_TIMES: {e}"))?);
    }
    Ok(())
}

const VK_RETURN: u32 = 13;
/// The game takes no press from F9 (code 234).
const VK_F9: u32 = 120;

/// The window's events into the game's queues, but for Alt+Enter and F9, which the play-test takes, and a close request, which
/// the game's next frame takes (`Link::closes`). False: the window is gone. `switching`: the Enter of an Alt+Enter is down.
fn take_events(link: &Link, keep_running: bool, switching: &mut bool, fps: &mut Fps) -> bool {
    let mut e = hi::HostEvent::default();
    while unsafe { host_event_next(&mut e) } == 1 {
        let mut q = link.queues.lock().unwrap();
        match e.kind {
            hi::EVENT_CLOSE => {
                link.closes.fetch_add(1, Ordering::SeqCst);
            }
            hi::EVENT_DESTROY => return false,
            hi::EVENT_FOCUS if e.a == 0 => {
                q.release_keys();
                fps.held = false;
            }
            hi::EVENT_SYS_KEY_DOWN if e.a == VK_RETURN => {
                if !std::mem::replace(switching, true) {
                    host_window::winsys::toggle_fullscreen();
                }
            }
            hi::EVENT_KEY_UP | hi::EVENT_SYS_KEY_UP if e.a == VK_RETURN && *switching => *switching = false,
            hi::EVENT_KEY_DOWN if e.a == VK_F9 => {
                if !std::mem::replace(&mut fps.held, true) {
                    fps.toggle();
                }
            }
            hi::EVENT_KEY_UP if e.a == VK_F9 => fps.held = false,
            hi::EVENT_KEY_DOWN | hi::EVENT_SYS_KEY_DOWN => q.push(1, e.a as i32, 0),
            hi::EVENT_KEY_UP | hi::EVENT_SYS_KEY_UP => q.push(2, e.a as i32, 0),
            hi::EVENT_CHAR => q.push(3, e.a as i32, 0),
            hi::EVENT_MOUSE_MOVE => {
                *lock(&link.pointer) = Some((e.x, e.y));
                q.push(4, e.x, e.y)
            }
            hi::EVENT_LBUTTON_DOWN => q.push(5, e.x, e.y),
            hi::EVENT_LBUTTON_UP => q.push(6, e.x, e.y),
            hi::EVENT_RBUTTON_DOWN => q.push(7, e.x, e.y),
            hi::EVENT_RBUTTON_UP => q.push(8, e.x, e.y),
            hi::EVENT_WHEEL => q.push(client_kind::WHEEL, e.a as i32, 0),
            hi::EVENT_MBUTTON_DOWN => q.push(client_kind::MIDDLE_DOWN, 0, 0),
            hi::EVENT_MBUTTON_UP => q.push(client_kind::MIDDLE_UP, 0, 0),
            _ => {}
        }
    }
    let idle = !keep_running && host_window_has_focus() == 0;
    link.idle.store(idle, Ordering::SeqCst);
    if let Some(m) = link.music.get() {
        let mut m = lock(m);
        m.set_focus(!idle);
        m.tick();
    }
    true
}

/// Opens the window and gives the size the matches are shown at.
fn open_window(a: &Args) -> Result<(u32, u32), String> {
    // A window or screen that is not a whole multiple of 640 by 480 shows the menus filled to it, filtered, as a display
    // stretches a full-screen 640x480 mode, and not at a smaller whole step with a border (btm#180).
    host_window::keys::set_fill(!a.whole_steps);
    unsafe {
        let title = std::ffi::CString::new(TITLE).unwrap_or_default();
        host_window_open(title.as_ptr(), 640, 480, 0);
        host_display_mode_set(640, 480, 0, std::ptr::null());
    }
    if a.fullscreen {
        host_window::winsys::set_fullscreen(true);
    }
    match a.size {
        Size::Pixels(w, h) => Ok((w, h)),
        Size::Native => {
            let (w, h) = host_window::winsys::monitor_size().ok_or("--size native: no monitor")?;
            Ok((w.clamp(MIN_SIZE.0, MAX_SIZE.0), h.clamp(MIN_SIZE.1, MAX_SIZE.1)))
        }
    }
}

/// A frame ready to be shown.
struct Drawn {
    shown: Shown,
    view: Option<draw::View>,
    players: Option<host_window::display::Players>,
    palette: Vec<u8>,
    size: (u32, u32),
    cursor: Vec<(i32, i32, u8)>,
    cursor_at: CursorAt,
    sounds: Vec<String>,
    client_sounds: Vec<engine_core::play::client_sound::SoundOrder>,
    map: Option<String>,
    /// It is a picture between two frames of the game.
    between: bool,
    /// The scroll it shows, where that can differ from the game's.
    scroll: Option<(i32, i32)>,
    /// The game's work on the frame, and the drawing so far.
    game: Duration,
    draw: Duration,
}

/// The frame-rate counter for the GPU renderer's next frame, whose pixels are out of the window's thread's reach.
#[cfg(feature = "gpu-renderer")]
type Counter = Arc<Mutex<Option<([i32; 2], btm_raster::formats::Picture)>>>;

/// What draws the game's frames for the window.
struct Artist<'a> {
    d: Drawer,
    #[cfg_attr(not(feature = "mods"), allow(dead_code))]
    game: &'a str,
    #[cfg(feature = "gpu-renderer")]
    on_gpu: Option<Counter>,
    #[cfg(feature = "gpu-renderer")]
    sharp: bool,
    #[cfg(feature = "gpu-renderer")]
    pointer: Arc<Mutex<Option<(i32, i32)>>>,
    counts: host_window::cursor::FrameCounts,
    /// The cursor of the last frame, for the pictures after it.
    cursor: (Vec<(i32, i32, u8)>, CursorAt),
    tx: SyncSender<Drawn>,
}

impl Artist<'_> {
    /// Draws a frame, with `left` of the way from the one before it to go.
    fn frame(&mut self, (mut p, cursor_at, work): Sent, #[cfg(feature = "gpu-renderer")] left: f64) -> Drawn {
        // the window's sounds are of the mods' files too
        #[cfg(feature = "mods")]
        if p.new_files {
            host_window::requests::set_game_dir(std::path::Path::new(self.game));
            sounds::set_table(self.game);
        }
        let t = Instant::now();
        let shown = self.d.draw(
            &mut p,
            #[cfg(feature = "gpu-renderer")]
            draw::OnGpu {
                scale: self.sharp.then(|| host_window::winsys::shown_scale(self.d.size())),
                overlay: self.on_gpu.as_ref().and_then(|c| lock(c).clone()).map(|(at, p)| (at, std::rc::Rc::new(p))),
                left,
                pointer: *lock(&self.pointer),
            },
        );
        let picture = p.cursor.split(' ').nth(1).unwrap_or("-");
        self.cursor = (host_window::cursor::cursor_sprite(&mut self.d.r, &mut self.counts, picture, now_ms()), cursor_at);
        let drawn = self.drawn(shown, t);
        Drawn { sounds: p.sounds, client_sounds: p.client_sounds, map: p.map, game: work.took, between: false, ..drawn }
    }

    /// Draws the last frame's view again, a little further on the way to it.
    #[cfg(feature = "gpu-renderer")]
    fn again(&mut self, left: f64) -> Option<Drawn> {
        let t = Instant::now();
        let pointer = *lock(&self.pointer);
        let shown = self.d.again(left, pointer)?;
        Some(self.drawn(shown, t))
    }

    fn drawn(&mut self, shown: Shown, t: Instant) -> Drawn {
        #[cfg(feature = "gpu-renderer")]
        let scroll = self.d.scroll;
        #[cfg(not(feature = "gpu-renderer"))]
        let scroll = None;
        let (cursor, cursor_at) = self.cursor.clone();
        let (d, none) = (&mut self.d, Duration::ZERO);
        Drawn { shown, view: d.view.take(), players: d.players.take(), palette: d.palette.clone(), size: d.size(), cursor, cursor_at, sounds: Vec::new(), client_sounds: Vec::new(), map: None, between: true, scroll, game: none, draw: t.elapsed() }
    }
}

/// Draws the game's frames until either end hangs up.
fn draw_frames(
    game: &str,
    #[cfg(feature = "gpu-renderer")] on_gpu: Option<Counter>,
    #[cfg(feature = "gpu-renderer")] (sharp, mod_shaders): (bool, bool),
    #[cfg(feature = "gpu-renderer")] pointer: Arc<Mutex<Option<(i32, i32)>>>,
    rx: Receiver<Sent>,
    tx: SyncSender<Drawn>,
) -> Result<(), String> {
    #[cfg_attr(not(feature = "gpu-renderer"), allow(unused_mut))]
    let mut d = Drawer::new(game).ok_or("the game directory has no palettes/PALETTE.PAL")?;
    #[cfg(feature = "gpu-renderer")]
    if on_gpu.is_some() {
        use_gpu(&mut d, host_window::winsys::device().ok_or("the window is closed".into()), mod_shaders);
    }
    let mut artist = Artist {
        d,
        game,
        #[cfg(feature = "gpu-renderer")]
        on_gpu,
        #[cfg(feature = "gpu-renderer")]
        sharp,
        #[cfg(feature = "gpu-renderer")]
        pointer,
        counts: Default::default(),
        cursor: (Vec::new(), CursorAt::Pointer),
        tx,
    };
    #[cfg(feature = "gpu-renderer")]
    let mut waiting = VecDeque::new();
    loop {
        #[cfg(feature = "gpu-renderer")]
        let sent = waiting.pop_front().or_else(|| rx.recv().ok());
        #[cfg(not(feature = "gpu-renderer"))]
        let sent = rx.recv().ok();
        let Some(sent) = sent else { return Ok(()) };
        #[cfg(feature = "gpu-renderer")]
        if sent.0.rate > 0 && artist.d.gpu.is_some() {
            waiting.push_front(sent);
            match smooth_frames(&mut artist, &rx, waiting) {
                Some(left) => waiting = left,
                None => return Ok(()),
            }
            continue;
        }
        let drawn = artist.frame(
            sent,
            #[cfg(feature = "gpu-renderer")]
            0.0,
        );
        if artist.tx.send(drawn).is_err() {
            return Ok(());
        }
    }
}

/// Draws the frames of a battle that the player has shown at more pictures a second than the game's, those that came first, until one comes
/// that isn't to be. Gives that one and what came after it, or nothing when either end hung up.
#[cfg(feature = "gpu-renderer")]
fn smooth_frames(artist: &mut Artist, rx: &Receiver<Sent>, came: VecDeque<Sent>) -> Option<VecDeque<Sent>> {
    let (give, given) = sync_channel(1);
    let (tell, told) = std::sync::mpsc::channel();
    let tx = artist.tx.clone();
    // the scope ends when all that was drawn is given
    std::thread::scope(|s| {
        s.spawn(move || give_in_time(given, tx, tell));
        draw_smooth(artist, rx, came, give, told)
    })
}

#[cfg(feature = "gpu-renderer")]
fn draw_smooth(artist: &mut Artist, rx: &Receiver<Sent>, came: VecDeque<Sent>, give: SyncSender<Given>, told: Receiver<smooth::Went>) -> Option<VecDeque<Sent>> {
    let mut pace = smooth::Pace::new();
    let mut waiting: VecDeque<(Instant, Sent)> = came.into_iter().map(|s| (pace.came(s.2.from, s.2.sent), s)).collect();
    // the frame that is shown, and what was left of the way to it in its last picture
    let mut shown: Option<(Instant, f64)> = None;
    let mut rate = 0;
    loop {
        rate = waiting.front().map_or(rate, |(_, s)| s.0.rate);
        let beat = host_window::winsys::beat();
        told.try_iter().for_each(|w| pace.went(&w, beat.every));
        let at = pace.next(beat, rate, Instant::now());
        let mut due = 0;
        for between in [false, true] {
            // a wait on the channel is as coarse as the system's timer, some 15 ms; a sleep isn't
            loop {
                // no more than one is ever early: where the drawing can't keep up, the game waits for it as it does without this
                while waiting.len() < 2 {
                    match rx.try_recv() {
                        Ok(s) => {
                            let start = pace.came(s.2.from, s.2.sent);
                            waiting.push_back((start, s));
                        }
                        Err(std::sync::mpsc::TryRecvError::Disconnected) if waiting.is_empty() => return None,
                        Err(_) => break,
                    }
                }
                let to = pace.starts(at, between).saturating_duration_since(Instant::now());
                if to.is_zero() {
                    break;
                }
                std::thread::sleep(to.min(Duration::from_millis(5)));
            }
            due = waiting.iter().take_while(|(start, s)| s.0.rate > 0 && pace.left(*start, at) < 1.0).count();
            if due > 0 {
                break;
            }
        }
        if waiting.front().is_some_and(|(_, s)| s.0.rate == 0) {
            return Some(waiting.into_iter().map(|(_, s)| s).collect());
        }
        let t = Instant::now();
        let mut drawn = None;
        for k in 0..due {
            let (start, s) = waiting.pop_front()?;
            // each is drawn, as the panels are drawn on from frame to frame
            let left = if k + 1 == due { pace.left(start, at).clamp(0.0, 1.0) } else { 0.0 };
            let before: Option<Drawn> = drawn.replace(artist.frame(s, left));
            if let Some(drawn) = before {
                give.send(Given { drawn, at: t, done: Box::new(|_| Instant::now()), went: None }).ok()?;
            }
            shown = Some((start, left));
        }
        if let Some((start, was)) = shown.filter(|_| due == 0) {
            if was > 0.0 {
                let left = pace.left(start, at).clamp(0.0, 1.0);
                drawn = artist.again(left);
                shown = Some((start, left));
            }
        }
        let Some(drawn) = drawn else {
            continue;
        };
        let Some(done) = artist.d.gpu.as_ref().map(|g| g.until_done()) else {
            // the adapter has failed, and the other renderer drew this one and draws all after it
            give.send(Given { drawn, at: t, done: Box::new(|_| Instant::now()), went: None }).ok()?;
            return Some(waiting.into_iter().map(|(_, s)| s).collect());
        };
        let drew = Instant::now();
        // two frames for one picture say nothing of what one takes
        let went = (due < 2).then_some((due == 0, t, drew));
        if give.send(Given { drawn, at, done: Box::new(done), went }).is_err() {
            return None;
        }
    }
}

/// A picture that the window is given at its time.
#[cfg(feature = "gpu-renderer")]
struct Given {
    drawn: Drawn,
    at: Instant,
    /// Waits until the adapter has finished it: the screen would show one that isn't later than the ones that are.
    done: Box<dyn FnOnce(Duration) -> Instant + Send>,
    /// Whether it is one between two frames, and when its drawing started and ended.
    went: Option<(bool, Instant, Instant)>,
}

/// Gives the window each picture at its time, apart from the drawing, so that the next one is drawn while the adapter finishes this one.
#[cfg(feature = "gpu-renderer")]
fn give_in_time(given: Receiver<Given>, tx: SyncSender<Drawn>, tell: std::sync::mpsc::Sender<smooth::Went>) {
    for g in given {
        let done = (g.done)(Duration::from_millis(60));
        std::thread::sleep(g.at.saturating_duration_since(Instant::now()));
        let over = g.at.elapsed().as_secs_f64();
        if tx.send(g.drawn).is_err() {
            return;
        }
        if let Some((between, from, drawn)) = g.went {
            let _ = tell.send(smooth::Went { between, from, drawn, done, over });
        }
    }
}

/// The window gives the wheel and the middle button while the active session has script mods: a match joined from the menus
/// has a session of its own.
#[cfg(feature = "mods")]
fn follow_session() {
    host_window::winsys::set_scripts(engine_core::play::client::wanted());
}

/// `own`: the size the matches are shown at.
fn windowed(a: &Args, rx: Receiver<Sent>, link: &Link, own: (u32, u32)) -> Result<(), String> {
    let n = sounds::set_table(&a.game);
    eprintln!("{n} sounds");
    let mut scripts = sounds::Player::default();
    let mut size = MIN_SIZE;
    let mut scaled = false;
    link.queues.lock().unwrap().resize(size);
    let mut switching = false;
    let mut fps = Fps::new(a.fps);
    let (tx, drawn) = sync_channel(1);
    let game = a.game.clone();
    // Apart from the window's thread, so that the cursor moves while a frame is drawn.
    #[cfg(feature = "gpu-renderer")]
    let counter = a.gpu_renderer.then(Counter::default);
    #[cfg(feature = "gpu-renderer")]
    let for_drawer = counter.clone();
    #[cfg(feature = "gpu-renderer")]
    let how = (a.sharp_units, a.mod_shaders);
    #[cfg(feature = "gpu-renderer")]
    let pointer = link.pointer.clone();
    let drawer = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || {
            draw_frames(
                &game,
                #[cfg(feature = "gpu-renderer")]
                for_drawer,
                #[cfg(feature = "gpu-renderer")]
                how,
                #[cfg(feature = "gpu-renderer")]
                pointer,
                rx,
                tx,
            )
        })
       .map_err(|e| e.to_string())?;
    loop {
        #[cfg(feature = "mods")]
        follow_session();
        if host_pump_events(0) == 0 || !take_events(link, a.keep_running, &mut switching, &mut fps) {
            return Ok(());
        }
        // the state of a match between people (paused, waiting) in the title, and the plain title when there is none
        if let Some(t) = link.status.lock().unwrap().take() {
            host_window::winsys::set_title(&match t {
                Some(t) => format!("{TITLE} - {t}"),
                None => TITLE.to_string(),
            });
        }
        let mut f = match drawn.recv_timeout(Duration::from_millis(3)) {
            Ok(f) => f,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => return drawer.join().unwrap_or_else(|_| Err("the drawing thread panicked".into())),
        };
        lock(&link.queues).shown = f.scroll;
        if let Some(m) = &f.map {
            host_window::requests::set_map(m);
        }
        let has_view = match &f.shown {
            Shown::Indexes(_) => f.view.is_some(),
            #[cfg(feature = "gpu-renderer")]
            Shown::Drawn(frame) => frame.view.is_some(),
        };
        let is_scaled = has_view && f.size != own;
        if (f.size, is_scaled) != (size, scaled) {
            (size, scaled) = (f.size, is_scaled);
            host_window::keys::set_scaled(scaled);
            host_window::winsys::resize_frame(size.0, size.1);
            link.queues.lock().unwrap().resize(size);
        }
        f.sounds.iter().for_each(|s| sounds::play(s));
        f.client_sounds.iter().for_each(|s| scripts.follow(s));
        // The counter shows the readings before this frame: presenting it is part of what it counts.
        let t = match f.shown {
            Shown::Indexes(mut pix) => {
                fps.draw(&mut pix, f.players.as_mut(), f.size, &f.palette);
                let t = Instant::now();
                let under = f.view.take().map(|v| v.under(&pix, f.players.as_mut(), f.size));
                host_window::listplayer::present_over(&pix, &f.palette, f.cursor, f.cursor_at, under, f.players);
                t
            }
            #[cfg(feature = "gpu-renderer")]
            Shown::Drawn(frame) => {
                let t = Instant::now();
                host_window::listplayer::present_drawn(frame, &f.palette, f.cursor, f.cursor_at);
                t
            }
        };
        if f.between {
            fps.between(Instant::now(), f.draw + t.elapsed());
        } else {
            fps.frame(Instant::now(), f.game, f.draw + t.elapsed());
        }
        #[cfg(feature = "gpu-renderer")]
        if let Some(c) = &counter {
            *lock(c) = fps.picture(f.size, &f.palette).map(|(w, h, pix)| {
                let p = btm_raster::formats::Picture { w: w as i32, h: h as i32, pix, ..Default::default() };
                ([f.size.0 as i32 - p.w, 0], p)
            });
        }
        lock(&audio().mixer).frame_drawn(now_ms());
    }
}

/// The exit status (section 5.1 of docs/multiplayer-implementation.md): 0 with no match between people.
fn run(argv: Vec<String>) -> Result<i32, String> {
    let a = args(argv, config::default_path().as_deref()).map_err(|e| if e.starts_with("mods: ") { e } else { format!("{e}\n{USAGE}") })?;
    if a.fast_card {
        host_window::gpu::prefer_fast();
    }
    // the multiplayer build of the presentation module (docs/multiplayer-implementation.md, 10.2): its menus host and join matches between
    // people through the network side installed here; with --host or --join the match needs no menus, and only its notice is installed, below
    engine_core::play::machine::use_presentation_mp(true);
    #[cfg(feature = "mods")]
    {
        use engine_core::mods::{author, session};
        author::set_costs(a.mod_costs);
        author::set_changes(a.log_changes);
        session::set_launch(a.mods.clone());
        if a.net.is_none() {
            session::activate(Some(session::start(&a.mods, None, None)?));
        }
    }
    #[cfg(all(feature = "gpu-renderer", feature = "mods"))]
    engine_core::play::client::set_frame_rate(a.pictures);
    if a.net.is_none() {
        let mut lobby = btm_netplay::menu::MenuLobby::new(&a.game, &a.net_out, Box::new(Clip));
        lobby.tick_ms = a.tick_ms;
        engine_core::play::netlobby::install(Box::new(lobby));
    }
    if let Some(file) = &a.player_settings {
        engine_core::play::settings::install(Box::new(player::File::open(file.clone())));
    }
    // a match between people: the join comes first, before a window is opened, so that a code that fails says so at once
    let net = match &a.net {
        Some(n) => match btm_netplay::connect(n)? {
            btm_netplay::Start::Connected(c) => Some(c),
            // `connect` said why, on stderr and in lockstep.txt
            btm_netplay::Start::Failed(_) => return Ok(btm_netplay::Outcome::NotStarted.code()),
        },
        None => None,
    };
    let script = a.script.as_deref().map(read_script).transpose()?;
    btm_raster::vfs::HPI_LIMIT.store(usize::MAX, Ordering::Relaxed);
    #[cfg(feature = "mods")]
    layer_mods();
    let size = match a.size {
        _ if !a.headless => open_window(&a)?,
        Size::Pixels(w, h) => (w, h),
        Size::Native => return Err("the size native, from --size or the settings file, needs a window: give --size WxH".into()),
    };
    if !a.headless {
        // before the game's thread, which reads the music from it
        host_window::requests::set_game_dir(std::path::Path::new(&a.game));
    }
    let link = Arc::new(Link::default());
    if let Some(c) = &net {
        // no menus, but the match shows its notice ("paused by a player") as one the menus started does
        engine_core::play::netlobby::install(Box::new(btm_netplay::menu::MatchNotice::new(&c.shared, link.notice.clone())));
    }
    let (tx, rx) = sync_channel(1);
    let mut front = Front { link: link.clone(), tx, work_from: Instant::now(), pointer: None, screen: MIN_SIZE, script: if a.headless { Some(script.clone().unwrap_or_default()) } else { None }, realtime: !a.headless || a.realtime, size, headless: a.headless };
    let game = a.game.clone();
    // The core's modules call each other deeply through the interpreter.
    let sim = match net {
        None if a.scenario.is_some() => {
            let mut text = a.scenario.clone().unwrap_or_default();
            #[cfg(feature = "mods")]
            text.push_str(&engine_core::mods::session::host_lines(&a.mods, Some(&text))?);
            std::thread::Builder::new().stack_size(1 << 30).spawn(move || {
                let m = live::NetMatch { scenario: std::mem::take(&mut text), player_colors: Default::default(), hash_every: 30, dump_dir: None };
                let mut hook = alone::Alone::new();
                eprintln!("{}", live::run_match(&game, &mut front, &m, &mut hook)?);
                Ok(0)
            })
        }
        None => std::thread::Builder::new().stack_size(1 << 30).spawn(move || live::run(&game, &mut front).map(|_| 0)),
        Some(c) => {
            let out = a.net.as_ref().map(|n| n.out.clone()).unwrap_or_default();
            std::thread::Builder::new().stack_size(1 << 30).spawn(move || {
                use engine_core::play::lockstep_hook::Lockstep;
                let c = *c;
                let m = live::NetMatch { scenario: format!("{}local_player {}\n", c.shared, c.slot), player_colors: c.player_colors, hash_every: c.hash_every, dump_dir: Some(out.clone()) };
                let mut hook = c.hook;
                let why = live::run_match(&game, &mut front, &m, &mut hook)?;
                let msg = format!("lockstep: {why}; {}", hook.status());
                eprintln!("{msg}");
                btm_netplay::write_reason(&out, &msg);
                if why.starts_with("the match is over after tick") {
                    btm_netplay::forget_rejoin(&out);
                }
                // a decided match ended normally, though the host may have gone silent before this player closed the score screen
                let outcome = match hook.outcome() {
                    btm_netplay::Outcome::Lost if why.starts_with("the match is over after tick") => btm_netplay::Outcome::Ended,
                    o => o,
                };
                drop(hook);
                let _ = c.net.join();
                Ok(outcome.code())
            })
        }
    }
    .map_err(|e| e.to_string())?;
    let shown = if a.headless { headless(&a, rx, &script.unwrap_or_default()) } else { windowed(&a, rx, &link, size) };
    link.quit.store(true, Ordering::SeqCst);
    let played = sim.join().unwrap_or_else(|_| Err("the game's thread panicked".into()));
    // the program closes in a room of the menus: the others are told at once (a host's guests that it closed the game, a guest's
    // host that its seat is free), and the goodbyes are given a moment to go out
    let in_room = engine_core::play::netlobby::with(|l| matches!(l.state().get(1), Some(1..=3))).unwrap_or(false);
    if in_room {
        engine_core::play::netlobby::with(|l| l.act(11, 0, 0, &[]));
        std::thread::sleep(Duration::from_millis(300));
    }
    let code = shown.and(played)?;
    #[cfg(feature = "mods")]
    if code == 0 && a.headless && engine_core::mods::author::failed() {
        eprintln!("mods: a script raised an error");
        return Ok(btm_netplay::Outcome::Error.code());
    }
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cursor_follows_the_pointer_unless_the_game_moves_it() {
        let line = "cursor anims/cursors.gaf:cursornormal 320 240";
        assert_eq!(cursor_at(line, Some((320, 240))), CursorAt::Pointer);
        assert_eq!(cursor_at(line, Some((10, 20))), CursorAt::Fixed(320, 240));
        assert_eq!(cursor_at(line, None), CursorAt::Fixed(320, 240));
    }

    fn front(link: &Arc<Link>) -> (Front, Receiver<Sent>) {
        let (tx, rx) = sync_channel(1);
        let f = Front { link: link.clone(), tx, work_from: Instant::now(), pointer: None, screen: MIN_SIZE, script: None, realtime: false, size: (640, 480), headless: false };
        (f, rx)
    }

    #[test]
    fn a_close_request_in_a_battle_is_the_modules_and_elsewhere_ends_the_session() {
        use live::Front as _;
        let link = Arc::new(Link::default());
        let (mut f, _rx) = front(&link);
        link.closes.store(2, Ordering::SeqCst);
        let close = FInput { kind: 11, a: 0, b: 0 };
        assert_eq!(f.input(1, true), vec![close, close]);
        assert!(!link.quit.load(Ordering::SeqCst));
        assert_eq!(f.input(2, true), vec![]);
        link.closes.store(1, Ordering::SeqCst);
        assert_eq!(f.input(3, false), vec![]);
        assert!(link.quit.load(Ordering::SeqCst));
    }

    fn keys(q: &mut Queues) -> Vec<(i32, i32)> {
        q.keys.drain(..).map(|e| (e.kind, e.a)).collect()
    }

    fn mouse(q: &mut Queues) -> Vec<i32> {
        std::iter::from_fn(|| q.take_mouse()).map(|e| e.kind).collect()
    }

    #[test]
    fn the_wheel_takes_no_place_among_the_buttons() {
        let mut q = Queues::default();
        for _ in 0..30 {
            q.push(client_kind::WHEEL, 1, 0);
        }
        q.push(client_kind::WHEEL, -2, 0);
        q.push(5, 1, 1);
        q.push(6, 1, 1);
        assert_eq!(q.take_wheel(), Some(FInput { kind: client_kind::WHEEL, a: 28, b: 0 }));
        assert_eq!(q.take_wheel(), None);
        assert_eq!(mouse(&mut q), [5, 6]);
    }

    #[test]
    fn a_mouse_event_keeps_its_place_when_the_screen_takes_another_size() {
        use live::Front as _;
        let link = Arc::new(Link::default());
        let (mut f, _rx) = front(&link);
        let push = |x, y| {
            let mut q = link.queues.lock().unwrap();
            q.resize((1920, 1080));
            q.push(5, x, y);
            q.push(client_kind::WHEEL, 3, 0);
        };
        push(960, 1079);
        // the game has changed its size, and the window not yet
        f.screen = (1280, 720);
        assert_eq!(f.input(1, true), [FInput { kind: 5, a: 640, b: 719 }, FInput { kind: client_kind::WHEEL, a: 3, b: 0 }]);
        push(960, 540);
        link.queues.lock().unwrap().resize((1280, 720));
        assert_eq!(f.input(2, true)[0], FInput { kind: 5, a: 640, b: 360 });
        assert_eq!(f.pointer, Some((640, 360)));
    }

    #[test]
    fn a_full_queue_takes_the_release_of_a_held_button() {
        let mut q = Queues::default();
        q.push(7, 1, 1);
        for _ in 0..9 {
            q.push(5, 1, 1);
            q.push(6, 1, 1);
        }
        q.push(8, 1, 1);
        // a press is dropped, and its release with it
        q.push(5, 1, 1);
        q.push(6, 1, 1);
        let all = mouse(&mut q);
        assert_eq!((all.len(), all.last()), (20, Some(&8)));
    }

    #[test]
    fn only_a_mouse_event_moves_the_pointer() {
        use live::Front as _;
        let link = Arc::new(Link::default());
        let (mut f, _rx) = front(&link);
        for (kind, a, b) in [(5, 30, 40), (client_kind::MIDDLE_DOWN, 0, 0), (client_kind::MIDDLE_UP, 0, 0), (client_kind::WHEEL, 3, 0)] {
            link.queues.lock().unwrap().push(kind, a, b);
            assert_eq!(f.input(1, true), [FInput { kind, a, b }]);
            assert_eq!(f.pointer, Some((30, 40)));
        }
    }

    #[cfg(feature = "mods")]
    #[test]
    fn the_window_follows_the_active_session() {
        use engine_core::mods::session::{activate, ScriptMod, Session};
        let given = || {
            follow_session();
            host_window::winsys::scripts()
        };
        assert!(!given());
        activate(Some(Session { script_mods: vec![ScriptMod::default()], ..Default::default() }));
        assert!(given());
        activate(None);
        assert!(!given());
    }

    #[test]
    fn a_button_event_keeps_the_scroll_that_was_shown_as_it_came() {
        let mut q = Queues { shown: Some((10, 20)), ..Default::default() };
        q.push(5, 1, 1);
        q.push(4, 2, 2);
        q.shown = Some((30, 40));
        q.push(6, 3, 3);
        q.shown = None;
        q.push(7, 4, 4);
        let taken: Vec<_> = std::iter::from_fn(|| q.take_mouse().map(|e| (e.kind, q.saw.pop_front().flatten()))).collect();
        assert_eq!(taken, [(5, Some((10, 20))), (6, Some((30, 40))), (7, None), (4, None)]);
        assert!(q.saw.is_empty());
    }

    #[test]
    fn a_focus_loss_sends_the_keys_the_game_holds_up() {
        // Alt+Tab: Alt goes down in the window, its release is in another window.
        let mut q = Queues::default();
        q.push(1, 18, 0);
        q.push(1, 65, 0);
        q.push(3, 97, 0);
        q.push(2, 65, 0);
        keys(&mut q);
        q.release_keys();
        assert_eq!(keys(&mut q), vec![(2, 18)]);
        q.release_keys();
        assert_eq!(keys(&mut q), vec![]);
    }

    #[test]
    fn a_full_queue_takes_the_release_of_a_held_key() {
        // Ctrl goes down, the queue fills (a held key), and Ctrl comes up: the release is queued past the limit.
        let mut q = Queues::default();
        q.push(1, 17, 0);
        for _ in 0..28 {
            q.push(3, 61, 0);
        }
        q.push(2, 17, 0);
        assert_eq!(q.keys.len(), 30);
        assert_eq!(q.keys.back().map(|e| (e.kind, e.a)), Some((2, 17)));
        assert!(q.down.is_empty());
        // A second release of it, a key-up of a key the game never got down and a key-down are still held to the limit.
        q.push(2, 17, 0);
        q.push(2, 65, 0);
        q.push(1, 66, 0);
        assert_eq!(q.keys.len(), 30);
    }

    #[test]
    fn a_focus_loss_on_a_full_queue_sends_every_release() {
        let mut q = Queues::default();
        q.push(1, 16, 0);
        q.push(1, 18, 0);
        for _ in 0..27 {
            q.push(3, 61, 0);
        }
        q.release_keys();
        assert_eq!(q.keys.len(), 31);
        assert!(q.down.is_empty());
        let tail: Vec<_> = q.keys.iter().skip(29).map(|e| (e.kind, e.a)).collect();
        assert_eq!(tail, vec![(2, 16), (2, 18)]);
    }

    fn ka(v: Vec<FInput>) -> Vec<(i32, i32)> {
        v.into_iter().map(|e| (e.kind, e.a)).collect()
    }

    #[test]
    fn a_typed_letter_is_one_frame_and_a_release_takes_none() {
        let mut q = Queues::default();
        for (k, a) in [(1, 65), (3, 97), (2, 65), (1, 83), (3, 115), (2, 83)] {
            q.push(k, a, 0);
        }
        assert_eq!(ka(q.take_keys()), vec![(1, 65), (3, 97)]);
        assert_eq!(ka(q.take_keys()), vec![(2, 65), (1, 83), (3, 115)]);
        assert_eq!(ka(q.take_keys()), vec![(2, 83)]);
        assert_eq!(ka(q.take_keys()), vec![]);
    }

    #[test]
    fn a_held_key_makes_one_press_a_frame() {
        // Auto-repeat of the ` key: a key-down and a character each time.
        let mut q = Queues::default();
        for _ in 0..10 {
            q.push(1, 192, 0);
            q.push(3, 96, 0);
        }
        for _ in 0..10 {
            assert_eq!(ka(q.take_keys()), vec![(1, 192), (3, 96)]);
        }
        assert!(q.keys.is_empty());
    }

    #[test]
    fn with_ctrl_or_alt_the_key_down_is_the_press() {
        let mut q = Queues::default();
        for (k, a) in [(1, 17), (1, 65), (3, 1), (2, 65), (2, 17), (1, 18), (1, 49), (2, 49), (2, 18), (1, 38)] {
            q.push(k, a, 0);
        }
        assert_eq!(ka(q.take_keys()), vec![(1, 17), (1, 65)]);
        assert_eq!(ka(q.take_keys()), vec![(3, 1)]);
        assert_eq!(ka(q.take_keys()), vec![(2, 65), (2, 17), (1, 18), (1, 49)]);
        assert_eq!(ka(q.take_keys()), vec![(2, 49), (2, 18), (1, 38)]);
    }

    #[test]
    fn a_click_does_not_wait_behind_moves() {
        let mut q = Queues::default();
        q.push(4, 10, 10);
        q.push(5, 12, 12);
        q.push(4, 13, 13);
        q.push(6, 14, 14);
        q.push(4, 15, 15);
        let mut frames = Vec::new();
        while let Some(e) = q.take_mouse() {
            frames.push((e.kind, e.a));
        }
        assert_eq!(frames, vec![(5, 12), (6, 14), (4, 15)]);
    }

    fn parse(s: &str) -> Result<Args, String> {
        let dir = std::env::temp_dir();
        args(format!("--game {} {s}", dir.display()).split_whitespace().map(str::to_string).collect(), None)
    }

    #[test]
    fn the_lobby_launches_a_host_with_its_seats_and_a_guest_on_its_port() {
        let a = parse("--host --port 4000 --advertise 127.0.0.1 --no-stun --secret - --map M --players 4 --sides ARM,CORE,ARM,CORE --teams 1,1,2,2 --colors 0,1,2,3 --ai 3 --commander-death 0 --auto-start --name A").unwrap();
        let n = a.net.unwrap();
        assert!(n.secret_stdin && n.secret.is_none() && n.auto_start && n.no_stun && n.port == 4000);
        let g = n.generate.unwrap();
        assert_eq!((g.sides.len(), g.teams, g.colors, g.ai), (4, vec![1, 1, 2, 2], vec![0, 1, 2, 3], vec![false, false, false, true]));
        assert!(n.scenario_text.unwrap().contains("player3.controller ai\n"));
        let n = parse("--join --port 4001 --no-stun --slot 2 --name B").unwrap().net.unwrap();
        assert_eq!((n.port, n.no_stun, n.slot, n.join.as_deref()), (4001, true, 2, Some("")));
        assert_eq!(parse("--host --map M --lan --secret 00ff00ff00").unwrap().net.unwrap().secret, Some(vec![0, 255, 0, 255, 0]));
        let n = parse("--host --map M --lan --mapping mapped --line-of-sight permanent --start-metal 5000").unwrap().net.unwrap();
        assert!(["mapping 0\n", "line_of_sight 0\n", "player1.metal 5000\n"].iter().all(|l| n.scenario_text.as_ref().unwrap().contains(l)));
        for bad in ["--mapping mapped", "--join --difficulty hard", "--host --scenario S --lan --start-energy 500", "--host --map M --lan --mapping 1", "--join --secret -", "--join --ai 1", "--host --scenario S --lan --teams 1,2", "--host --map M --colors 1,1", "--host --map M --ai 0", "--host --map M --secret 12", "--host --map M --players 4 --ai 3 --slot 3", "--host --map M --slot 1", "--host --scenario S --lan --players 0", "--host --scenario S --lan --players 1", "--host --scenario S --lan --players 11"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_networked_run_knows_its_net_out_before_parsing() {
        let v = |s: &str| s.split_whitespace().map(str::to_string).collect::<Vec<_>>();
        assert_eq!(net_out_of(&v("--host --map M --ai 0 --net-out D")).as_deref(), Some("D"));
        assert_eq!(net_out_of(&v("--net-out D --join")).as_deref(), Some("D"));
        assert_eq!(net_out_of(&v("--join CODE")).as_deref(), Some(NET_OUT));
        assert_eq!(net_out_of(&v("--net-out D --headless")), None);
    }

    #[test]
    fn a_flag_overrides_the_settings_file_and_a_scripted_run_reads_only_a_given_one() {
        let dir = std::env::temp_dir().join(format!("btm-playtest-config-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("c.toml");
        std::fs::write(&file, "size = \"800x600\"\nfullscreen = true\nfps = true\nnewer = 1\n").unwrap();
        let run = |s: &str, default: bool| {
            let mut v = vec!["--game".to_string(), dir.display().to_string()];
            v.extend(s.split_whitespace().map(|w| if w == "FILE" { file.display().to_string() } else { w.to_string() }));
            args(v, default.then_some(file.as_path())).map(|a| (a.size, a.fullscreen, a.fps))
        };
        let of_file = Ok((Size::Pixels(800, 600), true, true));
        let defaults = Ok((Size::Pixels(640, 480), false, false));
        assert_eq!(run("", true), of_file);
        assert_eq!(run("", false), defaults);
        assert_eq!(run("-c FILE", false), of_file);
        assert_eq!(run("--no-fullscreen --config FILE --size native", false), Ok((Size::Native, false, true)));
        assert_eq!(run("--headless", true), defaults);
        assert_eq!(run("--headless --config FILE", false), of_file);
        assert!(run("--config missing.toml", true).is_err());
        assert_eq!(run("--join -c FILE", false), of_file);
        assert!(run("--check-config", true).is_err());
        // the menus' settings are kept beside the settings file of the user's directory, whatever --config names, and by a scripted run
        // only where it is told
        let kept = |s: &str| {
            let mut v = vec!["--game".to_string(), dir.display().to_string()];
            v.extend(s.split_whitespace().map(|w| if w == "FILE" { file.display().to_string() } else { w.to_string() }));
            args(v, Some(&file)).unwrap().player_settings
        };
        let beside = Some(dir.join(player::NAME));
        assert_eq!((kept(""), kept("-c FILE")), (beside.clone(), beside));
        assert_eq!((kept("--headless"), kept("--headless -c FILE")), (None, None));
        assert_eq!(kept("--headless --player-settings p.bin"), Some("p.bin".into()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sizes() {
        assert_eq!(parse_size("1920x1080"), Ok(Size::Pixels(1920, 1080)));
        assert_eq!(parse_size("native"), Ok(Size::Native));
        for bad in ["", "1920", "x", "1920x", "639x480", "640x479", "3841x2160", "-800x600"] {
            assert!(parse_size(bad).is_err(), "{bad}");
        }
    }
}

fn main() {
    // before anything else, so that it needs no game directory
    if std::env::args().skip(1).any(|a| a == "--version") {
        print!("{}", btm_netplay::version_text("btm-playtest"));
        return;
    }
    let argv: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(feature = "mods")]
    if let Some(code) = mods::command(&argv) {
        std::process::exit(code);
    }
    if let Some(done) = config::command(&argv) {
        match done {
            Ok(text) => print!("{text}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(btm_netplay::Outcome::Error.code());
            }
        }
        return;
    }
    btm_netplay::install_crash_report();
    let net_out = net_out_of(&argv);
    #[cfg(feature = "mods")]
    let headless = argv.iter().any(|a| a == "--headless");
    let result = match &net_out {
        Some(out) => btm_netplay::clear_reason(out).and_then(|_| run(argv)),
        None => run(argv),
    };
    if let Some(out) = &net_out {
        btm_netplay::leave_reason(out, &result);
    }
    let code = result.unwrap_or_else(|e| {
        eprintln!("btm-playtest: {e}");
        // a player with a window sees no terminal; one who came from the lobby is told there
        #[cfg(feature = "mods")]
        if net_out.is_none() && !headless && e.starts_with(engine_core::play::run::NO_MAP) {
            // the sound stops and the window goes first: nothing draws it while the box is up
            if shared().audio.get().is_some() {
                close_program();
            }
            host_window::errorbox::show("btm", &e);
            std::process::exit(btm_netplay::Outcome::Error.code());
        }
        btm_netplay::Outcome::Error.code()
    });
    if shared().audio.get().is_some() {
        end_program(code);
    }
    std::process::exit(code);
}
