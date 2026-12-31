//! The live loop (engine-play.md 4.11): menus, a match paced by a clock, its end, and the menus again.
use super::super::client_sound::SoundOrder;
use super::super::present::display::LiveOp;
use super::super::routes::Module;
use super::super::savegame::{self, Saved, State, PRES_WINDOW};
use super::super::scene::Scene;
use super::super::run::setup_game_record;
use super::super::scenario;
use super::*;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

#[cfg(feature = "mods")]
#[path = "live_mods.rs"]
mod author;

/// What one `Frame` call drew and asked for.
pub struct Packet {
    pub frame: u32,
    pub tick: u32,
    pub steps: u32,
    pub ops: Vec<LiveOp>,
    /// What the operations show, in a frame of a battle played with client mods.
    pub scene: Option<Box<Scene>>,
    pub cursor: String,
    /// Lines of the sound log.
    pub sounds: Vec<String>,
    /// The map of a match that has just been loaded.
    pub map: Option<String>,
    /// By a player's colour, the red, green and blue that a client script (`specs/client-lua.md`, section 4.18) or the match's host shows it in.
    pub player_colors: [Option<[u8; 3]>; 10],
    /// The mods' files are other ones since the frame before (`crate::mods::session::view_files` and `hidden`).
    pub new_files: bool,
    /// The sounds the client scripts start and stop; each started one has its line in `sounds` too, of the kind `client_sound`.
    pub client_sounds: Vec<SoundOrder>,
    /// The least pictures a second that the player wants the battle shown with, or 0 for the frames alone, and the time in ticks that this
    /// frame has it at.
    pub rate: u32,
    pub time: f64,
}

pub trait Front {
    /// The input of the next frame (at most one mouse and one key event). `battle`: the frame has a view of a match not yet over, so a
    /// close request of the window is the module's, input kind 11; at any other time it ends the session (engine-play.md 4.11).
    fn input(&mut self, frame: u32, battle: bool) -> Vec<FInput>;
    /// False ends the session.
    fn present(&mut self, p: Packet) -> bool;
    /// Blocks while the window has no focus; false ends the session.
    fn wait_active(&mut self) -> bool;
    /// False runs as fast as it can, one tick a frame; a match between people waits for that tick (`play_net`).
    fn realtime(&self) -> bool;
    /// A player sits at it, so the client mods keep their texts in the player's own folder (`specs/client-lua.md`, section 4.3); false for a
    /// run by a script.
    fn player(&self) -> bool {
        false
    }
    /// The wait for the frame's thirtieth of a second is over: its work starts.
    fn paced(&mut self) {}
    /// The first value of the display size option, which the matches are shown at; the menus are 640 by 480.
    fn display_size(&self) -> (i32, i32) {
        (640, 480)
    }
    /// The state of a match between people, in a few words for the player ("paused by a player"), or None when there is nothing to
    /// say. Called when it changes; a front with nowhere to show it ignores it.
    fn status(&mut self, _text: Option<&str>) {}
    /// The session's music player, asked for before each `Load` of a presentation module: every call gives the same player, which the
    /// menus' machine and a match between people use in turn. None: nothing plays.
    fn music(&mut self) -> Option<Box<dyn present::MusicPlayer>> {
        None
    }
}

/// The input that asks the window to close (engine-play.md 4.11, "The input").
const INPUT_CLOSE: i32 = 11;

const UNIT: Duration = Duration::from_nanos(1_000_000_000 / 30);

/// The ticks a frame of a match between people runs when its machine isn't behind.
const TICKS_A_FRAME: u32 = 5;
/// The most it runs when it is: half a minute of the match, so that what a frame hands on stays bounded however fast the ticks are.
const TICKS_A_FRAME_BEHIND: u32 = 900;

/// The time a frame may spend on ticks beyond the first `TICKS_A_FRAME` (specs/engine-play.md, 4.11 "A machine that is behind"):
/// none below 2 s of held ticks (30 to the second), 30 ms from there, 100 ms from 10 s, and 200 ms for a newcomer.
fn tick_budget(held: u32, catching_up: bool) -> Option<Duration> {
    let ms = match held {
        _ if catching_up => 200,
        0..60 => return None,
        60..300 => 30,
        _ => 100,
    };
    Some(Duration::from_millis(ms))
}

/// Whether a frame that has run `steps` ticks in `spent` takes the next one it has.
fn takes_more(steps: u32, budget: Option<Duration>, spent: Duration) -> bool {
    steps < TICKS_A_FRAME || steps < TICKS_A_FRAME_BEHIND && budget.is_some_and(|b| spent < b)
}

/// A line of the sound log that ends a sound and starts none.
fn ends_sound(line: &str) -> bool {
    line.split(' ').nth(1).is_some_and(|kind| kind.starts_with("stop"))
}

/// The picture that says who looks at the screen has won or lost.
fn says_won_or_lost(op: &LiveOp) -> bool {
    matches!(op, LiveOp::Line(l) if l.contains("igtitles.gaf:igvictory") || l.contains("igtitles.gaf:igdefeat"))
}

#[cfg(test)]
#[test]
fn a_frame_takes_ticks_by_how_far_behind_it_is() {
    let ms = |n| Some(Duration::from_millis(n));
    for (held, catching_up, want) in [(0, false, None), (59, false, None), (60, false, ms(30)), (299, false, ms(30)), (300, false, ms(100)), (100_000, false, ms(100)), (0, true, ms(200)), (100_000, true, ms(200))] {
        assert_eq!(tick_budget(held, catching_up), want, "{held} held, catching up: {catching_up}");
    }
    let spent = |n| Duration::from_millis(n);
    // five whatever the time, and no more without a budget
    assert!(takes_more(4, None, spent(1000)) && !takes_more(5, None, spent(0)));
    assert!(takes_more(4, ms(30), spent(1000)));
    assert!(takes_more(5, ms(30), spent(29)) && !takes_more(5, ms(30), spent(30)));
    assert!(takes_more(TICKS_A_FRAME_BEHIND - 1, ms(200), spent(0)) && !takes_more(TICKS_A_FRAME_BEHIND, ms(200), spent(0)));
}

#[cfg(test)]
#[test]
fn only_a_line_that_ends_a_sound_is_kept_from_a_newcomers_ticks() {
    assert!(ends_sound("3 stop_all - - - - -") && ends_sound("3 stop_stream - - - - -"));
    assert!(!ends_sound("3 play stopwatch - - - -"));
}

struct Clock {
    start: Instant,
    last_frame: u64,
    last_pace: u64,
    owed: f32,
    streak: i16,
    /// It says when the match's ticks run. A session between people says that itself.
    paces: bool,
    /// The last frame's tick, and the time that it showed.
    shown: (u32, f64),
}

impl Clock {
    fn new() -> Clock {
        Clock { start: Instant::now(), last_frame: 0, last_pace: 0, owed: 0.0, streak: 0, paces: false, shown: (0, 0.0) }
    }

    /// The time, in ticks, that the frame after `tick` shows. At a speed that isn't whole ticks a frame, a part of the next tick has gone by,
    /// and what it does isn't known yet: such frames are a tick late, all of them. The time never goes back in a match.
    fn time(&mut self, tick: u32, speed: u16) -> f64 {
        let t = if self.paces && speed % 10 != 0 { tick as f64 + self.owed as f64 - 1.0 } else { tick as f64 };
        let (last, shown) = self.shown;
        let t = if tick < last { t } else { t.max(shown) };
        self.shown = (tick, t);
        t
    }

