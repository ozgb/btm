//! The state block as the module reads it: the data words, references, and the facts of players, units and types.
use btm_abi::{Array, BlockRef, Game, Player, PlayerAi, PlayerId, Pod, Record, SimGlobals, Table, Unit, UnitDef, Word};

/// A position or a step, 65536 to a world unit.
pub type Vec3 = [i32; 3];
/// A cell of the map, or the columns and rows of a footprint.
pub type Cell2 = [i16; 2];

#[no_mangle]
pub static g_game: Word = Word::new(0);
#[no_mangle]
pub static g_simGlobals: Word = Word::new(0);
// Exported for the manifest; nothing reads it.
#[no_mangle]
pub static g_extTdf: Word = Word::new(0);
#[no_mangle]
pub static g_blockBase: Word = Word::new(0);

/// Bits of `Unit.flags`.
pub mod flag {
    /// Both bits. A unit of mode 2 is no one's nearest enemy.
    pub const MODE: u32 = 3;
    pub const MODE_2: u32 = 2;
    pub const SELECTABLE: u32 = 1 << 5;
    pub const KILL_PENDING: u32 = 1 << 14;
    pub const BIT_15: u32 = 1 << 15;
    /// Both bits of the firing state.
    pub const FIRE_ORDER: u32 = 3 << 20;
    pub const FIRE_AT_WILL: u32 = 2 << 20;
    pub const ALIVE: u32 = 1 << 28;
    pub const IMMOBILE: u32 = 1 << 29;
    pub const ARMED: u32 = 1 << 31;
}

/// Bits of `Unit.activateFlags`.
pub mod activity {
    /// The unit is no one's nearest enemy.
    pub const BIT_2: u8 = 4;
    pub const PARALYZED: u8 = 0x10;
}

/// Bits of `UnitDef.flags1`.
pub mod trait1 {
    pub const DOWNLOADABLE: u32 = 1 << 5;
    pub const CAN_BUILD: u32 = 1 << 6;
    pub const FLYING: u32 = 1 << 11;
    pub const BIT_24: u32 = 1 << 24;
}

/// Bits of `UnitDef.flags2`.
pub mod trait2 {
    pub const CAN_ATTACK: u32 = 1 << 4;
    pub const BIT_8: u32 = 1 << 8;
    /// Of the commanders.
    pub const CAPTURE: u32 = 1 << 12;
}

/// Bits of `WeaponDef.flags`.
pub mod weapon {
    pub const PARALYZER: u32 = 1 << 7;
    pub const DROPPED: u32 = 1 << 8;
    pub const COMMAND_FIRE: u32 = 1 << 26;
    #[cfg(feature = "mods")]
    pub const STOCKPILE: u32 = 1 << 28;
    pub const INTERCEPTOR: u32 = 1 << 30;
}

pub fn game() -> Game {
    // SAFETY: the engine sets `g_game` to the game record before it calls a slot.
    unsafe { Game::at(g_game.get()) }
}

pub fn sim() -> SimGlobals {
    // SAFETY: as in `game`, for `g_simGlobals`.
    unsafe { SimGlobals::at(g_simGlobals.get()) }
}

pub fn ticks() -> u32 {
    game().ticks().get()
}

/// The address at a block offset, 0 for null.
pub fn address(offset: u32) -> u32 {
    if offset == 0 { 0 } else { offset.wrapping_add(g_blockBase.get()) }
}

/// The block offset of an address, which is not null.
pub fn offset(address: u32) -> u32 {
    address.wrapping_sub(g_blockBase.get())
}

/// The record a field of the block refers to, or `None` for null.
#[inline(always)]
pub fn follow<R: Record>(reference: BlockRef<R>) -> Option<R> {
    // SAFETY: the engine keeps the block's references null or good.
    unsafe { reference.get(g_blockBase.get()) }
}

/// The record of a reference that the engine never leaves null. For null it is the one at address 0, which reads as zeros.
#[inline(always)]
pub fn record_of<R: Record>(reference: BlockRef<R>) -> R {
    // SAFETY: as in `follow`, and the memory starts with a page that no module writes.
    unsafe { R::at(address(reference.offset())) }
}

pub fn reference<R: Record>(record: R) -> BlockRef<R> {
    BlockRef::to(record, g_blockBase.get())
}

pub fn reference_or_null<R: Record>(record: Option<R>) -> BlockRef<R> {
    record.map_or(BlockRef::new(0), reference)
}

/// The values of the block from `address`, which the caller has from [`address`].
pub fn values_at<T: Pod>(address: u32) -> Array<T> {
    // SAFETY: the vectors and tables of the block have every value that the spec asks them for.
    unsafe { Array::at(address) }
}

/// The records from the one a field of the block refers to.
pub fn table<R: Record>(first: BlockRef<R>) -> Table<R> {
    // SAFETY: the tables hold every record that the spec asks them for.
    unsafe { first.table(g_blockBase.get()) }
}

/// The player's `PlayerAi`, when it has one.
#[inline(always)]
pub fn ai_of(player: PlayerId) -> Option<PlayerAi> {
    follow(sim().player_ai().item(player.index()).get())
}

/// Whether `player` holds the player numbered `index` an ally.
pub fn is_allied(player: Player, index: u8) -> bool {
    player.allied().get().get(index as usize).is_some_and(|ally| *ally != 0)
}

/// The definition of a unit type.
#[inline(always)]
pub fn unit_type(number: u32) -> UnitDef {
    record_of(game().unit_defs().get().nth(number))
}

pub fn def(unit: Unit) -> UnitDef {
    record_of(unit.def().get())
}

pub const fn has(word: u32, bits: u32) -> bool {
    word & bits != 0
}

/// Whether a unit with these flags lives and nothing has ordered its death.
pub const fn is_live(flags: u32) -> bool {
    flags & (flag::ALIVE | flag::KILL_PENDING) == flag::ALIVE
}

pub const fn fires_at_will(flags: u32) -> bool {
    flags & flag::FIRE_ORDER == flag::FIRE_AT_WILL
}

pub fn is_built(unit: Unit) -> bool {
    unit.build_left().get() == 0.0
}

/// The units from one to another of the pool, both included. None when the first is null.
#[inline(always)]
pub fn units_between(first: BlockRef<Unit>, last: BlockRef<Unit>) -> impl Iterator<Item = Unit> {
    let mut next = record_of(first).addr();
    let last = record_of(last).addr();
    core::iter::from_fn(move || {
        if next == 0 || next > last {
            return None;
        }
        let unit = next;
        next = next.wrapping_add(Unit::SIZE);
        // SAFETY: it lies between two units of the pool.
        Some(unsafe { Unit::at(unit) })
    })
}

/// The units of the player's slice of the pool.
#[inline(always)]
pub fn units_of(player: Player) -> impl Iterator<Item = Unit> {
    units_between(player.units_begin().get(), player.units_end().get())
}
