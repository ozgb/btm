//! The imports of the manifest entry.
#[cfg(feature = "mods")]
use crate::block::game;
use crate::block::{follow, record_of, reference, Cell2, Vec3};
use btm_abi::{address_or_null, Array, BlockRef, Cell, Field, Order, OrderFx, PathOrderAttach, Record, Unit, UnitDef};
use core::ffi::CStr;
use core::marker::PhantomData;

/// The address of a position: of a field of the block, or of a copy.
#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct Place<'a>(*const Vec3, PhantomData<&'a Vec3>);

impl Place<'_> {
    pub const NOWHERE: Self = Place(core::ptr::null(), PhantomData);

    pub fn is_nowhere(self) -> bool {
        self.0.is_null()
    }

    /// The position, zeros for nowhere: what the first page of the memory holds.
    pub fn get(self) -> Vec3 {
        // SAFETY: the address is of a position, or 0.
        unsafe { Field::<Vec3>::at(self.0 as u32) }.get()
    }

    /// # Safety
    /// `address` is 0 or that of a position, for as long as the place is used.
    pub unsafe fn at(address: u32) -> Self {
        Place(address as usize as *const Vec3, PhantomData)
    }
}

impl<'a> From<&'a Vec3> for Place<'a> {
    fn from(pos: &'a Vec3) -> Self {
        Place(pos, PhantomData)
    }
}

impl From<Field<Vec3>> for Place<'_> {
    fn from(pos: Field<Vec3>) -> Self {
        Place(pos.addr() as usize as *const Vec3, PhantomData)
    }
}

/// The address of a cell or of a size: as for [`Place`].
#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct CellPlace<'a>(*const Cell2, PhantomData<&'a Cell2>);

impl<'a> From<&'a Cell2> for CellPlace<'a> {
    fn from(cell: &'a Cell2) -> Self {
        CellPlace(cell, PhantomData)
    }
}

impl From<Field<Cell2>> for CellPlace<'_> {
    fn from(cell: Field<Cell2>) -> Self {
        CellPlace(cell.addr() as usize as *const Cell2, PhantomData)
    }
}

fn present<R: Record>(record: R) -> Option<R> {
    (record.addr() != 0).then_some(record)
}

/// The resources a request is for.
#[repr(i32)]
#[derive(Clone, Copy)]
pub enum Resources {
    Metal = 2,
    EnergyAndMetal = 3,
}

#[link(wasm_import_module = "economy")]
unsafe extern "C" {
    #[link_name = "RequestGranted"]
    safe fn economy_request_granted(unit: BlockRef<Unit>, resources: Resources) -> i32;
}

pub fn request_granted(unit: Unit, resources: Resources) -> bool {
    economy_request_granted(reference(unit), resources) != 0
}

// Each `new_` makes a target for the order and returns its offset, 0 for none.
#[link(wasm_import_module = "movement")]
unsafe extern "C" {
    #[link_name = "NewPathOrderAt"]
    pub safe fn new_path_order_at(order: BlockRef<Order>, pos: Place) -> BlockRef<OrderFx>;
    #[link_name = "NewPathOrderToUnit"]
    pub safe fn new_path_order_to_unit(order: BlockRef<Order>, target: Unit) -> BlockRef<OrderFx>;
    #[link_name = "NewPathOrderToUnitAt"]
    safe fn movement_new_path_order_to_unit_at(order: BlockRef<Order>, target: u32, pos: Place) -> BlockRef<OrderFx>;
    #[link_name = "NewPathOrderToUnitAtAngle"]
    pub safe fn new_path_order_to_piece(order: BlockRef<Order>, target: Unit, piece: i32) -> BlockRef<OrderFx>;
    #[link_name = "NewAirManeuverOrder"]
    pub safe fn new_air_maneuver(order: BlockRef<Order>, pos: Place, velocity: &Vec3) -> BlockRef<OrderFx>;
    #[link_name = "NewApproachRadius"]
    pub safe fn new_approach_radius(order: BlockRef<Order>, x: i32, z: i32, radius: i32) -> BlockRef<OrderFx>;
    #[link_name = "NewRingApproach"]
    pub safe fn new_ring_approach(order: BlockRef<Order>, x: i32, z: i32, outer: i32, inner: i32) -> BlockRef<OrderFx>;
    #[link_name = "NewPointMarker"]
    pub safe fn new_point_marker(order: BlockRef<Order>, cell: CellPlace, size: CellPlace) -> BlockRef<OrderFx>;
    #[link_name = "UnitTarget"]
    pub safe fn unit_target(unit: Unit) -> BlockRef<OrderFx>;
}