    fn units(&self) -> u64 {
        (self.start.elapsed().as_millis() as u64) * 30 / 1000
    }

    /// The frame meant for `from` starts at `to`: the clock moves with it, or a frame a little short would now and then have a
    /// `frameTime` of 0, and the one after it 2, which shows in the scrolling.
    fn shift(&mut self, from: Instant, to: Instant) {
        self.start = if to >= from { self.start + (to - from) } else { self.start.checked_sub(from - to).unwrap_or(self.start) };
    }

    fn ticks<C: AsContextMut<Data = Host>>(&mut self, c: &mut C) -> u32 {
        let now = self.units();
        let d = now - self.last_pace;
        self.last_pace = now;
        let h = host(c);
        let (s, game) = (h.g16(L::Game::effectiveGameSpeed), h.g16(L::Game::gameSpeed));
        let x = d as f64 * (s as f64 * 0.1) + self.owed as f64;
        let n = x.floor().max(0.0);
        self.owed = (x - n) as f32;
        if n > 5.0 {
            self.streak += 1;
            if self.streak > 10 {
                self.streak = 0;
                if s > 1 {
                    h.gw16(L::Game::effectiveGameSpeed, s - 1);
                }
            }
            return 5;
        }
        self.streak -= 1;
        if self.streak < -100 {
            self.streak = 0;
            if s < game {
                h.gw16(L::Game::effectiveGameSpeed, s + 1);
            }
        }
        n as u32
    }
}

#[cfg(test)]
#[test]
fn the_clock_moves_with_the_frames() {
    let ms = Duration::from_millis;
    let start = Instant::now() - ms(10_000);
    let mut c = Clock { start, ..Clock::new() };
    c.shift(start + ms(50), start + ms(52));
    assert_eq!(c.start, start + ms(2));
    c.shift(start + ms(50), start + ms(49));
    assert_eq!(c.start, start + ms(1));
}

#[cfg(test)]
#[test]
fn the_time_goes_on_evenly_at_any_speed() {
    let mut c = Clock { paces: true, ..Clock::new() };
    // half speed: a tick in every second frame
    let times = |c: &mut Clock, speed: u16, frames: &[(u32, f32)]| -> Vec<f64> {
        let one = |&(tick, owed): &(u32, f32)| {
            c.owed = owed;
            c.time(tick, speed)
        };
        frames.iter().map(one).collect()
    };
    assert_eq!(times(&mut c, 5, &[(9, 0.5), (10, 0.0), (10, 0.5), (11, 0.0)]), [8.5, 9.0, 9.5, 10.0]);
    // one and a half
    assert_eq!(times(&mut c, 15, &[(12, 0.5), (14, 0.0), (15, 0.5)]), [11.5, 13.0, 14.5]);
    // the game's own is a tick less late, and what is left of an odd speed doesn't count
    assert_eq!(times(&mut c, 10, &[(16, 0.5), (17, 0.5)]), [16.0, 17.0]);
    // back to half speed the picture stands for a frame or two, and doesn't go back
    assert_eq!(times(&mut c, 5, &[(18, 0.0), (18, 0.5), (19, 0.0)]), [17.0, 17.5, 18.0]);
    assert_eq!(times(&mut c, 10, &[(20, 0.0)]), [20.0]);
    assert_eq!(times(&mut c, 5, &[(20, 0.5), (21, 0.0), (21, 0.5)]), [20.0, 20.0, 20.5]);
    // another match, and one between people
    assert_eq!(times(&mut c, 10, &[(1, 0.0)]), [1.0]);
    c.paces = false;
    assert_eq!(times(&mut c, 15, &[(2, 0.5)]), [2.0]);
}

/// The session of a live match or of its menus.
fn live_sess(sc: &Scenario) -> Sess<'_> {
    let mut s = new_sess(sc);
    s.view.follow_pictures();
    s
}

/// The state before the first match, which each later match starts from. The presentation module's memory is not part of it.
struct Fresh {
    low: Vec<u8>,
    block: Vec<u8>,
    load: Vec<(u32, Vec<u8>)>,
    regions: Vec<u32>,
    speed: u16,
}

impl Fresh {
    fn take(h: &Host) -> Fresh {
        Fresh {
            low: h.mem.read(0, PRES_WINDOW.0 as usize),
            block: h.mem.read(BLOCK_BASE, (h.block_extent() - BLOCK_BASE) as usize),
            load: h.load_used().into_iter().map(|(a, n)| (a, h.mem.read(a, n as usize))).collect(),
            regions: h.mods.iter().map(|m| m.region).collect(),
            speed: h.g16(L::Game::gameSpeed),
        }
    }

    fn restore(&self, h: &mut Host) {
        // the block and the load region go back to what they held: the module's allocator, its load words, the queue and the arena are in them
        let used = h.load_used();
        // the two streams run on across matches: their words are in the block's head
        let streams = (h.head(crate::engine::HEAD_MAIN), h.head(crate::engine::HEAD_LOAD));
        h.mem.fill(h.block_more.0, h.block_more_used() as usize, 0);
        h.mem.fill(BLOCK_BASE, (h.block_extent() - BLOCK_BASE) as usize, 0);
        for (a, n) in used {
            h.mem.fill(a, n as usize, 0);
        }
        h.mem.write(0, &self.low);
        h.mem.write(BLOCK_BASE, &self.block);
        h.set_head(crate::engine::HEAD_MAIN, streams.0);
        h.set_head(crate::engine::HEAD_LOAD, streams.1);
        for (a, d) in &self.load {
            h.mem.write(*a, d);
        }
        for (m, r) in h.mods.iter_mut().zip(&self.regions) {
            m.region = *r;
        }
        h.sweet_memo.clear();
        h.pose_key.clear();
        h.tex_gafs.clear();
        h.collected.clear();
        for q in h.inbox.iter_mut() {
            q.clear();
        }
        h.set_game_tick(0);
    }
}

fn seed() -> u32 {
    let d = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
    d.as_secs() as u32 ^ d.subsec_nanos()
}

struct Live<'f, F: Front> {
    front: &'f mut F,
    clock: Clock,
    next: Instant,
    map: Option<String>,
    /// The last match between people was decided (not ended by a fault or by the player closing the window).
    decided: bool,
    /// The player left the last match between people by the exit question.
    left: bool,
    /// The session ends: the window was closed, or the player left a match for the desktop.
    closed: bool,
    /// The machine's first match has been loaded, and is the saved one where it came from a save.
    resumed: bool,
    /// Why the match of a saved game could not go on, for the menus that follow.
    not_loaded: Option<String>,
    #[cfg(feature = "mods")]
    author: author::Author,
    /// The match between a player and nobody else starts again, from this text.
    #[cfg(feature = "mods")]
    again: Option<String>,
    /// For the mixer with the next frame, before the scripts' own.
    sound_orders: Vec<SoundOrder>,
    /// The frames being drawn are of a newcomer's ticks, which are not heard.
    quiet: bool,
    /// This machine only watches the match between people.
    watching: bool,
    /// The window was asked to close in this match.
    close_asked: bool,
    /// Whether the net match's pauses dropped while catching up leave one of this machine's unmatched.
    pause_dropped: bool,
}

