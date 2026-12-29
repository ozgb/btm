//! The state block as the module reads it: the data words, the flags of its records, and the references between them.
use btm_abi::{BlockRef, Cell, Feature, Field, Game, Player, PlayerId, Record, SimGlobals, Table, Unit, WeaponDef, Word};

#[no_mangle]
pub static g_game: Word = Word::new(0);
#[no_mangle]
pub static g_simGlobals: Word = Word::new(0);
#[no_mangle]
pub static g_blockBase: Word = Word::new(0);

/// A position, velocity or direction, 65536 to a world unit.
pub type Vec3 = [i32; 3];

/// The bits of `WeaponDef.flags`. A weapon's keys give them (`load/record.rs`).
pub mod weapon_flags {
    pub const LINE_OF_SIGHT: u32 = 1;
    pub const BALLISTIC: u32 = 1 << 1;
    pub const BEAM: u32 = 1 << 3;
    pub const VERTICAL_LAUNCH: u32 = 1 << 4;
    pub const METEOR: u32 = 1 << 5;
    pub const PARALYZER: u32 = 1 << 7;
    pub const DROPPED: u32 = 1 << 8;
    pub const START_SMOKE: u32 = 1 << 9;
    pub const END_SMOKE: u32 = 1 << 10;
    pub const SOUND_TRIGGER: u32 = 1 << 11;
    pub const GUIDANCE: u32 = 1 << 12;
    pub const TRACKS: u32 = 1 << 13;
    pub const UNITS_ONLY: u32 = 1 << 14;
    pub const GROUND_BOUNCE: u32 = 1 << 15;
    pub const WATER: u32 = 1 << 16;
    pub const TO_AIR: u32 = 1 << 17;
    pub const SMOKE_TRAIL: u32 = 1 << 18;
    pub const TURRET: u32 = 1 << 19;
    pub const SELF_PROPELLED: u32 = 1 << 20;
    pub const PROPELLER: u32 = 1 << 21;
    pub const NO_EXPLODE: u32 = 1 << 22;
    pub const BURN_BLOW: u32 = 1 << 23;
    pub const TWO_PHASE: u32 = 1 << 24;
    pub const CRUISE: u32 = 1 << 25;
    pub const COMMAND_FIRE: u32 = 1 << 26;
    pub const NO_AUTO_RANGE: u32 = 1 << 27;
    pub const STOCKPILE: u32 = 1 << 28;
    pub const TARGETABLE: u32 = 1 << 29;
    pub const INTERCEPTOR: u32 = 1 << 30;
    /// The one bit that no key gives.
    pub const UNKNOWN: u32 = 1 << 31;
}

/// The bits of `WeaponSlot.flags`.
pub mod slot_flags {
    /// The aim script runs, or has returned.
    pub const AIMING: u8 = 1;
    pub const HAS_WEAPON: u8 = 1 << 1;
    pub const INDEX_SHIFT: u32 = 2;
    /// No order holds the slot.
    pub const RELEASED: u8 = 1 << 4;
    /// The bits the module keeps as they are.
    pub const OTHERS: u8 = 7 << 5;
}

/// The bits of `Unit.flags`.
pub mod unit_flags {
    /// The unit's layer, which is `IN_AIR` for one that flies.
    pub const LAYER: u32 = 3;
    pub const IN_AIR: u32 = 2;
    /// Either bit loosens the aim of a weapon without a tolerance.
    pub const LOOSE_AIM: u32 = 0xc;
    pub const KILL_PENDING: u32 = 0x4000;
    pub const ALIVE: u32 = 0x1000_0000;
    pub const IMMOBILE: u32 = 0x2000_0000;
}

/// The bits of `UnitDef.flags1`.
pub mod def_flags {
    /// A weapon in the water reaches the unit when half its height is not above the water.
    pub const HALF_IN_WATER: u32 = 1 << 12;
    /// A weapon in the water reaches the unit though its place is above the water.
    pub const REACHED_FROM_WATER: u32 = 1 << 19;
    pub const NOT_PARALYZED: u32 = 1 << 26;
}

/// The bits of `Game.uiOptionFlags`.
mod option_flags {
    pub const DOUBLE_DAMAGE: u16 = 1 << 7;
    pub const HALF_DAMAGE: u16 = 1 << 8;
}

/// The bit of `Unit.activateFlags` with which the definition's `damagemodifier` scales a damage.
const ARMOURED: u8 = 2;
/// Bit 0 of `Game.netGameFlags`.
const NETWORK_GAME: u8 = 1;
/// The first of the values of `Cell.feature` that are no type's number.
const NO_FEATURE: u16 = 0xfffb;
/// Another cell's feature covers the cell.
const COVERED: u16 = 0xfffe;
/// Bit 0 of `Cell.flags`: the feature has a spot.
const HAS_SPOT: u8 = 1;

pub fn game() -> Game {
    // SAFETY: the engine sets `g_game` to the game record before it calls a slot.
    unsafe { Game::at(g_game.get()) }
}

