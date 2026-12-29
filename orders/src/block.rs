//! The state block as the module reads it: the data words, references, and the facts of units and orders.
use btm_abi::{Array, BlockRef, Field, Game, Order, Player, Record, SimGlobals, Unit, UnitDef, UnitTypeSet, WeaponDef, Word};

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

/// The record a field of the block refers to, or `None` for null.
pub fn follow<R: Record>(reference: BlockRef<R>) -> Option<R> {
    // SAFETY: the engine keeps the block's references null or good.
    unsafe { reference.get(g_blockBase.get()) }
}

/// The record of a reference that the engine never leaves null. For null it is the one at address 0, which reads as zeros.
pub fn record_of<R: Record>(reference: BlockRef<R>) -> R {
    // SAFETY: the memory starts with a page that no module writes.
    follow(reference).unwrap_or_else(|| unsafe { R::at(0) })
}

/// The record at a reference that the spec has read untested: null is the record at the block's start.
pub fn record_at<R: Record>(reference: BlockRef<R>) -> R {
    // SAFETY: as in `follow`, and the block starts with more bytes than a record has.
    unsafe { R::at(g_blockBase.get().wrapping_add(reference.offset())) }
}

/// The record itself, or for `None` what [`record_at`] gives for null.
pub fn or_block_start<R: Record>(record: Option<R>) -> R {
    record.unwrap_or_else(|| record_at(BlockRef::new(0)))
}

pub fn reference<R: Record>(record: R) -> BlockRef<R> {
    BlockRef::to(record, g_blockBase.get())
}

pub fn reference_or_null<R: Record>(record: Option<R>) -> BlockRef<R> {
    record.map_or(BlockRef::new(0), reference)
}

/// The class word of an `Order`.
pub fn order_class() -> u32 {
    const CLASS_WORDS: u32 = 0x1010_0000;
    const ORDER: u32 = 19;
    // SAFETY: the table starts the `load_data` region, which the host fills before it calls a slot.
    unsafe { Field::<u32>::at(CLASS_WORDS + 4 * ORDER) }.get()
}

/// `block_max` of the manifest entry: the block's largest extent.
const BLOCK_MAX: u64 = 268435456;
/// The word of the block that holds the offset of its extension (`specs/engine.md`, section 3).
const EXTENSION: u32 = 0x3c;
const EXTENSION_HEADER: u64 = 16;

/// Whether `size` bytes at the block offset `offset` lie in the block, or in its extension in a match that has one.
fn in_block(offset: u32, size: u32) -> bool {
    let end = offset as u64 + size as u64;
    if end <= BLOCK_MAX {
        return true;
    }
    // SAFETY: both words are the block's own, the second where the first says the extension is.
    let word = |offset: u32| unsafe { Field::<u32>::at(g_blockBase.get().wrapping_add(offset)) }.get();
    let extension = word(EXTENSION);
    let first = extension as u64 + EXTENSION_HEADER;
    extension != 0 && offset as u64 >= first && end <= first + word(extension) as u64
}

/// The order an event names, or `None` when the record there is not an order in the block.
pub fn valid_order(order: BlockRef<Order>) -> Option<Order> {
    follow(order).filter(|_| in_block(order.offset(), Order::SIZE)).filter(|order| order.class().get() == order_class())
}

/// The unit an event names, or `None` when that is not a unit of the pool.
pub fn valid_unit(unit: BlockRef<Unit>) -> Option<Unit> {
    let first = game().units().get().offset();
    let last = game().units_end().get().offset();
    let place = unit.offset().checked_sub(first)?;
    let in_pool = unit.offset() <= last && place.is_multiple_of(Unit::SIZE);
    follow(unit).filter(|_| in_pool)
}

/// The unit an event names, `Some(None)` when it names none, or `None` when that is not a unit of the pool.
pub fn valid_unit_or_null(unit: BlockRef<Unit>) -> Option<Option<Unit>> {
    if unit.is_null() {
        Some(None)
    } else {
        valid_unit(unit).map(Some)
    }
}

