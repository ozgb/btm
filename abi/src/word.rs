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

/// A module's own memory that lasts between its calls. In place of a `static mut`.
#[repr(transparent)]
pub struct Static<T>(UnsafeCell<T>);

// SAFETY: the modules run on one thread.
unsafe impl<T> Sync for Static<T> {}

impl<T> Static<T> {
    pub const fn new(value: T) -> Self {
        Static(UnsafeCell::new(value))
    }

    /// # Safety
    /// No other reference from `borrow` to this static is live while this one is. An import never re-enters its module, so the
    /// callers in the module are all there is to look at.
    #[inline]
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn borrow(&self) -> &mut T {
        &mut *self.0.get()
    }
}
