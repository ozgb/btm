//! The cursor line of a frame: which pixels of the picture shown the cursor's sprite covers (section 4.4, "The cursor").

use std::collections::HashMap;

use btm_raster::raster::{Renderer, Target};

/// The number of frames of each cursor picture seen, so that an entry is counted once.
/// A made, unknown or target picture: one frame, named as it is.
fn is_single(picture: &str) -> bool {
    picture.starts_with('@') || picture.starts_with('?') || picture.starts_with("target:")
}

#[derive(Default)]
pub struct FrameCounts(HashMap<String, usize>);

impl FrameCounts {
    /// The frames of a cursor picture: one for a made, unknown or target picture, and for a GAF entry the frames it holds.
    fn count(&mut self, r: &mut Renderer, picture: &str) -> usize {
        if is_single(picture) {
            return 1;
        }
        *self.0.entry(picture.to_string()).or_insert_with(|| (0..1024).take_while(|k| r.picture(&format!("{picture}:{k}")).is_some()).count())
    }
}

/// The pixels, as `(x, y, index)`, that one frame of `picture` draws as a `sprite` item would with its origin at `(x, y)`,
/// clipped to the 640 by 480 frame. The frame is number `(t div 33) mod n` of the entry's `n` frames, `t` being `t_ms`.
///
/// The sprite is drawn twice, on a target filled with 0 and on one filled with 255: a pixel the sprite wrote is the same
/// in both.
pub fn cursor_pixels(r: &mut Renderer, counts: &mut FrameCounts, picture: &str, x: i32, y: i32, t_ms: u32) -> Vec<(i32, i32, u8)> {
    if picture == "-" {
        return Vec::new();
    }
    let n = counts.count(r, picture);
    if n == 0 {
        return Vec::new();
    }
    let pic = if is_single(picture) {
        picture.to_string()
    } else {
        format!("{picture}:{}", (t_ms / 33) as usize % n)
    };
    const SCRATCH: &str = "\u{1}cursor";
    let (xs, ys) = (x.to_string(), y.to_string());
    let mut runs = Vec::new();
    for fill in [0u8, 255u8] {
        let mut t = Target::new(640, 480);
        t.pix.fill(fill);
        r.targets.insert(SCRATCH.to_string(), t);
        // A panic inside the item loses the cursor, as it loses an item of a frame; the scratch target does not stay behind.
        let drawn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| r.item(&["sprite", SCRATCH, "0", "0", "640", "480", &pic, &xs, &ys])));
        let pix = r.targets.remove(SCRATCH).map(|t| t.pix).unwrap_or_default();
        if drawn.is_err() {
            return Vec::new();
        }
        runs.push(pix);
    }
    let mut out = Vec::new();
    if runs.iter().all(|p| p.len() == 640 * 480) {
        for i in 0..640 * 480 {
            if runs[0][i] == runs[1][i] {
                out.push(((i % 640) as i32, (i / 640) as i32, runs[0][i]));
            }
        }
    }
    out
}
