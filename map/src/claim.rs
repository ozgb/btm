//! Which unit holds which cell.
use crate::block::{add_flags, array, chain, follow, unit_flags, Map, Rect, MARKED};
use crate::buckets::{self, Grid};
use crate::import;
use btm_abi::{Array, Cell, Field, Record, Table, Unit};

/// The bits of a byte of a yard map.
pub mod yard {
    pub const MARKED: u8 = 0x01;
    pub const HELD_OPEN: u8 = 0x02;
    pub const HELD_CLOSED: u8 = 0x04;
    /// The heights of the cell make the ground level.
    pub const LEVEL: u8 = 0x08;
    /// The cell must not stand above the ground level.
    pub const NOT_ABOVE: u8 = 0x10;
    pub const NOT_BLOCKED: u8 = 0x20;
    pub const NOT_INDESTRUCTIBLE: u8 = 0x40;
    pub const GEOTHERMAL: u8 = 0x80;
}

/// The bit of `Unit.cob_state_flags` of an open yard.
pub const YARD_OPEN: u8 = 4;

/// How a unit holds the cells it stands on.
#[derive(Clone, Copy)]
pub enum Layer {
    /// A structure, by its yard map.
    Structure(Array<u8>),
    Ground,
    Air,
    None,
}

impl Layer {
    pub fn of(unit: Unit) -> Self {
        let flags = unit.flags().get();
        match flags & 3 {
            _ if flags & unit_flags::STRUCTURE != 0 => yardmap(unit).map_or(Layer::None, Layer::Structure),
            1 => Layer::Ground,
            2 => Layer::Air,
            _ => Layer::None,
        }
    }
}

/// The yard map of a unit's type, a byte for each cell it stands on.
pub fn yardmap(unit: Unit) -> Option<Array<u8>> {
    follow(unit.def().get()).map(|def| array(def.yardmap().get()))
}

/// The bit of the yard map's bytes for the cells a structure holds.
pub fn held(open: bool) -> u8 {
    if open {
        yard::HELD_OPEN
    } else {
        yard::HELD_CLOSED
    }
}

pub fn held_now(unit: Unit) -> u8 {
    held(unit.cob_state_flags().get() & YARD_OPEN != 0)
}

/// Takes a cell's `unit` or `unit2` for a unit. From another unit only a remote player's gives it up.
fn take(map: &Map, holder: Field<u16>, unit: Unit) {
    const REMOTE: u8 = 3;
    let id = holder.get();
    if id == 0 {
        holder.set(unit.id().get());
        return;
    }
    // It may be the unit itself, which then gets both bits (Q2).
    let other = map.unit(id);
    let is_remote = follow(other.player().get()).is_some_and(|player| player.active().get() != 0 && player.controller().get() == REMOTE);
    if is_remote {
        add_flags(other, unit_flags::CLAIM_PENDING);
        add_flags(unit, unit_flags::OVERLAPPED);
        holder.set(unit.id().get());
    } else {
        add_flags(other, unit_flags::OVERLAPPED);
        add_flags(unit, unit_flags::CLAIM_PENDING);
    }
}

fn release(holder: Field<u16>, id: u16) {
    if holder.get() == id {
        holder.set(0);
    }
}

/// Takes the cells of a unit that is new on the map.
pub fn take_all(map: &Map, unit: Unit) {
    let held = held_now(unit);
    let layer = Layer::of(unit);
    Rect::of(unit).for_each(|k, x, y| {
        let cell = map.cell(x, y);
        match layer {
            Layer::Structure(yardmap) => {
                let bits = yardmap.nth(k).get();
                if bits & held != 0 {
                    take(map, cell.unit(), unit);
                }
                if bits & yard::MARKED != 0 {
                    cell.flags().set(cell.flags().get() | MARKED);
                }
            }
            Layer::Ground => take(map, cell.unit(), unit),
            Layer::Air => take(map, cell.unit2(), unit),
            Layer::None => {}
        }
    });
}

/// Gives up the cells of a unit that leaves them.
pub fn release_all(map: &Map, unit: Unit) {
    let id = unit.id().get();
    let layer = Layer::of(unit);
    Rect::of(unit).for_each(|k, x, y| {
        if !map.contains(x, y) {
            return;
        }
        let cell = map.cell(x, y);
        match layer {
            Layer::Structure(yardmap) => {
                release(cell.unit(), id);
                if yardmap.nth(k).get() & yard::MARKED != 0 {
                    cell.flags().set(cell.flags().get() & !MARKED);
                }
            }
            Layer::Ground => release(cell.unit(), id),
            Layer::Air => release(cell.unit2(), id),
            Layer::None => {}
        }
    });
}

/// Takes the cells of a unit whose claim is pending.
pub fn claim(map: &Map, unit: Unit) {
    let flags = unit.flags().get();
    if flags & unit_flags::CLAIM_PENDING == 0 {
        return;
    }
    unit.flags().set(flags & !unit_flags::CLAIM_PENDING);
    let rect = Rect::of(unit);
    // SAFETY: the cells of a footprint, from its first.
    let cells: Table<Cell> = unsafe { Table::at(import::map_cell(rect.x, rect.y).addr()) };
    let id = unit.id().get();
    let held = held_now(unit);
    let layer = Layer::of(unit);
    Rect { x: 0, y: 0, ..rect }.for_each(|k, column, row| {
        let cell = cells.nth(map.index(column, row) as u32);
        match layer {
            Layer::Structure(yardmap) if yardmap.nth(k).get() & held != 0 => take(map, cell.unit(), unit),
            Layer::Structure(_) => release(cell.unit(), id),
            Layer::Ground => take(map, cell.unit(), unit),
            Layer::Air | Layer::None => take(map, cell.unit2(), unit),
        }
    });
}

/// Makes the claims of the units, and of those they carry, that overlap a rectangle.
pub fn reclaim(map: &Map, rect: Rect) {
    let grid = Grid::now();
    let claim_if_over = |unit: Unit| {
        if rect.overlaps(Rect::of(unit)) {
            claim(map, unit);
        }
    };
    let around = |first: i32, size: i32| (first >> buckets::CELLS) - 1..((first + size) >> buckets::CELLS) + 2;
    for column in around(rect.x, rect.width) {
        for row in around(rect.y, rect.height) {
            let Some(bucket) = grid.get(column, row) else { continue };
            for unit in chain(bucket.head().get()) {
                claim_if_over(unit);
                chain(unit.cargo().get()).for_each(claim_if_over);
            }
        }
    }
}
