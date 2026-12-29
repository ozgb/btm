//! The room for the lists of a call, too large for the stack. It is all zero between the calls.
use btm_abi::{Array, Pod, Static};

const WORDS: usize = 3584;

static AREA: Static<[u32; WORDS]> = Static::new([0; WORDS]);

/// A list in the area, which has one list at a time. A list that the area can't hold is cut to the values that it can
/// (`specs/ai.md`, section 5, leaves that open).
pub struct List<T> {
    values: Array<T>,
    room: u32,
}

impl<T: Pod> List<T> {
    const WORDS_EACH: usize = size_of::<T>() / 4;

    /// The room for `wanted` values, or for those that fit.
    pub fn new(wanted: u32) -> Self {
        const { assert!(size_of::<T>().is_multiple_of(4)) };
        // SAFETY: the area lasts, and no Rust reference to it is live but in `end`.
        let values = unsafe { Array::at(&raw const AREA as usize as u32) };
        List { values, room: wanted.min((WORDS / Self::WORDS_EACH) as u32) }
    }

    pub fn room(&self) -> u32 {
        self.room
    }

    pub fn values(&self) -> Array<T> {
        self.values
    }

    /// Zeroes the first `used` values, and gives the area back.
    pub fn end(self, used: u32) {
        let words = used.min(self.room) as usize * Self::WORDS_EACH;
        // SAFETY: the list is over, and this is the one borrow.
        let area = unsafe { AREA.borrow() };
        area[..words.min(WORDS)].fill(0);
    }
}
