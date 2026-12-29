//! What the load reads from the game's files (`specs/features.md`, "The load slots"). All that it keeps lives in the load region.
mod files;
mod gaf;
mod model;
mod number;
mod tdf;
mod types;

pub use files::{forget_files, list_files};
pub use types::{find_or_load, link_types, load_type};

use crate::import;
use btm_abi::{Field, LoadRef, Record, Text};
use core::ffi::CStr;

/// The bytes of a text, up to the NUL that ends it.
pub fn bytes_of<'a>(text: Text) -> &'a [u8] {
    // SAFETY: whoever made the handle promised a text, and nothing writes the names that the load is given.
    unsafe { CStr::from_ptr(text.addr() as *const _) }.to_bytes()
}

pub fn until_nul(bytes: &[u8]) -> &[u8] {
    let end = bytes.iter().position(|&byte| byte == 0).unwrap_or(bytes.len());
    &bytes[..end]
}

/// The text in a buffer that has a NUL.
fn text_in(buffer: &[u8]) -> &CStr {
    CStr::from_bytes_until_nul(buffer).unwrap_or(c"")
}

/// Writes the parts, one after the other, to `out`, and a NUL. No part has a NUL of its own.
fn join<'a>(out: &'a mut [u8], parts: [&[u8]; 3]) -> &'a CStr {
    let mut length = 0;
    for part in parts {
        out[length..length + part.len()].copy_from_slice(part);
        length += part.len();
    }
    out[length] = 0;
    // SAFETY: the NUL just written is the only one.
    unsafe { CStr::from_bytes_with_nul_unchecked(&out[..=length]) }
}

/// Whether a name of the shared memory, which a NUL ends when it is shorter than its field, is `name`, whatever the case.
fn is_named<const N: usize>(stored: Field<[u8; N]>, name: &[u8]) -> bool {
    name.len() <= N
        && name.iter().enumerate().all(|(i, byte)| stored.item(i).get().eq_ignore_ascii_case(byte))
        && (name.len() == N || stored.item(name.len()).get() == 0)
}

/// Ends the game with a message about `name`.
fn fatal(message: &[u8], name: &[u8]) -> ! {
    const LONGEST: usize = 200;
    let out = import::load_value::<[u8; 320]>();
    import::fatal_error(join(out, [message, &name[..name.len().min(LONGEST)], b""]))
}

/// A file in the load region, whose offsets become addresses.
#[derive(Clone, Copy)]
struct LoadedFile {
    base: u32,
    size: u32,
}

impl LoadedFile {
    fn read(path: &CStr) -> Option<Self> {
        let bytes = import::read_file(path)?;
        Some(LoadedFile { base: bytes.as_mut_ptr() as u32, size: bytes.len() as u32 })
    }

    /// Whether `length` bytes from `offset` are in the file.
    fn holds(self, offset: u32, length: u32) -> bool {
        offset <= self.size && length <= self.size - offset
    }

    /// As [`Self::holds`], from an address.
    fn holds_at(self, addr: u32, length: u32) -> bool {
        self.holds(addr.wrapping_sub(self.base), length)
    }

    /// The first record of the file.
    ///
    /// # Safety
    /// The file is large enough for an `R`.
    unsafe fn start<R: Record>(self) -> R {
        R::at(self.base)
    }

    /// Makes the offset in `field` the address of what it refers to. `None` when `length` bytes from there are not all in the file.
    fn locate<R: Record>(self, field: Field<LoadRef<R>>, length: u32) -> Option<R> {
        let offset = field.get().addr();
        if !self.holds(offset, length) {
            return None;
        }
        let addr = self.base.wrapping_add(offset);
        field.set(LoadRef::new(addr));
        // SAFETY: the caller asks for as many bytes as it reads of the record.
        Some(unsafe { R::at(addr) })
    }
}