pub fn new_path_order_to_unit_at(order: BlockRef<Order>, target: Option<Unit>, pos: &Vec3) -> BlockRef<OrderFx> {
    movement_new_path_order_to_unit_at(order, address_or_null(target), pos.into())
}

#[link(wasm_import_module = "units")]
unsafe extern "C" {
    #[link_name = "CreateUnit"]
    safe fn units_create_unit(player: i32, unit_type: i32, pos: Place, heading: i32, unfinished: i32, id: i32) -> Unit;
    #[link_name = "FindUnitTypeId"]
    fn units_find_unit_type_id(name: *const u8) -> i32;
    #[link_name = "AddBuildProgress"]
    safe fn units_add_build_progress(builder: Unit, unit: Unit, amount: f32) -> i32;
    #[link_name = "AddRepairProgress"]
    safe fn units_add_repair_progress(builder: Unit, unit: Unit, amount: f32) -> i32;
    #[link_name = "CanLoad"]
    safe fn units_can_load(unit: Unit, cargo: u32) -> i32;
    #[link_name = "CanReclaim"]
    safe fn units_can_reclaim(unit: Unit, target: Unit) -> i32;
    #[link_name = "CanRepair"]
    safe fn units_can_repair(unit: Unit, target: u32) -> i32;
    #[link_name = "GetFactoriesInRadius"]
    fn units_get_factories(player: i32, pos: Place, radius: i32, out: u32, capacity: i32) -> i32;
    #[link_name = "UnitRefInit"]
    safe fn units_ref_init(link: PathOrderAttach, target: u32, value: u32);
    #[link_name = "UnitRefSetUnit"]
    safe fn units_ref_set_unit(link: PathOrderAttach, target: u32);
    #[link_name = "UnitRefGet"]
    safe fn units_ref_get(link: PathOrderAttach) -> Unit;
    #[link_name = "UnitRefSetValue"]
    safe fn units_ref_set_value(link: PathOrderAttach, value: Order);
}

/// An unfinished unit of a type for the player of `builder`.
pub fn create_unit(builder: Unit, unit_type: u16, pos: Field<Vec3>) -> Option<Unit> {
    present(units_create_unit(builder.player_index().get() as i32, unit_type as i32, pos.into(), 0, 1, 0))
}

/// The number of the unit type with a name that a NUL ends, or `None`.
pub fn find_unit_type(name: &[u8]) -> Option<u16> {
    // The buffers end in a NUL that nothing overwrites.
    assert!(name.last() == Some(&0));
    // SAFETY: the name ends within the buffer.
    let number = unsafe { units_find_unit_type_id(name.as_ptr()) } as u16;
    (number != 0).then_some(number)
}

/// The amounts say whether something was built, for the spray to show.
pub fn add_build_progress(builder: Unit, unit: Unit, amount: f32) -> bool {
    units_add_build_progress(builder, unit, amount) != 0
}

pub fn add_repair_progress(builder: Unit, unit: Unit, amount: f32) -> bool {
    units_add_repair_progress(builder, unit, amount) != 0
}

pub fn can_load(unit: Unit, cargo: Option<Unit>) -> bool {
    units_can_load(unit, address_or_null(cargo)) != 0
}

pub fn can_reclaim(unit: Unit, target: Unit) -> bool {
    units_can_reclaim(unit, target) != 0
}

pub fn can_repair(unit: Unit, target: Option<Unit>) -> bool {
    units_can_repair(unit, address_or_null(target)) != 0
}

/// Starts the reference of a new order to its target.
pub fn link_new(order: Order, target: Option<Unit>) {
    units_ref_init(order.link(), address_or_null(target), 0);
    units_ref_set_value(order.link(), order);
}

pub fn set_target(order: Order, target: Option<Unit>) {
    units_ref_set_unit(order.link(), address_or_null(target));
}

pub fn linked_unit(order: Order) -> Option<Unit> {
    present(units_ref_get(order.link()))
}

#[link(wasm_import_module = "scripts")]
unsafe extern "C" {
    #[link_name = "QueryScript"]
    fn scripts_query(script: u32, name: *const core::ffi::c_char, a: u32, b: u32, c: u32, d: u32) -> i32;
    #[link_name = "FindScript"]
    fn scripts_find(script: u32, name: *const core::ffi::c_char) -> i32;
    #[link_name = "GetPieceOffset"]
    safe fn scripts_piece_offset(unit: Unit, piece: i32, out: &mut Vec3);
    #[link_name = "GetPiecePosition"]
    safe fn scripts_piece_position(unit: Unit, piece: i32, out: &mut Vec3);
    #[link_name = "GetNanoPiecePosition"]
    safe fn scripts_nano_position(unit: Unit, out: &mut Vec3);
}

