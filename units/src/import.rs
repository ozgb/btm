//! The imports of the manifest entry that the tick slots call, and the payloads they take.
use crate::block::{is_living, reference, reference_or_null, Vec3};
use btm_abi::{address_or_null, BlockRef, Cell, Field, LoadRef, ModelNode, ModelState, Order, Player, Record, Unit, UnitDef, UnitScript};
use core::ffi::{c_char, c_void, CStr};

#[link(wasm_import_module = "los_radar")]
unsafe extern "C" {
    #[link_name = "GetMapCell"]
    safe fn get_map_cell(x: i32, z: i32) -> u32;
}

/// The cell at (x, z), or `None` off the map.
pub fn map_cell([x, z]: [i16; 2]) -> Option<Cell> {
    let cell = get_map_cell(x as i32, z as i32);
    // SAFETY: the import returns null or the address of a cell.
    (cell != 0).then(|| unsafe { Cell::at(cell) })
}

#[link(wasm_import_module = "map")]
unsafe extern "C" {
    #[link_name = "GetGroundHeight"]
    fn get_ground_height(pos: u32) -> i32;
}

pub fn ground_height(pos: Field<Vec3>) -> i32 {
    // SAFETY: the import reads the position.
    unsafe { get_ground_height(pos.addr()) }
}

#[repr(C)]
#[derive(Default)]
pub struct MissionParams {
    unread: [i32; 7],
    water_does_damage: i32,
    water_damage: i32,
    unread_too: [i32; 22],
}

pub mod game_type {
    pub const SKIRMISH: i32 = 2;
    pub const MULTIPLAYER: i32 = 3;
}

#[link(wasm_import_module = "mission")]
unsafe extern "C" {
    #[link_name = "GetGameType"]
    pub safe fn get_game_type() -> i32;
    #[link_name = "GetMissionParams"]
    safe fn get_mission_params(out: &mut MissionParams);
}

/// The damage that water does to units on this map, or `None`.
pub fn water_damage() -> Option<i32> {
    let mut params = MissionParams::default();
    get_mission_params(&mut params);
    (params.water_does_damage != 0 && params.water_damage != 0).then_some(params.water_damage)
}

#[link(wasm_import_module = "network")]
unsafe extern "C" {
    #[link_name = "SendNewUnit"]
    pub safe fn send_new_unit(unit: Unit);
    #[link_name = "SendBuilderLink"]
    pub safe fn send_builder_link(builder: Unit, unit: Unit);
    #[link_name = "SendUnitKilled"]
    pub safe fn send_unit_killed(unit: Unit, severity: i32, wreck_level: i32, cause: i32);
    #[link_name = "SendAttach"]
    safe fn network_send_attach(unit: Unit, carrier: u32, piece: i32, mode: i32);
    #[link_name = "SendOwnershipTransfer"]
    pub safe fn send_ownership_transfer(unit: Unit, player: Player);
    #[link_name = "SendActivateFlags"]
    pub safe fn send_activate_flags(unit: Unit);
    #[link_name = "SendUnitStates"]
    pub safe fn send_unit_states(player: Player);
}

pub fn send_attach(unit: Unit, carrier: Option<Unit>, piece: i8, mode: i8) {
    network_send_attach(unit, address_or_null(carrier), piece as i32, mode as i32);
}

/// A `FeaturesPlace`, which is an effect too.
#[repr(C)]
pub struct Wreck {
    pub kind: i32,
    pub cell_x: u32,
    pub cell_z: u32,
    pub feature: u32,
    pub flags: u32,
    pub player: i32,
    pub pos: Vec3,
    pub bank: i32,
    pub heading: i32,
    pub pitch: i32,
}

#[link(wasm_import_module = "features")]
unsafe extern "C" {
    #[link_name = "Place"]
    safe fn features_place(wreck: &Wreck) -> i32;
}

impl Wreck {
    pub const KIND: i32 = 32;

    /// Places the wreck at once, and says whether the ground has it.
    pub fn place(&self) -> bool {
        features_place(self) != 0
    }

    pub fn publish(&self) {
        publish(self);
    }
}

#[link(wasm_import_module = "movement")]
unsafe extern "C" {
    #[link_name = "UpdateMotion"]
    pub safe fn update_motion(unit: Unit);
}

#[link(wasm_import_module = "orders")]
unsafe extern "C" {
    #[link_name = "GetOrderFlags"]
    pub safe fn order_flags(unit: Unit) -> u32;
    #[link_name = "RunOrders"]
    pub safe fn run_orders(unit: Unit);
    #[link_name = "RunSecondaryOrders"]
    pub safe fn run_secondary_orders(unit: Unit);
}