/// The unit `index` places after `unit` in the pool.
pub fn unit_after(unit: Unit, index: u32) -> Unit {
    // SAFETY: the caller's index is of a unit of the pool.
    unsafe { Unit::at(unit.addr().wrapping_add(Unit::SIZE.wrapping_mul(index))) }
}

/// The unit with a number, which `UnitsInRange` or a cell of the map gave.
pub fn unit_by_number(number: u16) -> Unit {
    unit_after(record_of(game().units().get()), number as u32)
}

/// The units from `from` to the last of the pool.
pub fn units_from(from: Unit) -> impl Iterator<Item = Unit> {
    let last = record_of(game().units_end().get()).addr();
    let mut unit = from;
    core::iter::from_fn(move || {
        let now = unit;
        unit = unit_after(unit, 1);
        (now.addr() <= last).then_some(now)
    })
}

/// All records of the pool, the first of which is no unit's.
pub fn all_units() -> impl Iterator<Item = Unit> {
    units_from(record_of(game().units().get()))
}

/// The definition of a unit type.
pub fn unit_type(number: u16) -> UnitDef {
    let first = record_of(game().unit_defs().get());
    // SAFETY: the number is of a type of the table.
    unsafe { UnitDef::at(first.addr().wrapping_add(UnitDef::SIZE.wrapping_mul(number as u32))) }
}

pub const fn has(word: u32, bits: u32) -> bool {
    word & bits != 0
}

/// Bits of `Unit.flags`.
pub mod flag {
    /// Both bits: 1 on the ground, 2 in the air.
    pub const MODE: u32 = 3;
    pub const ON_GROUND: u32 = 1;
    pub const IN_AIR: u32 = 2;
    /// Both bits of the rate at which the unit moves, 0 for a unit that stands.
    pub const MOVE_RATE: u32 = 0xc;
    pub const SELECTABLE: u32 = 0x20;
    pub const CLOAKED: u32 = 0x800;
    pub const DYING: u32 = 0x4000;
    /// Bit 15, which a unit that becomes selectable loses.
    pub const BIT_15: u32 = 0x8000;
    pub const FIRE_ORDER: u32 = 0x300000;
    pub const ALIVE: u32 = 0x1000_0000;
    pub const IMMOBILE: u32 = 0x2000_0000;
    pub const CARGO_SELECTABLE: u32 = 0x4000_0000;
    pub const ARMED: u32 = 0x8000_0000;
}

/// Bits of `UnitDef.flags1`, by the keys of the unit files.
pub mod trait1 {
    pub const BUILDER: u32 = 0x40;
    pub const AIR_BASE: u32 = 0x200;
    pub const CAN_FLY: u32 = 0x800;
    pub const CAN_HOVER: u32 = 0x1000;
    /// Set by the type's weapons.
    pub const ARMED: u32 = 0x10000;
    pub const HOVER_ATTACK: u32 = 0x800_0000;
    pub const KAMIKAZE: u32 = 0x1000_0000;
}

/// Bits of `UnitDef.flags2`, by the keys of the unit files.
pub mod trait2 {
    pub const MOBILE_STAND_ORDERS: u32 = 1;
    pub const FIRE_STAND_ORDERS: u32 = 2;
    pub const ON_OFFABLE: u32 = 4;
    pub const CAN_ATTACK: u32 = 0x10;
    pub const CAN_GUARD: u32 = 0x20;
    pub const CAN_PATROL: u32 = 0x40;
    pub const CAN_MOVE: u32 = 0x80;
    pub const CAN_LOAD: u32 = 0x100;
    /// The two bits of `canreclamate`.
    pub const CAN_REPAIR_PATROL: u32 = 0x200;
    pub const CAN_RECLAIM: u32 = 0x400;
    pub const CAN_RESURRECT: u32 = 0x800;
    pub const CAN_CAPTURE: u32 = 0x1000;
    pub const CAN_CLOAK: u32 = 0x2000;
    pub const CAN_DGUN: u32 = 0x4000;
}

