//! The interface part's state and frame order (interface spec 4.1, 4.7). Stub accessors for the other files of the part.
#![allow(dead_code)]

/// The name (the first 16 bytes) of the gadget of the side panel's top layer under the pointer, empty when none (4.5, "Inputs").
pub unsafe fn hover_button() -> &'static [u8] {
    b""
}
/// The hover unit's id (4.7, "The hover unit"), or None.
pub unsafe fn hover_unit() -> Option<u32> {
    None
}
/// The definition (`featureIndex`) of the hover feature (4.7, "The cursor's ground point"), or -1 for none.
pub unsafe fn hover_feature() -> i32 {
    -1
}
/// Debug mode (F11, 4.7) and debug info (`i`).
pub unsafe fn debug_mode() -> bool {
    false
}
pub unsafe fn debug_info() -> bool {
    false
}
/// The score option (F4, code 229).
pub unsafe fn score_option() -> bool {
    false
}
/// Space is held (4.1, "Held keys"), and a text input has the focus (4.3).
pub unsafe fn space_held() -> bool {
    false
}
pub unsafe fn text_focus() -> bool {
    false
}
