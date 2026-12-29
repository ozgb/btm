//! The unit types, and the search of them by name (`specs/units.md`, "The search").
use crate::block::{game, table};
use btm_abi::{Array, Field, Name, Record, Text, UnitDef};
use core::cmp::Ordering;

/// How many types there are, with the number 0, which is none.
pub fn count() -> u32 {
    game().unit_def_count().get() as u32
}

pub fn definition(number: u32) -> UnitDef {
    table(game().unit_defs().get()).nth(number)
}

/// The order of two names by the letters at their places, without regard to case. A 0 ends a name, and so do its 32 places.
pub fn compare(a: impl Fn(usize) -> u8, b: impl Fn(usize) -> u8) -> Ordering {
    for index in 0..size_of::<Name>() {
        let (a, b) = (a(index).to_ascii_lowercase(), b(index).to_ascii_lowercase());
        if a != b || a == 0 {
            return a.cmp(&b);
        }
    }
    Ordering::Equal
}

/// The letters of a name of the block.
pub fn letters<const N: usize>(name: Field<[u8; N]>) -> impl Fn(usize) -> u8 {
    move |index| name.item(index).get()
}

/// The number of the type with a name that a caller has.
pub fn find_text(name: Text) -> Option<u32> {
    // SAFETY: the caller's text is in the linear memory up to its end, where each comparison stops.
    let name = unsafe { Array::<u8>::at(name.addr()) };
    find(|index| name.nth(index as u32).get())
}

pub fn find_bytes(name: &[u8]) -> Option<u32> {
    find(|index| name.get(index).copied().unwrap_or(0))
}

/// The number of the type with the name of these letters, which is not 0.
pub fn find(name: impl Fn(usize) -> u8) -> Option<u32> {
    let count = game().unit_def_count().get();
    let types = table(game().unit_defs().get());
    let compare_type = |number: i32| compare(letters(types.nth(number as u32).unit_name()), &name);
    let (mut low, mut rest) = (1, count - 1);
    while rest > 0 {
        let half = rest / 2;
        if compare_type(low + half).is_lt() {
            low += half + 1;
            rest -= half + 1;
        } else {
            rest = half;
        }
    }
    (low < count && compare_type(low).is_eq()).then_some(low as u32)
}
