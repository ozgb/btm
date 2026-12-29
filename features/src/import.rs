//! The imports of the manifest entry, and the payloads they take.
use crate::block::Vec3;
use btm_abi::{BlockRef, Cell, Cursor, Feature, Field, Frame, LoadRef, ModelNode, Pod, Record, Sequence, Unit, WeaponDef};
use core::ffi::{c_char, c_void, CStr};

#[link(wasm_import_module = "los_radar")]
unsafe extern "C" {
    #[link_name = "GetMapCell"]
    safe fn get_map_cell(x: i32, z: i32) -> u32;
    #[link_name = "SoundHeardMask"]
    pub safe fn sound_heard_mask(pos: &Vec3) -> i32;
}

/// The cell at (x, z), or `None` off the map.
pub fn map_cell(x: i32, z: i32) -> Option<Cell> {
    let cell = get_map_cell(x, z);
    // SAFETY: the import returns null or the address of a cell.
    (cell != 0).then(|| unsafe { Cell::at(cell) })
}

#[link(wasm_import_module = "map")]
unsafe extern "C" {
    #[link_name = "GetCellMeanHeight"]
    fn get_cell_mean_height(pos: u32) -> i32;
    #[link_name = "GetGroundHeight"]
    pub safe fn ground_height(pos: &Vec3) -> i32;
}

/// The height of the cell under a position of the block.
pub fn cell_mean_height(pos: Field<Vec3>) -> i32 {
    // SAFETY: the import reads the position.
    unsafe { get_cell_mean_height(pos.addr()) }
}

/// A `MissionFeature` as the mission gives it.
#[repr(C)]
#[derive(Default)]
pub struct MissionFeature {
    /// The address of a text that a NUL ends, or 0.
    pub name: u32,
    pub x: i32,
    pub y: i32,
}

#[link(wasm_import_module = "mission")]
unsafe extern "C" {
    #[link_name = "GetGameType"]
    safe fn get_game_type() -> i32;
    #[link_name = "CountMissionFeatures"]
    pub safe fn count_mission_features() -> i32;
    #[link_name = "GetMissionFeature"]
    pub safe fn get_mission_feature(index: i32, out: &mut MissionFeature) -> i32;
}

pub fn is_multiplayer() -> bool {
    get_game_type() == 3
}

#[link(wasm_import_module = "weapons")]
unsafe extern "C" {
    #[link_name = "FindWeaponByName"]
    fn find_weapon_by_name(name: *const c_char) -> u32;
}

pub fn find_weapon(name: &CStr) -> Option<WeaponDef> {
    // SAFETY: the import reads the text, and returns null or the address of a weapon.
    unsafe {
        let weapon = find_weapon_by_name(name.as_ptr());
        (weapon != 0).then(|| WeaponDef::at(weapon))
    }
}

/// A find record (`kit:docs/module-abi.md`, section 17).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FoundFile {
    attributes: u32,
    unread: [u32; 4],
    name: [u8; 260],
}

// SAFETY: words and bytes, without padding.
unsafe impl Pod for FoundFile {}

impl FoundFile {
    pub fn is_directory(&self) -> bool {
        self.attributes & 0x10 != 0
    }

    pub fn name(&self) -> &[u8] {
        crate::load::until_nul(&self.name)
    }
}

/// What a search reads.
#[derive(Clone, Copy)]
pub enum Source {
    Disk,
    /// The archives from this position on.
    Archives(i32),
}

impl Source {
    fn state(self) -> i32 {
        match self {
            Source::Disk => -1,
            Source::Archives(first) => first,
        }
    }
}

/// An open search. Its first entry is found.
pub struct Search(i32);

impl Search {
    const NONE: i32 = -1;

    /// Finds the first entry of `pattern`, in `out`, or gives `None`.
    pub fn open(pattern: &CStr, out: &mut FoundFile, source: Source, recursive: bool) -> Option<Self> {
        // SAFETY: the import reads the text.
        let handle = unsafe { find_first(pattern.as_ptr(), out, source.state(), recursive as i32) };
        (handle != Self::NONE).then_some(Search(handle))
    }

    pub fn next(&self, out: &mut FoundFile) -> bool {
        find_next(self.0, out) != Self::NONE
    }

    pub fn close(self) {
        find_close(self.0);
    }
}

