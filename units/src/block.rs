//! The state block as the module reads it: the data words, the flags of its records, and the references between them.
use btm_abi::{BlockRef, Field, Game, Player, PlayerId, Record, SimGlobals, Table, Unit, UnitDef, Word};

#[no_mangle]
pub static g_game: Word = Word::new(0);
#[no_mangle]
pub static g_simGlobals: Word = Word::new(0);
#[no_mangle]
pub static g_blockBase: Word = Word::new(0);

/// A position, 65536 to a world unit.
pub type Vec3 = [i32; 3];

/// The bits of `Unit.flags`.
pub mod unit_flags {
    /// The unit's layer, `ON_GROUND` or `IN_AIR`: the layout's `mode`.
    pub const LAYER: u32 = 3;
    pub const ON_GROUND: u32 = 1;
    pub const IN_AIR: u32 = 2;
    pub const UNKNOWN_2: u32 = 3 << 2;
    pub const SELECTED: u32 = 1 << 4;
    pub const SELECTABLE: u32 = 1 << 5;
    pub const UNKNOWN_8: u32 = 1 << 8;
    pub const OWNER_IS_VIEWED: u32 = 1 << 9;
    pub const UNKNOWN_10: u32 = 1 << 10;
    pub const CLOAK_ON: u32 = 1 << 11;
    pub const BUILD_LEFT_CHANGED: u32 = 1 << 13;
    pub const KILL_PENDING: u32 = 1 << 14;
    /// The unit's height is to be set again.
    pub const MOVED: u32 = 1 << 16;
    pub const CARRIED_AT_NO_PIECE: u32 = 1 << 17;
    pub const MOVE_ORDER: u32 = 3 << 18;
    pub const FIRE_ORDER: u32 = 3 << 20;
    pub const MENU_22: u32 = 3 << 22;
    pub const MENU_24: u32 = 3 << 24;
    pub const MENU_26: u32 = 3 << 26;
    pub const ALIVE: u32 = 1 << 28;
    pub const IMMOBILE: u32 = 1 << 29;
    pub const CARGO_SELECTABLE: u32 = 1 << 30;
    pub const ARMED: u32 = 1 << 31;
}

/// The bits of `UnitDef.flags1`.
pub mod type_flags {
    pub const MOVE_ORDER: u32 = 3;
    pub const FIRE_ORDER: u32 = 3 << 2;
    pub const INIT_CLOAKED: u32 = 1 << 4;
    pub const DOWNLOADABLE: u32 = 1 << 5;
    pub const BUILDER: u32 = 1 << 6;
    pub const Z_BUFFER: u32 = 1 << 7;
    pub const AIR_BASE: u32 = 1 << 9;
    pub const CAN_FLY: u32 = 1 << 11;
    /// The unit floats, and hovers with the movement for it.
    pub const CAN_HOVER: u32 = 1 << 12;
    pub const ARMED: u32 = 1 << 16;
    pub const ACTIVATE_WHEN_BUILT: u32 = 1 << 18;
    pub const FLOATER: u32 = 1 << 19;
    pub const UPRIGHT: u32 = 1 << 20;
    pub const AMPHIBIOUS: u32 = 1 << 21;
    /// The type can be created.
    pub const KEPT: u32 = 1 << 23;
    pub const IS_FEATURE: u32 = 1 << 24;
    /// The type has a build menu of its own.
    pub const GUI: u32 = 1 << 31;
}

/// The bits of `UnitDef.flags2`.
pub mod type_flags2 {
    pub const CAN_LOAD: u32 = 1 << 8;
    pub const CAN_REPAIR: u32 = 1 << 9;
    pub const CAN_RECLAIM: u32 = 1 << 10;
    pub const CAN_CAPTURE: u32 = 1 << 12;
    pub const CAN_CLOAK: u32 = 1 << 13;
    pub const CANT_BE_TRANSPORTED: u32 = 1 << 19;
    pub const SELF_DESTRUCT_COUNTDOWN: u32 = 7 << 20;
}

/// The bits of `Unit.activateFlags`.
pub mod activation_flags {
    pub const ON: u8 = 1;
    pub const ARMOURED: u8 = 2;
    pub const CLOAKED: u8 = 4;
    pub const BUILDING: u8 = 8;
}

/// The bits of `Unit.netDirtyFlags`.
pub mod dirty_flags {
    pub const SCRIPT_VALUE: u16 = 4;
    pub const BUILD: u16 = 0x8000;
}

/// The kinds of a damage, which are those of the death it brings too (`kit:docs/sim-events.md`, Terms).
pub mod damage_kind {
    pub const WEAPON: i32 = 1;
    pub const SELF_DESTRUCT: i32 = 3;
    pub const OWNER_CHANGE: i32 = 4;
    pub const RECLAIM: i32 = 5;
    pub const CARRIER_DEATH: i32 = 6;
    pub const FEATURE: i32 = 7;
    pub const REMOVAL: i32 = 8;
    pub const BUILD_DECAY: i32 = 9;
    pub const REPAIR: i32 = 10;
    pub const WATER: i32 = 11;
}

/// The damage that kills any unit.
pub const FATAL: i32 = 30000;
/// The number that stands for no player.
pub const NO_PLAYER: u8 = PlayerId::COUNT;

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

/// The most records that a walk of a list visits: a damaged list can go round.
pub const LONGEST_LIST: usize = 100_000;

/// The records of a list, by the field of each that refers to the next one. It is read once the record's turn is over.
pub fn list<R: Record>(first: BlockRef<R>, next: impl Fn(R) -> Field<BlockRef<R>>) -> impl Iterator<Item = R> {
    let mut last = None;
    let records = core::iter::from_fn(move || {
        let reference = last.map_or(first, |last| next(last).get());
        last = follow(reference).filter(|record| is_in_memory(record.addr(), R::SIZE));
        last
    });
    records.take(LONGEST_LIST)
}

