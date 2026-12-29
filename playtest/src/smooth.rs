//! The pictures between two frames of a battle (specs/client-lua.md, section 4.20): the world of the newer frame, with its things and its
//! camera part of the way from where the older one had them, and the times at which they are shown.
use btm_raster::model::{parse_mitem, MItem};
use engine_core::play::present::display::LiveOp;
use engine_core::play::scene::{Kind, Layer, Scene, Thing};
use engine_core::play::session::live::Packet;
use host_window::winsys::Beat;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

/// The game's frame.
pub const UNIT: Duration = Duration::from_nanos(1_000_000_000 / 30);
/// A thing that goes further than this in a tick, in map units, or a camera in a frame, was put there and didn't move.
const JUMP: f64 = 200.0;
/// The most states that are kept: the frame's, and those that a time of it can be between at a speed that isn't whole ticks a frame.
const KEPT: usize = 3;

struct Pose {
    at: [i32; 3],
    item: Option<MItem>,
}

/// Where the things were at a tick.
struct State {
    tick: f64,
    things: HashMap<(u64, u8), Pose>,
}

/// A thing in one of its entries: the unit and its box are of one `id`.
fn key(t: &Thing) -> (u64, u8) {
    (t.id, (t.kind as u8) << 1 | t.shadow as u8)
}

/// The first model of the thing's operations.
fn item(t: &Thing, ops: &[LiveOp]) -> Option<MItem> {
    ops.get(t.ops.clone())?.iter().find_map(|o| {
        let LiveOp::Line(l) = o else { return None };
        (l.starts_with("model ") || l.starts_with("cargo ")).then(|| parse_mitem(&l.split(' ').skip(6).collect::<Vec<_>>()))?
    })
}

/// What was drawn, as far as the pictures after it need it.
#[derive(Default)]
pub struct Past {
    states: VecDeque<State>,
    /// The camera and the time of the frame before and of the last one.
    camera: [(i32, i32); 2],
    time: [f64; 2],
    rect: [i32; 4],
    /// The number of the last frame.
    frame: u32,
}

impl Past {
    /// `p` is drawn next.
    pub fn follow(&mut self, p: &Packet) {
        let Some(s) = p.scene.as_deref().filter(|_| p.rate > 0) else {
            *self = Past::default();
            return;
        };
        if p.map.is_some() || self.frame + 1 != p.frame || self.states.back().is_some_and(|b| b.tick > p.tick as f64) {
            *self = Past::default();
        }
        let new = self.states.is_empty();
        self.frame = p.frame;
        self.camera = [if new { s.view.camera } else { self.camera[1] }, s.view.camera];
        self.time = [if new { p.time } else { self.time[1].min(p.time) }, p.time];
        let gone = |k: fn((i32, i32)) -> i32| (k(self.camera[0]) - k(self.camera[1])).abs() as f64;
        if std::mem::replace(&mut self.rect, s.view.rect) != s.view.rect || gone(|c| c.0).max(gone(|c| c.1)) > JUMP {
            self.camera[0] = self.camera[1];
        }
        if self.states.back().is_some_and(|b| b.tick == p.tick as f64) {
            self.states.pop_back();
        }
        let things = s.things.iter().map(|t| (key(t), Pose { at: t.at, item: item(t, &p.ops) })).collect();
        self.states.push_back(State { tick: p.tick as f64, things });
        if self.states.len() > KEPT {
            self.states.pop_front();
        }
    }

    /// The picture with `left` of the way from the frame before still to go: 0 is the last frame as it is.
    pub fn between(&self, left: f64) -> Between<'_> {
        let left = left.clamp(0.0, 1.0);
        let by = [self.camera[0].0 - self.camera[1].0, self.camera[0].1 - self.camera[1].1];
        Between { past: self, time: self.time[1] + (self.time[0] - self.time[1]) * left, camera: by.map(|v| (v as f64 * left) as f32) }
    }
}

pub struct Between<'a> {
    past: &'a Past,
    /// In ticks.
    pub time: f64,
    /// How far the camera is from the last frame's.
    camera: [f32; 2],
}

