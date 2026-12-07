//! Interface spec 4.5: the top bar, the bottom panel and the score panel. (Stub: written by another session.)
#![allow(dead_code)]

/// `Load`: the session's start (the top bar's readout marks start at 0xFFFFFFFF, the shown record at 0).
pub unsafe fn load() {}
/// The match load (the frame with the load's events): what a match load resets (4.5, "State").
pub unsafe fn match_start() {}
/// A sim event of the frame (`SIM_EVENT_SCORE_FLASH` is the only kind this part reads).
pub unsafe fn event(_ev: usize, _tick: i32) {}
/// Stage 4 of the battle frame: the top bar and the bottom panel, with the whole screen as the clip. Called once in each frame
/// that has a view (the part makes its own change tests).
pub unsafe fn draw_bars() {}
/// Stage 19: the score panel (game types 2 and 3). Makes the decay step, the slide, its sounds and `PLAYERS_COMPACT_RANKS`; called
/// in every frame with a view, with the whole screen as the clip (the caller sets the battle view's clip after it).
pub unsafe fn draw_score_panel() {}
