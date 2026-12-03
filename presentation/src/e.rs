//! Chapter 4.E: the camera and the minimap (4.E).
#![allow(dead_code)]

use crate::mem::*;

/// `Load`.
pub unsafe fn load() {}

/// The match is set up (the load's frame): resets the camera state and the minimap.
pub unsafe fn match_start() {}

/// The first view of the match: the start camera (4.E.3).
pub unsafe fn first_view() {}

/// A sim event of the frame (shake requests, the commander focus, the radar events), at `tick`.
pub unsafe fn event(_ev: usize, _tick: i32) {}

/// The frame's input events that move the camera (the mouse of 4.E.6), taken in at the start of the frame.
pub unsafe fn frame_start() {}

/// The camera's step of one tick (4.E.4): follow, approach, shake (two draws), clamp.
pub unsafe fn camera_step(_tick: i32) {}

/// The keys of the frame (4.E.6), after the last tick step.
pub unsafe fn frame_keys() {}

pub static mut SCROLL: [i32; 2] = [0, 0];

#[inline]
pub fn scroll_x() -> i32 {
    unsafe { SCROLL[0] }
}
#[inline]
pub fn scroll_y() -> i32 {
    unsafe { SCROLL[1] }
}

pub unsafe fn followed_unit() -> Option<u32> {
    None
}
pub unsafe fn cursor_world() -> (i32, i32, i32) {
    (0, 0, 0)
}