/// Bits of a weapon slot's flags.
pub mod slot {
    pub const HAS_WEAPON: u8 = 2;
    /// The slot is free to take a target of its own.
    pub const FREE: u8 = 0x10;
}

/// Bits of `WeaponDef.flags`.
pub mod weapon {
    /// The weapon falls from an aircraft that flies over its target.
    pub const DROPPED: u32 = 0x100;
    pub const WATER: u32 = 0x10000;
    pub const BIT_17: u32 = 0x20000;
    pub const COMMAND_FIRE: u32 = 0x400_0000;
}

/// Of `Player.controller`.
pub const HUMAN: u8 = 1;
pub const COMPUTER: u8 = 2;

pub fn def(unit: Unit) -> UnitDef {
    record_of(unit.def().get())
}

pub fn owner(unit: Unit) -> Player {
    record_of(unit.player().get())
}

pub fn unit_has(unit: Unit, bits: u32) -> bool {
    has(unit.flags().get(), bits)
}

pub fn def_has(def: UnitDef, bits: u32) -> bool {
    has(def.flags1().get(), bits)
}

pub fn def_can(def: UnitDef, bits: u32) -> bool {
    has(def.flags2().get(), bits)
}

pub fn is_aircraft(def: UnitDef) -> bool {
    def_has(def, trait1::CAN_FLY)
}

pub fn is_mobile(unit: Unit) -> bool {
    !unit.motion().get().is_null()
}

pub fn is_live(unit: Unit) -> bool {
    unit.flags().get() & (flag::ALIVE | flag::DYING) == flag::ALIVE
}

pub fn mode(unit: Unit) -> u32 {
    unit.flags().get() & flag::MODE
}

/// How the unit moves on its own, 0 to 3, and how it fires.
pub fn stance(unit: Unit) -> (u32, u32) {
    let flags = unit.flags().get();
    (flags >> 18 & 3, flags >> 20 & 3)
}

pub fn is_built(unit: Unit) -> bool {
    unit.build_left().get() == 0.0
}

/// The health is sign-extended and compared as an unsigned number.
pub fn is_below(unit: Unit, health: u32) -> bool {
    (unit.health().get() as u32) < health
}

pub fn is_damaged(unit: Unit) -> bool {
    is_below(unit, (def(unit).max_health().get() >> 2).wrapping_mul(3))
}

pub fn is_repaired(unit: Unit) -> bool {
    !is_below(unit, def(unit).max_health().get())
}

/// Whether `player` holds the player numbered `index` an ally.
pub fn is_allied(player: Player, index: u8) -> bool {
    player.allied().get().get(index as usize).is_some_and(|ally| *ally != 0)
}

/// Whether the player of `unit` holds the player of `other` an ally.
pub fn holds_ally(unit: Unit, other: Unit) -> bool {
    is_allied(owner(unit), owner(other).index().get())
}

/// Whether two handles are of the same record.
pub fn same<R: Record>(a: R, b: R) -> bool {
    a.addr() == b.addr()
}

/// Whether a set of unit types has a type. The word is read with no bound, as the spec has it.
fn set_has(set: BlockRef<UnitTypeSet>, unit_type: u16) -> bool {
    // SAFETY: the set is of the block, and what follows it is too.
    let words = unsafe { Array::<u32>::at(record_of(set).addr()) };
    words.nth(unit_type as u32 >> 5).get() >> (unit_type & 31) & 1 != 0
}

/// Whether a unit of the type leaves `target` alone.
pub fn ignores(def: UnitDef, target: Unit) -> bool {
    set_has(def.categories().get(), target.def_index().get())
}

