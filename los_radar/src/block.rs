//! The state block as the module reads it: the data words, the module's region, the units and the flags.
use btm_abi::{record, Array, BlockArray, BlockRef, Game, Player, PlayerId, Pod, Record, SimGlobals, Table, Unit, Word};

#[no_mangle]
pub static g_game: Word = Word::new(0);
#[no_mangle]
pub static g_simGlobals: Word = Word::new(0);
#[no_mangle]
pub static g_blockBase: Word = Word::new(0);
#[no_mangle]
pub static g_region: Word = Word::new(0);

/// A position of 65536 to a world unit.
pub type Vec3 = [i32; 3];

record! {
    /// A `Vec3` of a caller.
    pub struct Position: 12 {
        whole: Vec3 = 0,
        x: i32 = 0,
        z: i32 = 8,
    }

    /// The `LosSightCache` of a unit slot, which the region starts with one of for each: where the unit's sight is on the map.
    pub struct SightCache: 5 {
        whole: [u8; 5] = 0,
        x: i16 = 0,
        y: i16 = 2,
        frame: u8 = 4,
    }
}

impl Position {
    /// The x and z.
    pub fn on_ground(self) -> [i32; 2] {
        [self.x().get(), self.z().get()]
    }
}

/// The bits of `Game.mapFlags`.
pub mod map_flags {
    pub const MAPPING: u16 = 1;
    pub const LINE_OF_SIGHT: u16 = 2;
    /// Sight stops at the terrain. Without it, a sight is a circle.
    pub const TRUE_SIGHT: u16 = 4;
    /// Asks for the fog to be drawn again.
    pub const REDRAW_FOG: u16 = 8;
}

/// The bit of `Game.viewDirtyFlags` that asks for a new picture of the map.
pub const MAP_CHANGED: u16 = 4;

/// The bits of `Unit.flags`.
pub mod unit_flags {
    pub const ON_RADAR: u32 = 0x100;
    pub const ON_SONAR: u32 = 0x200;
    pub const DETECTED: u32 = ON_RADAR | ON_SONAR;
    pub const JAMMED: u32 = 0x400;
    /// An enemy is near enough to end the unit's cloak.
    pub const DECLOAKED: u32 = 0x1000;
    pub const DYING: u32 = 0x4000;
    /// The index leaves the unit out of those seen.
    pub const NOT_INDEXED: u32 = 0x8000;
    pub const ALIVE: u32 = 0x1000_0000;
}

/// The bits of `Unit.activateFlags`.
pub mod activation {
    pub const ON: u8 = 1;
    pub const CLOAKED: u8 = 4;
}

/// The bits of `PlayerInfo.flags_97`.
pub mod sharing {
    pub const MAPPING: u16 = 0x20;
    pub const RADAR: u16 = 0x40;
}

pub fn game() -> Game {
    // SAFETY: the engine sets `g_game` to the game record before it calls a slot.
    unsafe { Game::at(g_game.get()) }
}

pub fn sim() -> SimGlobals {
    // SAFETY: as in `game`, for `g_simGlobals`.
    unsafe { SimGlobals::at(g_simGlobals.get()) }
}

/// The record a field of the block refers to, or `None` for null.
pub fn follow<R: Record>(reference: BlockRef<R>) -> Option<R> {
    // SAFETY: the engine keeps the block's references null or good.
    unsafe { reference.get(g_blockBase.get()) }
}

/// The records from the one a field of the block refers to.
pub fn table<R: Record>(first: BlockRef<R>) -> Table<R> {
    // SAFETY: the tables of the block hold every record that the spec asks them for.
    unsafe { first.table(g_blockBase.get()) }
}

/// The values that a field of the block refers to.
pub fn array<T: Pod>(values: BlockArray<T>) -> Array<T> {
    // SAFETY: as in `table`, for the arrays of the block.
    unsafe { values.get(g_blockBase.get()) }
}

pub fn reference<R: Record>(record: R) -> BlockRef<R> {
    BlockRef::to(record, g_blockBase.get())
}

