//! The state block as the module reads it: the data words, the map's cells and the feature types.
use btm_abi::{BlockRef, Cell, Feature, Game, Record, Table, Word};

#[no_mangle]
pub static g_game: Word = Word::new(0);
#[no_mangle]
pub static g_blockBase: Word = Word::new(0);

pub type Vec3 = [i32; 3];

pub fn game() -> Game {
    // SAFETY: the engine sets `g_game` to the game record before it calls a slot.
    unsafe { Game::at(g_game.get()) }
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

/// The values of `Cell.feature` that are no type's number.
pub mod marker {
    pub const NONE: u16 = 0xffff;
    /// Another cell's feature covers the cell.
    pub const COVERED: u16 = 0xfffe;
    /// What a placement of this type leaves.
    pub const BLANK: u16 = 0xfffc;
    pub const FIRST: u16 = 0xfffb;
}

/// The bits of `Feature.flags`.
pub mod type_flags {
    /// The type has no model.
    pub const SPRITE: u16 = 1;
    pub const ANIMATING: u16 = 1 << 1;
    pub const TRANSLUCENT: u16 = 1 << 2;
    pub const SHADOW_TRANSLUCENT: u16 = 1 << 3;
    pub const FLAMMABLE: u16 = 1 << 4;
    pub const GEOTHERMAL: u16 = 1 << 5;
    pub const BLOCKING: u16 = 1 << 6;
    pub const RECLAIMABLE: u16 = 1 << 7;
    pub const AUTO_RECLAIMABLE: u16 = 1 << 8;
    pub const INDESTRUCTIBLE: u16 = 1 << 9;
    pub const NO_DISPLAY_INFO: u16 = 1 << 10;
    pub const NO_DRAW_UNDER_GRAY: u16 = 1 << 11;
}

/// Bit 0 of `Cell.flags`: the feature has a spot.
const HAS_SPOT: u8 = 1;
/// Bits 3 to 6 of `Cell.flags`.
const OWNER_SHIFT: u8 = 3;
const OWNER: u8 = 15 << OWNER_SHIFT;

/// The cell `index` places after the map's first.
pub fn cell(index: i32) -> Cell {
    table(game().cells().get()).nth(index as u32)
}

/// The cell at (x, z), which is on the map.
pub fn cell_at(x: i32, z: i32) -> Cell {
    cell(z.wrapping_mul(game().width().get()).wrapping_add(x))
}

pub fn is_on_map(x: i32, z: i32) -> bool {
    (0..game().width().get()).contains(&x) && (0..game().height().get()).contains(&z)
}

pub fn index_of(cell: Cell) -> i32 {
    let first = block_base().wrapping_add(game().cells().get().offset());
    (cell.addr().wrapping_sub(first) / Cell::SIZE) as i32
}

/// The column and the row of a cell.
pub fn position(cell: Cell) -> (i32, i32) {
    let (index, width) = (index_of(cell), game().width().get());
    (index.wrapping_rem(width), index.wrapping_div(width))
}

/// The cell `columns` and `rows` after `cell`.
pub fn beside(cell: Cell, columns: i32, rows: i32, width: i32) -> Cell {
    let cells = rows.wrapping_mul(width).wrapping_add(columns);
    // SAFETY: a footprint and the offsets of a covered cell stay among the map's cells.
    unsafe { Cell::at(cell.addr().wrapping_add((cells as u32).wrapping_mul(Cell::SIZE))) }
}

pub fn feature_type(number: u16) -> Feature {
    table(game().features().get()).nth(number as u32)
}

pub fn feature_types() -> impl Iterator<Item = Feature> {
    let types = table(game().features().get());
    (0..game().feature_count().get()).map(move |number| types.nth(number as u32))
}

/// What `Cell.feature` says of a cell.
#[derive(Clone, Copy)]
pub enum Content {
    /// The first cell of a feature of this type.
    Origin(u16),
    Covered,
    /// No feature.
    Marker,
}

pub fn content(cell: Cell) -> Content {
    match cell.feature().get() {
        number if number < marker::FIRST => Content::Origin(number),
        marker::COVERED => Content::Covered,
        _ => Content::Marker,
    }
}

/// The type of the feature whose first cell this is.
pub fn type_on(cell: Cell) -> Option<u16> {
    let number = cell.feature().get();
    (number < marker::FIRST).then_some(number)
}

/// How far a covered cell is from its feature's first one, in columns and in rows.
pub fn offsets(cell: Cell) -> (i32, i32) {
    (cell.offset_x().get() as i32, cell.offset_y().get() as i32)
}

/// The first cell of the feature that covers `cell`.
pub fn origin_of_covered(cell: Cell) -> Cell {
    let (columns, rows) = offsets(cell);
    beside(cell, -columns, -rows, game().width().get())
}

pub fn has_spot(cell: Cell) -> bool {
    cell.flags().get() & HAS_SPOT != 0
}

pub fn set_has_spot(cell: Cell, has_spot: bool) {
    let others = cell.flags().get() & !HAS_SPOT;
    cell.flags().set(others | has_spot as u8);
}

pub fn set_owner(cell: Cell, owner: u8) {
    let others = cell.flags().get() & !OWNER;
    cell.flags().set(others | owner << OWNER_SHIFT & OWNER);
}

pub fn has(feature: Feature, flags: u16) -> bool {
    feature.flags().get() & flags != 0
}

/// The columns and rows of a type's footprint.
pub fn footprint(feature: Feature) -> (i32, i32) {
    let [columns, rows] = feature.footprint().get();
    (columns as i32, rows as i32)
}
