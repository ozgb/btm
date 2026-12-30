//! Texts of the files, and texts for the imports.
use core::ffi::c_char;

/// Bytes of the load region that nothing writes any more, or of the module's constants.
pub type Bytes = &'static [u8];

/// Where some `Bytes` are, as a table stores it.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct StoredBytes {
    addr: u32,
    len: u32,
}

impl StoredBytes {
    pub const NONE: Self = StoredBytes { addr: 0, len: 0 };

    pub fn new(bytes: Bytes) -> Self {
        StoredBytes { addr: bytes.as_ptr() as usize as u32, len: bytes.len() as u32 }
    }

    #[inline]
    pub fn get(self) -> Bytes {
        if self.addr == 0 {
            return &[];
        }
        // SAFETY: only `new` gives the fields other values than 0, from bytes that stay.
        unsafe { core::slice::from_raw_parts(self.addr as usize as *const u8, self.len as usize) }
    }
}

/// A text with a NUL after it, for an import.
pub struct TextBuffer([u8; 132]);

impl TextBuffer {
    pub const fn new() -> Self {
        TextBuffer([0; 132])
    }

    /// The address of a copy of the text, which is cut when it is longer than the buffer.
    pub fn copy(&mut self, text: &[u8]) -> *const c_char {
        let text = cut(text, self.0.len() - 1);
        self.0[..text.len()].copy_from_slice(text);
        self.0[text.len()] = 0;
        self.0.as_ptr().cast()
    }
}

/// The text that a caller has at an address, up to its NUL or to the end of the memory, whichever comes first.
pub fn callers_text(addr: u32) -> Bytes {
    const LONGEST: u32 = 0x10000;
    let read = |at: u32| crate::block::is_in_memory(addr.wrapping_add(at), 1).then(|| {
        // SAFETY: the byte is in the memory.
        unsafe { btm_abi::Field::<u8>::at(addr.wrapping_add(at)) }.get()
    });
    let len = (0..LONGEST).take_while(|&at| read(at).is_some_and(|byte| byte != 0)).count();
    if len == 0 {
        return &[];
    }
    // SAFETY: the `len` bytes were all in the memory.
    unsafe { core::slice::from_raw_parts(addr as usize as *const u8, len) }
}

pub fn is_blank(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

pub fn trim(text: Bytes) -> Bytes {
    let start = text.iter().position(|&byte| !is_blank(byte)).unwrap_or(text.len());
    let end = text.iter().rposition(|&byte| !is_blank(byte)).map_or(start, |last| last + 1);
    &text[start..end]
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
    let end = name.iter().rposition(|&byte| byte == b'.');
    &name[..end.unwrap_or(name.len())]
}

/// The decimal digits of a number, in the end of `digits`.
pub fn decimal(number: u32, digits: &mut [u8; 10]) -> &[u8] {
    let mut rest = number;
    let mut start = digits.len();
    loop {
        start -= 1;
        digits[start] = b'0' + (rest % 10) as u8;
        rest /= 10;
        if rest == 0 {
            return &digits[start..];
        }
    }
}

/// A key with a number after it, such as `canbuild1`, in the start of `key`.
pub fn numbered<'a>(name: &[u8], number: u32, key: &'a mut [u8; 20]) -> &'a [u8] {
    let mut digits = [0; 10];
    let digits = decimal(number, &mut digits);
    let end = name.len() + digits.len();
    key[..name.len()].copy_from_slice(name);
    key[name.len()..end].copy_from_slice(digits);
    &key[..end]
}