/// Takes a record out of the list that `first` starts.
#[inline(always)]
pub fn remove_from_list<R: Record>(first: Field<BlockRef<R>>, record: R, next: impl Fn(R) -> Field<BlockRef<R>>) {
    let after = next(record).get();
    if refers_to(first.get(), record) {
        first.set(after);
    } else if let Some(before) = list(first.get(), &next).find(|&other| refers_to(next(other).get(), record)) {
        next(before).set(after);
    }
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

/// The offset in the block of an address, or 0 for null.
pub fn offset_of(addr: u32) -> u32 {
    if addr == 0 { 0 } else { addr.wrapping_sub(block_base()) }
}

pub fn refers_to<R: Record>(reference_to: BlockRef<R>, record: R) -> bool {
    reference_to.offset() == reference(record).offset()
}

#[cfg(not(test))]
fn memory_size() -> u64 {
    const PAGE: u64 = 65536;
    core::arch::wasm32::memory_size(0) as u64 * PAGE
}

#[cfg(test)]
fn memory_size() -> u64 {
    1 << 32
}

/// Whether `size` bytes at an address of a caller are in the memory. Address 0 is null.
pub fn is_in_memory(addr: u32, size: u32) -> bool {
    addr != 0 && addr as u64 + size as u64 <= memory_size()
}

pub fn ticks() -> u32 {
    game().ticks().get()
}

pub fn sea_level() -> i32 {
    game().sea_level().get() as i32
}

/// The player of this number. `NO_PLAYER` has the record past the tenth player.
pub fn player(number: u8) -> Player {
    PlayerId::new(number as i32).map_or(game().no_player(), |player| game().player(player))
}

pub fn definition(unit: Unit) -> UnitDef {
    known(unit.def().get())
}

/// The model height of a type, in whole world units.
pub fn model_height(unit_type: UnitDef) -> i32 {
    unit_type.model_max_y_high().get() as i32
}

pub fn owner(unit: Unit) -> Player {
    known(unit.player().get())
}

/// Whether the player's units are simulated here: a person's of this machine, or a computer's.
pub fn is_simulated_player(player: Player) -> bool {
    player.active().get() != 0 && matches!(player.controller().get(), 1 | 2)
}

pub fn is_simulated(unit: Unit) -> bool {
    is_simulated_player(owner(unit))
}

/// Whether the player is in the match, on this machine or on another.
pub fn plays(player: Player) -> bool {
    player.active().get() != 0 && matches!(player.controller().get(), 1..=3) && player.index().get() != NO_PLAYER
}

pub fn has(unit: Unit, flags: u32) -> bool {
    unit.flags().get() & flags != 0
}

pub fn set_flags(unit: Unit, flags: u32) {
    unit.flags().update(|old| old | flags);
}

pub fn clear_flags(unit: Unit, flags: u32) {
    unit.flags().update(|old| old & !flags);
}

/// `word` with the bits of `mask` from the low bits of `value`.
pub const fn with_bits(word: u32, mask: u32, value: u32) -> u32 {
    word & !mask | value << mask.trailing_zeros() & mask
}

/// The value that the bits of `mask` hold in `word`.
pub const fn bits(word: u32, mask: u32) -> u32 {
    (word & mask) >> mask.trailing_zeros()
}

pub fn layer(unit: Unit) -> u32 {
    unit.flags().get() & unit_flags::LAYER
}

pub fn is_in_air(unit: Unit) -> bool {
    layer(unit) == unit_flags::IN_AIR
}

pub fn is_alive(unit: Unit) -> bool {
    has(unit, unit_flags::ALIVE)
}

/// Whether the unit lives and nothing has ordered its death yet.
pub fn is_living(unit: Unit) -> bool {
    unit.flags().get() & (unit_flags::ALIVE | unit_flags::KILL_PENDING) == unit_flags::ALIVE
}

pub fn has_type(unit: Unit, flags: u32) -> bool {
    definition(unit).flags1().get() & flags != 0
}

pub fn is_built(unit: Unit) -> bool {
    unit.build_left().get() == 0.0
}

/// The whole part of a coordinate: its high 16 bits.
pub fn whole(coordinate: i32) -> i32 {
    coordinate >> 16
}

/// The whole part of a unit's height, as a field of its own.
pub fn whole_height(unit: Unit) -> Field<i16> {
    // SAFETY: the high half of the coordinate, in the record.
    unsafe { Field::at(unit.pos().item(1).addr() + 2) }
}

/// The units from `first` to `last`, that one too.
pub fn units_from(first: Unit, last: Unit) -> impl Iterator<Item = Unit> {
    let count = last.addr().checked_sub(first.addr()).map_or(0, |distance| distance / Unit::SIZE + 1);
    // SAFETY: the pool holds the units between two of its own.
    let units = unsafe { Table::at(first.addr()) };
    (0..count).map(move |index| units.nth(index))
}

/// The pool, whose first unit is nobody's.
pub fn pool() -> impl Iterator<Item = Unit> {
    let game = game();
    units_from(known(game.units().get()), known(game.units_end().get()))
}

/// The first and the last unit of a player's slice of the pool, when it has one.
pub fn slice(player: Player) -> Option<(Unit, Unit)> {
    follow(player.units_begin().get()).zip(follow(player.units_end().get()))
}

/// The unit's place in the pool.
pub fn unit_number(unit: Unit) -> i32 {
    reference(unit).number(game().units().get())
}

/// Whether the record holds a unit.
pub fn is_used(unit: Unit) -> bool {
    unit.def_index().get() != 0
}