#[link(wasm_import_module = "files")]
unsafe extern "C" {
    #[link_name = "LengthByName"]
    fn length_by_name(name: *const c_char) -> i32;
    #[link_name = "ReadAt"]
    fn read_at(name: *const c_char, buffer: *mut u8, pos: i32, size: i32) -> u32;
    #[link_name = "FindFirst"]
    fn find_first(path: *const c_char, out: &mut FoundFile, state: i32, recursive: i32) -> i32;
    #[link_name = "FindNext"]
    safe fn find_next(search: i32, out: &mut FoundFile) -> i32;
    #[link_name = "FindClose"]
    safe fn find_close(search: i32) -> i32;
}

/// The bytes of a file, in the load region, or `None` for one that is missing, empty or not readable.
pub fn read_file(path: &CStr) -> Option<&'static mut [u8]> {
    /// Zeroes after the file.
    const TAIL: usize = 8;
    // SAFETY: the import reads the text.
    let size = unsafe { length_by_name(path.as_ptr()) };
    if size <= 0 {
        return None;
    }
    let buffer = load_slice(size as usize + TAIL);
    // SAFETY: the import reads the text, and writes at most `size` bytes.
    let read = unsafe { read_at(path.as_ptr(), buffer.as_mut_ptr(), 0, size) } != 0;
    read.then(|| &mut buffer[..size as usize])
}

#[link(wasm_import_module = "network")]
unsafe extern "C" {
    #[link_name = "SendFeatureHit"]
    pub safe fn send_feature_hit(weapon: WeaponDef, x: i32, z: i32);
    #[link_name = "SendFeatureKilled"]
    pub safe fn send_feature_killed(x: i32, z: i32);
    #[link_name = "SendFeatureBurning"]
    pub safe fn send_feature_burning(x: i32, z: i32);
    #[link_name = "SendFeatureReclaimed"]
    pub safe fn send_feature_reclaimed(unit: Unit, x: i32, z: i32);
}

#[link(wasm_import_module = "scripts")]
unsafe extern "C" {
    #[link_name = "ObjectStateSize"]
    safe fn object_state_size(model: LoadRef<ModelNode>) -> i32;
}

#[link(wasm_import_module = "services")]
unsafe extern "C" {
    #[link_name = "GameRand"]
    safe fn game_rand(stream: i32) -> i32;
    #[link_name = "RandomInt"]
    pub safe fn random_int(range: i32) -> i32;
    #[link_name = "SimRealloc"]
    fn sim_realloc(old: u32, size: i32) -> u32;
    #[link_name = "LoadAlloc"]
    safe fn load_alloc(size: i32) -> u32;
    // The engine ends the game: the import doesn't return.
    #[link_name = "FatalError"]
    fn services_fatal_error(message: *const c_char) -> !;
    #[link_name = "SimAllocTagged"]
    fn sim_alloc_tagged(tag: *const c_char, size: i32) -> u32;
    #[link_name = "RecordSimEvent"]
    fn record_sim_event(kind: i32, flags: i32, args: *const i32, count: i32);
    #[link_name = "InitGafSequence"]
    safe fn init_gaf_sequence(cursor: Cursor, sequence: LoadRef<Sequence>, index: i32);
    #[link_name = "StepGafSequence"]
    safe fn step_gaf_sequence(cursor: Cursor) -> i32;
    #[link_name = "GetGafSequenceFrame"]
    safe fn get_gaf_sequence_frame(cursor: Cursor) -> u32;
    #[link_name = "Emit"]
    fn emit(effect: *const c_void, size: i32);
}

/// A draw of the main stream, 0 to 32767.
pub fn main_draw() -> i32 {
    game_rand(0)
}

/// Memory of the load region: zeroed, and never freed.
pub fn load_slice<T: Pod>(count: usize) -> &'static mut [T] {
    let addr = load_alloc((count * size_of::<T>()) as i32);
    // SAFETY: the import returns an allocation of the size asked for, aligned to 8 bytes, that is nobody else's.
    unsafe { core::slice::from_raw_parts_mut(addr as *mut T, count) }
}

/// As [`load_slice`], for one value.
pub fn load_value<T: Pod>() -> &'static mut T {
    &mut load_slice(1)[0]
}

/// The feature types, moved to where there is room for `count` of them. The new ones are zeroed.
pub fn grow_types(types: Option<Feature>, count: i32) -> u32 {
    let size = (Feature::SIZE as i32).wrapping_mul(count);
    // SAFETY: the table is null or an allocation of the import.
    unsafe { sim_realloc(btm_abi::address_or_null(types), size) }
}

