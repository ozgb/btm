//! The generic message box `MSGBOX.GUI` (frontend spec 4.F.9 to 4.F.11).

/// Opens a message box with `text`, wrapped to `wrap` pixels; `shown` says whether `OK` is shown, `fit` whether the width is fitted.
pub unsafe fn open(_text: &[u8], _wrap: i32, _shown: bool, _fit: bool) {}