impl<'f, F: Front> Live<'f, F> {
    fn new(front: &'f mut F) -> Live<'f, F> {
        Live {
            front,
            clock: Clock::new(),
            next: Instant::now(),
            map: None,
            decided: false,
            left: false,
            closed: false,
            resumed: false,
            not_loaded: None,
            sound_orders: Vec::new(),
            quiet: false,
            watching: false,
            close_asked: false,
            pause_dropped: false,
            #[cfg(feature = "mods")]
            author: Default::default(),
            #[cfg(feature = "mods")]
            again: None,
        }
    }
}

/// How `Live::play` ended.
enum Played {
    /// The match is over.
    Over,
    /// The player left it for the menus.
    Left,
    /// The session ends.
    Quit,
    /// The match starts again, with the mods as their folders are now.
    #[cfg(feature = "mods")]
    Again(Box<crate::mods::reload::Renewed>),
    /// The player asked for a saved game.
    Load(Box<Saved>),
}

/// A match started at the menus, to be started again on another machine, or a saved game, whose match is started the same way.
#[derive(Clone)]
struct Again {
    rec: present::MatchRecord,
    game_seed: u32,
    /// The session's text, whose seeds the menus were loaded with.
    text: String,
    /// The presentation and its session, as the menus started the match.
    snap: Snap,
    /// The engine's words that the session before the match leaves in it.
    left: Left,
    /// The session's last frame.
    frame: u32,
    /// The saved game to go on from once the match is loaded: its state, the camera's place and the module's own bytes.
    saved: Option<Rc<Restored>>,
}

struct Restored {
    state: Option<State>,
    camera: (i32, i32),
    kept: Vec<u8>,
}

/// The words of the engine that a session's menus and matches hand on: the random streams, the speeds and the interface's options.
#[derive(Clone)]
struct Left {
    streams: (u32, u32),
    words: [u16; 3],
}

/// The interface's options at a session's start. A speed of 0 is the default one.
const UI_OPTIONS: u16 = 0x000c;
const LEFT_WORDS: [u32; 3] = [L::Game::gameSpeed, L::Game::effectiveGameSpeed, L::Game::uiOptionFlags];

impl Left {
    fn take(h: &Host) -> Left {
        Left { streams: (h.head(crate::engine::HEAD_MAIN), h.head(crate::engine::HEAD_LOAD)), words: LEFT_WORDS.map(|w| h.g16(w)) }
    }

    fn put(&self, h: &mut Host) {
        h.set_head(crate::engine::HEAD_MAIN, self.streams.0);
        h.set_head(crate::engine::HEAD_LOAD, self.streams.1);
        for (w, v) in LEFT_WORDS.into_iter().zip(self.words) {
            h.gw16(w, v);
        }
    }
}

impl Again {
    /// The match of a saved game, on another machine, from the presentation as it is in `snap`. `text`: this session's own.
    fn from_save(h: &Host, saved: Saved, text: String, snap: Snap, frame: u32) -> Again {
        let Saved { rec, game, camera, kept, .. } = saved;
        let (start, state) = game.unzip();
        let restored = Some(Rc::new(Restored { state, camera, kept }));
        match start {
            Some(s) => Again { rec, game_seed: s.game_seed, text: s.text, snap, left: Left { streams: s.streams, words: s.words }, frame, saved: restored },
            // a mission from its start: nothing of a match that the load left but the random streams
            None => Again { rec, game_seed: seed(), text, snap, left: Left { words: [0, 0, UI_OPTIONS], ..Left::take(h) }, frame, saved: restored },
        }
    }
}

/// The side the list of saved games names a match by: the player's, or the campaign's.
pub(crate) fn side_name(rec: &present::MatchRecord, campaign: Option<Vec<u8>>) -> String {
    let own = rec.players.get(rec.local_player.max(0) as usize).and_then(|p| p.side.clone());
    campaign.map(|c| c.iter().map(|b| *b as char).collect()).or(own).unwrap_or_default()
}

/// What the menus' frames ended with.
enum Menus {
    /// The module started a match (`StartMatch`).
    Start(present::MatchRecord),
    /// The host program's network side has fixed a match between people (netlobby.rs): it is played.
    Net(netlobby::NetStart),
    /// The module asked for a saved game (savegame.rs).
    Load(Box<Saved>),
}

enum Next {
    Go(present::FrameOutcome),
    Quit,
}

impl<F: Front> Live<'_, F> {
    /// Waits for the next thirtieth of a second.
    fn pace(&mut self) -> bool {
        if !self.front.wait_active() {
            return false;
        }
        self.wait_frame();
        true
    }

    /// The wait of `pace`, whether or not the window has the focus.
    fn wait_frame(&mut self) {
        if self.front.realtime() {
            let now = Instant::now();
            if now < self.next {
                std::thread::sleep(self.next - now);
            } else if now - self.next > UNIT * 3 {
                self.next = now;
            }
            self.next += UNIT;
        }
        self.front.paced();
    }

    fn frame<C: AsContextMut<Data = Host>>(&mut self, c: &mut C, s: &mut Sess, tick: u32, steps: u32, view: bool, ev: i32) -> Result<Next, String> {
        let now = self.clock.units();
        s.frame_time = if self.front.realtime() { now.saturating_sub(self.clock.last_frame).min(30) as i32 } else { 1 };
        self.clock.last_frame = now;
        #[allow(unused_mut)]
        let mut inputs = self.front.input(s.frame + 1, view && ev != 2);
        #[cfg(feature = "mods")]
        self.author.take(&mut inputs, view);
        self.close_asked |= inputs.iter().any(|e| e.kind == INPUT_CLOSE);
        s.pending_inputs.extend(inputs.into_iter().map(|e| (e, 0)));
        {
            let st = host(c).present.get_or_insert_with(Default::default);
            st.display.clear();
            st.sound.clear();
            st.ui.clear();
            st.commands.clear();
            st.scopes.clear();
        }
        let out = s.draw(c, tick, steps, view, ev)?;
        #[cfg(feature = "mods")]
        if view {
            crate::mods::author::draw(host(c));
        }
        #[cfg(feature = "mods")]
        let scene = super::super::client::scene::take(host(c));
        #[cfg(not(feature = "mods"))]
        let scene = None;
        let player_colors = present::shown_player_colors(host(c));
        let time = self.clock.time(tick, host(c).g16(L::Game::effectiveGameSpeed));
        #[cfg(feature = "mods")]
        let rate = if view { super::super::client::frame_rate(host(c)) } else { 0 };
        #[cfg(not(feature = "mods"))]
        let rate = 0;
        let st = host(c).present.get_or_insert_with(Default::default);
        let mut p = Packet {
            frame: s.frame,
            tick,
            steps,
            ops: st.disp.live.replace(Vec::new()).unwrap_or_default(),
            scene,
            cursor: st.disp.frame.cursor.clone(),
            sounds: std::mem::take(&mut st.sound),
            map: self.map.take(),
            player_colors,
            #[cfg(feature = "mods")]
            new_files: std::mem::take(&mut self.author.new_files),
            #[cfg(not(feature = "mods"))]
            new_files: false,
            client_sounds: std::mem::take(&mut self.sound_orders),
            rate,
            time,
        };
        #[cfg(feature = "mods")]
        {
            p.client_sounds.extend(super::super::client::sounds(host(c)));
        }
        if self.quiet {
            p.sounds.retain(|l| ends_sound(l));
            p.client_sounds.retain(|o| !matches!(o, SoundOrder::Play(_)));
        }
        if self.watching {
            p.ops.retain(|o| !says_won_or_lost(o));
        }
        if !self.front.present(p) {
            self.closed = true;
            return Ok(Next::Quit);
        }
        s.apply_requests(c, &out)?;
        Ok(Next::Go(out))
    }

