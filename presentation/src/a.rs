//! Chapter 4.A: the frame, its terrain and its overlays (specs/presentation-battle.md, 4.A).
#![allow(dead_code)]

use crate::mem::*;

/// `Load`: resets the state of the session.
pub unsafe fn load() {}

/// A match is set up (the load's frame, or the first frame with a view): the message log, the options and the like.
pub unsafe fn match_start() {}

/// The match has ended (the frame after the ended frame).
pub unsafe fn match_end() {}

/// A sim event of the frame (every kind: this part takes the ones that write the message log), `ev` is the address of its
/// `PresentationEvent`, `tick` the tick it counts for.
pub unsafe fn event(_ev: usize, _tick: i32) {}

/// The keys and mouse of the frame's input that are this chapter's (debug mode, the pause, Shift held), in the frame's input
/// order; called once per frame before the ticks.
pub unsafe fn inputs() {}

/// The whole battle frame in the order of 4.A.2, when the frame has a view.
pub unsafe fn draw_frame() {}

/// After the frame's ticks and drawing (the expiry of the message log).
pub unsafe fn frame_end() {}

/// True when the unit with this id was in the visible list of the latest frame that drew (4.A.2.1).
pub unsafe fn was_visible(_id: u32) -> bool {
    false
}

/// The message of a `SIM_EVENT_FORCES_DESTROYED` (13) or `SIM_EVENT_PLAYER_LEFT` (22) event with its first argument and the raw
/// value `d::announce_draw` drew for it (4.A.7).
pub unsafe fn announce(_kind: u32, _arg: i32, _draw: u32) {}

/// The debug overlay's mode (4.A.4, 4.C.9): 0 to 4; while it is not 0 every model item says `cloak` 1.
pub unsafe fn overlay_mode() -> i32 {
    0
}
