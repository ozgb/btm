//! The state block as the module reads it: the data words, the map with its cells, units and features, and rectangles of cells.
use btm_abi::{record, Array, BlockArray, BlockRef, Cell, Feature, Field, Game, Pod, Record, SimGlobals, Table, Unit, UnitDef, Word};

#[no_mangle]
pub static g_game: Word = Word::new(0);
#[no_mangle]
pub static g_simGlobals: Word = Word::new(0);
#[no_mangle]
pub static g_blockBase: Word = Word::new(0);

record! {
    /// A `Vec3`: 65536 to a world unit, 16 world units to a cell.
    pub struct Position: 12 {
        x: i32 = 0,
        y: i32 = 4,
        z: i32 = 8,
    }
}

pub fn game() -> Game {
    // SAFETY: the engine sets `g_game` to the game record before it calls a slot.
    unsafe { Game::at(g_game.get()) }
}

pub fn sim() -> SimGlobals {
    // SAFETY: as in `game`, for `g_simGlobals`.
    unsafe { SimGlobals::at(g_simGlobals.get()) }
}

pub fn block_base() -> u32 {
    g_blockBase.get()
}

/// The record a field of the block refers to, or `None` for null.
pub fn follow<R: Record>(reference: BlockRef<R>) -> Option<R> {
    // SAFETY: the engine keeps the block's references null or good.
    unsafe { reference.get(block_base()) }
}

/// The records from the one a field of the block refers to.
pub fn table<R: Record>(first: BlockRef<R>) -> Table<R> {
    // SAFETY: the tables of `Game` hold every record that the spec asks them for.
    unsafe { first.table(block_base()) }
}

/// The values that a field of the block refers to.
pub fn array<T: Pod>(values: BlockArray<T>) -> Array<T> {
    // SAFETY: as in `table`, for the arrays of the block.
    unsafe { values.get(block_base()) }
}

/// The unit an event names, or `None` when that is not a unit of the pool.
pub fn pool_unit(unit: BlockRef<Unit>) -> Option<Unit> {
    let first = game().units().get().offset();
    let last = game().units_end().get().offset();
    let place = unit.offset().wrapping_sub(first);
    let in_pool = place.is_multiple_of(Unit::SIZE) && last >= first && place <= last.wrapping_sub(first);
    follow(unit).filter(|_| in_pool)
}

/// The units of a chain, a bucket's or a carrier's.
pub fn chain(first: BlockRef<Unit>) -> impl Iterator<Item = Unit> {
    core::iter::successors(follow(first), |unit| follow(unit.cargo_next().get()))
}

/// The tick a unit last moved at, or `None` for a unit that has no motion.
pub fn stamp(unit: Unit) -> Option<Field<u32>> {
    follow(unit.motion().get()).map(|motion| motion.path_lock_stamp())
}

/// The whole world units of a coordinate.
pub const fn whole(fixed: i32) -> i32 {
    (fixed >> 16) as i16 as i32
}

/// The bits of `Unit.flags`.
pub mod unit_flags {
    pub const STRUCTURE: u32 = 0x2000_0000;
    pub const ALIVE: u32 = 0x1000_0000;
    /// The unit has cells to take again.
    pub const CLAIM_PENDING: u32 = 0x0800_0000;
    /// Another unit waits for cells that this one holds.
    pub const OVERLAPPED: u32 = 0x0400_0000;
}

/// The bit of `Cell.flags` under the marked cells of a structure.
pub const MARKED: u8 = 2;

pub fn add_flags(unit: Unit, bits: u32) {
    unit.flags().set(unit.flags().get() | bits);
}

/// Cells in rows and columns.
#[derive(Clone, Copy)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub fn new([x, y]: [i16; 2], [width, height]: [i16; 2]) -> Self {
        Rect { x: x as i32, y: y as i32, width: width as i32, height: height as i32 }
    }

    /// The cells a unit stands on.
    pub fn of(unit: Unit) -> Self {
        Self::new(unit.cell().get(), unit.footprint().get())
    }

    /// The cells a unit of a type stands on at `cell`.
    pub fn of_type(def: UnitDef, cell: [i16; 2]) -> Self {
        Self::new(cell, def.footprint().get())
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.x < other.x + other.width && self.x + self.width > other.x && self.y < other.y + other.height && self.y + self.height > other.y
    }

    /// Whether `test` holds for each cell in turn, row by row, up to the first for which it doesn't. It gets the number of the cell
    /// in the rectangle, and its column and row on the map.
    #[inline(always)]
    pub fn all(self, mut test: impl FnMut(u32, i32, i32) -> bool) -> bool {
        for row in 0..self.height {
            for column in 0..self.width {
                if !test((row * self.width + column) as u32, self.x + column, self.y + row) {
                    return false;
                }
            }
        }
        true
    }

    #[inline(always)]
    pub fn for_each(self, mut visit: impl FnMut(u32, i32, i32)) {
        self.all(|k, x, y| {
            visit(k, x, y);
            true
        });
    }
}

