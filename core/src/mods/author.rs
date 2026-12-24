//! What btm tells the maker of a mod while a match runs (`specs/mods.md`, section 4.20): the errors its scripts raise, on the error
//! stream and on the screen, the lines of `Mod.log`, what each mod costs, and the applied changes. Nothing here is part of a match:
//! no module and no script can read it.
use crate::play::host::Host;
use crate::play::present::display::{Display, Rect};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Mutex, MutexGuard};

/// The frames of a battle an error stays on the screen for, 15 seconds of them, and the lines shown at once.
const SHOWN_FRAMES: u32 = 450;
const MAX_SHOWN: usize = 4;
/// The frames, or ticks, that a mod's average cost is of.
const WINDOW: usize = 150;
/// The bytes of a line of `Mod.log` and its lines in a tick, for each mod (`specs/hooks.md`, section 2).
pub const LOG_BYTES: usize = 1024;
pub const LOG_LINES: u32 = 100;

static FAILED: AtomicBool = AtomicBool::new(false);
static COSTS: AtomicBool = AtomicBool::new(false);
static CHANGES: AtomicBool = AtomicBool::new(false);
static SHOWN: Mutex<VecDeque<Shown>> = Mutex::new(VecDeque::new());

/// A line on the screen: the mod it is about, its text, whether it is an error, and the frames it has left.
struct Shown {
    name: String,
    text: String,
    error: bool,
    left: u32,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A text as one line: its lines, without their indents, with a space between them.
fn one_line(text: &str) -> String {
    text.split(char::is_control).map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Tells of an error of mod `name`: a line that starts with `before` on the error stream, and one on the screen.
pub fn error(before: &str, name: &str, text: &str) {
    let text = &one_line(text);
    eprintln!("{before}{name}: {text}");
    FAILED.store(true, SeqCst);
    show(name, text, true);
}

/// Tells of what a mod's maker did, not a script: a line on the error stream and one on the screen.
pub fn notice(name: &str, text: &str) {
    let text = &one_line(text.strip_prefix("mods: ").unwrap_or(text));
    eprintln!("mods: {name}: {text}");
    show(name, text, false);
}

/// Puts a line about `name` on the screen of the battle, for a while.
fn show(name: &str, text: &str, error: bool) {
    let mut shown = lock(&SHOWN);
    // one that is still there is shown for longer
    shown.retain(|s| (s.name.as_str(), s.text.as_str()) != (name, text));
    while shown.len() >= MAX_SHOWN {
        shown.pop_front();
    }
    shown.push_back(Shown { name: name.to_string(), text: text.to_string(), error, left: SHOWN_FRAMES });
}

/// The lines that are on the screen, for the tests.
#[cfg(test)]
pub fn on_screen() -> Vec<String> {
    lock(&SHOWN).iter().map(|s| format!("{}: {}", s.name, s.text)).collect()
}

/// Whether a script has raised an error since the program started.
pub fn failed() -> bool {
    FAILED.load(SeqCst)
}

/// Takes the errors of `name` off the screen, as its scripts start anew; every line without a name, as a match ends. A notice
/// about the mod stays: the one that says its match files wait comes just before its scripts start.
pub fn forget(name: Option<&str>) {
    lock(&SHOWN).retain(|s| name.is_some_and(|n| n != s.name || !s.error));
    if name.is_none() {
        *lock(&INK) = None;
    }
}

/// Whether the mods' costs are measured and shown.
pub fn costs() -> bool {
    COSTS.load(SeqCst)
}

pub fn set_costs(on: bool) {
    COSTS.store(on, SeqCst);
}

/// Whether the applied changes are written on the error stream.
pub fn changes() -> bool {
    CHANGES.load(SeqCst)
}

pub fn set_changes(on: bool) {
    CHANGES.store(on, SeqCst);
}

/// A line of the log of changes: the event of `kind` that `by` sent about `unit` was applied, or refused by the module that owns it.
pub fn change(tick: u32, kind: u32, by: &str, unit: Option<u32>, applied: bool) {
    let name = crate::play::routes_gen::kind_name(kind).map_or_else(|| format!("kind {kind}"), str::to_string);
    let unit = unit.map_or(String::new(), |u| format!(" unit {u}"));
    eprintln!("change: tick {tick}: {name} by {by}:{unit} {}", if applied { "applied" } else { "refused" });
}

/// What a mod has cost, in frames or ticks: the period that runs, the last ones, and all of the match.
#[derive(Clone, Debug, Default)]
pub struct Track {
    now: u64,
    last: VecDeque<u64>,
    sum: u64,
    pub total: u64,
    pub periods: u64,
    pub most: u64,
}

impl Track {
    pub fn add(&mut self, n: u64) {
        self.now += n;
    }

    /// The period is over.
    pub fn close(&mut self) {
        let n = std::mem::take(&mut self.now);
        if self.last.len() == WINDOW {
            self.sum -= self.last.pop_front().unwrap_or(0);
        }
        self.last.push_back(n);
        self.sum += n;
        self.total += n;
        self.periods += 1;
        self.most = self.most.max(n);
    }

    /// The average of the last periods, and the most of them.
    fn recent(&self) -> (u64, u64) {
        (self.sum / self.last.len().max(1) as u64, self.last.iter().copied().max().unwrap_or(0))
    }

    fn average(&self) -> u64 {
        self.total / self.periods.max(1)
    }
}

/// The costs of the match's mods: each synced side by the mod's place in the set, and each unsynced side by its place in the running order.
fn tracks(h: &Host) -> Vec<(String, bool, &Track)> {
    let synced = h.hooks.as_deref().into_iter().flat_map(|k| {
        let answers = |m: usize| k.handlers.iter().any(|x| x.mod_index as usize == m);
        k.names.iter().zip(&k.costs).enumerate().filter(move |(m, _)| answers(*m)).map(|(_, (n, t))| (n.clone(), true, t))
    });
    let own = h.client.as_deref().into_iter().flat_map(|c| c.costs().map(|(n, t)| (n.to_string(), false, t)));
    synced.chain(own).filter(|(_, _, t)| t.periods > 0).collect()
}

/// A cost as text: steps of a tick, or the milliseconds of a frame from its microseconds.
fn amount(synced: bool, n: u64) -> String {
    match synced {
        true if n >= 1_000_000 => format!("{:.1} M", n as f64 / 1e6),
        true if n >= 10_000 => format!("{:.0} k", n as f64 / 1e3),
        true => n.to_string(),
        false => format!("{:.2} ms", n as f64 / 1e3),
    }
}

/// Writes what each mod cost in the match that ends, when the costs are on.
pub fn tell_costs(h: &Host) {
    if !costs() {
        return;
    }
    for (name, synced, t) in tracks(h) {
        let what = if synced { "steps a tick" } else { "a frame" };
        eprintln!("cost: {name}: {} {what} on average, {} at most, over {} {}", amount(synced, t.average()), amount(synced, t.most), t.periods, if synced { "ticks" } else { "frames" });
    }
}

/// The palette's colours, for the text over the battle.
struct Ink {
    back: i32,
    bar: i32,
    plain: i32,
    dim: i32,
    /// Behind an error.
    error: i32,
}

/// The colours as they were found in the match's palette.
static INK: Mutex<Option<[i32; 5]>> = Mutex::new(None);

fn ink(files: Option<&files::vfs::GameFiles>) -> Ink {
    let mut kept = lock(&INK);
    if kept.is_none() {
        let bytes = match files.map(|f| f.load(b"palettes\\palette.pal")) {
            Some(files::vfs::LoadOutcome::Data(d)) => d.to_vec(),
            _ => Vec::new(),
        };
        let rgb: Vec<[i32; 3]> = bytes.chunks_exact(4).take(256).map(|c| [c[0] as i32, c[1] as i32, c[2] as i32]).collect();
        let far = |p: &[i32; 3], c: [i32; 3]| (0..3).map(|i| (p[i] - c[i]).pow(2)).sum::<i32>();
        let nearest = |c: [i32; 3]| (0..rgb.len()).min_by_key(|i| far(&rgb[*i], c)).unwrap_or(0) as i32;
        *kept = Some([[16, 16, 24], [44, 48, 72], [230, 230, 230], [130, 130, 130], [112, 16, 16]].map(nearest));
    }
    let [back, bar, plain, dim, error] = kept.unwrap_or_default();
    Ink { back, bar, plain, dim, error }
}

const LINE: i32 = 14;
const FONT: &[u8] = b"smlfont";
/// Between the edge of the battle's part of the screen and what is drawn here.
const MARGIN: i32 = 4;

fn width(d: &mut Display, files: Option<&files::vfs::GameFiles>, t: &[u8]) -> i32 {
    let Some(f) = d.font(files, FONT) else { return 0 };
    t.iter().map(|b| f.glyph(*b).map_or(0, |g| g.width as i32)).sum()
}

/// A text at a place, cut to `end`: the display leaves out one that passes the clip.
fn text(d: &mut Display, files: Option<&files::vfs::GameFiles>, (x, y, end): (i32, i32, i32), t: &str, color: i32) {
    use crate::play::client::{spell, NO_BACKGROUND};
    let mut n = t.len();
    while n > 0 && x + width(d, files, &t.as_bytes()[..n]) >= end {
        n -= 1;
    }
    d.text(files, FONT, [color, NO_BACKGROUND, NO_BACKGROUND], x, y, &spell(&t.as_bytes()[..n]));
}

/// Draws the errors and, in a match with mods, the costs over the frame of a battle that has just been drawn.
pub fn draw(h: &mut Host) {
    let costs = costs() && crate::mods::session::has_mods();
    let lines: Vec<(String, bool)> = {
        let mut shown = lock(&SHOWN);
        shown.iter_mut().for_each(|s| s.left -= 1);
        let v = shown.iter().map(|s| (format!("{}: {}", s.name, s.text), s.error)).collect();
        shown.retain(|s| s.left > 0);
        v
    };
    let table: Vec<[String; 4]> = match costs {
        true => tracks(h).into_iter().map(|(name, synced, t)| {
            let (average, most) = t.recent();
            [name, if synced { "steps a tick" } else { "time a frame" }.to_string(), amount(synced, average), amount(synced, most)]
        }).collect(),
        false => Vec::new(),
    };
    if lines.is_empty() && !costs {
        return;
    }
    let Some(p) = h.present.as_deref_mut() else { return };
    let (d, files) = (&mut p.disp, h.files.as_ref());
    d.ensure();
    let area = [128 + MARGIN, 32 + MARGIN, d.surfaces[0].w - MARGIN, d.surfaces[0].h - 32 - MARGIN];
    let before = (d.cur, d.clip);
    let c = ink(files);
    d.target(b"screen");
    d.set_clip(area[0], area[1], area[2], area[3]);
    let mut y = area[1];
    for (line, error) in &lines {
        let w = (width(d, files, line.as_bytes()) + 2 * MARGIN + 1).min(area[2] - area[0]);
        let r: Rect = [area[0], y, area[0] + w, y + LINE];
        d.add("fill", r, &if *error { c.error } else { c.back }.to_string(), None);
        text(d, files, (r[0] + MARGIN, y + 1, r[2]), line, c.plain);
        y += LINE;
    }
    if costs {
        let w = 380.min(area[2] - area[0]);
        let r: Rect = [area[2] - w, y, area[2], y + LINE * (table.len().max(1) as i32 + 1)];
        d.add("fill", r, &c.back.to_string(), None);
        d.add("fill", [r[0], r[1], r[2], r[1] + LINE], &c.bar.to_string(), None);
        let at = [r[0] + MARGIN, r[0] + 160, r[0] + 250, r[0] + 315, r[2]];
        let mut row = |y: i32, cells: [&str; 4], color: i32| {
            for (i, cell) in cells.iter().enumerate() {
                text(d, files, (at[i], y + 1, at[i + 1]), cell, color);
            }
        };
        row(r[1], ["Mod costs (Ctrl+F11)", "", "average", "most"], c.plain);
        for (i, [name, what, average, most]) in table.iter().enumerate() {
            row(r[1] + LINE * (i as i32 + 1), [name, what, average, most], c.plain);
        }
        if table.is_empty() {
            row(r[1] + LINE, ["nothing measured yet", "", "", ""], c.dim);
        }
    }
    (d.cur, d.clip) = before;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_track_averages_the_last_periods() {
        let mut t = Track::default();
        for n in 0..WINDOW as u64 + 10 {
            t.add(n);
            t.add(1);
            t.close();
        }
        assert_eq!(t.periods, 160);
        assert_eq!(t.most, 160);
        // the last 150 are 11 to 160
        assert_eq!(t.recent(), (85, 160));
        assert_eq!(t.total, (1..=160).sum::<u64>());
        assert_eq!(t.average(), 80);
        assert_eq!(Track::default().recent(), (0, 0));
    }

    #[test]
    fn an_error_is_one_line_and_leaves_with_its_scripts_but_a_notice_stays() {
        assert_eq!(one_line("trapped:\nbacktrace:\r\n\t0: x\x1b"), "trapped: backtrace: 0: x");
        let mine = || lock(&SHOWN).iter().filter(|s| s.name == "Forgets").map(|s| s.text.clone()).collect::<Vec<_>>();
        show("Forgets", "an error", true);
        show("Forgets", "a file for the match changed", false);
        forget(Some("Forgets"));
        assert_eq!(mine(), ["a file for the match changed"]);
        forget(None);
        assert_eq!(mine(), [""; 0]);
    }

    #[test]
    fn an_amount_is_steps_or_milliseconds() {
        assert_eq!([0, 9_999, 12_345, 1_250_000].map(|n| amount(true, n)), ["0", "9999", "12 k", "1.2 M"]);
        assert_eq!(amount(false, 1234), "1.23 ms");
    }
}