    /// Frames with no match until the module starts one. None: the session ends.
    fn menus<C: AsContextMut<Data = Host>>(&mut self, c: &mut C, s: &mut Sess, tick: u32) -> Result<Option<Menus>, String> {
        loop {
            if !self.pace() {
                return Ok(None);
            }
            let Next::Go(out) = self.frame(c, s, tick, 0, false, 0)? else { return Ok(None) };
            for r in out.requests {
                if let Request::StartMatch(m) = r {
                    return Ok(Some(Menus::Start(m)));
                }
            }
            if let Some(saved) = host(c).saves.asked.take() {
                return Ok(Some(Menus::Load(saved)));
            }
            // a match between people the network side has fixed (only when a backend is installed: the multiplayer build)
            if let Some(Some(n)) = netlobby::with(|b| b.take_match()) {
                return Ok(Some(Menus::Net(n)));
            }
            if out.ret != 0 {
                return Ok(None);
            }
        }
    }

    /// Plays a loaded match until it is over or the player leaves it for the menus.
    /// `n`: the tick it is at, 0 but for a saved game.
    fn play<C: AsContextMut<Data = Host>>(&mut self, c: &mut C, sc: &Scenario, st: &Setup, s: &mut Sess, mut n: u32) -> Result<Played, String> {
        self.clock.last_pace = self.clock.units();
        self.clock.owed = 0.0;
        self.clock.streak = 0;
        self.clock.paces = self.front.realtime();
        loop {
            if !self.pace() {
                return Ok(Played::Quit);
            }
            #[cfg(feature = "mods")]
            if let Some(r) = self.author.follow(host(c), None) {
                return Ok(Played::Again(Box::new(r)));
            }
            let mut digest = Digest::unread();
            tick::drain(c, &mut digest, "outside");
            s.push_outside(c, Outside::Deferred);
            let steps = if s.paused {
                self.clock.last_pace = self.clock.units();
                0
            } else if self.front.realtime() {
                self.clock.ticks(c)
            } else {
                1
            };
            for _ in 0..steps {
                n += 1;
                let h = host(c);
                h.set_game_tick(n);
                h.in_tick = false;
                tick::before_step(c, sc, st.game_type, n);
                tick::logic(c, &mut digest).map_err(|e| err(c, e))?;
                tick::drain(c, &mut digest, "sharing");
                crate::play::lockstep::end_of_tick(c, n)?;
                let (recs, radar) = take_collected(c);
                let i = Cell::new(0usize);
                s.view.end_of_tick(c, n, &recs, &|_, _| {
                    let k = i.get();
                    i.set(k + 1);
                    radar.get(k).cloned().unwrap_or_default()
                });
            }
            let over = tick::match_over(host(c));
            let ev = if over {
                2
            } else if s.first_view && steps > 0 {
                1
            } else {
                0
            };
            // The first view has to be of a tick that has run.
            if s.first_view && steps == 0 {
                continue;
            }
            s.first_view = false;
            let Next::Go(out) = self.frame(c, s, n, steps, true, ev)? else { return Ok(Played::Quit) };
            if out.ret != 0 {
                return Ok(Played::Quit);
            }
            if let Some(saved) = host(c).saves.asked.take() {
                return Ok(Played::Load(saved));
            }
            let left = out.requests.iter().any(|r| matches!(r, Request::LeaveMatch));
            if over || left {
                removal::remove_match(c, &mut digest)?;
                s.push_outside(c, Outside::Removal);
                host(c).present.get_or_insert_with(Default::default).match_left();
                return Ok(if over { Played::Over } else { Played::Left });
            }
        }
    }
}

/// Mounts every archive: one `mount` takes ten `.hpi` files, and the campaign menu reads maps before the mission module mounts the rest.
pub fn mount_all(files: &mut files::vfs::GameFiles) {
    let mut n = 0;
    while files.mount().mounted.len() > n {
        n = files.archive_count();
    }
}

/// Plays a session against the game in `game` until the player quits. A match that starts again takes the session to another machine,
/// since its mods may have other modules and options.
pub fn run<F: Front>(game: &str, front: &mut F) -> Result<(), String> {
    let mut live = Live::new(front);
    let mut again: Option<Again> = None;
    loop {
        #[cfg(feature = "mods")]
        let same = again.clone();
        let mut m = match Machine::new_live() {
            // mods that can't be loaded don't end the session: the match goes on with those it had
            #[cfg(feature = "mods")]
            Err(e) if live.author.back(&e) => Machine::new_live()?,
            made => made?,
        };
        m.init_state();
        let from_save = again.as_ref().is_some_and(|a| a.saved.is_some());
        live.resumed = false;
        let r = session(&mut m.store, game, &mut live, again.take());
        // `CORE_PROFILE=1`: where the session's time went
        crate::play::run::print_profile(&mut m.store);
        // a saved game that can't go on leads to the menus, on a new machine, since this one has half a match
        let r = match r {
            Err(e) if from_save && !live.resumed => {
                eprintln!("saved games: {e}");
                live.not_loaded = Some(format!("This saved game can't be loaded: {e}."));
                continue;
            }
            r => r,
        };
        // nor do those with which the match can't be loaded
        #[cfg(feature = "mods")]
        let r = match r {
            Err(e) if same.is_some() && live.author.back(&e) => {
                again = same;
                continue;
            }
            r => r,
        };
        match r? {
            None => return Ok(()),
            next => again = next,
        }
    }
}

