//! Chapter 4.C: the units and their models (4.C).
#![allow(dead_code)]

/// A match is set up: every unit's memory is clear.
pub unsafe fn match_start() {}

/// Applies the frame's poses and `SIM_EVENT_REMOVE_UNIT_SPEECH` events in tick order (4.C.5, State 3.C); called once, before
/// the frame's first item, when the frame has a view.
pub unsafe fn apply_poses() {}

/// A `SIM_EVENT_REMOVE_UNIT_SPEECH` of unit `id`: clears its memory.
pub unsafe fn remove_unit(_id: u32) {}

/// Draws the unit whose `ViewUnit` row is at `u`: its `model` item and its `cargo` items (4.C.2 to 4.C.7); the selection box
/// is made by the caller.
pub unsafe fn draw_unit(_u: usize) {}

/// Draws the feature row at `f` as a model (4.C.8, 4.B.8).
pub unsafe fn draw_feature_model(_f: usize) {}

/// The footprint (fx, fz) in cells and the model height `H` (16.16) of a unit definition (4.C.3).
pub unsafe fn bounds(_def: u32) -> (i32, i32, i32) {
    (0, 0, 0)
}