/// The part `k` of the way from `a` to `b`.
fn mid(a: i32, b: i32, k: f64) -> i32 {
    (a as f64 + (b as f64 - a as f64) * k).round() as i32
}

/// The same for a turn, 65536 a full one, the short way round.
fn turn(a: i32, b: i32, k: f64) -> i32 {
    let by = b.wrapping_sub(a) as i16;
    // a half turn has no short way
    if by == i16::MIN { b } else { a.wrapping_add((by as f64 * k).round() as i32) }
}

fn turned(a: [i32; 3], b: [i32; 3], k: f64) -> [i32; 3] {
    [turn(a[0], b[0], k), turn(a[1], b[1], k), turn(a[2], b[2], k)]
}

/// `now` with its place, its turn and its pieces part of the way from `a` to `b`.
fn blend(now: &MItem, a: &MItem, b: &MItem, at: [i32; 3], from: [i32; 3], k: f64) -> MItem {
    // a model's place is its thing's, but for what a script of the game may add
    let w = std::array::from_fn(|i| now.w[i].wrapping_add(at[i].wrapping_sub(from[i])));
    let alike = a.pieces.len() == b.pieces.len() && now.pieces.len() == b.pieces.len() && a.model == b.model;
    let pieces = now.pieces.iter().enumerate().map(|(i, p)| {
        let mut p = p.clone();
        if let Some((a, b)) = a.pieces.get(i).zip(b.pieces.get(i)).filter(|(a, b)| alike && a.name == b.name && a.flags & 1 == b.flags & 1) {
            p.t = turned(a.t, b.t, k);
            p.m = std::array::from_fn(|i| mid(a.m[i], b.m[i], k));
        }
        p
    });
    MItem {
        model: now.model.clone(),
        x: now.x,
        y: now.y,
        w,
        a: turned(a.a, b.a, k),
        colour: now.colour,
        build: now.build,
        cloak: now.cloak,
        light: now.light,
        key: now.key.clone(),
        cache: now.cache,
        draw: now.draw.clone(),
        pieces: pieces.collect(),
    }
}

/// Where a place of the map is in the view, in pixels of a target `s` times its size, as the game has it: x and z - y / 2, each made whole.
fn drawn(at: [i32; 3], s: f64) -> [f64; 2] {
    let [x, y, z] = at.map(|v| v as f64 / 65536.0);
    [(x * s).floor() / s, ((z * s).floor() - (y * s / 2.0).floor()) / s]
}

