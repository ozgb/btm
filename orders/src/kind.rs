//! The kinds of order as the order type table of the block has them. A mod may have added to that table, so a kind is found in it by its
//! name whenever it is used.
use crate::block::{follow, sim};
use crate::otable::{Entry, Kind, TABLE};
use btm_abi::{Array, BlockRef, OrderTableEntry, Record, Table};
use core::cmp::Ordering;
use core::ffi::CStr;

fn table() -> Table<OrderTableEntry> {
    let first = follow(BlockRef::<OrderTableEntry>::new(sim().order_table().first().get()));
    // SAFETY: the table that the load made, whose length each caller keeps to.
    unsafe { Table::at(first.map_or(0, |entry| entry.addr())) }
}

fn table_length() -> u32 {
    let table = sim().order_table();
    table.last().get().wrapping_sub(table.first().get()) / OrderTableEntry::SIZE
}

/// The flags that a new order of the kind numbered `kind` starts with.
pub fn table_flags(kind: u8) -> u32 {
    table().nth(kind as u32).flags().get()
}

/// Whether the table has the kind that the low byte of a payload's word names.
pub fn is_known(kind: u32) -> bool {
    kind & 0xff < table_length()
}

/// Compares two texts that a NUL ends, without regard to case.
fn compare(a: Array<u8>, b: Array<u8>) -> Ordering {
    let mut index = 0;
    loop {
        let (x, y) = (a.nth(index).get().to_ascii_lowercase(), b.nth(index).get().to_ascii_lowercase());
        if x != y {
            return x.cmp(&y);
        }
        if x == 0 {
            return Ordering::Equal;
        }
        index += 1;
    }
}

fn name_of(entry: OrderTableEntry) -> Array<u8> {
    // SAFETY: the table's names are texts of the load region, which a NUL ends.
    unsafe { Array::at(entry.name().get()) }
}

fn text(text: &'static CStr) -> Array<u8> {
    // SAFETY: a NUL ends the text.
    unsafe { Array::at(text.as_ptr() as u32) }
}

/// The number of the kind with a name, 0 for none. The table is in the order of its names.
pub fn number_by_name(name: Array<u8>) -> u8 {
    let table = table();
    for number in 0..table_length() {
        match compare(name_of(table.nth(number)), name) {
            Ordering::Less => {}
            Ordering::Equal => return number as u8,
            Ordering::Greater => return 0,
        }
    }
    0
}

/// What the entry of a number is.
pub enum Named {
    Kind(Kind),
    /// A kind of a mod's, which is none of the engine's.
    Other,
    /// The table has no such entry.
    Outside,
}

impl Kind {
    fn entry(self) -> &'static Entry {
        &TABLE[self as usize]
    }

    /// The kind's number in the table now, 0 (`Ready`'s) when the table lacks it.
    pub fn number(self) -> u8 {
        if self == Kind::Ready {
            return 0;
        }
        number_by_name(text(self.entry().name))
    }
}

/// The kind that a number of the table stands for.
pub fn named(number: u8) -> Named {
    if number as u32 >= table_length() {
        return Named::Outside;
    }
    let name = name_of(table().nth(number as u32));
    TABLE.iter().find(|entry| compare(name, text(entry.name)) == Ordering::Equal).map_or(Named::Other, |entry| Named::Kind(entry.kind))
}

/// The number that scripts know a kind by.
#[cfg(feature = "mods")]
pub fn script_number(number: u8) -> i32 {
    match named(number) {
        Named::Kind(kind) => kind as i32,
        Named::Other => 0xff,
        Named::Outside => 0xfe,
    }
}
