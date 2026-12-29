//! The table of the unit types, before their files are read: the types that are kept, in the order of their names.
use crate::block::{game, type_flags};
use crate::types::{compare, count, definition, letters};
use btm_abi::{Record, UnitDef};

fn copy(from: UnitDef, to: UnitDef) {
    // SAFETY: both records are whole ones, of the table or of a buffer.
    unsafe { core::ptr::copy(from.addr() as usize as *const u8, to.addr() as usize as *mut u8, UnitDef::SIZE as usize) };
}

pub fn drop_unused() {
    let mut kept = 1;
    for number in 1..count() {
        if definition(number).flags1().get() & type_flags::KEPT != 0 {
            copy(definition(number), definition(kept));
            kept += 1;
        }
    }
    game().unit_def_count().set(kept as i32);
}

/// The bytes of a type.
pub type Buffer = [u8; UnitDef::SIZE as usize];

/// Sorts the types, through a buffer for the one that is moved.
pub fn sort(moved: &mut Buffer) {
    // SAFETY: the buffer has the size of a record, and is only read and written through this one from here on.
    let moved = unsafe { UnitDef::at(moved.as_mut_ptr() as usize as u32) };
    for number in 2..count() {
        copy(definition(number), moved);
        let mut place = number;
        while place > 1 && compare(letters(definition(place - 1).unit_name()), letters(moved.unit_name())).is_gt() {
            copy(definition(place - 1), definition(place));
            place -= 1;
        }
        copy(moved, definition(place));
    }
}