impl Between<'_> {
    /// The thing's place now, and its model if it has one. None: it is where the frame has it.
    fn pose(&self, t: &Thing) -> Option<([i32; 3], Option<MItem>)> {
        let (states, key) = (&self.past.states, key(t));
        let last = states.back()?;
        if self.time >= last.tick {
            return None;
        }
        let i = states.iter().rposition(|s| s.tick <= self.time);
        let (a, b) = match i {
            Some(i) => (&states[i], &states[i + 1]),
            // before all that is kept
            None => (&states[0], states.get(1)?),
        };
        let now = last.things.get(&key)?;
        let Some(to) = b.things.get(&key) else { return None };
        let k = ((self.time - a.tick) / (b.tick - a.tick)).clamp(0.0, 1.0);
        let Some(from) = a.things.get(&key) else {
            // a shot that is new comes from where it started
            let start = t.from.filter(|_| t.kind == Kind::Shot && std::ptr::eq(b, last))?;
            return near(start, to.at, 1.0).then(|| (std::array::from_fn(|i| mid(start[i], to.at[i], k)), None));
        };
        if !near(from.at, to.at, b.tick - a.tick) {
            return None;
        }
        let at = std::array::from_fn(|i| mid(from.at[i], to.at[i], k));
        let item = match (&now.item, &from.item, &to.item) {
            (Some(n), Some(a), Some(b)) => Some(blend(n, a, b, at, now.at, k)),
            _ => None,
        };
        Some((at, item))
    }

    /// How far the thing is drawn from where the frame has it on a target `s` times its size, and its model.
    pub fn thing(&self, t: &Thing, s: u32) -> ([f32; 2], Option<MItem>) {
        let Some((mut at, item)) = self.pose(t) else { return ([0.0; 2], None) };
        if t.shadow {
            // it lies on the ground
            at[1] = t.at[1];
        }
        let (to, from) = (drawn(at, s as f64), drawn(t.at, 1.0));
        ([(to[0] - from[0]) as f32, (to[1] - from[1]) as f32], item)
    }

    /// How far the camera is from the frame's, which has room round the view for no more than this.
    pub fn camera(&self, room: i32) -> [f32; 2] {
        self.camera.map(|v| v.clamp(-room as f32, room as f32))
    }

    /// How far the operation `i` of a layer is drawn from where it has its place, on the surface of a view with this much room round it.
    pub fn layer(&self, l: Option<Layer>, thing: Option<&Thing>, i: usize, room: i32) -> [f32; 2] {
        let (r, by) = (room as f32, self.camera(room));
        match l {
            Some(Layer::Ground | Layer::Scripts) => [r, r],
            Some(Layer::World) if thing.is_some_and(|t| t.script.contains(&i)) => [r, r],
            // these are on the map
            Some(Layer::Interface) if thing.is_some_and(|t| matches!(t.kind, Kind::Site | Kind::Drag)) => [r, r],
            Some(Layer::Interface) => [r + by[0], r + by[1]],
            _ => [0.0; 2],
        }
    }
}

/// The scroll that a picture of the scene shows.
pub fn scroll(s: &Scene, by: [f32; 2]) -> (i32, i32) {
    (s.view.camera.0 + s.view.margin + by[0].round() as i32, s.view.camera.1 + s.view.margin + by[1].round() as i32)
}

/// The `outline` of the drag's box with its corner at the pointer moved by `by`: the one nearest to where the pointer was, `then`.
pub fn drag(line: &str, then: [f32; 2], by: [f32; 2]) -> Option<String> {
    let mut f: Vec<String> = line.split(' ').map(str::to_string).collect();
    if f.first()? != "outline" || f.len() < 11 {
        return None;
    }
    let v: Vec<f32> = f[6..10].iter().map(|v| v.parse().unwrap_or(0.0)).collect();
    let mut c = [v[0], v[1], v[2], v[3]];
    for k in 0..2 {
        let i = if (c[k] - then[k]).abs() < (c[k + 2] - then[k]).abs() { k } else { k + 2 };
        c[i] += by[k];
        // the inner line of the box stays inside the outer one when the corner goes past the other
        if c[k] > c[k + 2] {
            c.swap(k, k + 2);
        }
    }
    f.iter_mut().skip(6).zip(c).for_each(|(f, c)| *f = (c.round() as i32).to_string());
    Some(f.join(" "))
}

/// Whether a thing can have gone from one place to the other in so many ticks.
fn near(a: [i32; 3], b: [i32; 3], ticks: f64) -> bool {
    (0..3).all(|i| (b[i] as f64 - a[i] as f64).abs() / 65536.0 <= JUMP * ticks.max(1.0))
}

/// When the pictures are drawn and which part of the way each has: they come at an even pace, which is a whole part of the screen's, and
/// each shows the world as it is at its own time, so many milliseconds late that the next frame of the game has come by then.
pub struct Pace {
    /// The start of the last frame of the game that came, as an even clock has it.
    start: Option<Instant>,
    /// How long after its start a frame comes, and how long a frame's own picture and one between two take until the adapter has
    /// finished them: more than most of late, in seconds.
    late: Takes,
    cost: [Takes; 2],
    /// How far behind the game's clock the pictures are, in seconds.
    behind: f64,
    /// The time the last picture was for.
    last: Option<Instant>,
    /// When the adapter had finished the last one.
    done: Option<Instant>,
    /// How much earlier than its even time the last one was, in seconds.
    off: f64,
    load: Load,
}

