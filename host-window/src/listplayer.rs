//! A display list played through the host's own slots: each frame line is drawn by the rasteriser and presented.
//!
//! This is the glue between the gate host's rasteriser code and the display slots; the engine's live mode is to use the
//! same path for the frames of the presentation module.

use std::path::Path;

use btm_raster::run::{make_renderer, next_frame, Run};

use crate::cursor::{cursor_pixels, FrameCounts};
use crate::slots::{host_frame_lock, host_frame_present, host_frame_present_rect, host_frame_unlock, host_palette_create, HostFrame};
use crate::state::{lock, now_ms, shared};

pub struct ListPlayer {
    run: Run,
    text: String,
    last_palette: Vec<u8>,
    counts: FrameCounts,
}

/// What one frame line of the list was.
pub struct Played {
    pub tick: i32,
    /// The frame's indices as the rasteriser made them (before the cursor).
    pub pixels: Vec<u8>,
    pub palette: Vec<u8>,
}

impl ListPlayer {
    /// `None` when the game directory has no palette.
    pub fn new(game_dir: &Path, list: &Path) -> Option<ListPlayer> {
        let r = make_renderer(game_dir.to_str()?)?;
        let text: String = std::fs::read(list).ok()?.iter().map(|&c| c as char).collect();
        Some(ListPlayer { run: Run { r, pos: 0, done: Default::default(), trace: -1 }, text, last_palette: Vec::new(), counts: FrameCounts::default() })
    }

    /// Draw the next frame line of the list and present it. `None` at the end of the list.
    pub fn play_next(&mut self) -> Option<Played> {
        let lines: Vec<&str> = self.text.lines().collect();
        let (tick, cursor) = next_frame(&mut self.run, &lines)?;
        let pixels = self.run.r.targets.get("screen").map(|t| t.pix.clone()).unwrap_or_else(|| vec![0; 640 * 480]);
        let palette = self.run.r.tab.pal.to_vec();
        // The cursor line closes the frame: `cursor <picture> <x> <y>`, or `cursor - - -`.
        // Under `HOST_DISPLAY_WINDOWED` the system's pointer is shown and the cursor sprite is not drawn, so it is not made.
        let windowed = lock(&shared().display).kind() == Some(crate::display::Kind::Windowed);
        let overlay = match (cursor.get(1), cursor.get(2), cursor.get(3)) {
            (Some(&p), Some(x), Some(y)) if p != "-" && !windowed => {
                cursor_pixels(&mut self.run.r, &mut self.counts, p, btm_raster::raster::pnum(x), btm_raster::raster::pnum(y), now_ms())
            }
            _ => Vec::new(),
        };
        present(&pixels, &palette, &mut self.last_palette, overlay);
        Some(Played { tick, pixels, palette })
    }
}

/// Copy a finished frame into the back frame through the slots and present it with its cursor.
pub fn present(pixels: &[u8], palette: &[u8], last_palette: &mut Vec<u8>, cursor: Vec<(i32, i32, u8)>) {
    unsafe {
        if last_palette.as_slice() != palette {
            host_palette_create(palette.as_ptr());
            *last_palette = palette.to_vec();
        }
        let mut f = HostFrame { pixels: std::ptr::null_mut(), pitch: 0, width: 0, height: 0 };
        if host_frame_lock(0, &mut f) == 0 {
            for y in 0..480usize {
                std::ptr::copy_nonoverlapping(pixels.as_ptr().add(y * 640), f.pixels.offset(y as isize * f.pitch as isize), 640);
            }
            host_frame_unlock(0);
        }
    }
    let windowed = {
        let mut d = lock(&shared().display);
        d.set_cursor(cursor);
        d.kind() == Some(crate::display::Kind::Windowed)
    };
    if windowed {
        host_frame_present_rect(0, 0, 640, 480);
    } else {
        host_frame_present(1);
    }
}
