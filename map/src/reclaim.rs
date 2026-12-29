//! `PickRandomReclaimableResourcesInRadius`: a random feature with energy and one with metal, for an order to reclaim.
use crate::block::{feature_flags, Map, Position, SPECIAL};
use crate::import::{self, Vec3};
use btm_abi::{record, Record, Table};

record! {
    pub struct Entry: 16 {
        pos: Vec3 = 0,
        amount: f32 = 12,
    }
}

/// A list of what the scan found, in an allocation of its own.
struct List {
    address: u32,
    entries: Table<Entry>,
    len: u32,
}

impl List {
    fn new(capacity: u32) -> Self {
        let address = import::alloc(capacity.wrapping_mul(Entry::SIZE));
        // SAFETY: new memory. The scan may find more than fits, which goes past its end as in the reference (Q22).
        List { address, entries: unsafe { Table::at(address) }, len: 0 }
    }

    /// Adds a find that has some of the resource. A NaN is some (X38).
    fn add(&mut self, pos: Vec3, amount: f32) {
        if amount != 0.0 {
            let entry = self.entries.nth(self.len);
            entry.pos().set(pos);
            entry.amount().set(amount);
            self.len += 1;
        }
    }

    /// The best of three draws, or the first entry when none has an amount above 0 (Q23).
    fn pick(&self) -> Option<Find> {
        if self.len == 0 {
            return None;
        }
        let (mut best, mut most) = (0, 0.0);
        for _ in 0..3 {
            let draw = import::random_int(self.len);
            let amount = self.entries.nth(draw).amount().get();
            if amount > most {
                (best, most) = (draw, amount);
            }
        }
        let entry = self.entries.nth(best);
        Some(Find { pos: entry.pos().get(), amount: entry.amount().get() })
    }

    fn free(self) {
        // SAFETY: allocated in `new`, and gone with `self`.
        unsafe { import::free(self.address) }
    }
}

pub struct Find {
    pub pos: Vec3,
    pub amount: f32,
}

#[derive(Default)]
pub struct Finds {
    pub energy: Option<Find>,
    pub metal: Option<Find>,
}

/// The coordinates of the scan from `center - half` to `center + half`. One that would wrap ends it, which is outside the contract.
fn scan(center: i32, half: i32) -> impl Iterator<Item = i32> {
    const STEP: i32 = 0x30_0000;
    let last = center.wrapping_add(half);
    let mut next = Some(center.wrapping_sub(half));
    core::iter::from_fn(move || {
        let at = next.filter(|at| *at <= last)?;
        next = at.checked_add(STEP);
        Some(at)
    })
}

pub fn pick(center: Position, range: i32) -> Finds {
    let map = Map::now();
    let width = range >> 16;
    let capacity = width.wrapping_mul(width) as u32 / 256;
    let mut metal = List::new(capacity);
    let mut energy = List::new(capacity);
    let (x, y, z) = (center.x().get(), center.y().get(), center.z().get());
    for z in scan(z, range / 2) {
        for x in scan(x, range / 2) {
            let pos = [x, y, z];
            let Some(cell) = import::map_cell_at_position(&pos) else { continue };
            let number = import::cell_feature(cell) as u16;
            if number >= SPECIAL {
                continue;
            }
            let feature = map.feature(number);
            if feature.flags().get() & feature_flags::RECLAIMED_BY_ITSELF == feature_flags::RECLAIMED_BY_ITSELF {
                energy.add(pos, feature.energy().get());
                metal.add(pos, feature.metal().get());
            }
        }
    }
    let finds = Finds { energy: energy.pick(), metal: metal.pick() };
    energy.free();
    metal.free();
    finds
}