/// The session on one machine, from the menus or from a match that starts again. The match that does so after it; None: the player quit.
fn session<F: Front>(c: &mut crate::wasm::Store<Host>, game: &str, live: &mut Live<F>, again: Option<Again>) -> Result<Option<Again>, String> {
    let mut files = files::vfs::GameFiles::new(game);
    mount_all(&mut files);
    #[cfg(feature = "mods")]
    crate::mods::session::layer(&mut files)?;
    let text = match &again {
        Some(a) => a.text.clone(),
        None => format!("frontend 1\ngame_seed {}\ncrt_seed {}\nview_seed {}\nticks 1000\n", seed() >> 1, seed() >> 1, seed() >> 1),
    };
    let mut sc = scenario::parse("live", &text)?;
    sc.after_end = Some(1);
    {
        let h = host(c);
        h.files = Some(files);
        h.seed_stream(0, sc.crt_seed);
        h.gw16(L::Game::uiOptionFlags, UI_OPTIONS);
        h.saves.begin(game);
        h.saves.kept = again.as_ref().and_then(|a| a.saved.as_ref()).map_or(Vec::new(), |s| s.kept.clone());
        h.saves.why = live.not_loaded.take().unwrap_or_default();
    }
    setup::load_sides(c);
    setup::alloc_records(c)?;
    call_void(c, Module::Orders, "RegisterAllOrderTypes", &[]).map_err(|e| err(c, e))?;
    end_process_load(c);
    let fresh = Fresh::take(host(c));

    let sides = setup::load_sides(c);
    {
        let p = host(c).present.get_or_insert_with(Default::default);
        p.sides = sides.iter().map(|x| String::from_utf8_lossy(&x.name).into_owned()).collect();
        p.disp.live = Some(Vec::new());
        p.music = live.front.music();
        // what the match before played is over with it
        if let Some(m) = p.music.as_mut().filter(|_| again.is_some()) {
            m.stop();
        }
    }
    let (width, height) = live.front.display_size();
    let rec = LoadRecord { view_seed: sc.view_seed as i32, width, height, crt_seed: sc.crt_seed as i32, ..Default::default() };
    present::load(c, &rec)?;
    (live.clock, live.next) = (Clock::new(), Instant::now());
    let mut s = live_sess(&sc);
    let mut last_tick = 0;
    let mut played = false;
    let mut again = again;
    if let Some(a) = &again {
        s.restore(c, a.snap.clone());
        s.frame = a.frame;
        // the screen is as the menus had it, as after a match of a machine of its own
        if let Some(p) = host(c).present.as_mut() {
            p.disp.ensure();
            let (w, h) = (p.disp.surfaces[0].w, p.disp.surfaces[0].h);
            p.disp.target_create(b"screen", w, h);
        }
    }
    loop {
        let same = again.take();
        #[cfg(feature = "mods")]
        let mods = author::MenuMods::now();
        let menus = match &same {
            Some(a) => Some(Menus::Start(a.rec.clone())),
            None => live.menus(c, &mut s, last_tick)?,
        };
        let rec = match menus {
            None => return Ok(None),
            Some(Menus::Start(rec)) => {
                #[cfg(feature = "mods")]
                if same.is_none() {
                    mods.back();
                }
                rec
            }
            Some(Menus::Load(saved)) => {
                #[cfg(feature = "mods")]
                mods.back();
                let snap = s.snapshot(c);
                return Ok(Some(Again::from_save(host(c), *saved, text, snap, s.frame)));
            }
            Some(Menus::Net(n)) => {
                // a match between people, from the multiplayer build's menus: played by a machine of its own, made as `run_match`
                // makes one, so that it is the match every peer and the record's replay compute; this machine and its menus wait
                let mut hook = n.hook;
                let m = NetMatch { scenario: n.scenario, player_colors: n.player_colors, hash_every: n.hash_every, dump_dir: n.dump_dir };
                #[cfg(feature = "mods")]
                let other_files = mods.differ();
                #[cfg(feature = "mods")]
                {
                    live.author.new_files |= other_files;
                }
                let r = live.net_match(game, &m, hook.as_mut(), s.frame);
                #[cfg(feature = "mods")]
                {
                    mods.back();
                    live.author.new_files |= other_files;
                }
                let status = hook.status();
                // the hook says goodbye and the network thread ends before the backend is told
                drop(hook);
                // the menus' screen is back at the size this machine's module last made it (the match's machine made it the match's)
                if let Some(p) = host(c).present.as_mut() {
                    p.disp.ensure();
                    let (w, h) = (p.disp.surfaces[0].w, p.disp.surfaces[0].h);
                    p.disp.target_create(b"screen", w, h);
                }
                let (why, failed) = match &r {
                    Ok((why, frame)) => {
                        s.frame = *frame;
                        (format!("{why}; {status}"), !live.decided && !live.left)
                    }
                    Err(e) => (e.clone(), true),
                };
                eprintln!("lockstep: {why}");
                netlobby::with(|b| b.match_over(&why, failed));
                if live.closed {
                    return Ok(None);
                }
                continue;
            }
        };
        let mut msc = scenario_from_record(&sc, &rec);
        msc.game_seed = same.as_ref().map_or_else(seed, |a| a.game_seed);
        #[cfg(feature = "mods")]
        let snap = crate::mods::session::has_folders().then(|| s.snapshot(c));
        let mut map = msc.map.clone();
        let mut campaignside = None;
        if let (1, Some(camp)) = (rec.game_type, &rec.campaign) {
            let (name, file) = campaign_mission(host(c), camp, rec.los_type - 1).ok_or(format!("campaign {camp:?} has no mission number {}", rec.los_type))?;
            (msc.map, map) = (Some(name), Some(file));
            campaignside = Some(super::super::eslots_mission::campaign_side(c, camp.as_bytes()));
        }
        eprintln!("match: {:?}, {:?}, map {:?}", rec.campaign.as_deref().unwrap_or("skirmish"), msc.map.as_deref().unwrap_or(""), map.as_deref().unwrap_or(""));
        if played {
            fresh.restore(host(c));
        }
        played = true;
        if let Some(a) = &same {
            a.left.put(host(c));
        }
        let left = Left::take(host(c));
        let sides = setup::load_sides(c);
        if let Some(cs) = &campaignside {
            setup::menu_mission_sides(&mut msc.slots, &sides, cs.as_deref());
        }
        let mut st = setup::setup_match(c, &msc, sides)?;
        setup_game_record(c, &msc, &mut st)?;
        if st.game_type != 3 {
            host(c).gw16(L::Game::netGameFlags, 0x000c);
        }
        let speed = if fresh.speed == 0 { 10 } else { fresh.speed };
        if host(c).g16(L::Game::gameSpeed) == 0 {
            host(c).gw16(L::Game::gameSpeed, speed);
            host(c).gw16(L::Game::effectiveGameSpeed, speed);
        }
        host(c).collect = true;
        let mut digest = Digest::unread();
        load::load_match(c, &msc, &st, &mut digest)?;
        let saved = same.as_ref().and_then(|a| a.saved.clone());
        if let Some((state, camera)) = saved.as_ref().and_then(|s| Some((s.state.as_ref()?, s.camera))) {
            state.restore(c)?;
            savegame::record_radar(c)?;
            tick::drain(c, &mut digest, "load");
            host(c).saves.loaded = Some((state.tick, camera));
        }
        live.resumed = true;
        let from = host(c).tick;
        host(c).saves.running = Some(savegame::Running {
            start: savegame::Start { text: text.clone(), game_seed: msc.game_seed, streams: left.streams, words: left.words },
            rec: rec.clone(),
            summary: savegame::Summary { side: side_name(&rec, campaignside.flatten()), mission: msc.map.clone().unwrap_or_default(), map: map.clone().unwrap_or_default() },
        });
        host(c).present.get_or_insert_with(Default::default).match_started();
        let mut ms = live_sess(&msc);
        ms.frame = s.frame;
        #[cfg(feature = "mods")]
        super::super::client::begin_match(host(c), map.as_deref().unwrap_or(""), live.front.player());
        live.map = map;
        ms.push_outside(c, Outside::Load);
        for _ in 0..2 {
            if let Next::Quit = live.frame(c, &mut ms, 0, 0, false, 0)? {
                return Ok(None);
            }
        }
        #[cfg(feature = "mods")]
        {
            live.author.begin(true);
        }
        let ended = live.play(c, &msc, &st, &mut ms, from)?;
        {
            let s = &mut host(c).saves;
            (s.running, s.loaded) = (None, None);
            s.kept.clear();
        }
        #[cfg(feature = "mods")]
        {
            live.author.alone = false;
            crate::mods::author::tell_costs(host(c));
            crate::mods::author::forget(None);
        }
        match ended {
            Played::Over | Played::Left => {}
            Played::Quit => return Ok(None),
            #[cfg(feature = "mods")]
            Played::Again(r) => {
                live.author.enter(*r);
                eprintln!("mods: the match starts again");
                return Ok(snap.map(|snap| Again { rec, game_seed: msc.game_seed, text, snap, left, frame: ms.frame, saved: None }));
            }
            Played::Load(saved) => {
                live.sound_orders = vec![SoundOrder::StopAll];
                let snap = ms.snapshot(c);
                return Ok(Some(Again::from_save(host(c), *saved, text, snap, ms.frame)));
            }
        }
        present::end_match_colors(host(c), matches!(ended, Played::Over));
        live.sound_orders = vec![SoundOrder::StopAll];
        last_tick = host(c).tick;
        s = live_sess(&sc);
        s.frame = ms.frame;
        s.view = ms.view;
    }
}

