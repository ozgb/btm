//! The imports of the manifest entry.
use btm_abi::{BlockRef, Field, Name, Player, PlayerId, Record, Unit, UnitDef};
use core::mem::MaybeUninit;

pub type Vec3 = [i32; 3];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GameType {
    Campaign,
    Skirmish,
    Multiplayer,
    Other,
}

impl GameType {
    pub fn now() -> Self {
        match get_game_type() {
            1 => GameType::Campaign,
            2 => GameType::Skirmish,
            3 => GameType::Multiplayer,
            _ => GameType::Other,
        }
    }
}

/// A `MissionParams`: 31 words, of which the module reads the lava flag and the start resources.
#[repr(C)]
#[derive(Default)]
pub struct MissionParams {
    words: [u32; 31],
}

impl MissionParams {
    pub fn lava_world(&self) -> i32 {
        self.words[5] as i32
    }

    /// `startMetal[player]`.
    pub fn start_metal(&self, player: PlayerId) -> f32 {
        f32::from_bits(self.words[11 + player.index()])
    }

    /// `startEnergy[player]`.
    pub fn start_energy(&self, player: PlayerId) -> f32 {
        f32::from_bits(self.words[21 + player.index()])
    }
}

/// A `Point16`.
#[repr(C)]
pub struct Cell {
    pub x: u16,
    pub y: u16,
}

#[link(wasm_import_module = "mission")]
unsafe extern "C" {
    #[link_name = "GetGameType"]
    safe fn get_game_type() -> i32;
    #[link_name = "GetMissionParams"]
    pub safe fn get_mission_params(out: &mut MissionParams);
}

#[link(wasm_import_module = "units")]
unsafe extern "C" {
    #[link_name = "CreateUnit"]
    safe fn create_unit(player: i32, unit_type: i32, pos: &Vec3, a: i32, b: i32, c: i32) -> u32;
    #[link_name = "FindUnitTypeId"]
    fn find_unit_type_id(name: u32) -> i32;
    #[link_name = "CreateFactoryIndex"]
    pub safe fn create_factory_index(player: i32);
    #[link_name = "RefreshFactoryIndex"]
    pub safe fn refresh_factory_index(player: i32);
}

/// The commander of `player` at `pos`, finished.
pub fn create_commander(player: PlayerId, unit_type: u16, pos: &Vec3) -> Option<Unit> {
    let unit = create_unit(player.get(), unit_type as i32, pos, 1, 1, 0);
    // SAFETY: the import returns null or the address of a unit.
    (unit != 0).then(|| unsafe { Unit::at(unit) })
}

pub fn unit_type_named(name: Field<Name>) -> u16 {
    // SAFETY: the import reads the name, which is in the block.
    unsafe { find_unit_type_id(name.addr()) as u16 }
}

#[link(wasm_import_module = "map")]
unsafe extern "C" {
    #[link_name = "UnitsInRange"]
    fn get_units_in_range(pos: u32, radius: i32, skip: i32, ids: *mut u16, capacity: i32) -> i32;
    #[link_name = "GetCellMeanHeight"]
    pub safe fn cell_mean_height(pos: &Vec3) -> i32;
    #[link_name = "CanPlaceUnitFootprint"]
    safe fn can_place_unit_footprint(def: UnitDef, a: i32, cell: &Cell, b: i32) -> i32;
}

/// Fills `ids` with the numbers of the units in a circle after the first `skip`. Returns the count the import gives.
pub fn units_in_range(centre: Field<Vec3>, radius: i32, skip: i32, ids: &mut [u16]) -> i32 {
    // SAFETY: the import writes at most the capacity it is given.
    unsafe { get_units_in_range(centre.addr(), radius, skip, ids.as_mut_ptr(), ids.len() as i32) }
}

pub fn can_place(def: UnitDef, cell: &Cell) -> bool {
    can_place_unit_footprint(def, 0, cell, 1) != 0
}

#[link(wasm_import_module = "features")]
unsafe extern "C" {
    #[link_name = "FindFeatureAtPos"]
    safe fn find_feature_at_pos(pos: &Vec3, a: u32, b: u32) -> i32;
}

pub fn has_feature(pos: &Vec3) -> bool {
    const NONE: u16 = 0xffff;
    find_feature_at_pos(pos, 0, 0) as u16 != NONE
}

#[link(wasm_import_module = "network")]
unsafe extern "C" {
    #[link_name = "BroadcastPlayerInfo"]
    pub safe fn broadcast_player_info();
    #[link_name = "SendShareMetal"]
    pub safe fn send_share_metal(from: i32, to: i32, amount: f32);
    #[link_name = "SendShareEnergy"]
    pub safe fn send_share_energy(from: i32, to: i32, amount: f32);
    #[link_name = "BroadcastPlayerEconomy"]
    pub safe fn broadcast_player_economy(player: Player);
}