#[link(wasm_import_module = "weapons")]
unsafe extern "C" {
    #[link_name = "UpdateUnitWeapons"]
    pub safe fn update_unit_weapons(unit: Unit);
}

#[link(wasm_import_module = "scripts")]
unsafe extern "C" {
    #[link_name = "RunScripts"]
    pub safe fn run_scripts(script: UnitScript, ticks: i32);
    #[link_name = "QueryScript"]
    fn query_script(script: u32, name: *const c_char, a: &mut i32, b: &mut i32, c: u32, d: u32) -> i32;
    #[link_name = "CreateObjectState"]
    safe fn create_object_state(model: LoadRef<ModelNode>) -> u32;
    #[link_name = "FreeObjectState"]
    pub safe fn free_object_state(state: ModelState);
    #[link_name = "NewUnitScript"]
    pub safe fn new_unit_script(unit: Unit);
    #[link_name = "SetCob"]
    safe fn set_cob(script: u32, unit_type: UnitDef);
    #[link_name = "CreatePlayerObjectState"]
    safe fn create_player_object_state(model: LoadRef<ModelNode>, unit_type: UnitDef, unit: Unit) -> u32;
    #[link_name = "SetObjectState"]
    safe fn set_object_state(script: u32, state: u32);
    #[link_name = "DeleteScript"]
    pub safe fn delete_script(script: UnitScript);
}

/// Asks a unit's `Killed` script what the severity of the death leaves: the severity and the level of the wreck.
pub fn query_killed(script: Option<UnitScript>, severity: i32) -> (i32, i32) {
    let (mut severity, mut wreck_level) = (severity, 0);
    // SAFETY: the import reads the text, and writes the two arguments.
    unsafe { query_script(address_or_null(script), c"Killed".as_ptr(), &mut severity, &mut wreck_level, 0, 0) };
    (severity, wreck_level)
}

fn state_or_none(state: u32) -> Option<ModelState> {
    // SAFETY: the imports return null or the address of a state.
    (state != 0).then(|| unsafe { ModelState::at(state) })
}

/// A model state that no script moves.
pub fn new_model_state(model: LoadRef<ModelNode>) -> Option<ModelState> {
    state_or_none(create_object_state(model))
}

/// Gives a new unit's script its type's code and a model state, which it returns.
pub fn set_up_script(script: Option<UnitScript>, model: LoadRef<ModelNode>, unit_type: UnitDef, unit: Unit) -> Option<ModelState> {
    let script = address_or_null(script);
    set_cob(script, unit_type);
    let state = create_player_object_state(model, unit_type, unit);
    // the unit has the state before its script does
    unit.state().set(reference_or_null(state_or_none(state)));
    set_object_state(script, state);
    state_or_none(state)
}

/// What a builder pays for.
#[repr(i32)]
#[derive(Clone, Copy)]
pub enum Resources {
    Energy = 1,
    Metal = 2,
    EnergyAndMetal = 3,
}

#[link(wasm_import_module = "economy")]
unsafe extern "C" {
    #[link_name = "UpdateMetalExtraction"]
    pub safe fn update_metal_extraction(unit: BlockRef<Unit>);
    #[link_name = "RequestGranted"]
    safe fn economy_request_granted(unit: BlockRef<Unit>, resources: Resources) -> i32;
}

pub fn request_granted(unit: Option<Unit>, resources: Resources) -> bool {
    economy_request_granted(reference_or_null(unit), resources) != 0
}

/// The passes whose effects are delivered before a step of a unit's turn.
#[repr(i32)]
#[derive(Clone, Copy)]
pub enum Pass {
    Units = 2,
    Orders = 3,
    Weapons = 6,
    Scripts = 13,
    Movement = 14,
}

#[link(wasm_import_module = "services")]
unsafe extern "C" {
    #[link_name = "RandomInt"]
    pub safe fn random_int(range: i32) -> i32;
    #[link_name = "SimAlloc"]
    safe fn sim_alloc(size: i32) -> u32;
    #[link_name = "SimFree"]
    fn sim_free(allocation: u32);
    #[link_name = "SchedPassDeliver"]
    pub safe fn deliver(pass: Pass);
    #[link_name = "RecordSimEvent"]
    fn record_sim_event(kind: i32, flags: i32, args: *const i32, count: i32);
    #[link_name = "GetSlotDpid"]
    pub safe fn slot_dpid(slot: i32) -> i32;
    #[link_name = "FindSlotByDpid"]
    pub safe fn find_slot_by_dpid(dpid: i32) -> i32;
    #[link_name = "Emit"]
    fn emit(effect: *const c_void, size: i32);
}

