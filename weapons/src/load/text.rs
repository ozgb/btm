//! Texts of the load region.
use crate::import::load_slice;
use btm_abi::{LoadRef, Pod, Text};

/// Bytes of the load region that nothing writes any more.
pub type Bytes = &'static [u8];

/// Where some `Bytes` are, as a table of the load region stores it.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct StoredBytes {
    addr: u32,
    len: u32,
}

// SAFETY: two words.
unsafe impl Pod for StoredBytes {}

impl StoredBytes {
    pub fn new(bytes: Bytes) -> Self {
        StoredBytes { addr: bytes.as_ptr() as usize as u32, len: bytes.len() as u32 }
    }

    pub fn get(self) -> Bytes {
        if self.addr == 0 {
            return &[];
        }
        // SAFETY: only `new` gives the fields other values than 0, from bytes that stay.
        unsafe { core::slice::from_raw_parts(self.addr as usize as *const u8, self.len as usize) }
    }
}

/// The bytes of a text up to its NUL.
///
/// # Safety
/// The text is in the linear memory, and nothing writes it any more.
pub unsafe fn bytes_at(addr: u32) -> Bytes {
    /// A longer text is cut.
    const LONGEST: usize = 4096;
    let first = addr as usize as *const u8;
    let mut len = 0;
    while len < LONGEST && first.add(len).read() != 0 {
        len += 1;
    }
    core::slice::from_raw_parts(first, len)
}

/// A copy of a text in the load region, whose new memory has the NUL after it.
pub fn keep(text: &[u8]) -> LoadRef<Text> {
    let copy = load_slice(text.len() + 1);
    copy[..text.len()].copy_from_slice(text);
    LoadRef::new(copy.as_ptr() as usize as u32)
}

pub fn until_nul(bytes: &[u8]) -> &[u8] {
    let end = bytes.iter().position(|&byte| byte == 0);
    &bytes[..end.unwrap_or(bytes.len())]
}

/// At most the first `len` bytes.
pub fn cut(bytes: &[u8], len: usize) -> &[u8] {
    &bytes[..bytes.len().min(len)]
}

/// A file's name up to its last `.`, or all of a name without one.
pub fn stem(name: &[u8]) -> &[u8] {
    const LONGEST: usize = 255;
    let end = name.iter().rposition(|&byte| byte == b'.');
    cut(&name[..end.unwrap_or(name.len())], LONGEST)
}

/// The order of two names without regard to case.
pub fn compare(a: &[u8], b: &[u8]) -> core::cmp::Ordering {
    a.iter().map(u8::to_ascii_lowercase).cmp(b.iter().map(u8::to_ascii_lowercase))
}
