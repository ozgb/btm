//! The files that the load finds and reads.
use super::text::{stem, until_nul};
use crate::import::load_slice;
use core::ffi::{c_char, CStr};

/// A find record (`kit:docs/module-abi.md`, section 17).
#[repr(C)]
struct FoundFile {
    attributes: u32,
    times: [u32; 2],
    /// The time of the last write, which is 0 for a file of an archive.
    write_time: u32,
    size: u32,
    name: [u8; 260],
}

#[link(wasm_import_module = "files")]
unsafe extern "C" {
    #[link_name = "LengthByName"]
    fn length_by_name(name: *const u8) -> i32;
    #[link_name = "ReadAt"]
    fn read_at(name: *const u8, buffer: *mut u8, pos: i32, size: i32) -> u32;
    #[link_name = "FindFirst"]
    fn find_first(path: *const c_char, out: &mut FoundFile, state: i32, recursive: i32) -> i32;
    #[link_name = "FindNext"]
    safe fn find_next(search: i32, out: &mut FoundFile) -> i32;
    #[link_name = "FindClose"]
    safe fn find_close(search: i32) -> i32;
}

/// Gives `visit` the name of each file of the archives that the pattern finds.
pub fn found_files(pattern: &CStr, mut visit: impl FnMut(&[u8])) {
    const NONE: i32 = -1;
    const ALL_ARCHIVES: i32 = -1;
    let mut found = FoundFile { attributes: 0, times: [0; 2], write_time: 0, size: 0, name: [0; 260] };
    // SAFETY: the import reads the text.
    let search = unsafe { find_first(pattern.as_ptr(), &mut found, ALL_ARCHIVES, 1) };
    if search == NONE {
        return;
    }
    loop {
        let name = until_nul(&found.name);
        if name != b"." && name != b".." && found.write_time == 0 {
            visit(name);
        }
        if find_next(search, &mut found) == NONE {
            break;
        }
    }
    find_close(search);
}

/// Reads files whole, by paths that it makes in a buffer of the load region.
pub struct FileReader {
    path: &'static mut [u8],
}

impl FileReader {
    pub fn new() -> Self {
        FileReader { path: load_slice(512) }
    }

    /// The bytes of a file, or `None` for one that is missing or empty. The path is the folder, the name up to its last `.`, and the
    /// extension.
    pub fn read(&mut self, folder: &[u8], name: &[u8], extension: &[u8]) -> Option<&'static mut [u8]> {
        /// Zeroes after the file.
        const TAIL: usize = 8;
        let mut end = 0;
        for part in [folder, stem(name), extension, b"\0"] {
            self.path[end..end + part.len()].copy_from_slice(part);
            end += part.len();
        }
        let path = self.path.as_ptr();
        // SAFETY: the import reads the path, which ends with a NUL.
        let size = unsafe { length_by_name(path) };
        if size <= 0 {
            return None;
        }
        let buffer = load_slice(size as usize + TAIL);
        // SAFETY: as before, and the import writes at most `size` bytes.
        let is_read = unsafe { read_at(path, buffer.as_mut_ptr(), 0, size) } != 0;
        is_read.then(|| &mut buffer[..size as usize])
    }
}
