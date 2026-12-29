//! The NUL-terminated texts of the callers, and the building of a data path (`specs/engine.md`, 4.10).
use crate::block::given;
use btm_abi::{Array, Record, Text};

/// The bytes of a text before its NUL.
pub fn len(text: Text) -> u32 {
    // SAFETY: the text goes on to its NUL.
    let bytes = unsafe { Array::<u8>::at(text.addr()) };
    let mut len = 0;
    while bytes.nth(len).get() != 0 {
        len += 1;
    }
    len
}

/// # Safety
/// While the result lives nothing writes to the text.
pub unsafe fn bytes<'a>(text: Text) -> &'a [u8] {
    core::slice::from_raw_parts(text.addr() as *const u8, len(text) as usize)
}

/// Copies `len` bytes, and gives the address after them. The two places may overlap.
///
/// # Safety
/// Both places are in the linear memory, and no Rust reference to the second is live.
pub unsafe fn copy(from: u32, to: u32, len: u32) -> u32 {
    (from as *const u8).copy_to(to as *mut u8, len as usize);
    to + len
}

/// The buffer has room for the whole path. `extension` may be null.
#[no_mangle]
pub extern "C" fn BuildDataPath(buffer: u32, dir: Text, name: Text, extension: Text) -> u32 {
    let (dir_len, name_len) = (len(dir), len(name));
    // SAFETY: the caller's buffer, which has room for the path.
    let path = unsafe { Array::<u8>::at(buffer) };
    // SAFETY: as for `path`.
    unsafe {
        copy(dir.addr(), buffer, dir_len);
        path.nth(dir_len).set(b'\\');
        copy(name.addr(), buffer + dir_len + 1, name_len);
    }
    let mut end = dir_len + 1 + name_len;
    if let Some(extension) = given(extension).filter(|extension| !extension.is_empty()) {
        end = (0..end).rev().find(|&place| path.nth(place).get() == b'.').unwrap_or(end);
        path.nth(end).set(b'.');
        let extension_len = len(extension);
        // SAFETY: as for `path`.
        unsafe { copy(extension.addr(), buffer + end + 1, extension_len) };
        end += 1 + extension_len;
    }
    path.nth(end).set(0);
    buffer
}