/// The address of a unit's script, 0 when it has none.
fn script_of(unit: Unit) -> u32 {
    address_or_null(follow(unit.script().get()))
}

/// Asks the script `name` of a unit for the word at `out`.
pub fn query_script(unit: Unit, name: &CStr, out: Field<i32>) {
    // SAFETY: the engine reads the name and writes the word within the call, and passes over the words at 0.
    unsafe { scripts_query(script_of(unit), name.as_ptr(), out.addr(), 0, 0, 0) };
}

/// The piece a unit builds on.
pub fn query_build_piece(unit: Unit) -> i32 {
    let mut piece = -1;
    // SAFETY: as in `query_script`.
    unsafe { scripts_query(script_of(unit), c"QueryBuildInfo".as_ptr(), &raw mut piece as u32, 0, 0, 0) };
    piece
}

/// The pieces that aircraft land on, -1 for none.
pub fn query_landing_pads(unit: Unit) -> [i32; 4] {
    let mut pads = [-1; 4];
    let first = &raw mut pads as u32;
    // SAFETY: as in `query_script`, for four words.
    unsafe { scripts_query(script_of(unit), c"QueryLandingPad".as_ptr(), first, first + 4, first + 8, first + 12) };
    pads
}

pub fn find_script(unit: Unit, name: &CStr) -> i32 {
    // SAFETY: the engine reads the name within the call.
    unsafe { scripts_find(script_of(unit), name.as_ptr()) }
}

pub fn piece_offset(unit: Unit, piece: i32) -> Vec3 {
    let mut out = [0; 3];
    scripts_piece_offset(unit, piece, &mut out);
    out
}

pub fn piece_position(unit: Unit, piece: i32) -> Vec3 {
    let mut out = [0; 3];
    scripts_piece_position(unit, piece, &mut out);
    out
}

/// The point a builder sprays from.
pub fn nano_point(unit: Unit) -> Vec3 {
    let mut out = [0; 3];
    scripts_nano_position(unit, &mut out);
    out
}

#[link(wasm_import_module = "weapons")]
unsafe extern "C" {
    #[link_name = "GetWeaponRange"]
    pub safe fn weapon_range(unit: Unit, weapon: i32) -> i32;
    #[link_name = "WeaponCanReachUnit"]
    safe fn weapons_can_reach(unit: Unit, target: u32, weapon: i32) -> i32;
}

pub fn weapon_can_reach(unit: Unit, target: Option<Unit>, weapon: i32) -> bool {
    weapons_can_reach(unit, address_or_null(target), weapon) != 0
}

#[link(wasm_import_module = "map")]
unsafe extern "C" {
    #[link_name = "PickRandomReclaimableResourcesInRadius"]
    fn map_pick_reclaimable(pos: &Vec3, radius: i32, energy: &mut *mut Vec3, amount: &mut f32, metal: &mut *mut Vec3, amount: &mut f32) -> i32;
    #[link_name = "UnitsInRange"]
    fn map_units_in_range(pos: Place, radius: i32, skip: i32, out: u32, capacity: i32) -> i32;
    #[link_name = "CanPlaceUnitFootprint"]
    safe fn map_can_place_unit(def: UnitDef, unit: i32, cell: &Cell2, mode: i32) -> i32;
    #[link_name = "SnapWorldPosToFootprint"]
    safe fn map_snap_to_footprint(def: UnitDef, pos: &mut Vec3);
    #[link_name = "CanPlaceFootprintAt"]
    safe fn map_can_stand(unit: Unit, pos: Place) -> i32;
    #[link_name = "IsPadSlotFree"]
    safe fn map_is_pad_free(base: Unit, piece: i32) -> i32;
    #[link_name = "GetGroundHeight"]
    pub safe fn ground_height(pos: Place) -> i32;
}

/// A feature to reclaim: where it is, at height 0, and what it gives.
#[derive(Clone, Copy)]
pub struct Find {
    pub pos: Vec3,
    pub amount: f32,
}

