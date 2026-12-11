//! The generic message box `MSGBOX.GUI` (frontend spec 4.F.9 to 4.F.11): the kit's message box (`dlg::msgbox`) opened from the
//! frontend. A handler asks for one; it opens after the update that made the request, in the frame of the request. A request
//! never opens a box itself, so that no handler (running inside the update of a layer) calls the update that a box opens with: the
//! boxes that wait open in the order they were asked for, when the frame loop (or a stage) flushes.

use crate::fe::*;

/// Asks for a message box with `text` (at most 319 bytes), wrapped to `wrap` pixels; `shown` says whether `OK` is shown and `fit`
/// whether the width is fitted to the text. A box that waits opens first: the later one comes on top of it (4.E.7, steps 8 and 9).
#[inline(never)]
pub unsafe fn open(text: &[u8], wrap: i32, shown: bool, fit: bool) {
    let f = fe();
    let k = (f.msg_count as usize).min(MSG_Q - 1);
    let n = text.len().min(319);
    let m = &mut f.msgs[k];
    m.text[..n].copy_from_slice(&text[..n]);
    m.text[n] = 0;
    m.n = n as i32 + 1;
    m.wrap = wrap;
    m.shown = shown as i32;
    m.fit = fit as i32;
    f.msg_count = k as i32 + 1;
}

/// Opens the boxes that were asked for, the oldest first. A box asked for while these open waits for the next flush.
#[inline(never)]
pub unsafe fn flush() {
    let n = fe().msg_count as usize;
    for k in 0..n {
        open_one(k);
    }
    // the requests made meanwhile move to the front
    let f = fe();
    let more = f.msg_count as usize - n;
    for k in 0..more {
        f.msgs[k] = f.msgs[n + k];
    }
    f.msg_count = more as i32;
}

#[inline(never)]
unsafe fn open_one(k: usize) {
    let m = &fe().msgs[k];
    let t = crate::mem::bytes(m.text.as_ptr() as usize, (m.n - 1) as usize);
    crate::dlg::msgbox(t, m.wrap, m.shown != 0, m.fit != 0);
}
