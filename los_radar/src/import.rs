//! The imports of the manifest entry, the buffers they take and the events the module publishes.
use crate::block::{Position, Vec3};
use btm_abi::{Field, Record, Text};
use core::ffi::{c_void, CStr};

#[link(wasm_import_module = "network")]
unsafe extern "C" {
    #[link_name = "BroadcastPlayerInfo"]
    pub safe fn broadcast_player_info();
}

#[link(wasm_import_module = "map")]
unsafe extern "C" {
    #[link_name = "UnitsInRange"]
    fn get_units_in_range(pos: Position, range: i32, skip: i32, ids: *mut u16, capacity: i32) -> i32;
    #[link_name = "GetGroundHeight"]
    pub safe fn ground_height(pos: &Vec3) -> i32;
    #[link_name = "AllocateBuckets"]
    pub safe fn allocate_buckets();
}

#[link(wasm_import_module = "mission")]
unsafe extern "C" {
    #[link_name = "GetNameSlot"]
    pub safe fn name_slot(file: MissionFile) -> Text;
    #[link_name = "GetMissionParams"]
    safe fn get_mission_params(out: &mut MissionParams);
}

#[link(wasm_import_module = "features")]
unsafe extern "C" {
    #[link_name = "InitFeatureAnimPool"]
    pub safe fn init_feature_anim_pool(map: &TntInfo);
    #[link_name = "PlaceMissionFeatures"]
    pub safe fn place_mission_features();
    #[link_name = "StampFeatureMetal"]
    pub safe fn stamp_feature_metal();
    #[link_name = "LoadFeatureType"]
    pub safe fn load_feature_type(name: Text) -> i32;
}

#[link(wasm_import_module = "files")]
unsafe extern "C" {
    #[link_name = "LengthByName"]
    safe fn length_by_name(name: Text) -> i32;
    #[link_name = "ReadAt"]
    fn read_at(name: Text, buffer: u32, pos: i32, size: i32) -> u32;
}

#[link(wasm_import_module = "services")]
unsafe extern "C" {
    #[link_name = "FatalError"]
    pub safe fn fatal_error(text: Text);
    /// The address of `size` new bytes of the block, all 0, and the same under a name.
    #[link_name = "SimAlloc"]
    pub safe fn sim_alloc(size: i32) -> u32;
    #[link_name = "SimAllocTagged"]
    pub safe fn sim_alloc_tagged(tag: Text, size: i32) -> u32;
    /// Frees what `sim_alloc` gave: nothing may use it after.
    #[link_name = "SimFree"]
    pub fn sim_free(address: u32);
    #[link_name = "LoadAlloc"]
    safe fn load_alloc(size: i32) -> u32;
    #[link_name = "RecordSimEvent"]
    fn record_sim_event(kind: i32, flags: i32, args: *const u32, count: i32);
    #[link_name = "SimCaptureAlloc"]
    safe fn sim_capture_alloc(size: i32, offset: &mut u32) -> u32;
    #[link_name = "GetGafFrame"]
    pub safe fn gaf_frame(table: u32, index: i32) -> u32;
    #[link_name = "Emit"]
    fn emit(event: *const c_void, size: i32);
}

/// A file of the mission, by its name slot.
#[repr(i32)]
pub enum MissionFile {
    Terrain = 1,
}

/// The first of the `MissionParams`.
#[repr(C)]
#[derive(Default)]
pub struct MissionParams {
    pub surface_metal: i32,
    pub min_wind: i32,
    pub max_wind: i32,
    pub gravity: i32,
    pub tidal_strength: f32,
    pub lava_world: i32,
    unread: [i32; 25],
}

impl MissionParams {
    pub fn now() -> Self {
        let mut params = Self::default();
        get_mission_params(&mut params);
        params
    }
}

/// The first words of a map file.
pub type TntInfo = [u32; 17];