/// What is left for the window to do from when it is given a picture.
const HAND: f64 = 0.0015;

/// How long something takes: what it does on the whole, and what is more than most of it, in seconds.
#[derive(Clone, Copy)]
struct Takes {
    mean: f64,
    most: f64,
}

impl Takes {
    const fn new(v: f64) -> Takes {
        Takes { mean: v, most: v }
    }

    fn add(&mut self, now: f64) {
        self.mean += (now - self.mean) * 0.05;
        self.most += (now - self.most) * if now > self.most { 0.25 } else { 0.03 };
    }
}

/// The pictures of the screen that each of ours stays for, to have at least `rate` a second.
fn stays(beat: Beat, rate: u32) -> u32 {
    ((1.0 / beat.every / rate.max(1) as f64) + 0.02).floor().max(1.0) as u32
}

/// What became of a picture that was drawn: when its drawing started and ended, when the adapter had finished it, how much later than
/// it was to be it was given to the window, and whether it was one between two frames.
pub struct Went {
    pub between: bool,
    pub from: Instant,
    pub drawn: Instant,
    pub done: Instant,
    pub over: f64,
}

/// Fewer pictures at an even pace look better than more of them with some left out: where the processor or the adapter can't keep up, each
/// stays longer.
struct Load {
    /// For how many more halves of a picture of the screen each of ours stays. With an odd number it is one more for every other: each shows
    /// the world at its own time, so the movement stays even.
    more: u32,
    from: Option<Instant>,
    /// What the processor and the adapter take for a frame's picture and for one between two.
    takes: [[Takes; 2]; 2],
    /// Of the last second: the pictures, and those that came late.
    drawn: u32,
    out: u32,
    /// Seconds in a row with many late ones, or with room for more pictures.
    bad: u32,
    good: u32,
    /// The least of `more` that is tried, until when, and for how many seconds the next time.
    least: u32,
    until: Option<Instant>,
    wait: u32,
    /// When there were last made more pictures.
    up: Option<Instant>,
}

impl Load {
    fn new() -> Load {
        let takes = [[Takes::new(0.005), Takes::new(0.002)], [Takes::new(0.004), Takes::new(0.004)]];
        Load { more: 0, from: None, takes, drawn: 0, out: 0, bad: 0, good: 0, least: 0, until: None, wait: 5, up: None }
    }

    /// Whether pictures that far apart can be drawn.
    fn fits(&self, step: f64, most: f64) -> bool {
        let between = (UNIT.as_secs_f64() / step - 1.0).max(0.0);
        self.takes.iter().all(|t| t[0].mean + t[1].mean * between <= UNIT.as_secs_f64() * most)
    }

    /// The next picture is about to be timed: `stays` pictures of the screen are what was asked for.
    fn second(&mut self, stays: u32, every: f64, now: Instant) {
        if away(now, *self.from.get_or_insert(now)) < 1.0 {
            return;
        }
        let bad = self.out * 8 > self.drawn;
        self.bad = if bad { self.bad + 1 } else { 0 };
        (self.from, self.drawn, self.out) = (Some(now), 0, 0);
        // no slower than the game's own pace
        let last = ((UNIT.as_secs_f64() * 2.02 / every) as u32).saturating_sub(stays * 2);
        if self.bad >= 2 && self.more < last {
            (self.least, self.until, self.bad) = (self.more + 1, Some(now + Duration::from_secs(self.wait as u64)), 0);
            self.wait = (self.wait * 2).min(60);
        } else if self.until.is_some_and(|t| now > t) {
            (self.least, self.until) = (0, None);
        }
        // there must be more room for more pictures than for as many as there are, or the pace would go up and down
        let fits = |m: &u32| self.fits((stays as f64 + *m as f64 / 2.0) * every, if *m < self.more { 0.65 } else { 0.85 });
        let fits = (0..last).find(fits).unwrap_or(last).max(self.least.min(last));
        self.good = if fits < self.more { self.good + 1 } else { 0 };
        if fits > self.more {
            // an adapter with less to do can also be a slower one: what was tried and didn't last is not tried again soon
            if self.up.is_some_and(|t| away(now, t) < 15.0) {
                (self.least, self.until) = (fits, Some(now + Duration::from_secs(self.wait as u64)));
                self.wait = (self.wait * 2).min(60);
            }
            self.more = fits;
        } else if self.good >= 3 {
            (self.more, self.good, self.up) = (self.more - 1, 0, Some(now));
        }
    }
}