/// The name of a campaign's mission `index` and its map file's name without the extension.
pub(crate) fn campaign_mission(h: &Host, campaign: &str, index: i32) -> Option<(String, String)> {
    let files::vfs::LoadOutcome::Data(d) = h.files.as_ref()?.load(format!("camps\\{campaign}.tdf").as_bytes()) else { return None };
    let doc = files::tdf::Document::parse(&d).ok()?;
    let sec = doc.root().section(format!("MISSION{index}"))?;
    let text = |k: &str| sec.raw_value(k).map(|v| v.iter().map(|b| *b as char).collect::<String>());
    let file = text("missionfile")?;
    let base = file.rsplit('\\').next().unwrap_or(&file);
    Some((text("missionname")?, base.rsplit_once('.').map_or(base, |p| p.0).to_string()))
}

// ---------------------------------------------------------------------------------------------------------------------------------
// A match between people (docs/multiplayer-implementation.md, sections 3.3 and 8.2)
use super::super::{lockstep, lockstep_hook, netlobby, viewer};

/// What a match between people is played from: the scenario every machine was given, with this machine's `local_player`.
pub struct NetMatch {
    pub scenario: String,
    /// by slot, the red, green and blue the player is shown in, in the place of the game's colour: display only
    pub player_colors: [Option<[u8; 3]>; 10],
    /// the sync hash is given to the hook after every so many ticks
    pub hash_every: u32,
    /// where a desync's dump is written
    pub dump_dir: Option<String>,
}

