//! Chapter 4.E.9 to 4.E.14: the minimap (radar events, the three targets, the pictures and their items).
#![allow(dead_code)]

/// The load's frame: the match is set up (the geometry and the surfaces are made at the first radar event).
pub unsafe fn match_start() {}

/// A radar event (`SIM_EVENT_RADAR_UNITS` 34, `SIM_EVENT_RADAR_MAPPED` 35) at `tick`; other kinds do nothing here.
pub unsafe fn event(_ev: usize, _tick: i32) {}

/// The items the panel pass makes on `screen` for the minimap (4.E.13), in a frame with a view that held a radar event.
pub unsafe fn panel_items() {}

/// Called at the end of the frame's events (the load's frame: the pictures of 4.E.14 are made after its last radar event).
pub unsafe fn after_events() {}