#[link(wasm_import_module = "los_radar")]
unsafe extern "C" {
    #[link_name = "ClampWorldPosToTerrain"]
    fn clamp_world_pos_to_terrain(x: i32, z: i32, out: u32);
    #[link_name = "UpdateUnitLineOfSight"]
    pub safe fn update_unit_line_of_sight(unit: Unit);
    #[link_name = "RecordRadarUnits"]
    pub safe fn record_radar_units();
    #[link_name = "UpdateSensorRadarAndCloak"]
    pub safe fn update_sensor_radar_and_cloak();
    #[link_name = "RecordRadarMapped"]
    pub safe fn record_radar_mapped();
    #[link_name = "CreateUnitIndex"]
    pub safe fn create_unit_index(player: i32);
    #[link_name = "RefreshUnitIndex"]
    pub safe fn refresh_unit_index(player: i32);
}

/// Puts `out` on the ground at `x` and `z`.
pub fn clamp_to_terrain(x: i32, z: i32, out: Field<Vec3>) {
    // SAFETY: `out` is a position in the block.
    unsafe { clamp_world_pos_to_terrain(x, z, out.addr()) }
}

/// A `PathfindingFinished`, which goes on to movement as it came.
#[repr(C)]
#[derive(Default)]
pub struct PathEvent {
    words: [u32; 7],
}

/// A `PathPoint`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PathPoint {
    x: i16,
    y: i16,
}

pub type Waypoints = [MaybeUninit<PathPoint>; 64];

#[link(wasm_import_module = "pathfinding")]
unsafe extern "C" {
    #[link_name = "Step"]
    pub safe fn pathfinding_step();
    #[link_name = "Poll"]
    fn pathfinding_poll(event: *mut PathEvent, size: i32, points: *mut PathPoint, count: i32) -> i32;
}

#[link(wasm_import_module = "movement")]
unsafe extern "C" {
    #[link_name = "ApplyPathEvent"]
    fn apply_path_event(event: *const PathEvent, size: i32, points: *const PathPoint);
}

/// Hands the next path event to movement. False when there is none.
pub fn pass_on_path_event(points: &mut Waypoints) -> bool {
    /// The size of a `PathfindingEventHeader`.
    const HEADER: i32 = 20;
    const SIZE: i32 = size_of::<PathEvent>() as i32;
    let mut event = PathEvent::default();
    // SAFETY: the import writes at most the sizes it is given.
    let size = unsafe { pathfinding_poll(&mut event, SIZE, points.as_mut_ptr().cast(), points.len() as i32) };
    if size < HEADER {
        return false;
    }
    // SAFETY: movement reads the event and the waypoints that the event counts, which `Poll` wrote.
    unsafe { apply_path_event(&event, size.min(SIZE), points.as_ptr().cast()) };
    true
}

#[link(wasm_import_module = "ai")]
unsafe extern "C" {
    #[link_name = "CreatePlayerAI"]
    pub safe fn create_player_ai(player: i32);
    #[link_name = "CreateSquads"]
    pub safe fn create_squads(player: Player);
    #[link_name = "CreateSquadManager"]
    pub safe fn create_squad_manager(player: Player);
    #[link_name = "LoadProfiles"]
    pub safe fn load_profiles();
    #[link_name = "UpdatePlayerAI"]
    pub safe fn update_player_ai(player: i32);
    #[link_name = "UpdateSquads"]
    pub safe fn update_squads(player: i32);
    #[link_name = "RebuildFeatureCells"]
    pub safe fn rebuild_feature_cells(player: i32);
}

#[link(wasm_import_module = "economy")]
unsafe extern "C" {
    #[link_name = "Spend"]
    safe fn economy_spend(spend: &EconomyEvent) -> i32;
    #[link_name = "UpdatePlayerEconomy"]
    pub safe fn update_player_economy(player: i32);
}

/// The scheduler's modules.
#[derive(Clone, Copy)]
pub enum Module {
    Economy = 1,
    Units = 2,
    Players = 4,
    Ai = 10,
    LosRadar = 11,
}

#[link(wasm_import_module = "services")]
unsafe extern "C" {
    #[link_name = "RandomInt"]
    pub safe fn random_int(range: i32) -> i32;
    #[link_name = "LoadAlloc"]
    safe fn load_alloc(size: i32) -> u32;
    #[link_name = "SimAlloc"]
    pub safe fn sim_alloc(size: i32) -> u32;
    #[link_name = "SimFree"]
    pub safe fn sim_free(addr: u32);
    #[link_name = "TdfRecord_GetFieldInt"]
    safe fn tdf_get_field_int(record: u32, key: *const u8, default: i32) -> i32;
    #[link_name = "TdfRecord_GetFieldString"]
    safe fn tdf_get_field_string(record: u32, buffer: *mut u8, key: *const u8, size: i32, default: *const u8) -> i32;
    #[link_name = "RecordSimEvent"]
    fn record_sim_event(kind: i32, flags: i32, args: *const i32, count: i32);
    #[link_name = "SchedPassDeliver"]
    safe fn sched_pass_deliver(module: i32);
    #[link_name = "Emit"]
    fn emit(effect: *const core::ffi::c_void, size: i32);
}

// No slot calls it: the manifest entry lists it, so the module must import it.
#[used]
static LOAD_ALLOC: extern "C" fn(i32) -> u32 = load_alloc;