impl<F: Front> Live<'_, F> {
    /// Plays a loaded match under a lockstep hook. The loop of `play`, with these differences: a tick runs when the hook has its
    /// commands, not when the clock says so, at most five a frame, or more where this machine is behind (`tick_budget`); what the player asks goes to the hook and comes back in a later
    /// tick's commands; the tick's logic runs with nobody viewed (viewer.rs) and the frame with this machine's player; and the match's
    /// end is the lockstep layer's to find. Returns why the match ended.
    fn play_net<C: AsContextMut<Data = Host>>(&mut self, c: &mut C, sc: &Scenario, st: &Setup, s: &mut Sess, ls: &mut dyn lockstep_hook::Lockstep, m: &NetMatch) -> Result<String, String> {
        use lockstep_hook::{self as lh, Cmd, Command, Gate};
        let seat = sc.local_player.unwrap_or(0).min(9) as u8;
        viewer::enable(seat, viewer::NOBODY, viewer::NOBODY);
        self.clock.paces = false;
        let every = m.hash_every.max(1);
        #[cfg(feature = "mods")]
        {
            host(c).hash_every = every;
        }
        #[cfg(feature = "mods")]
        {
            self.author.begin(ls.alone());
        }
        // the hash of the loaded match, before anyone has played
        let loaded = lockstep::sync_hash(c)?;
        ls.hash(0, loaded);
        let mut n = 0u32;
        // the last frame of the started match had no tick
        let mut still = false;
        let mut ending = lh::Ending::new(sc.ticks);
        // what the player is told of the session (waiting, paused), given to the front when it changes
        let mut said: Option<String> = None;
        host(c).present.get_or_insert_with(Default::default).chat = Some(Default::default());
        loop {
            // a frame that starts in a newcomer's catch-up is quiet whole: all its ticks are old
            let catching_up = ls.catching_up().is_some();
            let watching = ls.watching();
            (self.quiet, self.watching, s.view.see_all) = (catching_up, watching, watching);
            let notice = ls.notice();
            if notice != said {
                self.front.status(notice.as_deref());
                said = notice;
            }
            if self.front.realtime() {
                let at = ls.frame_start(n + 1, self.next);
                self.clock.shift(self.next, at);
                self.next = at;
            }
            // a match between people does not stop while the window has no focus (engine-play.md, the live loop): the others play on
            self.wait_frame();
            #[cfg(feature = "mods")]
            if ls.alone() {
                if let Some(r) = self.author.follow(host(c), Some(&m.scenario)) {
                    self.again = r.text.clone();
                    self.author.enter(r);
                    ls.restart();
                    return Ok("the match starts again".to_string());
                }
            }
            let mut digest = Digest::unread();
            tick::drain(c, &mut digest, "outside");
            s.push_outside(c, Outside::Deferred);
            let mut steps = 0;
            let mut ended: Option<String> = None;
            let mut decided: Option<lh::Standing> = None;
            // A run at no set pace (`--headless` without `--realtime`) draws frames as fast as it can, and `--frames` counts them: its
            // frames wait for their tick, so that the run is as long in ticks on every machine. A second at most, so that joining and
            // loading cost few frames; once the match stands still (paused, no tick to come) 10 ms, so that it does not crawl.
            let patience = Duration::from_millis(if still { 10 } else { 1000 });
            let wait = (!self.front.realtime()).then(|| Instant::now() + patience);
            let budget = tick_budget(ls.held(), catching_up);
            let started = Instant::now();
            while ended.is_none() && decided.is_none() && takes_more(steps, budget, started.elapsed()) {
                let cmds = match ls.gate(n + 1) {
                    Gate::Wait if steps == 0 && wait.is_some_and(|until| Instant::now() < until) => {
                        std::thread::sleep(Duration::from_millis(1));
                        continue;
                    }
                    Gate::Wait => break,
                    Gate::Ended(why) => {
                        ended = Some(why);
                        break;
                    }
                    Gate::Ready(v) => v,
                };
                n += 1;
                steps += 1;
                let h = host(c);
                h.set_game_tick(n);
                h.in_tick = false;
                tick::before_step(c, sc, st.game_type, n);
                // the scenario's fixtures, as a headless match under a hook applies them (`play_headless`): every machine alike, with
                // nobody viewed. Its `order` lines are not given: here the people give the orders
                viewer::as_player(c, viewer::NOBODY, |c| -> Result<(), String> {
                    for l in sc.spawns.iter().filter(|l| l.tick == n) {
                        cmds::spawn(c, &l.text).map_err(|e| format!("scenario line {}: {e}", l.line))?;
                    }
                    for l in sc.consoles.iter().filter(|l| l.tick == n) {
                        let t = l.text.strip_prefix('+').unwrap_or(&l.text);
                        cmds::console_line(c, t.as_bytes()).map_err(|e| format!("scenario line {}: {e}", l.line))?;
                    }
                    Ok(())
                })?;
                for cmd in &cmds {
                    if let Cmd::Send(p) = &cmd.cmd {
                        if let Err(why) = lh::validate(&lh::seats(host(c)), cmd.slot, p) {
                            eprintln!("lockstep: before tick {n} a command of slot {} is refused: {why}", cmd.slot);
                        }
                    }
                    lh::apply(c, cmd).map_err(|e| err(c, e))?;
                }
                tick::logic(c, &mut digest).map_err(|e| err(c, e))?;
                let over = lh::judge(c, &mut ending, n).map_err(|e| err(c, e))?;
                tick::drain(c, &mut digest, "sharing");
                crate::play::lockstep::end_of_tick(c, n)?;
                let (recs, radar) = take_collected(c);
                let i = Cell::new(0usize);
                s.view.end_of_tick(c, n, &recs, &|_, _| {
                    let k = i.get();
                    i.set(k + 1);
                    radar.get(k).cloned().unwrap_or_default()
                });
                if lockstep::is_sync_tick(n, every) || over {
                    let v = lockstep::sync_hash(c)?;
                    ls.hash(n, v);
                }
                if over {
                    decided = Some(ending.standing().clone());
                }
            }
            still = n > 0 && steps == 0;
            if catching_up {
                s.view.drop_passing_events();
            }
            if watching {
                s.view.drop_watch_prompts();
            }
            if steps > TICKS_A_FRAME {
                s.view.coalesce();
            }
            if watching {
                s.view.reveal_radar(c);
            }
            // the host went while the decided match waited for its end: it ends here, with its result
            if ending.waiting() && ended.as_deref().is_some_and(|why| ls.host_gone(why)) {
                if !lockstep::is_sync_tick(n, every) {
                    let v = lockstep::sync_hash(c)?;
                    ls.hash(n, v);
                }
                ended = None;
                decided = Some(ending.standing().clone());
            }
            if let Some(t) = ls.desync() {
                if let Some(dir) = &m.dump_dir {
                    lh::dump_desync(c, dir, t, seat, n);
                }
                ended = Some(format!("desync at tick {t}; stopped after tick {n}"));
                // the machines may not agree on who won: the desync is the match's end, not the result
                decided = None;
            }
            if let Some(stand) = &decided {
                // the players module would have set these for the local player; nobody is local while a tick runs, so they are set
                // here, after the last hash, for the display to show the match's end
                // (players.md: the match ends with v: bit 2 ended, and bit 5 won or bit 6 lost, and `endGameVictory` v)
                let h = host(c);
                let won = stand.plays[seat as usize] && !stand.out[seat as usize];
                let f = h.g16(L::Game::endGameFlags);
                // ended for all; a machine that only watches has no won or lost of its own
                let result = match (watching, won) {
                    (true, _) => 0,
                    (false, true) => 0x20,
                    (false, false) => 0x40,
                };
                h.gw16(L::Game::endGameFlags, f | 4 | result);
                h.gw8(L::Game::endGameVictory, won as u8);
            }
            let over = decided.is_some();
            let ev = if over {
                2
            } else if s.first_view && steps > 0 {
                1
            } else {
                0
            };
            // The first view has to be of a tick that has run.
            if s.first_view && steps == 0 {
                if let Some(why) = ended {
                    return Ok(why);
                }
                // the others are still joining or loading: a frame with no view, as before the load, keeps the window alive and
                // lets the player close it
                if let Next::Quit = self.frame(c, s, 0, 0, false, 0)? {
                    return Ok("the player closed the match".to_string());
                }
                s.net = Some(Vec::new());
                continue;
            }
            s.first_view = false;
            #[cfg(feature = "mods")]
            if let Some(cl) = host(c).client.as_deref_mut() {
                cl.room = Some(if catching_up || watching { 0 } else { ls.room() });
            }
            if let Some(chat) = host(c).present.as_mut().and_then(|p| p.chat.as_mut()) {
                chat.heard.extend(ls.heard());
            }
            let Next::Go(out) = self.frame(c, s, n, steps, true, ev)? else { return Ok("the player closed the match".to_string()) };
            self.see_leave(&out);
            // a closed window gives no `Leave`: the seat is held for its player to come back to (the exit menu gives it up)
            let keeps = self.closed && self.close_asked && ls.holds_seat();
            let lines = host(c).present.as_mut().and_then(|p| p.chat.as_mut()).map(|chat| std::mem::take(&mut chat.said)).unwrap_or_default();
            for line in lines.into_iter().filter(|_| !watching) {
                ls.say(lh::recipients(host(c), seat, &line), &line);
            }
            // what the player asked in this frame travels to every machine
            if let Some(asked) = s.net.replace(Vec::new()) {
                // a newcomer may still give up its seat; a machine that watches has none
                for cmd in asked.into_iter().filter(|_| !watching) {
                    match cmd {
                        Cmd::Leave if keeps => continue,
                        // a pause asks to turn the match's over: one dropped while catching up takes the one that closes it along
                        Cmd::Pause if catching_up => self.pause_dropped = !self.pause_dropped,
                        Cmd::Pause if std::mem::take(&mut self.pause_dropped) => continue,
                        _ => {}
                    }
                    if catching_up && cmd != Cmd::Leave {
                        continue;
                    }
                    ls.submit(Command { slot: seat, cmd });
                }
            }
            if let Some(stand) = decided {
                self.decided = true;
                // nobody is waited for any more
                if said.take().is_some() {
                    self.front.status(None);
                }
                removal::remove_match(c, &mut digest)?;
                // the screens after the match have no client mods, and keep the colours the match was shown in
                present::end_match_colors(host(c), true);
                s.push_outside(c, Outside::Removal);
                let left: Vec<String> = stand.remaining().iter().map(|p| p.to_string()).collect();
                // the match is over; the window stays, with what the module shows after a match, until the player closes it
                eprintln!("lockstep: the match is over after tick {n}");
                self.quiet = false;
                while !self.left {
                    if self.front.realtime() {
                        let now = Instant::now();
                        if now < self.next {
                            std::thread::sleep(self.next - now);
                        }
                        self.next = Instant::now() + UNIT;
                    }
                    self.front.paced();
                    // the others' hashes of the last ticks may come after the end: a desync they show undoes the result
                    if let Some(t) = ls.desync() {
                        self.decided = false;
                        return Ok(format!("desync at tick {t}, found after the match was decided at tick {n}"));
                    }
                    match self.frame(c, s, n, 0, false, 0)? {
                        Next::Quit => break,
                        // the multiplayer build's menus: the player left the score screen, and the session's menus take over
                        Next::Go(_) if netlobby::with(|b| b.left_score()).unwrap_or(false) => break,
                        Next::Go(out) => {
                            self.see_leave(&out);
                            s.net = Some(Vec::new());
                        }
                    }
                }
                return Ok(format!("the match is over after tick {n}; still in: slot {}", if left.is_empty() { "none".to_string() } else { left.join(", ") }));
            }
            if let Some(why) = ended {
                return Ok(why);
            }
            if self.left {
                if !watching && !keeps {
                    ls.submit(Command { slot: seat, cmd: Cmd::Leave });
                }
                return Ok("the player left the match".to_string());
            }
        }
    }
}

/// Plays one match between people against the game in `game`, with no menus: the match is the scenario every machine agreed on, and
/// `ls` carries the players' commands. Returns why the match ended.
pub fn run_match<F: Front>(game: &str, front: &mut F, m: &NetMatch, ls: &mut dyn lockstep_hook::Lockstep) -> Result<String, String> {
    let mut live = Live::new(front);
    #[allow(unused_mut)]
    let (mut why, mut _frame) = live.net_match(game, m, ls, 0)?;
    // a match with nobody else may start again, with its mods as their folders are then
    #[cfg(feature = "mods")]
    {
        let mut now = m.scenario.clone();
        while let Some(new) = live.again.take() {
            eprintln!("mods: {why}");
            let mut play = |live: &mut Live<F>, text: &str| {
                live.net_match(game, &NetMatch { scenario: text.to_string(), player_colors: m.player_colors, hash_every: m.hash_every, dump_dir: m.dump_dir.clone() }, ls, _frame)
            };
            (why, _frame) = match play(&mut live, &new) {
                Err(e) if live.author.back(&e) => play(&mut live, &now)?,
                played => {
                    now = new;
                    played?
                }
            };
        }
    }
    Ok(why)
}

