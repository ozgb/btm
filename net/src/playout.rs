//! When a guest's live match starts its frames (docs/multiplayer-implementation.md, 4.2): just after the tick each one plays is
//! expected, so that a tick waits a few milliseconds for its frame and not up to a whole one, and never comes just too late for it.
//! Times are microseconds of one clock of the caller's.
use std::collections::VecDeque;

/// The arrivals the expectation is made of, and the fewest that make one.
const WINDOW: usize = 128;
const ENOUGH: usize = 32;
/// The most a frame starts after the expected arrival of its tick. A tick later than that is played a frame late: waiting for it
/// would delay every order to hide a rare hitch.
pub const MARGIN_MAX: f64 = 15_000.0;
/// What the margin has beyond the lateness seen, for the wait of the threads for each other.
const SLACK: f64 = 2_000.0;
/// An arrival this far off is no jitter. Arrivals that stay off for `MOVED` mean that the host's clock or
/// the way here changed (a pause, a stall, another route).
const OFF: f64 = 2.0 * MARGIN_MAX;
const MOVED: u64 = 250_000;
/// The most one frame's start is moved, later and earlier. Earlier has to make up for a tick of 33 ms against a frame of 33.3.
const LATER: f64 = 2_000.0;
const EARLIER: f64 = 500.0;

struct Fit {
    /// the tick the line starts at, its expected arrival and the time from tick to tick
    tick: u32,
    at: f64,
    period: f64,
    margin: f64,
}

impl Fit {
    fn expected(&self, tick: u32) -> f64 {
        self.at + (tick as f64 - self.tick as f64) * self.period
    }
}

#[derive(Default)]
pub struct Playout {
    samples: VecDeque<(u32, u64)>,
    /// every arrival, those that make no sample among them
    recent: VecDeque<(u32, u64)>,
    off_since: Option<u64>,
    fit: Option<Fit>,
}

/// The least-squares line through `(tick, arrival)`, as the arrival at tick 0 and the time per tick.
fn line(points: &[(f64, f64)]) -> Option<(f64, f64)> {
    let n = points.len() as f64;
    let (mx, my) = (points.iter().map(|p| p.0).sum::<f64>() / n, points.iter().map(|p| p.1).sum::<f64>() / n);
    let xx: f64 = points.iter().map(|p| (p.0 - mx).powi(2)).sum();
    let xy: f64 = points.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    (xx > 0.0).then(|| (my - mx * xy / xx, xy / xx))
}

/// The points' distances from the line, least first.
fn off_line(points: &[(f64, f64)], (at, period): (f64, f64)) -> Vec<f64> {
    let mut v: Vec<f64> = points.iter().map(|p| p.1 - at - p.0 * period).collect();
    v.sort_by(f64::total_cmp);
    v
}

impl Playout {
    /// Bundles up to that of `tick` have come. Of several that come at once only the last was not held up on the way.
    pub fn arrived(&mut self, tick: u32, now: u64) {
        self.recent.push_back((tick, now));
        if self.recent.len() > WINDOW {
            self.recent.pop_front();
        }
        if self.fit.as_ref().is_some_and(|f| (now as f64 - f.expected(tick)).abs() > OFF) {
            if now - *self.off_since.get_or_insert(now) < MOVED {
                return;
            }
            self.restart();
        }
        self.off_since = None;
        self.samples.push_back((tick, now));
        if self.samples.len() > WINDOW {
            self.samples.pop_front();
        }
        self.fit = self.make_fit();
    }

    /// The ticks come at another pace from here: the match's speed changed.
    pub fn restart(&mut self) {
        self.samples.clear();
        self.off_since = None;
        self.fit = None;
    }

    fn make_fit(&self) -> Option<Fit> {
        if self.samples.len() < ENOUGH {
            return None;
        }
        let (tick, from) = self.samples[0];
        let mut points: Vec<(f64, f64)> = self.samples.iter().map(|(t, at)| ((t - tick) as f64, (at - from) as f64)).collect();
        let first = line(&points)?;
        let off = off_line(&points, first);
        let middle = off[off.len() / 2];
        points.retain(|p| (p.1 - first.0 - p.0 * first.1 - middle).abs() <= OFF);
        let l = if points.len() >= ENOUGH / 2 { line(&points)? } else { first };
        let off = off_line(&points, l);
        if off.is_empty() || l.1 <= 0.0 {
            return None;
        }
        let middle = off[off.len() / 2];
        let late = off[(off.len() - 1) * 97 / 100] - middle;
        Some(Fit { tick, at: from as f64 + l.0 + middle, period: l.1, margin: (late + SLACK).min(MARGIN_MAX) })
    }

    /// Whether a frame of `frame` microseconds plays one tick, so that the frames can follow the ticks.
    pub fn follows(&self, frame: u64) -> bool {
        self.fit.as_ref().is_some_and(|f| (f.period / frame as f64 - 1.0).abs() < 0.02)
    }

    /// When the frame meant for `at`, which plays `tick`, starts.
    pub fn frame_start(&self, tick: u32, at: u64, frame: u64) -> u64 {
        let Some(f) = self.fit.as_ref().filter(|_| self.follows(frame)) else { return at };
        let off = f.expected(tick) + f.margin - at as f64;
        let off = off - (off / f.period).round() * f.period;
        (at as f64 + off.clamp(-EARLIER, LATER)) as u64
    }

    /// When `tick` came.
    pub fn came(&self, tick: u32) -> Option<u64> {
        let i = self.recent.partition_point(|(t, _)| *t < tick);
        self.recent.get(i).map(|(_, at)| *at)
    }

