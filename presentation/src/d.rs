//! Chapter 4.D: the sim events, the particles, the projectiles, the explosions and the screen shake (4.D).
#![allow(dead_code)]

/// `Load`: the session's start.
pub unsafe fn load() {}

/// A match is set up: empty lists, the shake at rest, the explosion shadow pictures.
pub unsafe fn match_start() {}

/// The match has ended: every system is dropped.
pub unsafe fn match_end() {}

/// A sim event (the kinds of 4.D.3 that this part acts on) at `tick`; `ev` is the address of its `PresentationEvent`.
pub unsafe fn event(_ev: usize, _tick: i32) {}

/// The particle step of one tick (4.D.4.2).
pub unsafe fn step(_tick: i32) {}

/// The draws a frame's own drawing makes before it draws the lists (4.D.6.3: the creations for the exploded pieces).
pub unsafe fn frame_creations() {}

/// Draws particle layer `n` (0 to 9).
pub unsafe fn draw_layer(_n: u32) {}

/// The projectiles (stage 11).
pub unsafe fn draw_projectiles() {}

/// The explosions: exploded pieces, debris shadows, shards and sprites (stage 11).
pub unsafe fn draw_explosions() {}