impl<F: Front> Live<'_, F> {
    /// One match between people on a machine of its own: made, loaded and played as a test-mode run of the scenario with no menus is
    /// (run.rs, then `play`), so that its record replays there. `frame` is the number of the session's frame before it (the menus'
    /// frames go on counting through it). Returns why the match ended and the session's last frame.
    fn net_match(&mut self, game: &str, m: &NetMatch, ls: &mut dyn lockstep_hook::Lockstep, frame: u32) -> Result<(String, u32), String> {
        (self.decided, self.left) = (false, false);
        (self.close_asked, self.pause_dropped) = (false, false);
        let r = self.net_match_on(game, m, ls, frame);
        // a match that ends early (a desync, the host gone) asks for no stop of its own
        if let Some(mut p) = self.front.music() {
            p.stop();
        }
        // the viewer handling was this match's: the thread goes back to the menus, whose next match may be a single-player one
        viewer::disable();
        (self.quiet, self.watching) = (false, false);
        // the machine that had the scripts is gone, and their sounds end with it
        self.sound_orders = vec![SoundOrder::StopAll];
        // what the player was told of the match (paused, waiting) is over with it
        self.front.status(None);
        r
    }

    /// The exit question's Yes in a match between people: to the main menu (`LeaveMatch`), or to the desktop (`Frame` returned 1),
    /// which ends the session too.
    fn see_leave(&mut self, out: &present::FrameOutcome) {
        if out.ret != 0 || out.requests.iter().any(|r| matches!(r, Request::LeaveMatch)) {
            self.left = true;
            self.closed = out.ret != 0;
        }
    }

    fn net_match_on(&mut self, game: &str, m: &NetMatch, ls: &mut dyn lockstep_hook::Lockstep, frame: u32) -> Result<(String, u32), String> {
        #[cfg(feature = "mods")]
        let _set = crate::mods::session::enter_match(&m.scenario)?;
        let sc = scenario::parse("match", &m.scenario)?;
        let mut mach = crate::play::machine::with_shared_sight(sc.share_sight, Machine::new_live)?;
        mach.init_state_sized(sc.block_bytes);
        let c = &mut mach.store;
        host(c).test_mode = true;
        let mut files = files::vfs::GameFiles::new(game);
        mount_all(&mut files);
        // without it this match would differ from the other players'. What to do comes first: the menus cut a long reason short
        let lost = if ls.others() { files.lost() } else { Vec::new() };
        if !lost.is_empty() {
            return Err(format!("put back into the game folder and try again, or restart btm if you removed it on purpose; btm read it earlier and can't now: {}", lost.join(", ")));
        }
        #[cfg(feature = "mods")]
        crate::mods::session::layer(&mut files)?;
        {
            let h = host(c);
            h.files = Some(files);
            h.seed_stream(0, sc.crt_seed);
            h.gw16(L::Game::uiOptionFlags, 0x000c);
        }
        // the order of a test-mode run of a scenario with no menus (run.rs, then `play`), so that the match's record replays there
        let sides = setup::load_sides(c);
        setup::alloc_records(c)?;
            call_void(c, Module::Orders, "RegisterAllOrderTypes", &[]).map_err(|e| err(c, e))?;
        end_process_load(c);
        let mut st = setup::setup_match(c, &sc, sides)?;
        setup_game_record(c, &sc, &mut st)?;
        // two players of one colour are both shown in the first one's
        let own: Vec<_> = std::iter::zip(st.slot_color, m.player_colors).filter_map(|(c, rgb)| Some((c as usize, rgb?))).collect();
        host(c).present.get_or_insert_with(Default::default).player_colors = std::array::from_fn(|c| own.iter().find(|v| v.0 == c).map(|v| v.1));
        let side = {
            let h = host(c);
            let lp = h.g8(L::Game::localPlayer) as u32;
            cmds::side_of(h, lp) as i32
        };
        {
            let p = host(c).present.get_or_insert_with(Default::default);
            p.sides = st.sides.iter().map(|x| String::from_utf8_lossy(&x.name).into_owned()).collect();
            p.disp.live = Some(Vec::new());
            p.music = self.front.music();
            // what the menus' module played or faded is not this module's: its end must not reach this one
            if let Some(m) = &mut p.music {
                m.stop();
            }
        }
        let (width, height) = self.front.display_size();
        let rec = LoadRecord {
            view_seed: sc.view_seed as i32,
            width,
            height,
            crt_seed: sc.crt_seed as i32,
            map: sc.map.clone().unwrap_or_default().into_bytes(),
            difficulty: sc.difficulty as i32,
            side,
            debug_keys: sc.debug_keys as i32,
            ..Default::default()
        };
        present::load(c, &rec)?;
        // the screen takes the match's size. The module shows a match it was loaded into at the load's size and tells the host only
        // of a change of it (a match started from its menus begins at 640 by 480), so the host's screen is made that size here, as
        // the module will draw it (its limits: screen.rs)
        {
            let (w, h) = (width.clamp(640, 3840), height.clamp(480, 2160));
            let d = &mut host(c).present.get_or_insert_with(Default::default).disp;
            d.ensure();
            d.target_create(b"screen", w, h);
        }
        let mut s = live_sess(&sc);
        s.frame = frame;
        s.net = Some(Vec::new());
        let closed = |s: &Sess| Ok(("the player closed the match".to_string(), s.frame));
        if let Next::Quit = self.frame(c, &mut s, 0, 0, false, 0)? {
            return closed(&s);
        }
        host(c).collect = true;
        let mut digest = Digest::unread();
        load::load_match(c, &sc, &st, &mut digest)?;
        host(c).present.get_or_insert_with(Default::default).match_started();
        #[cfg(feature = "mods")]
        super::super::client::begin_match(host(c), sc.map.as_deref().unwrap_or(""), self.front.player());
        self.map = sc.map.clone();
        s.push_outside(c, Outside::Load);
        for _ in 0..2 {
            if let Next::Quit = self.frame(c, &mut s, 0, 0, false, 0)? {
                return closed(&s);
            }
        }
        let why = self.play_net(c, &sc, &st, &mut s, ls, m)?;
        #[cfg(feature = "mods")]
        {
            self.author.alone = false;
            crate::mods::author::tell_costs(host(c));
            crate::mods::author::forget(None);
        }
        Ok((why, s.frame))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::machine;

    /// What a match leaves in the block does not reach the next one: after the restore the block holds what the fresh one held, and what is
    /// allocated then is all 0 and lies where it lay in the fresh block.
    #[test]
    fn a_restored_block_is_like_a_fresh_one() {
        let mut store = machine::test_store();
        let c = &mut store;
        let fresh = Fresh::take(host(c));
        let sizes = [8, 100, 4000, 1 << 20];
        let mut first = Vec::new();
        for _ in 0..2 {
            let at = sizes.map(|n| machine::sim_alloc(c, n).unwrap());
            for (a, n) in at.iter().zip(sizes) {
                let h = host(c);
                assert!(h.mem.read(*a, n as usize).iter().all(|b| *b == 0), "{n} bytes at {a:#x}");
                h.mem.fill(*a, n as usize, 0xa5);
            }
            first.push(at);
            // one freed below the others and one at the end, whose bytes the module leaves as they are
            machine::sim_free(c, at[1]);
            machine::sim_free(c, at[3]);
            let h = host(c);
            fresh.restore(h);
            assert_eq!(h.block_extent() - BLOCK_BASE, fresh.block.len() as u32);
            assert!(h.mem.read(BLOCK_BASE, fresh.block.len()) == fresh.block);
        }
        assert_eq!(first[0], first[1]);
    }
}