/// A feature with energy and one with metal around a place, or `None` when there is neither.
pub fn pick_reclaimable(pos: Vec3, radius: i32) -> Option<[Option<Find>; 2]> {
    let (mut energy_pos, mut metal_pos) = ([0; 3], [0; 3]);
    let (mut energy_amount, mut metal_amount) = (0.0, 0.0);
    let (mut energy, mut metal) = (&raw mut energy_pos, &raw mut metal_pos);
    // SAFETY: the import writes the positions through the pointers it is given, or clears a pointer.
    let any = unsafe { map_pick_reclaimable(&pos, radius, &mut energy, &mut energy_amount, &mut metal, &mut metal_amount) };
    let find = |at: *mut Vec3, [x, _, z]: Vec3, amount| (!at.is_null()).then_some(Find { pos: [x, 0, z], amount });
    (any != 0).then(|| [find(energy, energy_pos, energy_amount), find(metal, metal_pos, metal_amount)])
}

/// The most units that one `UnitsInRange` gives.
pub const IDS: usize = 256;

/// Up to [`IDS`] numbers of the units around a place, after the first `skip` of them, into `out`. Returns how many it found.
///
/// # Safety
/// `out` has room for [`IDS`] numbers.
pub unsafe fn units_in_range(pos: Place, radius: i32, skip: i32, out: Array<u16>) -> i32 {
    map_units_in_range(pos, radius, skip, out.nth(0).addr(), IDS as i32)
}

pub fn can_place_unit(def: UnitDef, cell: Cell2, mode: i32) -> bool {
    map_can_place_unit(def, 0, &cell, mode) != 0
}

pub fn snap_to_footprint(def: UnitDef, mut pos: Vec3) -> Vec3 {
    map_snap_to_footprint(def, &mut pos);
    pos
}

pub fn can_stand<'a>(unit: Unit, pos: impl Into<Place<'a>>) -> bool {
    map_can_stand(unit, pos.into()) != 0
}

pub fn is_pad_free(base: Unit, piece: i32) -> bool {
    map_is_pad_free(base, piece) != 0
}

#[link(wasm_import_module = "network")]
unsafe extern "C" {
    #[link_name = "SendFeatureReclaimed"]
    pub safe fn send_feature_reclaimed(unit: Unit, x: i32, z: i32);
    #[link_name = "SendScriptCall"]
    safe fn network_send_script_call(unit: Unit, script: i32, count: i32, a: i32, b: i32, c: i32, d: i32) -> i32;
    #[link_name = "SendScriptCallByName"]
    fn network_send_script_call_by_name(unit: Unit, name: *const core::ffi::c_char, count: i32, a: i32, b: i32, c: i32, d: i32) -> i32;
}

/// Tells the other machines of a script that was started, with its argument when it has one.
pub fn send_script_call(unit: Unit, script: i32, argument: Option<i32>) {
    network_send_script_call(unit, script, argument.is_some() as i32, argument.unwrap_or(0), 0, 0, 0);
}

pub fn send_script_call_by_name(unit: Unit, name: &CStr, argument: i32) {
    // SAFETY: the engine reads the name within the call.
    unsafe { network_send_script_call_by_name(unit, name.as_ptr(), 1, argument, 0, 0, 0) };
}

#[link(wasm_import_module = "los_radar")]
unsafe extern "C" {
    #[link_name = "GetMapCellAtPosition"]
    safe fn los_map_cell_at(pos: Place) -> Cell;
    #[link_name = "GetOriginCellAtPosition"]
    safe fn los_origin_cell_at(pos: Place) -> Cell;
    #[link_name = "GetVisibleEnemiesInRadius"]
    fn los_visible_enemies(player: i32, pos: Place, radius: i32, flags: i32, out: u32, capacity: i32) -> i32;
}

pub fn map_cell_at(pos: Place) -> Option<Cell> {
    present(los_map_cell_at(pos))
}

/// The first cell of the feature at a place where there is one.
pub fn origin_cell_at(pos: Field<Vec3>) -> Cell {
    los_origin_cell_at(pos.into())
}

/// The room for a list of units, or the list.
pub type UnitList = Array<BlockRef<Unit>>;

/// A list of units.
#[derive(Clone, Copy)]
pub struct Units {
    first: UnitList,
    pub count: usize,
}

impl Units {
    /// # Safety
    /// The list has `count` units.
    pub unsafe fn new(first: UnitList, count: usize) -> Self {
        Units { first, count }
    }

    pub fn nth(self, index: u32) -> Unit {
        record_of(self.first.nth(index).get())
    }

    /// Keeps, in their order, the units that `keep` holds for.
    pub fn retain(&mut self, keep: impl Fn(Unit) -> bool) {
        let mut kept = 0;
        for index in 0..self.count as u32 {
            let unit = self.nth(index);
            if keep(unit) {
                self.first.nth(kept).set(reference(unit));
                kept += 1;
            }
        }
        self.count = kept as usize;
    }
}