/// An integer key of a mission file's record (`key` ends in a NUL).
pub fn tdf_int(record: u32, key: &'static [u8], default: i32) -> i32 {
    tdf_get_field_int(record, key.as_ptr(), default)
}

/// The text of a key of a mission file's record, in `buffer`, which is empty when the record has no such key.
pub fn tdf_text(record: u32, key: &'static [u8], buffer: &mut [u8; 256]) -> bool {
    static EMPTY: u8 = 0;
    tdf_get_field_string(record, buffer.as_mut_ptr(), key.as_ptr(), 256, &EMPTY) != 0
}

pub fn deliver(module: Module) {
    sched_pass_deliver(module as i32);
}

/// A zeroed record of the block.
pub fn alloc<R: Record>() -> Option<R> {
    let addr = sim_alloc(R::SIZE as i32);
    // SAFETY: the import returns an allocation of the size asked for.
    (addr != 0).then(|| unsafe { R::at(addr) })
}

/// The sim events that the module records.
#[derive(Clone, Copy)]
pub enum SimEvent {
    ConditionSound,
    FocusCommander,
    WatchPrompt(PlayerId),
    WatchModeNotice(PlayerId),
}

pub fn record(event: SimEvent) {
    let (kind, args, count) = match event {
        SimEvent::ConditionSound => (2, [0, 0], 2),
        SimEvent::FocusCommander => (19, [1, 0], 1),
        SimEvent::WatchPrompt(player) => (25, [player.get(), 0], 1),
        SimEvent::WatchModeNotice(player) => (26, [player.get(), 0], 1),
    };
    // SAFETY: the engine reads `count` arguments within the call.
    unsafe { record_sim_event(kind, 0, args.as_ptr(), count) }
}

/// Publishes a payload, a `repr(C)` struct of its kind.
fn publish<T>(payload: &T) {
    // SAFETY: the engine reads the payload within the call.
    unsafe { emit((&raw const *payload).cast(), size_of::<T>() as i32) }
}

pub fn emit_economy_reset(player: PlayerId) {
    #[repr(C)]
    struct Reset {
        kind: i32,
        player: i32,
        unit: BlockRef<Unit>,
    }
    publish(&Reset { kind: 0, player: player.get(), unit: BlockRef::new(0) });
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Resource {
    Energy,
    Metal,
}

impl Resource {
    /// The resource of an event's word.
    pub fn new(word: u32) -> Option<Self> {
        match word {
            0 => Some(Resource::Energy),
            1 => Some(Resource::Metal),
            _ => None,
        }
    }
}

/// An `EconomyIncome` or an `EconomySpend`, by its kind.
#[repr(C)]
struct EconomyEvent {
    kind: i32,
    player: i32,
    unit: BlockRef<Unit>,
    resources: u32,
    energy: f32,
    metal: f32,
}

impl EconomyEvent {
    fn new(kind: i32, player: i32, unit: BlockRef<Unit>, resource: Resource, amount: f32) -> Self {
        let (resources, energy, metal) = match resource {
            Resource::Energy => (1, amount, 0.0),
            Resource::Metal => (2, 0.0, amount),
        };
        EconomyEvent { kind, player, unit, resources, energy, metal }
    }
}

/// Grants an amount to a unit of a player, or to the player itself.
pub fn emit_income(player: i32, unit: Option<BlockRef<Unit>>, resource: Resource, amount: f32) {
    publish(&EconomyEvent::new(4, player, unit.unwrap_or(BlockRef::new(0)), resource, amount));
}

pub fn spend(player: PlayerId, resource: Resource, amount: f32) {
    economy_spend(&EconomyEvent::new(3, player.get(), BlockRef::new(0), resource, amount));
}

/// Has los_radar work out what is seen afresh.
pub fn emit_recalculate() {
    #[repr(C)]
    struct Recalculate {
        kind: i32,
        reset: i32,
    }
    publish(&Recalculate { kind: 133, reset: 1 });
}

pub fn emit_kill_unit(unit: BlockRef<Unit>, self_destruct: bool) {
    #[repr(C)]
    struct KillUnit {
        kind: i32,
        unit: BlockRef<Unit>,
        self_destruct: i32,
    }
    publish(&KillUnit { kind: 208, unit, self_destruct: self_destruct as i32 });
}

pub fn emit_send_unit(unit: BlockRef<Unit>, to: PlayerId) {
    #[repr(C)]
    struct SendUnit {
        kind: i32,
        unit: BlockRef<Unit>,
        to: i32,
    }
    publish(&SendUnit { kind: 209, unit, to: to.get() });
}

/// `record` is the unit's record, as the event that gave the unit had it.
pub fn emit_capture_unit(unit: BlockRef<Unit>, to: PlayerId, record: [u32; 9]) {
    #[repr(C)]
    struct CaptureUnit {
        kind: i32,
        unit: BlockRef<Unit>,
        to: i32,
        record: [u32; 9],
    }
    publish(&CaptureUnit { kind: 210, unit, to: to.get(), record });
}