/// A new table of `count` records in the block, when there is room for one.
pub fn allocate_table<R: Record>(count: u32) -> Option<R> {
    let table = sim_alloc((count * R::SIZE) as i32);
    // SAFETY: the import returns an allocation of the size asked for, or null.
    (table != 0).then(|| unsafe { R::at(table) })
}

/// # Safety
/// The record starts an allocation of the block that nothing uses any more.
pub unsafe fn free<R: Record>(allocation: Option<R>) {
    sim_free(address_or_null(allocation));
}

/// The lines that a unit speaks.
#[repr(i32)]
#[derive(Clone, Copy)]
pub enum Speech {
    Attacked = 2,
    SwitchedOn = 3,
    SwitchedOff = 4,
    Cloaked = 14,
    Uncloaked = 15,
}

/// A living unit says a line.
pub fn speak(unit: Unit, line: Speech) {
    /// The line is held back when others come too fast.
    const ATTACKED: i32 = 1;
    if is_living(unit) {
        let flags = if matches!(line, Speech::Attacked) { ATTACKED } else { 0 };
        record(1, flags, [unit.id().get() as i32, line as i32, 0]);
    }
}

/// The sim events that the module records, but for the speech.
pub enum SimEvent {
    /// A player of this machine has the credit for a kill.
    CdActivity { player: u8 },
    ForcesDestroyed { player: u8 },
    ScoreFlash { killer: u8, victim: u8 },
    SelectionOrdersDirty(Unit),
    BuildMenuUpdate(Unit),
    DeselectIfIneligible(Unit),
    GuiChanged,
    PopToGameLayout,
    PlayerTookLead { player: u8, kills: i32 },
    PlayerLeft { id: u32 },
    WreckSmoke(Vec3),
    RemoveUnitSpeech(Unit),
}

impl SimEvent {
    #[inline(always)]
    pub fn record(self) {
        const SMOKE_PERIOD: i32 = 15;
        const SMOKE_LIFETIME: i32 = 900;
        /// The layer of the smoke.
        const SMOKE_LIST: i32 = 9;
        const KILL: i32 = 5;
        let id = |unit: Unit| unit.id().get() as i32;
        match self {
            SimEvent::CdActivity { player } => record(12, 0, [KILL, player as i32, player as i32]),
            SimEvent::ForcesDestroyed { player } => record(13, 0, [player as i32]),
            SimEvent::ScoreFlash { killer, victim } => record(14, 0, [killer as i32, victim as i32]),
            SimEvent::SelectionOrdersDirty(unit) => record(15, 0, [id(unit)]),
            SimEvent::BuildMenuUpdate(unit) => record(16, 0, [id(unit)]),
            SimEvent::DeselectIfIneligible(unit) => record(17, 0, [id(unit)]),
            SimEvent::GuiChanged => record(18, 0, [0]),
            SimEvent::PopToGameLayout => record(20, 0, [1]),
            SimEvent::PlayerTookLead { player, kills } => record(21, 0, [player as i32, kills]),
            SimEvent::PlayerLeft { id } => record(22, 0, [id as i32]),
            SimEvent::WreckSmoke([x, y, z]) => record(27, 0, [x, y, z, SMOKE_PERIOD, SMOKE_LIFETIME, SMOKE_LIST]),
            SimEvent::RemoveUnitSpeech(unit) => record(32, 0, [id(unit)]),
        }
    }
}

#[inline(always)]
fn record<const N: usize>(kind: i32, flags: i32, args: [i32; N]) {
    // SAFETY: the engine reads the arguments within the call.
    unsafe { record_sim_event(kind, flags, args.as_ptr(), N as i32) }
}

/// The effects whose payload is the kind and a unit.
#[repr(i32)]
#[derive(Clone, Copy)]
pub enum UnitEffect {
    UpdateSight = 128,
    RemoveSight = 129,
    RevealUnit = 130,
    ResetSight = 137,
    AddToMap = 160,
    RemoveFromMap = 161,
    ClearFromMap = 162,
    UnlinkBucket = 165,
    PrependBucket = 166,
    Created = 194,
    Died = 195,
    SetUpWeapons = 261,
    RemoveProjectiles = 262,
    BeCarried = 291,
    NewMotion = 320,
    DestroyMotion = 321,
}

impl UnitEffect {
    #[inline(always)]
    pub fn publish(self, unit: Unit) {
        publish(&[self as u32, reference(unit).offset()]);
    }
}