impl Pace {
    pub fn new() -> Pace {
        Pace { start: None, late: Takes::new(0.006), cost: [Takes::new(0.01), Takes::new(0.006)], behind: 0.052, last: None, done: None, off: 0.0, load: Load::new() }
    }

    /// A frame of the game came at `at`, whose work started at `from`. Gives its start as the even clock has it.
    pub fn came(&mut self, from: Instant, at: Instant) -> Instant {
        let start = match self.start.map(|s| s + UNIT) {
            Some(s) if away(from, s).abs() < 0.015 => add(s, away(from, s) * 0.1),
            _ => from,
        };
        self.start = Some(start);
        self.late.add(away(at, start).clamp(0.0, 0.03));
        let to = UNIT.as_secs_f64() + self.late.most + self.cost[0].most + 0.003;
        self.behind += (to - self.behind).clamp(-0.0003, 0.001);
        start
    }

    /// A picture was given to the window.
    pub fn went(&mut self, w: &Went, every: f64) {
        let k = w.between as usize;
        self.cost[k].add(away(w.done, w.from).min(0.04));
        // the adapter starts with it when it has finished the one before
        let from = self.done.map_or(w.drawn, |d| d.max(w.drawn));
        for (i, t) in [away(w.drawn, w.from), away(w.done, from).max(0.0)].into_iter().enumerate() {
            self.load.takes[i][k].add(t.min(0.04));
        }
        self.done = Some(w.done);
        self.load.drawn += 1;
        self.load.out += (w.over > every * 0.5) as u32;
    }

    /// The time at which the next picture is given to the window. The middle between two pictures of the screen is where a little more or
    /// less time matters least.
    pub fn next(&mut self, beat: Beat, rate: u32, now: Instant) -> Instant {
        let stays = stays(beat, rate);
        self.load.second(stays, beat.every, now);
        let step = beat.every * (stays as f64 + self.load.more as f64 / 2.0);
        let mut at = self.last.map_or(add(now, self.cost[0].most), |l| add(l, step + self.off - beat.every * 0.01));
        if let Some(b) = beat.at {
            let n = (away(at, b) / beat.every - 0.5).round();
            let to = add(b, (n + 0.5) * beat.every);
            // what was rounded is made up for by the next
            self.off = if self.load.more % 2 == 1 { away(at, to) } else { 0.0 };
            at = to;
        }
        // one that would come too late is left out
        if away(at, now) < self.cost[1].mean * 0.5 {
            self.load.out += 1;
            while away(at, now) < self.cost[1].mean {
                at = add(at, beat.every);
            }
        }
        self.last = Some(at);
        at
    }

    /// When the drawing of the picture for `at` starts.
    pub fn starts(&self, at: Instant, between: bool) -> Instant {
        add(at, -self.cost[between as usize].most - HAND)
    }

    /// How much of the way to the frame that started at `start` is left at the time `at`: above 1 it isn't its turn.
    pub fn left(&self, start: Instant, at: Instant) -> f64 {
        (self.behind - away(at, start)) / UNIT.as_secs_f64()
    }
}

/// How long `a` is after `b`, in seconds.
fn away(a: Instant, b: Instant) -> f64 {
    if a >= b { (a - b).as_secs_f64() } else { -(b - a).as_secs_f64() }
}

fn add(a: Instant, s: f64) -> Instant {
    if s >= 0.0 { a + Duration::from_secs_f64(s) } else { a.checked_sub(Duration::from_secs_f64(-s)).unwrap_or(a) }
}

#[cfg(test)]
#[path = "smooth_test.rs"]
mod tests;
