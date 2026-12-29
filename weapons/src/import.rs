//! The imports of the manifest entry, and the payloads they take.
use crate::block::{block_base, follow, reference, Vec3};
use btm_abi::{address_or_null, BlockRef, Cell, Cursor, Feature, Field, LoadRef, Pod, Record, Sequence, Unit, WeaponDef, WeaponSlot};
use core::ffi::{c_char, c_void, CStr};

#[link(wasm_import_module = "features")]
unsafe extern "C" {
    #[link_name = "GetFootprintCentre"]
    safe fn get_footprint_centre(cell: &[i16; 2], feature: Feature, out: &mut Vec3);
}

/// The middle of a feature's footprint, when its first cell is at (x, z).
pub fn footprint_centre(feature: Feature, x: i32, z: i32) -> Vec3 {
    let mut centre = [0; 3];
    get_footprint_centre(&[x as i16, z as i16], feature, &mut centre);
    centre
}

#[link(wasm_import_module = "los_radar")]
unsafe extern "C" {
    #[link_name = "GetMapCell"]
    safe fn get_map_cell(x: i32, z: i32) -> u32;
    #[link_name = "GetMapCellAtPosition"]
    fn get_map_cell_at_position(pos: u32) -> u32;
    #[link_name = "SoundHeardMask"]
    safe fn sound_heard_mask(pos: &Vec3) -> i32;
}

fn cell_or_none(cell: u32) -> Option<Cell> {
    // SAFETY: the imports return null or the address of a cell.
    (cell != 0).then(|| unsafe { Cell::at(cell) })
}

/// The cell at (x, z), or `None` off the map.
pub fn map_cell(x: i32, z: i32) -> Option<Cell> {
    cell_or_none(get_map_cell(x, z))
}

/// The cell under a position of the block.
pub fn cell_under(pos: Field<Vec3>) -> Option<Cell> {
    // SAFETY: the import reads the position.
    cell_or_none(unsafe { get_map_cell_at_position(pos.addr()) })
}

pub fn cell_under_point(pos: &Vec3) -> Option<Cell> {
    // SAFETY: as in `cell_under`.
    cell_or_none(unsafe { get_map_cell_at_position(&raw const *pos as usize as u32) })
}

#[link(wasm_import_module = "map")]
unsafe extern "C" {
    #[link_name = "GetCellMeanHeight"]
    fn get_cell_mean_height(pos: u32) -> i32;
    #[link_name = "GetGroundHeight"]
    fn get_ground_height(pos: u32) -> i32;
}

/// The height of the cell under a position of the block.
pub fn cell_mean_height(pos: Field<Vec3>) -> i32 {
    // SAFETY: the import reads the position.
    unsafe { get_cell_mean_height(pos.addr()) }
}

