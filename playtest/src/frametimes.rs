//! The frame times of a headless run (docs/performance.md): a line for each frame in the file that `BTM_FRAME_TIMES`
//! names, and at the end the percentiles of the game's work and of the drawing.

use std::io::Write;
use std::time::{Duration, Instant};

/// The first tick whose frames the percentiles count: the frames before it load the match, and tick 1's sets it up.
const FIRST_COUNTED_TICK: u32 = 2;

pub struct FrameTimes<W: Write> {
    out: W,
    /// The game's work and the drawing of each counted frame.
    game: Vec<Duration>,
    draw: Vec<Duration>,
    /// When the last frame was done with.
    done: Instant,
}

impl<W: Write> FrameTimes<W> {
    pub fn new(out: W) -> Self {
        FrameTimes { out, game: Vec::new(), draw: Vec::new(), done: Instant::now() }
    }

    /// One frame, drawn: its number, the game's tick and ticks run for it, the game's work on it, the drawing, and how many
    /// operations it drew. `received` is when the drawing side got it, so that the line also has how long it waited.
    pub fn frame(&mut self, (frame, tick, steps): (u32, u32, u32), game: Duration, draw: Duration, received: Instant, ops: usize) -> std::io::Result<()> {
        let waited = received.saturating_duration_since(self.done);
        self.done = Instant::now();
        if tick >= FIRST_COUNTED_TICK {
            self.game.push(game);
            self.draw.push(draw);
        }
        writeln!(self.out, "{frame} {tick} {steps} {} {} {} {ops}", game.as_micros(), draw.as_micros(), waited.as_micros())
    }

    /// Ends the file and gives the summary line.
    pub fn finish(mut self) -> std::io::Result<String> {
        self.out.flush()?;
        Ok(format!("{} frames from tick {FIRST_COUNTED_TICK}: game {}; drawing {}", self.game.len(), percentiles(&mut self.game), percentiles(&mut self.draw)))
    }
}

/// The median, the 99th percentile and the longest, by nearest rank.
fn percentiles(times: &mut [Duration]) -> String {
    times.sort_unstable();
    let at = |percent: usize| times.get((times.len() * percent / 100).min(times.len().saturating_sub(1))).map_or(0.0, |t| t.as_secs_f64() * 1e3);
    format!("median {:.2} ms, p99 {:.2} ms, max {:.2} ms", at(50), at(99), at(100))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_has_every_frame_and_the_summary_leaves_out_the_load() {
        let ms = Duration::from_millis;
        let mut file = Vec::new();
        let mut times = FrameTimes::new(&mut file);
        times.frame((1, 0, 0), ms(400), ms(90), Instant::now(), 3).unwrap();
        times.frame((2, 1, 1), ms(50), ms(80), Instant::now(), 4).unwrap();
        for i in 0..100u32 {
            times.frame((3 + i, 2 + i, 1), ms(u64::from(i) + 1), ms(2), Instant::now(), 5).unwrap();
        }
        let summary = times.finish().unwrap();
        assert_eq!(summary, "100 frames from tick 2: game median 51.00 ms, p99 100.00 ms, max 100.00 ms; drawing median 2.00 ms, p99 2.00 ms, max 2.00 ms");
        let file = String::from_utf8(file).unwrap();
        assert_eq!(file.lines().count(), 102);
        let first: Vec<&str> = file.lines().next().unwrap().split(' ').collect();
        assert_eq!(first[..5], ["1", "0", "0", "400000", "90000"]);
        assert_eq!(first[6], "3");
    }

    #[test]
    fn a_run_that_ends_in_the_load_has_a_summary() {
        let times = FrameTimes::new(Vec::new());
        assert!(times.finish().unwrap().starts_with("0 frames from tick 2: game median 0.00 ms"));
    }
}
