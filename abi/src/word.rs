use core::cell::UnsafeCell;

/// A data word a module exports (ABI 8.2), which the host writes. In place of a `static mut`.
#[repr(transparent)]
pub struct Word(UnsafeCell<u32>);

// SAFETY: the modules run on one thread.
unsafe impl Sync for Word {}

impl Word {
    pub const fn new(value: u32) -> Self {
        Word(UnsafeCell::new(value))
    }

    /// The word now. The read is volatile: no code the compiler sees writes the word.
    #[inline]
    pub fn get(&self) -> u32 {
        // SAFETY: the cell is valid, and nothing keeps a reference into it.
        unsafe { self.0.get().read_volatile() }
    }

    #[inline]
    pub fn set(&self, value: u32) {
        // SAFETY: as in `get`.
        unsafe { self.0.get().write_volatile(value) }
    }
}
