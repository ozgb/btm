//! The imports of the manifest entry.
use crate::block::{Cell2, Vec3};
use btm_abi::{address_or_null, Array, BlockRef, Cell, Player, Projectile, Record, Table, Unit, UnitDef};
use core::ffi::{c_char, c_void, CStr};

/// What a squad's units are asked to do: the modes of `GetOrderType`.
#[repr(i32)]
#[derive(Clone, Copy)]
pub enum Mode {
    Move = 2,
    Attack = 3,
    Patrol = 9,
    Build = 14,
}

/// The kind of an order for no order at all.
pub const NO_ORDER: i32 = 0;

#[link(wasm_import_module = "orders")]
unsafe extern "C" {
    #[link_name = "GetOrderType"]
    safe fn get_order_type(mode: Mode, unit: Unit, target: u32, pos: Option<&Vec3>) -> i32;
}

/// The kind of the order with which a unit does this.
pub fn order_type(mode: Mode, unit: Unit, target: Option<Unit>, pos: Option<&Vec3>) -> i32 {
    get_order_type(mode, unit, address_or_null(target), pos)
}

#[repr(C)]
struct MissionParams {
    surface_metal: i32,
    unread: [i32; 30],
}

#[link(wasm_import_module = "mission")]
unsafe extern "C" {
    #[link_name = "GetGameType"]
    pub safe fn game_type() -> i32;
    #[link_name = "GetNameSlot"]
    pub safe fn get_name_slot(slot: i32) -> u32;
    #[link_name = "GetMissionParams"]
    safe fn get_mission_params(out: &mut MissionParams);
}

/// The metal of each cell of the map.
pub fn surface_metal() -> i32 {
    let mut params = MissionParams { surface_metal: 0, unread: [0; 30] };
    get_mission_params(&mut params);
    params.surface_metal
}

// ABI 9.1 wants the table import present: a function in a static table entry that `CreatePlayerAI` reads keeps it.
fn names() {}

#[link(wasm_import_module = "files")]
unsafe extern "C" {
    #[link_name = "LengthByName"]
    fn length_by_name(name: *const c_char) -> i32;
    #[link_name = "ReadAt"]
    fn read_at(name: *const c_char, buffer: u32, offset: i32, size: i32) -> u32;
}

/// The size of a file of the engine's, or `None` for one that is missing or empty.
pub fn file_size(name: &CStr) -> Option<u32> {
    // SAFETY: the import reads the name.
    u32::try_from(unsafe { length_by_name(name.as_ptr()) }).ok().filter(|size| *size > 0)
}

/// Reads `size` bytes of a file to the memory at `buffer`. Whether it did.
pub fn read_file(name: &CStr, buffer: u32, size: u32) -> bool {
    // SAFETY: the import reads the name, and the callers' buffers have `size` bytes.
    unsafe { read_at(name.as_ptr(), buffer, 0, size as i32) != 0 }
}

#[link(wasm_import_module = "units")]
unsafe extern "C" {
    #[link_name = "UnitTypeSetAddTypeOrCategory"]
    safe fn type_set_add(set: &mut [u8; 64], text: &[u8; 256], fix: &mut i32);
}

/// Adds to `set` the types that `text` names. Whether the scale or limit that goes with them stays fixed.
pub fn add_to_type_set(set: &mut [u8; 64], text: &[u8; 256]) -> bool {
    let mut fix = 0;
    type_set_add(set, text, &mut fix);
    fix != 0
}

static KEEP: [fn(); 1] = [names];

pub fn keep_unused() {
    // SAFETY: a static.
    unsafe { (&raw const KEEP).read_volatile() };
}

#[link(wasm_import_module = "los_radar")]
unsafe extern "C" {
    #[link_name = "GetMapCell"]
    safe fn get_map_cell(x: i32, y: i32) -> u32;
    #[link_name = "IsPointVisible"]
    safe fn is_point_visible(player: Player, pos: &Vec3) -> i32;
    #[link_name = "GetSeenUnitsInRadius"]
    fn get_seen_units(player: i32, pos: &Vec3, radius: i32, out: u32, capacity: i32) -> i32;
}

/// The cells of a row of the map.
pub fn map_row(row: i32) -> Table<Cell> {
    // SAFETY: the import returns the address of the row's first cell.
    unsafe { Table::at(get_map_cell(0, row)) }
}

pub fn is_visible(player: Player, pos: &Vec3) -> bool {
    is_point_visible(player, pos) != 0
}

/// Fills `out` with the first `room` of the enemies that the player sees around a place, and returns how many there are.
pub fn seen_units(player: u8, pos: &Vec3, radius: i32, out: Array<BlockRef<Unit>>, room: u32) -> i32 {
    // SAFETY: the import writes at most `room` references, for which the callers have the space.
    unsafe { get_seen_units(player as i32, pos, radius, out.nth(0).addr(), room as i32) }
}