/// Text of the module, for the engine to read.
pub fn text(text: &'static CStr) -> Text {
    // SAFETY: the text stays, and the engine only reads it.
    unsafe { Text::at(text.as_ptr() as u32) }
}

/// The address and size of a whole file in new memory of the load, or `None` for a file that is empty or isn't there.
pub fn read_file(name: Text) -> Option<(u32, usize)> {
    let size = length_by_name(name);
    if size <= 0 {
        return None;
    }
    let buffer = load_alloc(size);
    // SAFETY: the buffer has `size` bytes, which are the module's until the slot returns.
    unsafe { read_at(name, buffer, 0, size) };
    Some((buffer, size as usize))
}

/// Room for a snapshot of `size` bytes, all 0, and its offset for the event, or `None` when there is none.
pub fn capture(size: u32) -> Option<(u32, Snapshot)> {
    let mut offset = 0;
    let address = sim_capture_alloc(size as i32, &mut offset);
    (address != 0).then_some((address, Snapshot(offset)))
}

/// A snapshot, by its offset in the arena.
pub struct Snapshot(u32);

/// An event that `RecordSimEvent` takes.
pub enum SimEvent {
    /// A message text of the engine, and its number.
    Message { text: u32, value: u32 },
    RadarUnits(Snapshot),
    RadarMapped(Snapshot),
}

impl SimEvent {
    pub fn record(self) {
        let record = |kind: i32, args: &[u32]| {
            // SAFETY: the engine reads the arguments within the call.
            unsafe { record_sim_event(kind, 0, args.as_ptr(), args.len() as i32) }
        };
        match self {
            SimEvent::Message { text, value } => record(33, &[text, value]),
            SimEvent::RadarUnits(Snapshot(offset)) => record(34, &[offset]),
            SimEvent::RadarMapped(Snapshot(offset)) => record(35, &[offset]),
        }
    }
}

/// An event for another module, which `Emit` takes with its size and delivers before it returns.
pub trait Publish: Sized {
    fn publish(self) {
        // SAFETY: the engine reads the payload within the call.
        unsafe { emit((&raw const self).cast(), size_of::<Self>() as i32) }
    }
}

/// The event LIMITS, of wind_meteors.
#[repr(C)]
pub struct WindLimits {
    kind: i32,
    min: i32,
    max: i32,
}

impl WindLimits {
    pub fn new(min: i32, max: i32) -> Self {
        WindLimits { kind: 68, min, max }
    }
}

/// The event PLACE, of features.
#[repr(C)]
pub struct PlaceFeature {
    kind: i32,
    cell: [u32; 2],
    feature: u32,
    flags: i32,
    owner: i32,
    pos: Vec3,
    rotation: Vec3,
}

impl PlaceFeature {
    pub fn new(cell: [u32; 2], feature: u16) -> Self {
        const NOBODY: i32 = 10;
        PlaceFeature { kind: 32, cell, feature: feature as u32, flags: 0, owner: NOBODY, pos: [0; 3], rotation: [0; 3] }
    }
}

impl Publish for WindLimits {}
impl Publish for PlaceFeature {}

/// Calls `visit` with the slot of each unit within `range` of a position.
#[inline(always)]
pub fn units_in_range(pos: Field<Vec3>, range: i32, mut visit: impl FnMut(u32)) {
    const CAPACITY: usize = 256;
    let mut slots = [0u16; CAPACITY];
    // SAFETY: the field is a whole `Vec3`.
    let pos = unsafe { Position::at(pos.addr()) };
    let mut skip = 0;
    loop {
        // SAFETY: the import writes at most the capacity it is given.
        let count = unsafe { get_units_in_range(pos, range, skip, slots.as_mut_ptr(), CAPACITY as i32) };
        for slot in &slots[..count.clamp(0, CAPACITY as i32) as usize] {
            visit(*slot as u32);
        }
        if count < CAPACITY as i32 {
            return;
        }
        skip += count;
    }
}