pub fn fatal_error(message: &CStr) -> ! {
    // SAFETY: the import reads the text.
    unsafe { services_fatal_error(message.as_ptr()) }
}

/// The address of zeroed memory of the block.
pub fn sim_alloc(tag: &CStr, size: i32) -> u32 {
    // SAFETY: the import reads the text.
    unsafe { sim_alloc_tagged(tag.as_ptr(), size) }
}

/// The address of a new piece state for a model.
pub fn new_object_state(model: LoadRef<ModelNode>) -> u32 {
    sim_alloc(c"Object State", object_state_size(model))
}

/// Starts a cursor on a sequence, and its shadow's when there is one.
pub fn start(anim: Cursor, sequence: LoadRef<Sequence>, shadow: Cursor, shadow_sequence: LoadRef<Sequence>) {
    init_gaf_sequence(anim, sequence, 0);
    if !shadow_sequence.is_null() {
        init_gaf_sequence(shadow, shadow_sequence, 0);
    }
}

pub fn step(cursor: Cursor) {
    step_gaf_sequence(cursor);
}

/// The frame a cursor shows.
pub fn current_frame(cursor: Cursor) -> Option<Frame> {
    let frame = get_gaf_sequence_frame(cursor);
    // SAFETY: the import returns null or the address of a frame.
    (frame != 0).then(|| unsafe { Frame::at(frame) })
}

/// The sim events that the module records.
#[derive(Clone, Copy)]
pub enum SimEvent {
    /// The plume of a vent.
    Plume(Vec3),
    Smoke(Vec3),
    BurnSound { pos: Vec3, heard: i32 },
}

pub fn record(event: SimEvent) {
    let (kind, args, count) = match event {
        SimEvent::Plume([x, y, z]) => (10, [x, y, z, 4, 0], 4),
        SimEvent::Smoke([x, y, z]) => (28, [x, y, z, 5, 0], 4),
        SimEvent::BurnSound { pos: [x, y, z], heard } => (31, [1, x, y, z, heard], 5),
    };
    // SAFETY: the engine reads `count` arguments within the call.
    unsafe { record_sim_event(kind, 0, args.as_ptr(), count) }
}

/// Publishes a payload, a `repr(C)` struct of its kind.
fn publish<T>(payload: &T) {
    // SAFETY: the engine reads the payload within the call.
    unsafe { emit((&raw const *payload).cast(), size_of::<T>() as i32) }
}

/// Has scripts drop the piece state at this offset.
pub fn emit_free_state(state: u32) {
    #[repr(C)]
    struct FreeState {
        kind: i32,
        state: u32,
    }
    publish(&FreeState { kind: 48, state });
}

/// Has scripts set up the piece state at this offset for a feature type.
pub fn emit_init_state(state: u32, feature: u16) {
    #[repr(C)]
    struct InitState {
        kind: i32,
        state: u32,
        feature: i32,
    }
    publish(&InitState { kind: 49, state, feature: feature as i32 });
}

/// Has map work out afresh where units can pass, for a footprint at (x, z).
pub fn emit_pass_maps(x: i16, z: i16, (columns, rows): (i32, i32)) {
    #[repr(C)]
    struct PassMaps {
        kind: i32,
        x: i32,
        z: i32,
        footprint: [i32; 2],
    }
    publish(&PassMaps { kind: 50, x: x as i32, z: z as i32, footprint: [columns, rows] });
}

pub fn emit_area_damage(weapon: u32, pos: Vec3) {
    #[repr(C)]
    struct AreaDamage {
        kind: i32,
        weapon: u32,
        pos: Vec3,
    }
    publish(&AreaDamage { kind: 51, weapon, pos });
}

/// Grants a unit's account the energy and then the metal of a feature.
pub fn emit_income(player: u8, unit: BlockRef<Unit>, energy: f32, metal: f32) {
    #[repr(C)]
    struct Income {
        kind: i32,
        player: i32,
        unit: BlockRef<Unit>,
        resources: i32,
        energy: f32,
        metal: f32,
    }
    let income = |resources, energy, metal| publish(&Income { kind: 4, player: player as i32, unit, resources, energy, metal });
    income(1, energy, 0.0);
    income(2, 0.0, metal);
}