/// Whether the weapon `weapon` of the type leaves `target` alone.
pub fn weapon_ignores(def: UnitDef, weapon: u32, target: Unit) -> bool {
    set_has(def.weapon_categories().item(weapon as usize).get(), target.def_index().get())
}

pub fn first_weapon(unit: Unit) -> WeaponDef {
    record_at(unit.weapon(0).weapon().get())
}

pub fn off_map(unit: Unit) -> bool {
    unit.bucket().get().offset() == game().overflow_bucket().get().offset()
}

pub fn sea_level() -> i32 {
    game().sea_level().get() as i32
}

/// Whether the top of a unit is out of the water.
pub fn off_the_water(unit: Unit) -> bool {
    let height = (def(unit).model_max().item(1).get() >> 16).wrapping_add(unit.pos().item(1).get() >> 16);
    height >= sea_level()
}

pub fn first_order(unit: Unit) -> Option<Order> {
    follow(unit.list().get())
}

pub fn next(order: Order) -> Option<Order> {
    follow(order.next().get())
}

/// An order and those after it.
pub fn orders_from(first: Option<Order>) -> impl Iterator<Item = Order> {
    core::iter::successors(first, |order| next(*order))
}

pub fn target(order: Order) -> Option<Unit> {
    follow(order.target().get())
}

/// Bits of `Order.flags_42`.
pub mod mark {
    /// The order was given to the unit by an event.
    pub const GIVEN: u32 = 1;
    /// A group given the order keeps its shape.
    pub const KEEPS_SHAPE: u32 = 2;
    /// The order outlives those that a new order replaces.
    pub const STAYS: u32 = 4;
    pub const IN_FRONT: u32 = 0x20;
    pub const KEEPS_OTHERS: u32 = 0x40;
    pub const TARGET: u32 = 0x200;
    pub const POSITION: u32 = 0x400;
    /// The next order in the queue goes after this one.
    pub const LAST_QUEUED: u32 = 0x1000;
    pub const ANNOUNCE: u32 = 0x2000;
    pub const COMMAND: u32 = 0x4000;
    pub const PATROL_RETURN: u32 = 0x8000;
    /// Deleted from behind the first order: its end leaves the weapons alone.
    pub const KEEPS_WEAPONS: u32 = 0x10000;
    pub const IDLE: u32 = 0x20000;
    pub const SECOND_LIST: u32 = 0x40000;
    pub const BUILDS: u32 = 0x100000;
    pub const SCRIPT_STARTED: u32 = 0x400000;
    pub const REPEATED: u32 = 0x800000;
}

/// The conditions an order waits on, bits of `Order.flags` and of the code a run is given.
pub mod on {
    pub const WAKE: u32 = 1;
    /// The order's end, which then runs it with this code.
    pub const DELETED: u32 = 2;
    pub const SCRIPT: u32 = 4;
    pub const TARGET_GONE: u32 = 8;
    pub const TARGET_HIT: u32 = 0x10;
    pub const REACHED: u32 = 0x20;
    pub const NO_ROUTE: u32 = 0x40;
    pub const REPLACED: u32 = 0x80;
    /// The end of a move, whatever it came to.
    pub const MOVED: u32 = REACHED | NO_ROUTE | REPLACED;
    /// All that movement tells an order: these and that it started.
    pub const MOVEMENT: u32 = 0x3e0;
    /// The five that a new weapon target clears (`specs/targeting.md`, section 3), by their bits.
    pub const AIM_10: u32 = 0x400;
    pub const AIM_11: u32 = 0x800;
    pub const AIM_12: u32 = 0x1000;
    pub const AIM_13: u32 = 0x2000;
    pub const AIM_14: u32 = 0x4000;
    pub const BUILT_ON: u32 = 0x8000;
    pub const TARGET_CLOAKED: u32 = 0x10000;
    pub const TARGET_LOST: u32 = TARGET_GONE | TARGET_CLOAKED;
}