    pub fn margin(&self) -> Option<u64> {
        self.fit.as_ref().map(|f| f.margin as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: u64 = 33_333;

    struct Rng(u64);
    impl Rng {
        fn below(&mut self, n: u64) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0 % n.max(1)
        }
    }

    /// The arrivals of ticks closed every `period`, each up to `jitter` late; one in `lost` comes with the next tick (0: none).
    fn arrivals(from: u64, first: u32, ticks: u32, period: u64, jitter: u64, lost: u64) -> Vec<(u32, u64)> {
        let mut r = Rng(0x9e37_79b9_7f4a_7c15);
        let mut v = Vec::new();
        for i in 0..ticks {
            let late = 500 + r.below(jitter + 1);
            if lost == 0 || r.below(lost) != 0 {
                let at = from + i as u64 * period + late;
                v.push((first + i, v.last().map_or(at, |(_, before): &(u32, u64)| at.max(*before))));
            }
        }
        v
    }

    #[derive(Debug)]
    struct Seen {
        /// frames that played other than one tick, of a thousand
        uneven: u64,
        /// the mean wait of a tick for its frame
        wait: u64,
        last: u32,
    }

    /// A guest's frames over `coming`, counted once `settle` has passed.
    fn play(coming: &[(u32, u64)], paced: bool, settle: u64) -> Seen {
        let mut p = Playout::default();
        let mut r = Rng(77);
        let (mut at, mut i, mut n) = (20_000u64, 0, 0u32);
        let (mut frames, mut uneven, mut waits, mut played) = (0, 0, 0, 0);
        let end = coming.last().unwrap().1;
        while at < end {
            while i < coming.len() && coming[i].1 <= at {
                p.arrived(coming[i].0, coming[i].1);
                i += 1;
            }
            let start = if paced { p.frame_start(n + 1, at, FRAME) } else { at };
            assert!(start + 500 >= at && start <= at + 2_000);
            // the thread wakes a little late
            let now = start + r.below(200);
            while i < coming.len() && coming[i].1 <= now {
                p.arrived(coming[i].0, coming[i].1);
                i += 1;
            }
            let newest = if i == 0 { 0 } else { coming[i - 1].0 };
            let mut steps = 0;
            while n < newest && steps < 5 {
                n += 1;
                steps += 1;
                if now > settle {
                    waits += now - p.came(n).unwrap();
                    played += 1;
                }
            }
            if now > settle {
                frames += 1;
                uneven += (steps != 1) as u64;
            }
            at = start + FRAME;
        }
        Seen { uneven: uneven * 1000 / frames, wait: waits / played, last: n }
    }

    #[test]
    fn frames_follow_the_ticks_and_wait_less() {
        for (jitter, most_uneven, most_wait) in [(1_000, 1, 4_000), (5_000, 5, 7_000), (10_000, 15, 11_000)] {
            for period in [33_000, 33_333, 33_500] {
                let a = arrivals(0, 1, 3_000, period, jitter, 0);
                let (before, after) = (play(&a, false, 5_000_000), play(&a, true, 5_000_000));
                assert!(after.uneven <= most_uneven && after.wait <= most_wait, "jitter {jitter}, period {period}: {before:?} {after:?}");
                assert!(period == 33_333 || after.uneven < before.uneven, "jitter {jitter}, period {period}: {before:?} {after:?}");
                assert!(after.last >= 2_998);
            }
        }
    }

    #[test]
    fn a_lost_datagram_costs_its_own_hitch_and_no_delay() {
        let a = arrivals(0, 1, 9_000, 33_000, 2_000, 50);
        let after = play(&a, true, 5_000_000);
        // a frame with no tick and one with two, for each one lost
        assert!(after.uneven <= 50 && after.wait <= 6_000, "{after:?}");
    }

    #[test]
    fn the_margin_has_a_bound() {
        let mut p = Playout::default();
        for (t, at) in arrivals(0, 1, 300, 33_000, 80_000, 0) {
            p.arrived(t, at);
        }
        assert_eq!(p.margin(), Some(MARGIN_MAX as u64));
    }

    #[test]
    fn frames_follow_again_after_a_pause() {
        let mut a = arrivals(0, 1, 600, 33_000, 3_000, 0);
        a.extend(arrivals(600 * 33_000 + 7_012_000, 601, 3_000, 33_000, 3_000, 0));
        let after = play(&a, true, 600 * 33_000 + 7_012_000 + 3_000_000);
        assert!(after.uneven <= 5 && after.wait <= 6_000, "{after:?}");
    }

    #[test]
    fn frames_follow_again_after_the_way_gets_longer() {
        for step in [35_000, 50_000, 65_000, 95_000] {
            let from = 600 * 33_000 + step;
            let mut a = arrivals(0, 1, 600, 33_000, 4_000, 0);
            a.extend(arrivals(from, 601, 1_000, 33_000, 4_000, 0));
            let after = play(&a, true, from + 2_000_000);
            assert!(after.uneven <= 3 && after.wait <= 6_000, "step {step}: {after:?}");
        }
    }

    #[test]
    fn another_pace_leaves_the_frames_alone() {
        for period in [22_000, 40_000, 66_000] {
            let mut p = Playout::default();
            for (t, at) in arrivals(0, 1, 200, period, 5_000, 0) {
                p.arrived(t, at);
            }
            assert!(p.margin().is_some() && !p.follows(FRAME) && p.frame_start(201, 1_234_567, FRAME) == 1_234_567);
        }
    }
}
