//! The room for the lists of a slot call, too large for the stack. It is all zero between the engine's calls.
use crate::import::{UnitList, IDS};
use btm_abi::{Array, Static, Word};

/// As many units as the pool can hold, and the one before the first.
pub const LONG: usize = 5001;
pub const SHORT: usize = 64;

static NUMBERS: Static<[u16; IDS]> = Static::new([0; IDS]);
static SHORT_LIST: Static<[u32; SHORT]> = Static::new([0; SHORT]);
static LONG_LIST: Static<[u32; LONG]> = Static::new([0; LONG]);

/// The lists that were asked for since all were last zeroed.
static USED: Word = Word::new(0);
const NUMBERS_USED: u32 = 1;
const SHORT_USED: u32 = 2;
const LONG_USED: u32 = 4;

/// How many slot calls are under way: an effect of `ExpandGroupCommand` has the host call `Apply` on top of it.
static DEPTH: Word = Word::new(0);

fn mark(list: u32) {
    USED.set(USED.get() | list);
}

pub fn numbers() -> Array<u16> {
    mark(NUMBERS_USED);
    // SAFETY: the list lasts, and no Rust reference to it is live but while `zero` runs.
    unsafe { Array::at(&raw const NUMBERS as u32) }
}

pub fn short_list() -> UnitList {
    mark(SHORT_USED);
    // SAFETY: as in `numbers`.
    unsafe { Array::at(&raw const SHORT_LIST as u32) }
}

pub fn long_list() -> UnitList {
    mark(LONG_USED);
    // SAFETY: as in `numbers`.
    unsafe { Array::at(&raw const LONG_LIST as u32) }
}

/// The words of the long list, for another use than a list of units.
#[cfg(feature = "mods")]
pub fn long_words() -> Array<u32> {
    // SAFETY: a reference in the list is a word.
    unsafe { Array::at(long_list().nth(0).addr()) }
}

fn zero() {
    let used = USED.get();
    // SAFETY: the outermost call is over, and nothing else borrows the lists.
    unsafe {
        if used & NUMBERS_USED != 0 {
            *NUMBERS.borrow() = [0; IDS];
        }
        if used & SHORT_USED != 0 {
            *SHORT_LIST.borrow() = [0; SHORT];
        }
        if used & LONG_USED != 0 {
            *LONG_LIST.borrow() = [0; LONG];
        }
    }
    USED.set(0);
}

/// Runs a slot call that may use the lists.
pub fn with<T>(call: impl FnOnce() -> T) -> T {
    DEPTH.set(DEPTH.get() + 1);
    let answer = call();
    DEPTH.set(DEPTH.get() - 1);
    if DEPTH.get() == 0 && USED.get() != 0 {
        zero();
    }
    answer
}
