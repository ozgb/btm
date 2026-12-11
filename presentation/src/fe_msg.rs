//! The generic message box `MSGBOX.GUI` (frontend spec 4.F.9 to 4.F.11): the kit's message box (`dlg::msgbox`) opened from the
//! frontend. A handler asks for one; it opens after the update that made the request, in the frame of the request.

use crate::fe::*;

/// Asks for a message box with `text` (at most 319 bytes), wrapped to `wrap` pixels; `shown` says whether `OK` is shown and `fit`
/// whether the width is fitted to the text.
pub unsafe fn open(text: &[u8], wrap: i32, shown: bool, fit: bool) {
    // a box still waiting opens first: the later one comes on top of it (4.E.7, steps 8 and 9)
    if fe().msg_n != 0 {
        flush();
    }
    let f = fe();
    let n = text.len().min(319);
    f.msg[..n].copy_from_slice(&text[..n]);
    f.msg[n] = 0;
    f.msg_n = n as i32 + 1;
    f.msg_wrap = wrap;
    f.msg_shown = shown as i32;
    f.msg_fit = fit as i32;
}

/// Opens the box that was asked for.
pub unsafe fn flush() {
    let f = fe();
    if f.msg_n == 0 {
        return;
    }
    let n = (f.msg_n - 1) as usize;
    f.msg_n = 0;
    let t = crate::mem::bytes(f.msg.as_ptr() as usize, n);
    crate::dlg::msgbox(t, f.msg_wrap, f.msg_shown != 0, f.msg_fit != 0);
}
