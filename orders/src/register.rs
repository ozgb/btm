//! `RegisterAllOrderTypes`: the order type table (`specs/orders.md`, section 4).
use crate::block::{reference, sim};
use crate::import::{load_alloc, sim_alloc, sim_free};
use crate::otable::TABLE;
use btm_abi::{Array, OrderTableEntry, Record, Table};
use core::ffi::CStr;

const TABLE_SIZE: u32 = TABLE.len() as u32 * OrderTableEntry::SIZE;

/// The address of a copy of a text in the load region.
fn load_text(text: &CStr) -> u32 {
    let bytes = text.to_bytes_with_nul();
    let address = load_alloc(bytes.len() as i32);
    // SAFETY: the engine gave that many bytes.
    let copy = unsafe { Array::<u8>::at(address) };
    for (index, byte) in bytes.iter().enumerate() {
        copy.nth(index as u32).set(*byte);
    }
    address
}

/// Room for the table, made as a vector that grows: the pool's later addresses depend on it.
fn allocate_table() -> u32 {
    const GROWTH: [i32; 4] = [25, 575, 1125, TABLE_SIZE as i32];
    let mut before = None;
    let mut last = 0;
    for size in GROWTH {
        last = sim_alloc(size);
        if let Some(before) = before.replace(last) {
            // SAFETY: the room of the step before, which nothing uses.
            unsafe { sim_free(before) };
        }
    }
    last
}

pub fn register_all() {
    let address = allocate_table();
    // SAFETY: the room is for the table's entries.
    let table = unsafe { Table::<OrderTableEntry>::at(address) };
    for (number, kind) in TABLE.iter().enumerate() {
        let entry = table.nth(number as u32);
        entry.value().set(load_text(kind.value));
        entry.notify().set(kind.notify);
        entry.draw_mask().set(kind.draw_mask);
        entry.marker_anim().set(kind.marker_anim);
        entry.flags().set(kind.flags);
        entry.name().set(load_text(kind.name));
    }
    let first = reference(table.nth(0)).offset();
    let vector = sim().order_table();
    vector.first().set(first);
    vector.last().set(first + TABLE_SIZE);
    vector.end().set(first + TABLE_SIZE);
}