/// What a cell's `feature` says.
pub enum Ground {
    Bare,
    Feature(Feature),
    /// A number that no feature has.
    Blocked,
}

/// The values of `Cell.feature` from here on are not the number of a feature.
pub const SPECIAL: u16 = 0xfffb;
/// The cell is a part of the feature whose first cell its offsets lead to.
const PART: u16 = 0xfffe;
const BARE: u16 = 0xffff;

/// The bits of `Feature.flags`.
pub mod feature_flags {
    pub const GEOTHERMAL: u16 = 0x20;
    pub const BLOCKING: u16 = 0x40;
    /// Both the reclaimable and the autoreclaimable bit.
    pub const RECLAIMED_BY_ITSELF: u16 = 0x180;
    pub const INDESTRUCTIBLE: u16 = 0x200;
}

/// The map, with what `Game` holds of it at the start of a call.
#[derive(Clone, Copy)]
pub struct Map {
    pub width: i32,
    pub height: i32,
    pub sea_level: i32,
    cells: Table<Cell>,
    units: Table<Unit>,
    features: Table<Feature>,
    feature_count: i32,
}

impl Map {
    #[inline(always)]
    pub fn now() -> Self {
        let game = game();
        Map {
            width: game.width().get(),
            height: game.height().get(),
            sea_level: game.sea_level().get() as i32,
            cells: table(game.cells().get()),
            units: table(game.units().get()),
            features: table(game.features().get()),
            feature_count: game.feature_count().get(),
        }
    }

    /// The number of a cell, row by row.
    #[inline(always)]
    pub fn index(&self, x: i32, y: i32) -> i32 {
        y.wrapping_mul(self.width).wrapping_add(x)
    }

    #[inline(always)]
    pub fn cell(&self, x: i32, y: i32) -> Cell {
        self.cells.nth(self.index(x, y) as u32)
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= 0 && x < self.width && y >= 0 && y < self.height
    }

    /// Whether the cells right of and below a rectangle are on the map, for one whose first cell is.
    pub fn has_room_for(&self, rect: Rect) -> bool {
        rect.x.wrapping_add(rect.width) < self.width && rect.y.wrapping_add(rect.height) < self.height
    }

    pub fn unit(&self, id: u16) -> Unit {
        self.units.nth(id as u32)
    }

    pub fn feature(&self, number: u16) -> Feature {
        self.features.nth(number as u32)
    }

    #[inline(always)]
    pub fn ground(&self, x: i32, y: i32) -> Ground {
        let cell = self.cell(x, y);
        match cell.feature().get() {
            BARE => Ground::Bare,
            number @ 0..SPECIAL if (number as i32) < self.feature_count => Ground::Feature(self.feature(number)),
            PART => {
                let back = (cell.offset_y().get() as i32).wrapping_mul(self.width).wrapping_add(cell.offset_x().get() as i32);
                let first = self.cells.nth(self.index(x, y).wrapping_sub(back) as u32).feature().get();
                // Not checked against the count (Q1).
                if first < SPECIAL {
                    Ground::Feature(self.feature(first))
                } else {
                    Ground::Bare
                }
            }
            _ => Ground::Blocked,
        }
    }

    /// Whether a feature blocks the cell.
    #[inline(always)]
    pub fn is_blocked(&self, x: i32, y: i32) -> bool {
        match self.ground(x, y) {
            Ground::Bare => false,
            Ground::Feature(feature) => feature.flags().get() & feature_flags::BLOCKING != 0,
            Ground::Blocked => true,
        }
    }

    /// Whether the cell has a feature with a bit of `flags`.
    pub fn has_feature(&self, x: i32, y: i32, flags: u16) -> bool {
        matches!(self.ground(x, y), Ground::Feature(feature) if feature.flags().get() & flags != 0)
    }
}
