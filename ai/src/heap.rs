//! The heap of the feature placement search, whose order for equal keys the spec gives (`specs/ai.md`, section 5).
use crate::block::Cell2;
use crate::work::List;
use btm_abi::{Array, Pod};

#[repr(C)]
#[derive(Clone, Copy)]
struct Entry {
    cell: Cell2,
    key: f32,
}

// SAFETY: two halves and a word, with nothing between them.
unsafe impl Pod for Entry {}

/// Cells by their keys, the highest first.
pub struct Heap {
    list: List<Entry>,
    count: u32,
    /// The entries that were added, of which `count` are left.
    used: u32,
}

impl Heap {
    /// A heap for `room` cells, or for those that fit.
    pub fn new(room: u32) -> Self {
        Heap { list: List::new(room), count: 0, used: 0 }
    }

    /// Adds a cell, if there is room, to a heap that is yet to be put in order.
    pub fn add(&mut self, cell: Cell2, key: f32) {
        if self.count < self.list.room() {
            self.list.values().nth(self.count).set(Entry { cell, key });
            self.count += 1;
            self.used = self.count;
        }
    }

    pub fn order(&mut self) {
        if self.count == 0 {
            return;
        }
        let entries = self.list.values();
        for hole in (0..=self.count / 2).rev() {
            sift(entries, hole, self.count, entries.nth(hole).get());
        }
    }

    pub fn take(&mut self) -> Option<Cell2> {
        let entries = self.list.values();
        self.count = self.count.checked_sub(1)?;
        let first = entries.nth(0).get().cell;
        if self.count > 0 {
            sift(entries, 0, self.count, entries.nth(self.count).get());
        }
        Some(first)
    }

    pub fn end(self) {
        self.list.end(self.used);
    }
}

/// Sifts `entry` down from a hole in the first `count` entries, then back up.
fn sift(entries: Array<Entry>, top: u32, count: u32, entry: Entry) {
    let key = |place: u32| entries.nth(place).get().key;
    let mut hole = top;
    let mut child = 2 * hole + 2;
    while child < count {
        if key(child) < key(child - 1) {
            child -= 1;
        }
        entries.nth(hole).set(entries.nth(child).get());
        hole = child;
        child = 2 * hole + 2;
    }
    if child == count {
        entries.nth(hole).set(entries.nth(count - 1).get());
        hole = count - 1;
    }
    while hole > top {
        let above = (hole - 1) / 2;
        if key(above) >= entry.key {
            break;
        }
        entries.nth(hole).set(entries.nth(above).get());
        hole = above;
    }
    entries.nth(hole).set(entry);
}