/// The other effects that the module publishes.
pub enum Effect {
    ResetEconomy(Unit),
    /// What a builder uses in a step.
    Request { builder: Option<Unit>, resources: Resources, energy: f32, metal: f32 },
    MetalIncome { unit: Unit, metal: f32 },
    ResetTarget { unit: Unit, weapon: u32 },
    /// A player sees the place where its unit died for a while.
    AddEyeball { pos: Vec3, sight_distance: i32, eye_height: i32 },
    KillUnitsOf { player: u8 },
    SetSquad { unit: Unit, squad: i32 },
    Damage { source: Option<Unit>, unit: Unit, amount: i32, kind: i32 },
    Detonate { unit: Unit, selection: i32 },
    ReleaseWeapon { unit: Unit, weapon: u32 },
    SetStockpiles { unit: Unit, stockpiles: [u8; 3] },
    StopOrders(Unit),
    /// Tells an order what became of the unit that it refers to.
    Status { unit: Unit, order: BlockRef<Order>, status: u32 },
    SetMotionMode { unit: Unit, mode: u8 },
}

impl Effect {
    #[inline(always)]
    pub fn publish(self) {
        const EYEBALL_TICKS: i32 = 60;
        let offset = |unit: Unit| reference(unit).offset() as i32;
        let player = |unit: Unit| unit.player_index().get() as i32;
        match self {
            Effect::ResetEconomy(unit) => publish(&[0, player(unit), offset(unit)]),
            Effect::Request { builder, resources, energy, metal } => {
                let (player, builder) = (builder.map_or(0, player), builder.map_or(0, offset));
                publish(&[2, player, builder, resources as i32, energy.to_bits() as i32, metal.to_bits() as i32]);
            }
            Effect::MetalIncome { unit, metal } => {
                publish(&[4, player(unit), offset(unit), Resources::Metal as i32, 0, metal.to_bits() as i32]);
            }
            Effect::ResetTarget { unit, weapon } => publish(&[99, offset(unit), weapon as i32]),
            Effect::AddEyeball { pos: [x, y, z], sight_distance, eye_height } => {
                publish(&[131, x, y, z, sight_distance, eye_height, EYEBALL_TICKS]);
            }
            Effect::KillUnitsOf { player } => publish(&[193, 0, player as i32]),
            Effect::SetSquad { unit, squad } => publish(&[226, offset(unit), squad]),
            Effect::Damage { source, unit, amount, kind } => publish(&[256, offset(unit), source.map_or(0, offset), amount, kind, 0]),
            Effect::Detonate { unit, selection } => publish(&[258, offset(unit), selection]),
            Effect::ReleaseWeapon { unit, weapon } => publish(&[259, offset(unit), weapon as i32]),
            Effect::SetStockpiles { unit, stockpiles: [a, b, c] } => publish(&[267, offset(unit), a as i32, b as i32, c as i32]),
            Effect::StopOrders(unit) => publish(&[290, offset(unit), 1]),
            Effect::Status { unit, order, status } => publish(&[292, offset(unit), order.offset() as i32, status as i32]),
            Effect::SetMotionMode { unit, mode } => publish(&[323, offset(unit), mode as i32]),
        }
    }
}

#[inline(always)]
fn publish<T>(payload: &T) {
    // SAFETY: the engine reads the payload within the call.
    unsafe { emit((&raw const *payload).cast(), size_of::<T>() as i32) }
}

/// A `ScriptsStart`.
#[repr(C)]
struct StartScript {
    kind: i32,
    unit: u32,
    /// 1 for a script with arguments.
    form: i32,
    index: i32,
    name: [u8; 36],
    /// Whether the script runs up to its first wait at once.
    update: i32,
    count: i32,
    args: [i32; 4],
}

fn start_script(unit: Unit, name: &CStr, update: i32, arg: Option<i32>) {
    let mut start = StartScript {
        kind: 416,
        unit: reference(unit).offset(),
        form: arg.is_some() as i32,
        index: 0,
        name: [0; 36],
        update,
        count: arg.is_some() as i32,
        args: [arg.unwrap_or(0), 0, 0, 0],
    };
    let name = name.to_bytes();
    start.name[..name.len()].copy_from_slice(name);
    publish(&start);
}

pub fn start(unit: Unit, name: &CStr) {
    start_script(unit, name, 0, None);
}

pub fn start_now(unit: Unit, name: &CStr) {
    start_script(unit, name, 1, None);
}

pub fn start_with(unit: Unit, name: &CStr, arg: i32) {
    start_script(unit, name, 0, Some(arg));
}

pub fn start_now_with(unit: Unit, name: &CStr, arg: i32) {
    start_script(unit, name, 1, Some(arg));
}