pub fn ground_height(pos: Field<Vec3>) -> i32 {
    // SAFETY: as in `cell_mean_height`.
    unsafe { get_ground_height(pos.addr()) }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct MissionParams {
    unread: [i32; 5],
    lava_world: i32,
    no_sea_level_trigger: i32,
    unread_too: [i32; 24],
}

// SAFETY: words.
unsafe impl Pod for MissionParams {}

#[link(wasm_import_module = "mission")]
unsafe extern "C" {
    #[link_name = "GetMissionParams"]
    pub safe fn get_mission_params(out: &mut MissionParams);
}

impl MissionParams {
    pub fn now() -> Self {
        let mut params = Self::default();
        get_mission_params(&mut params);
        params
    }

    pub fn has_lava(&self) -> bool {
        self.lava_world != 0
    }

    /// Whether nothing happens to what falls in the water.
    pub fn ignores_sea(&self) -> bool {
        self.no_sea_level_trigger != 0
    }
}

#[link(wasm_import_module = "network")]
unsafe extern "C" {
    #[link_name = "SendUnitDamage"]
    safe fn send_unit_damage(source: u32, target: Unit, amount: i32, kind: i32, heading: i32);
    #[link_name = "SendWeaponFire"]
    safe fn send_weapon_fire(unit: Unit, slot: WeaponSlot, target: u32, from: &Vec3, to: &Vec3);
    #[link_name = "SendWeaponFireAt"]
    pub safe fn send_weapon_fire_at(weapon: i32, pos: &Vec3, velocity: &Vec3);
    #[link_name = "SendProjectileDetonated"]
    safe fn send_projectile_detonated(attacker: u32, projectile: u32);
    #[link_name = "SendScriptCallByName"]
    fn send_script_call_by_name(unit: Unit, name: *const c_char, count: i32, a: i32, b: i32, c: i32, d: i32) -> i32;
}

pub fn announce_damage(source: Option<Unit>, target: Unit, amount: i32, kind: i32, heading: i32) {
    send_unit_damage(address_or_null(source), target, amount, kind, heading);
}

pub fn announce_shot(unit: Unit, slot: WeaponSlot, target: Option<Unit>, from: &Vec3, to: &Vec3) {
    send_weapon_fire(unit, slot, address_or_null(target), from, to);
}

pub fn announce_detonation<R: Record>(attacker: Option<Unit>, projectile: BlockRef<R>) {
    send_projectile_detonated(address_or_null(attacker), address_or_null(follow(projectile)));
}

/// Announces the start of the unit's aim script for the slot `weapon`, with the angles to aim at.
pub fn announce_aim(unit: Unit, weapon: u32, heading: i32, pitch: i32) {
    // SAFETY: the import reads the text.
    unsafe { send_script_call_by_name(unit, script_name(AIM_NAMES, weapon).as_ptr(), 2, heading, pitch, 0, 0) };
}

const QUERY_NAMES: [&CStr; 3] = [c"QueryPrimary", c"QuerySecondary", c"QueryTertiary"];
const AIM_NAMES: [&CStr; 3] = [c"AimPrimary", c"AimSecondary", c"AimTertiary"];

fn script_name(names: [&'static CStr; 3], weapon: u32) -> &'static CStr {
    names[weapon.min(2) as usize]
}

#[link(wasm_import_module = "scripts")]
unsafe extern "C" {
    #[link_name = "QueryScript"]
    fn query_script(script: u32, name: *const c_char, a: &mut i32, b: u32, c: u32, d: u32) -> i32;
    #[link_name = "GetPieceOffset"]
    safe fn get_piece_offset(unit: Unit, piece: i32, out: &mut Vec3);
    #[link_name = "GetPiecePosition"]
    safe fn get_piece_position(unit: Unit, piece: i32, out: &mut Vec3);
    #[link_name = "GetAimFromPosition"]
    safe fn get_aim_from_position(unit: Unit, out: &mut Vec3, weapon: i32);
}

/// The piece that the unit's slot `weapon` fires from.
pub fn query_piece(unit: Unit, weapon: u32) -> i32 {
    let mut piece = 0;
    let script = follow(unit.script().get()).map_or(0, |script| script.addr());
    // SAFETY: the import reads the text, and writes the one argument.
    unsafe { query_script(script, script_name(QUERY_NAMES, weapon).as_ptr(), &mut piece, 0, 0, 0) };
    piece
}

/// Where a piece is from its unit's position.
pub fn piece_offset(unit: Unit, piece: i32) -> Vec3 {
    let mut offset = [0; 3];
    get_piece_offset(unit, piece, &mut offset);
    offset
}

pub fn piece_position(unit: Unit, piece: i32) -> Vec3 {
    let mut position = [0; 3];
    get_piece_position(unit, piece, &mut position);
    position
}

/// Where the unit's slot `weapon` aims from.
pub fn aim_position(unit: Unit, weapon: u32) -> Vec3 {
    let mut position = [0; 3];
    get_aim_from_position(unit, &mut position, weapon as i32);
    position
}

#[link(wasm_import_module = "targeting")]
unsafe extern "C" {
    #[link_name = "GetWeaponTargetUnit"]
    safe fn get_weapon_target_unit(unit: Unit, weapon: i32) -> u32;
    #[link_name = "GetWeaponTargetPos"]
    safe fn get_weapon_target_pos(unit: Unit, out: &mut Vec3, weapon: i32) -> i32;
}

pub fn target_unit(unit: Unit, weapon: u32) -> Option<Unit> {
    let target = get_weapon_target_unit(unit, weapon as i32);
    // SAFETY: the import returns null or the address of a unit.
    (target != 0).then(|| unsafe { Unit::at(target) })
}

pub fn target_position(unit: Unit, weapon: u32) -> Option<Vec3> {
    let mut position = [0; 3];
    (get_weapon_target_pos(unit, &mut position, weapon as i32) != 0).then_some(position)
}

/// An `EconomySpend`.
#[repr(C)]
struct Spending {
    kind: i32,
    player: i32,
    unit: BlockRef<Unit>,
    resources: i32,
    energy: f32,
    metal: f32,
}

#[link(wasm_import_module = "economy")]
unsafe extern "C" {
    #[link_name = "Spend"]
    safe fn spend(request: &Spending) -> i32;
}

/// Pays for a shot of the unit.
pub fn pay_for_shot(unit: Unit, weapon: WeaponDef) {
    const SPEND: i32 = 3;
    const ENERGY_AND_METAL: i32 = 3;
    spend(&Spending {
        kind: SPEND,
        player: unit.player_index().get() as i32,
        unit: reference(unit),
        resources: ENERGY_AND_METAL,
        energy: weapon.energy_per_shot().get(),
        metal: weapon.metal_per_shot().get(),
    });
}

#[link(wasm_import_module = "services")]
unsafe extern "C" {
    #[link_name = "RandomInt"]
    pub safe fn random_int(range: i32) -> i32;
    #[link_name = "GameRand"]
    safe fn game_rand(stream: i32) -> i32;
    #[link_name = "RecordSimEvent"]
    fn record_sim_event(kind: i32, flags: i32, args: *const i32, count: i32);
    #[link_name = "GetGafFrame"]
    safe fn get_gaf_frame(table: u32, index: i32) -> u32;
    #[link_name = "InitGafSequence"]
    safe fn init_gaf_sequence(cursor: Cursor, sequence: LoadRef<Sequence>, index: i32);
    #[link_name = "StepGafSequence"]
    safe fn step_gaf_sequence(cursor: Cursor) -> i32;
    #[link_name = "Emit"]
    fn emit(effect: *const c_void, size: i32);
    #[link_name = "BuildDataPath"]
    fn build_data_path(a: u32, b: u32, c: u32, d: u32) -> u32;
    #[link_name = "SimAlloc"]
    safe fn sim_alloc(size: i32) -> u32;
    #[link_name = "SimAllocTagged"]
    fn sim_alloc_tagged(tag: *const c_char, size: i32) -> u32;
    #[link_name = "SimFree"]
    fn sim_free(allocation: u32);
    #[link_name = "LoadAlloc"]
    safe fn load_alloc(size: i32) -> u32;
}

/// Keeps an import of the manifest that nothing calls, and the table import, which the linker makes only for a module that has a
/// function pointer.
#[used]
static UNUSED_IMPORT: unsafe extern "C" fn(u32, u32, u32, u32) -> u32 = build_data_path;

/// A draw of the load's stream, 0 to 32767.
pub fn load_rand() -> i32 {
    const LOAD_STREAM: i32 = 1;
    game_rand(LOAD_STREAM)
}

/// The address of the picture a sequence shows for a player's color.
pub fn color_picture(sequence: u32, color: u8) -> u32 {
    get_gaf_frame(sequence, color as i32)
}

/// Starts a cursor on a sequence, or empties it.
pub fn start_animation(cursor: Cursor, sequence: Option<LoadRef<Sequence>>) {
    match sequence {
        Some(sequence) => init_gaf_sequence(cursor, sequence, 0),
        None => cursor.sequence().set(LoadRef::NULL),
    }
}

pub fn step_animation(cursor: Cursor) {
    if !cursor.sequence().get().is_null() {
        step_gaf_sequence(cursor);
    }
}

/// A new table of `count` records in the block.
pub fn allocate_table<R: Record>(count: u32) -> R {
    // SAFETY: the import returns an allocation of the size asked for.
    unsafe { R::at(sim_alloc((count * R::SIZE) as i32)) }
}

pub fn allocate_tagged<R: Record>(tag: &CStr, size: i32) -> R {
    // SAFETY: the import reads the text. For the rest, as in `allocate_table`.
    unsafe { R::at(sim_alloc_tagged(tag.as_ptr(), size)) }
}

/// # Safety
/// The record starts an allocation of the block that nothing uses any more.
pub unsafe fn free<R: Record>(allocation: R) {
    sim_free(allocation.addr());
}

/// Values in the load region, where new memory is all 0.
pub fn load_slice<T: Pod>(count: usize) -> &'static mut [T] {
    let addr = load_alloc((count * size_of::<T>()) as i32);
    // SAFETY: the import returns an allocation of the size asked for, aligned to 8 bytes, that is nobody else's.
    unsafe { core::slice::from_raw_parts_mut(addr as usize as *mut T, count) }
}

/// A record in the load region with `more` bytes after it.
pub fn load_record<R: Record>(more: u32) -> R {
    // SAFETY: as in `allocate_table`.
    unsafe { R::at(load_alloc((R::SIZE + more) as i32)) }
}

/// The sim events that the module records.
pub enum SimEvent {
    WeaponSmoke(Vec3),
    ScreenShake { magnitude: i32, duration: i32 },
    /// A unit of one player hurt a unit of another, one of them this machine's.
    CdActivity { attacker: u8, victim: u8 },
    BuildMenuUpdate { unit: i32 },
    Smoke(Vec3),
    WhiteSmoke(Vec3),
    Sound { number: u16, pos: Vec3, heard: i32 },
}

impl SimEvent {
    #[inline(always)]
    pub fn record(self) {
        /// The layer of the smoke.
        const SMOKE_LIST: i32 = 9;
        const SMOKE_PERIOD: i32 = 7;
        const SMOKE_LIFETIME: i32 = 15;
        match self {
            SimEvent::WeaponSmoke([x, y, z]) => record(9, [x, y, z, SMOKE_LIST]),
            SimEvent::ScreenShake { magnitude, duration } => record(11, [magnitude, magnitude, duration]),
            SimEvent::CdActivity { attacker, victim } => record(12, [1, attacker as i32, victim as i32]),
            SimEvent::BuildMenuUpdate { unit } => record(16, [unit]),
            SimEvent::Smoke([x, y, z]) => record(27, [x, y, z, SMOKE_PERIOD, SMOKE_LIFETIME, SMOKE_LIST]),
            SimEvent::WhiteSmoke([x, y, z]) => record(28, [x, y, z, SMOKE_LIST]),
            SimEvent::Sound { number, pos: [x, y, z], heard } => record(30, [number as i32, x, y, z, heard]),
        }
    }
}

#[inline(always)]
fn record<const N: usize>(kind: i32, args: [i32; N]) {
    // SAFETY: the engine reads the arguments within the call.
    unsafe { record_sim_event(kind, 0, args.as_ptr(), N as i32) }
}

/// A sound at a position, for the players who hear it.
pub fn play_sound(number: u16, pos: &Vec3) {
    SimEvent::Sound { number, pos: *pos, heard: sound_heard_mask(pos) }.record();
}

/// The scripts of a unit that the module starts, by their numbers. `Fire` and `Aim` have one for each weapon slot.
pub enum Script {
    Fire(u32),
    Aim(u32),
    RockUnit,
    SetMaxReloadTime,
    HitByWeapon,
    TakeDamage,
}

impl Script {
    fn number(self) -> i32 {
        match self {
            Script::Fire(weapon) => 1 + weapon as i32,
            Script::Aim(weapon) => 4 + weapon as i32,
            Script::RockUnit => 7,
            Script::SetMaxReloadTime => 8,
            Script::HitByWeapon => 9,
            Script::TakeDamage => 10,
        }
    }
}

#[repr(C)]
struct StartScript {
    kind: i32,
    unit: BlockRef<Unit>,
    script: i32,
    /// The offset of the callback, or 0.
    callback: u32,
    update: i32,
    has_args: i32,
    count: i32,
    args: [i32; 4],
}

/// The effects that the module publishes.
pub enum Effect {
    /// A weapon hits the feature whose first cell is at (x, z).
    FeatureDamage { x: i32, z: i32, weapon: i32 },
    /// A slot loses its target.
    ClearTarget { unit: Unit, weapon: u32 },
    Attacked { unit: Unit, attacker: Option<Unit>, amount: i32 },
    /// What an attacker's detonation did.
    Hit { attacker: Unit, enemy: i32, friendly: i32 },
    MarkDamaged(Unit),
    DamageRecord { unit: Unit, kind: i32, attacker: Option<Unit> },
    Health { unit: Unit, health: i32, dying: bool },
    Paralyze { unit: Unit, amount: i32 },
    DetachPiece { unit: Unit, piece: i32 },
    ShotFired(Unit),
    /// The unit counts as busy until a tick.
    Busy { unit: Unit, until: i32 },
    CommandShotFired(Unit),
    OutOfReach(Unit),
}

impl Effect {
    #[inline(always)]
    pub fn publish(self) {
        let offset = |unit: Unit| reference(unit).offset() as i32;
        let offset_or_null = |unit: Option<Unit>| unit.map_or(0, offset);
        match self {
            Effect::FeatureDamage { x, z, weapon } => publish(&[34, x, z, weapon]),
            Effect::ClearTarget { unit, weapon } => publish(&[98, offset(unit), weapon as i32]),
            Effect::Attacked { unit, attacker, amount } => publish(&[272, offset(unit), offset_or_null(attacker), amount]),
            Effect::Hit { attacker, enemy, friendly } => publish(&[273, offset(attacker), enemy, friendly]),
            Effect::MarkDamaged(unit) => publish(&[274, offset(unit)]),
            Effect::DamageRecord { unit, kind, attacker } => publish(&[275, offset(unit), kind, offset_or_null(attacker)]),
            Effect::Health { unit, health, dying } => publish(&[276, offset(unit), health, dying as i32]),
            Effect::Paralyze { unit, amount } => publish(&[277, offset(unit), amount]),
            Effect::DetachPiece { unit, piece } => publish(&[279, offset(unit), piece, 1]),
            Effect::ShotFired(unit) => publish(&[280, offset(unit)]),
            Effect::Busy { unit, until } => publish(&[281, offset(unit), until]),
            Effect::CommandShotFired(unit) => publish(&[282, offset(unit)]),
            Effect::OutOfReach(unit) => publish(&[283, offset(unit)]),
        }
    }
}

#[inline(always)]
fn publish<T>(payload: &T) {
    // SAFETY: the engine reads the payload within the call.
    unsafe { emit((&raw const *payload).cast(), size_of::<T>() as i32) }
}

/// Starts a script. An aim script calls back the slot that waits for it.
#[inline(always)]
pub fn start_script(unit: Unit, script: Script, callback: Option<WeaponSlot>, args: &[i32]) {
    let mut all = [0; 4];
    for (to, from) in all.iter_mut().zip(args) {
        *to = *from;
    }
    publish(&StartScript {
        kind: 278,
        unit: reference(unit),
        script: script.number(),
        callback: callback.map_or(0, |slot| slot.aim_callback().addr().wrapping_sub(block_base())),
        update: 0,
        has_args: !args.is_empty() as i32,
        count: args.len() as i32,
        args: all,
    });
}