#[link(wasm_import_module = "weapons")]
unsafe extern "C" {
    #[link_name = "FindTargetableProjectile"]
    safe fn find_targetable_projectile(unit: Unit, weapon: u32) -> u32;
    #[link_name = "WeaponCanReachPos"]
    fn weapon_can_reach(unit: Unit, from: u32, to: &Vec3, weapon: i32) -> i32;
}

/// What the unit's interceptor `weapon` can shoot down.
pub fn targetable_projectile(unit: Unit, weapon: u32) -> Option<Projectile> {
    let projectile = find_targetable_projectile(unit, weapon);
    // SAFETY: the import returns null or the address of a projectile.
    (projectile != 0).then(|| unsafe { Projectile::at(projectile) })
}

/// Whether the unit's first weapon reaches a place from where the unit is.
pub fn first_weapon_reaches(unit: Unit, place: &Vec3) -> bool {
    // SAFETY: the import reads the position.
    unsafe { weapon_can_reach(unit, unit.pos().addr(), place, 0) != 0 }
}

#[link(wasm_import_module = "economy")]
unsafe extern "C" {
    #[link_name = "GetEnergyUse"]
    pub safe fn energy_use(unit_type: i32) -> f64;
}

#[link(wasm_import_module = "targeting")]
unsafe extern "C" {
    #[link_name = "GetWeaponTargetUnit"]
    safe fn get_weapon_target_unit(unit: Unit, weapon: u32) -> u32;
    #[link_name = "FindWeaponTarget"]
    safe fn find_weapon_target(unit: Unit, weapon: u32, flag: i32) -> u32;
}

fn unit_or_none(unit: u32) -> Option<Unit> {
    // SAFETY: the imports return null or the address of a unit.
    (unit != 0).then(|| unsafe { Unit::at(unit) })
}

/// The unit that a weapon aims at.
pub fn weapon_target(unit: Unit, weapon: u32) -> Option<Unit> {
    unit_or_none(get_weapon_target_unit(unit, weapon))
}

pub fn new_weapon_target(unit: Unit, weapon: u32) -> Option<Unit> {
    unit_or_none(find_weapon_target(unit, weapon, 1))
}

#[link(wasm_import_module = "map")]
unsafe extern "C" {
    #[link_name = "CanBuildAt"]
    safe fn can_build_at(def: UnitDef, cell: &Cell2, flags: i32, builder: u32) -> i32;
    #[link_name = "CanPlaceUnitFootprint"]
    safe fn can_place_unit_footprint(def: UnitDef, flags: i32, cell: &Cell2, whole: i32) -> i32;
}

/// Whether the type can be built at a cell. The metal there is then `last_place_metal_sum`, as it is after [`can_place`].
pub fn can_build(def: UnitDef, cell: &Cell2) -> bool {
    can_build_at(def, cell, 0, 0) != 0
}

pub fn can_place(def: UnitDef, cell: &Cell2) -> bool {
    can_place_unit_footprint(def, 0, cell, 1) != 0
}

#[link(wasm_import_module = "services")]
unsafe extern "C" {
    #[link_name = "RandomInt"]
    pub safe fn random(range: i32) -> i32;
    /// The memory is zeroed.
    #[link_name = "SimAlloc"]
    pub safe fn sim_alloc(size: u32) -> u32;
    #[link_name = "SimAllocTagged"]
    fn sim_alloc_tagged(tag: *const c_char, size: u32) -> u32;
    #[link_name = "SimFree"]
    pub safe fn sim_free(memory: u32);
    #[link_name = "RecordSimEvent"]
    fn record_sim_event(kind: i32, flags: i32, args: &BuildQueued, count: i32);
    #[link_name = "Emit"]
    pub fn emit(effect: *const c_void, size: i32);
}

/// A record of zeros in the block.
pub fn new_record<R: Record>() -> R {
    new_record_of(R::SIZE)
}

/// A record of zeros with room for more than its size.
pub fn new_record_of<R: Record>(size: u32) -> R {
    // SAFETY: the engine ends the game rather than return no memory, and the callers' sizes are not below the record's.
    unsafe { R::at(sim_alloc(size)) }
}

pub fn new_tagged<R: Record>(tag: &CStr, count: u32) -> Table<R> {
    // SAFETY: the import reads the tag, and as in `new_record`.
    unsafe { Table::at(sim_alloc_tagged(tag.as_ptr(), R::SIZE * count)) }
}

/// Frees a record, for whoever has taken its reference away.
pub fn free<R: Record>(record: R) {
    sim_free(record.addr());
}

/// The arguments of `SIM_EVENT_BUILD_QUEUE_SOUND`.
#[repr(C)]
struct BuildQueued {
    player: u32,
    change: u32,
}

/// Records that a player's build queue has one more unit.
pub fn build_queued(player: u8) {
    const BUILD_QUEUE_SOUND: i32 = 23;
    // SAFETY: the engine reads the two words within the call.
    unsafe { record_sim_event(BUILD_QUEUE_SOUND, 0, &BuildQueued { player: player as u32, change: 1 }, 2) };
}
