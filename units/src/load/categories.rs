//! The categories of the unit types: a set of types for each name (`specs/units.md`, "The categories").
use super::import::allocate_table;
use super::text::{is_blank, Bytes, StoredBytes};
use crate::block::{follow, offset_of};
use btm_abi::{BlockRef, UnitTypeSet};

#[derive(Clone, Copy)]
struct Category {
    name: StoredBytes,
    types: BlockRef<UnitTypeSet>,
}

pub struct Categories {
    all: [Category; 255],
    count: usize,
}

impl Categories {
    pub const fn new() -> Self {
        Categories { all: [Category { name: StoredBytes::NONE, types: BlockRef::new(0) }; 255], count: 0 }
    }

    pub fn clear(&mut self) {
        self.count = 0;
    }

    /// The set of a category that is known.
    pub fn find(&self, name: Bytes) -> Option<BlockRef<UnitTypeSet>> {
        let known = self.all[..self.count].iter().find(|category| category.name.get().eq_ignore_ascii_case(name));
        known.map(|category| category.types)
    }

    /// The set of a category, which is made when the name is new. It is null when there are too many.
    pub fn types(&mut self, name: Bytes) -> BlockRef<UnitTypeSet> {
        if let Some(types) = self.find(name) {
            return types;
        }
        let Some(place) = self.all.get_mut(self.count) else { return BlockRef::new(0) };
        let types = BlockRef::new(offset_of(allocate_table::<[u8; 64]>(c"CATEGORY MASK", 1)));
        *place = Category { name: StoredBytes::new(name), types };
        self.count += 1;
        types
    }

    /// Adds a type to a category. The sets have no room for a type past the 512th.
    pub fn add(&mut self, name: Bytes, unit_type: u32) {
        const ROOM: u32 = 512;
        if let Some(types) = follow(self.types(name)).filter(|_| unit_type < ROOM) {
            types.bits().item(unit_type as usize / 8).update(|bits| bits | 1 << (unit_type % 8));
        }
    }

    /// Adds a type to the categories of an FBI's text.
    pub fn add_all(&mut self, text: Bytes, unit_type: u32) {
        let (mut last, mut step) = (0, 0);
        for word in text.split(|&byte| is_blank(byte)).filter(|word| !word.is_empty()) {
            let start = word.as_ptr() as usize - text.as_ptr() as usize;
            (last, step) = (start, start - last);
            self.add(word, unit_type);
        }
        // the rest of the text from each further step counts as a category too
        if step != 0 {
            for start in (last + step..text.len()).step_by(step) {
                self.add(&text[start..], unit_type);
            }
        }
        self.add(b"ALL", unit_type);
    }
}