/// The offset in the block of an address in it.
pub fn offset_of(address: u32) -> u32 {
    address.wrapping_sub(g_blockBase.get())
}

pub fn has_map_flag(flag: u16) -> bool {
    game().map_flags().get() & flag != 0
}

pub fn sea_level() -> i32 {
    game().sea_level().get() as i32
}

/// `y`, or the height just above the sea where that is higher.
pub fn above_sea(y: i32) -> i32 {
    y.max((sea_level() + 1).wrapping_mul(65536))
}

/// The columns and rows of the half-size grid that sight counts on.
pub fn half_size() -> [i32; 2] {
    [game().width().get() / 2, game().height().get() / 2]
}

/// The bit of player `index` in a cell of the visibility mask.
pub fn mask_bit(index: u8) -> u16 {
    1u32.wrapping_shl(index as u32) as u16
}

pub fn viewed_player() -> u8 {
    game().viewed_player().get()
}

/// The player of an index that the block holds, which may be the record past the ten players.
pub fn player_at(index: u8) -> Player {
    let first = game().player(PlayerId::FIRST).addr();
    // SAFETY: the indices in the block are 0 to 10, of records that lie in `Game`.
    unsafe { Player::at(first.wrapping_add(Player::SIZE * index as u32)) }
}

/// Whether `player` holds the player `index` an ally.
pub fn is_allied(player: Player, index: u8) -> bool {
    index <= PlayerId::COUNT && player.allied().item(index as usize).get() != 0
}

/// The colour of the player `index` on the radar.
pub fn color(index: u8) -> u8 {
    follow(player_at(index).info().get()).map_or(0, |info| info.color().get())
}

/// The slots of the unit pool.
#[derive(Clone, Copy)]
pub struct Pool {
    units: Table<Unit>,
    last: u32,
}

impl Pool {
    pub fn now() -> Self {
        let first = game().units().get();
        let last = game().units_end().get().offset();
        Pool { units: table(first), last: last.saturating_sub(first.offset()) / Unit::SIZE }
    }

    pub fn unit(self, slot: u32) -> Unit {
        self.units.nth(slot)
    }

    /// The units from the slot `first` on, with their slots.
    #[inline(always)]
    pub fn from(self, first: u32) -> impl Iterator<Item = (u32, Unit)> {
        (first..self.last + 1).map(move |slot| (slot, self.unit(slot)))
    }

    /// The units, without the slot 0 that none has.
    #[inline(always)]
    pub fn units(self) -> impl Iterator<Item = Unit> {
        self.from(1).map(|(_, unit)| unit)
    }
}

pub fn slot_of(unit: Unit) -> u32 {
    reference(unit).offset().wrapping_sub(game().units().get().offset()) / Unit::SIZE
}

pub fn sight_cache(slot: u32) -> SightCache {
    // SAFETY: the region starts with a cache for each slot of the pool.
    unsafe { Table::at(g_region.get()) }.nth(slot)
}

pub fn is_ready(unit: Unit) -> bool {
    unit.flags().get() & (unit_flags::ALIVE | unit_flags::DYING) == unit_flags::ALIVE
}

pub fn is_alive(unit: Unit) -> bool {
    unit.flags().get() & unit_flags::ALIVE != 0
}

pub fn is_on(unit: Unit) -> bool {
    unit.activate_flags().get() & activation::ON != 0
}

pub fn is_cloaked(unit: Unit) -> bool {
    unit.activate_flags().get() & activation::CLOAKED != 0
}

/// The screen row of a position, in world units.
pub fn screen_row([_, y, z]: Vec3) -> i32 {
    (z >> 16) - ((y >> 16) >> 1)
}

/// The distance of `specs/los_radar.md`, section 4, on the ground from a position to a unit.
pub fn distance([x, z]: [i32; 2], unit: Unit) -> i32 {
    let square = |to: i32, from: i32| {
        let along = to.wrapping_sub(from) as i64;
        ((along * along) >> 32) as i32
    };
    let [unit_x, _, unit_z] = unit.pos().get();
    square(unit_x, x).wrapping_add(square(unit_z, z))
}