pub fn sim_globals() -> SimGlobals {
    // SAFETY: as in `game`.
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

/// The record a field refers to that is never null, such as a unit's definition.
pub fn known<R: Record>(reference: BlockRef<R>) -> R {
    // SAFETY: as in `follow`, and the block has more bytes than a record.
    unsafe { R::at(block_base().wrapping_add(reference.offset())) }
}

/// The records from the one a field of the block refers to.
pub fn table<R: Record>(first: BlockRef<R>) -> Table<R> {
    // SAFETY: the tables hold every record that the spec asks them for.
    unsafe { first.table(block_base()) }
}

pub fn reference<R: Record>(record: R) -> BlockRef<R> {
    BlockRef::to(record, block_base())
}

pub fn reference_or_null<R: Record>(record: Option<R>) -> BlockRef<R> {
    record.map_or(BlockRef::new(0), reference)
}

pub fn refers_to<R: Record>(reference_to: BlockRef<R>, record: R) -> bool {
    reference_to.offset() == reference(record).offset()
}

/// Copies `count` records in a row, to where they may overlap themselves.
///
/// # Safety
/// The records at both places are in the linear memory.
pub unsafe fn copy_records<R: Record>(from: R, to: R, count: u32) {
    let (from, to) = (from.addr() as usize as *const u8, to.addr() as usize as *mut u8);
    core::ptr::copy(from, to, (count * R::SIZE) as usize);
}

/// Whether `size` bytes at an address that a model's file gave are in the memory.
pub fn is_in_memory(addr: u32, size: u32) -> bool {
    const FIRST: u32 = 0x10000;
    /// The end of the load region.
    const END: u32 = 421_134_336 + 268_435_456;
    addr >= FIRST && addr < END - size
}

pub fn ticks() -> i32 {
    game().ticks().get() as i32
}

pub fn sea_level() -> i32 {
    game().sea_level().get() as i32
}

pub fn is_network_game() -> bool {
    game().net_game_flags().get() & NETWORK_GAME != 0
}

/// A damage as the game's options scale it.
pub fn scaled_by_options(damage: i32) -> i32 {
    let options = game().ui_option_flags().get();
    let damage = if options & option_flags::DOUBLE_DAMAGE != 0 { damage.wrapping_mul(2) } else { damage };
    if options & option_flags::HALF_DAMAGE != 0 { damage / 2 } else { damage }
}

/// The player of this number. Projectiles without a unit have the number 10, and with it the record past the tenth player.
pub fn player(number: u8) -> Player {
    PlayerId::new(number as i32).map_or(game().no_player(), |player| game().player(player))
}

/// The number of a weapon of `Game.weapons`, -1 for one that isn't.
pub fn weapon_number(weapon: WeaponDef) -> i32 {
    game().weapon_id(weapon).map_or(-1, |number| number as i32)
}

pub fn weapon_has(weapon: WeaponDef, flags: u32) -> bool {
    weapon.flags().get() & flags != 0
}

pub fn unit_has(unit: Unit, flags: u32) -> bool {
    unit.flags().get() & flags != 0
}

/// Whether the unit lives and nothing has ordered its death yet.
pub fn is_living(unit: Unit) -> bool {
    unit.flags().get() & (unit_flags::ALIVE | unit_flags::KILL_PENDING) == unit_flags::ALIVE
}

pub fn is_armoured(unit: Unit) -> bool {
    unit.activate_flags().get() & ARMOURED != 0
}

/// The unit's place in the pool, -1 for none.
pub fn unit_number(unit: Option<Unit>) -> i32 {
    unit.map_or(-1, |unit| reference(unit).number(game().units().get()))
}

/// The unit in the pool that a reference from outside the block names.
#[inline(always)]
pub fn pool_unit(unit: BlockRef<Unit>) -> Option<Unit> {
    let (index, rest) = place_in_pool(unit.offset())?;
    (rest == 0).then(|| table(game().units().get()).nth(index))
}

/// The number of the pool's unit that `offset` lies in, and how far in.
pub fn place_in_pool(offset: u32) -> Option<(u32, u32)> {
    let distance = offset.wrapping_sub(game().units().get().offset());
    let (index, rest) = (distance / Unit::SIZE, distance % Unit::SIZE);
    (index < game().pool_count().get() as u32).then_some((index, rest))
}

pub fn unit_at(index: u32) -> Unit {
    table(game().units().get()).nth(index)
}

/// The cell `index` places after `cell`, which is on the map with it.
pub fn cell_after(cell: Cell, index: i32) -> Cell {
    // SAFETY: the callers stay among the map's cells.
    unsafe { Cell::at(cell.addr().wrapping_add(Cell::SIZE.wrapping_mul(index as u32))) }
}

/// The type of the feature whose first cell this is.
pub fn feature_on(cell: Cell) -> Option<Feature> {
    let number = cell.feature().get();
    (number < NO_FEATURE && (number as i32) < game().feature_count().get())
        .then(|| table(game().features().get()).nth(number as u32))
}

/// How far a covered cell is from the first one of its feature, in columns and in rows, or `None` for a cell that isn't covered.
pub fn covered_offsets(cell: Cell) -> Option<(i32, i32)> {
    (cell.feature().get() == COVERED).then(|| (cell.offset_x().get() as i32, cell.offset_y().get() as i32))
}

/// Where the feature's spot is, when the cell has one.
pub fn spot_position(cell: Cell) -> Option<Vec3> {
    let spots = game().spot_pool().spots().get();
    (cell.flags().get() & HAS_SPOT != 0).then(|| table(spots).nth(cell.spot().get() as u32).pos().get())
}

pub fn plus(a: Vec3, b: Vec3) -> Vec3 {
    [a[0].wrapping_add(b[0]), a[1].wrapping_add(b[1]), a[2].wrapping_add(b[2])]
}

pub fn minus(a: Vec3, b: Vec3) -> Vec3 {
    [a[0].wrapping_sub(b[0]), a[1].wrapping_sub(b[1]), a[2].wrapping_sub(b[2])]
}

/// The whole part of a coordinate: its high 16 bits.
pub fn whole(coordinate: i32) -> i32 {
    coordinate >> 16
}

pub fn move_by(position: Field<Vec3>, distance: Vec3) {
    position.update(|position| plus(position, distance));
}