/// Writes up to `capacity` of the enemies that a unit's player sees around a place to `out`. Returns how many there are.
///
/// # Safety
/// `out` has room for `capacity` units.
pub unsafe fn visible_enemies(unit: Unit, pos: Field<Vec3>, radius: i32, out: UnitList, capacity: usize) -> i32 {
    los_visible_enemies(unit.player_index().get() as i32, pos.into(), radius, 0, out.nth(0).addr(), capacity as i32)
}

/// As [`visible_enemies`], for the player's air bases around the unit.
///
/// # Safety
/// `out` has room for `capacity` units.
pub unsafe fn air_bases(unit: Unit, out: UnitList, capacity: usize) -> i32 {
    const RADIUS: i32 = 0xf00;
    let player = crate::block::owner(unit).index().get() as i32;
    units_get_factories(player, unit.pos().into(), RADIUS, out.nth(0).addr(), capacity as i32)
}

#[link(wasm_import_module = "features")]
unsafe extern "C" {
    #[link_name = "GetCellFeature"]
    pub safe fn cell_feature(cell: Cell) -> i32;
    #[link_name = "FindFeatureAtPos"]
    safe fn features_find_at(pos: Place, cell: &mut Cell2, size: &mut Cell2) -> i32;
}

/// The number of the feature at a place, its first cell and its size, or `None` where there is none.
pub fn feature_at(pos: Field<Vec3>) -> Option<(u16, Cell2, Cell2)> {
    let (mut cell, mut size) = ([0; 2], [0; 2]);
    let number = features_find_at(pos.into(), &mut cell, &mut size) as u16;
    (number != 0xffff).then_some((number, cell, size))
}

#[link(wasm_import_module = "targeting")]
unsafe extern "C" {
    #[link_name = "GetWeaponTargetUnit"]
    safe fn targeting_weapon_target(unit: Unit, weapon: i32) -> Unit;
    #[link_name = "FindBestTargetIfFireAtWill"]
    safe fn targeting_find_target(unit: Unit) -> Unit;
    #[link_name = "ChooseWeapon"]
    pub safe fn choose_weapon(unit: Unit) -> i32;
}

pub fn weapon_target(unit: Unit, weapon: i32) -> Option<Unit> {
    present(targeting_weapon_target(unit, weapon))
}

pub fn find_target(unit: Unit) -> Option<Unit> {
    present(targeting_find_target(unit))
}

/// The answer of `game_type` for a match between machines.
pub const NET_GAME: i32 = 3;

/// The `MissionParams` that the import fills. The rest of the room stays 0.
#[repr(C)]
struct MissionParams {
    before: [i32; 3],
    gravity: i32,
    after: [i32; 28],
}

#[link(wasm_import_module = "mission")]
unsafe extern "C" {
    #[link_name = "GetGameType"]
    pub safe fn game_type() -> i32;
    #[link_name = "GetMissionParams"]
    safe fn mission_params(out: &mut MissionParams);
}

pub fn gravity() -> i32 {
    let mut params = MissionParams { before: [0; 3], gravity: 0, after: [0; 28] };
    mission_params(&mut params);
    params.gravity
}

#[link(wasm_import_module = "services")]
unsafe extern "C" {
    /// A number from 0 up to `range`, and 0 without a draw for a range of 0 or less.
    #[link_name = "RandomInt"]
    pub safe fn random_int(range: i32) -> i32;
    #[link_name = "SimAlloc"]
    pub safe fn sim_alloc(size: i32) -> u32;
    #[link_name = "SimFree"]
    pub fn sim_free(address: u32);
    #[link_name = "LoadAlloc"]
    pub safe fn load_alloc(size: i32) -> u32;
    #[link_name = "RecordSimEvent"]
    pub fn record_sim_event(kind: i32, flags: i32, args: *const u32, count: i32);
    #[link_name = "Emit"]
    pub fn emit(effect: *const u8, size: i32);
}

/// A new order, all zero but its class word.
pub fn allocate_order() -> Order {
    // SAFETY: the engine gives a zeroed record of the block for good.
    let order = unsafe { Order::at(sim_alloc(Order::SIZE as i32)) };
    order.class().set(crate::block::order_class());
    order
}

pub fn free_order(order: Order) {
    // SAFETY: the order was made by `allocate_order`, and is in no list.
    unsafe { sim_free(order.addr()) }
}

/// The number of a unit in the pool.
#[cfg(feature = "mods")]
pub fn number(unit: Unit) -> i32 {
    reference(unit).number(game().units().get())
}
