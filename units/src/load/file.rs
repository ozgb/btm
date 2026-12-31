//! The files that the load finds and reads.
use super::import::load_bytes;
use super::text::{cut, decimal, stem, until_nul};
use core::ffi::{c_char, CStr};

/// A find record (`kit:docs/module-abi.md`, section 17).
#[repr(C)]
struct FoundFile {
    unread: [u32; 5],
    name: [u8; 260],
}

#[link(wasm_import_module = "files")]
unsafe extern "C" {
    #[link_name = "LengthByName"]
    fn length_by_name(path: *const c_char) -> i32;
    #[link_name = "ReadAt"]
    fn read_at(path: *const c_char, buffer: *mut u8, pos: i32, size: i32) -> u32;
    #[link_name = "FindFirst"]
    fn find_first(path: *const c_char, out: &mut FoundFile, state: i32, recursive: i32) -> i32;
    #[link_name = "FindNext"]
    safe fn find_next(search: i32, out: &mut FoundFile) -> i32;
    #[link_name = "FindClose"]
    safe fn find_close(search: i32) -> i32;
}

/// Gives `visit` the name of each file that the pattern finds.
pub fn found_files(pattern: &CStr, mut visit: impl FnMut(&[u8])) {
    found_entries(pattern, |name, _, _| visit(name));
}

/// Gives `visit` the name, the attributes (word 0) and the last write time (word 3, 0 for an entry of an archive) of each entry
/// that the pattern finds.
pub fn found_entries(pattern: &CStr, mut visit: impl FnMut(&[u8], u32, u32)) {
    const NONE: i32 = -1;
    const ALL_ARCHIVES: i32 = -1;
    /// A longer name is cut.
    const LONGEST: usize = 259;
    let mut found = FoundFile { unread: [0; 5], name: [0; 260] };
    // SAFETY: the import reads the text.
    let search = unsafe { find_first(pattern.as_ptr(), &mut found, ALL_ARCHIVES, 1) };
    if search == NONE {
        return;
    }
    loop {
        let name = until_nul(&found.name[..LONGEST]);
        if name != b"." && name != b".." {
            visit(name, found.unread[0], found.unread[3]);
        }
        if find_next(search, &mut found) == NONE {
            break;
        }
    }
    find_close(search);
}

/// A text that ends with a NUL.
#[derive(Clone, Copy)]
pub struct Path<'a>(&'a [u8]);

impl Path<'_> {
    pub fn as_ptr(self) -> *const c_char {
        self.0.as_ptr().cast()
    }

    /// Reads `size` bytes from the start of the file into `buffer`, which has room for them. 0 when it reads none.
    pub fn read_into(self, buffer: &mut [u8]) -> u32 {
        // SAFETY: the import reads the path, and writes at most the buffer's length.
        unsafe { read_at(self.as_ptr(), buffer.as_mut_ptr(), 0, buffer.len() as i32) }
    }

    /// 0 for a file that is missing.
    pub fn file_size(self) -> i32 {
        // SAFETY: the import reads the path.
        unsafe { length_by_name(self.as_ptr()) }
    }
}

/// Reads files whole, by paths that it makes in its buffer.
pub struct Files {
    path: [u8; 300],
}

impl Files {
    pub const fn new() -> Self {
        Files { path: [0; 300] }
    }

    /// The parts after each other. A longer path is cut.
    pub fn path(&mut self, parts: &[&[u8]]) -> Path<'_> {
        const LONGEST: usize = 298;
        let mut end = 0;
        for part in parts {
            let part = cut(part, LONGEST - end);
            self.path[end..end + part.len()].copy_from_slice(part);
            end += part.len();
        }
        self.path[end] = 0;
        Path(&self.path[..=end])
    }

    /// The bytes of a file, or `None` for one that is missing or empty. The path is the folder, the name up to its last `.`, and the
    /// extension.
    pub fn read(&mut self, folder: &[u8], name: &[u8], extension: &[u8]) -> Option<&'static mut [u8]> {
        let path = self.path(&[folder, stem(name), extension]);
        let size = path.file_size();
        if size <= 0 {
            return None;
        }
        let buffer = load_bytes(size as usize + 1);
        // SAFETY: the import reads the path, and writes at most `size` bytes.
        let is_read = unsafe { read_at(path.as_ptr(), buffer.as_mut_ptr(), 0, size) } != 0;
        is_read.then(|| &mut buffer[..size as usize])
    }

    /// Whether there is a file whose name has a number after it.
    pub fn has_numbered(&mut self, folder: &[u8], name: &[u8], number: u32, extension: &[u8]) -> bool {
        self.path(&[folder, stem(name), decimal(number, &mut [0; 10]), extension]).file_size() != 0
    }
}
