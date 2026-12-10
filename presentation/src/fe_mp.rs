//! The multiplayer menus (frontend spec 4.E) and the multiplayer battle room (4.G).

pub unsafe fn open_from_main() {}
pub unsafe fn end_state0() {}
pub unsafe fn end_state1() {}

// ---- the frontend's hooks (fe.rs calls them for every module of this kind) ---------------------------------------------------
use crate::gui::Layer;
/// `Load`: the module's state is made.
pub unsafe fn load() {}
/// A gadget of a layer of this module was selected: `Some(true)` when the layer stays, `Some(false)` when it closes, `None` when the
/// layer is not this module's.
pub unsafe fn selected(_l: &mut Layer, _gi: usize, _btn: i32) -> Option<bool> {
    None
}
/// The owner's close rule of a layer of this module; true when the layer is this module's.
pub unsafe fn on_close(_l: &mut Layer) -> bool {
    false
}
/// A frame of a stage this module owns; true when the stage is its.
pub unsafe fn stage(_st: i32) -> bool {
    false
}
/// Before a selected gadget of the top layer is handled (the update's step 9), and the keys the layer left.
pub unsafe fn hook_select(_l: &mut Layer) {}
/// A click changed the selection of a list.
pub unsafe fn list_changed(_l: &mut Layer, _gi: usize) {}
/// A slider's knob moved (a drag or a step).
pub unsafe fn slider_changed(_l: &mut Layer, _gi: usize) {}
/// An action that a handler asked for runs after the update (`fe.pend`); true when the action is this module's.
pub unsafe fn pend(_p: i32) -> bool {
    false
}
