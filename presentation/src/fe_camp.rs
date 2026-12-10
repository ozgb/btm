//! The campaign screens (frontend spec 4.B.4 to 4.B.10) and the campaign parts of the end screens (4.F.6, 4.F.7, 4.F.13).

use crate::gui::Layer;

pub unsafe fn open_newgame() {}
pub unsafe fn mission_result(_won: bool) {}
pub unsafe fn mission_exists(_i: i32) -> bool {
    false
}
/// Branches A and B of the end state 5 (4.F.6); true when one was taken.
pub unsafe fn end_branch() -> bool {
    false
}
pub unsafe fn end_state6() {}
pub unsafe fn end_fill_missions(_l: &mut Layer) {}
/// `Start` or a double click on a mission of the end mission screen; true when the layer stays.
pub unsafe fn end_start(_l: &mut Layer) -> bool {
    true
}
