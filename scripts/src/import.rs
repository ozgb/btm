//! The imports of the manifest entry.
use crate::block::{follow, Vec3};
use btm_abi::{address_or_null, BlockRef, Player, Record, Text, Unit, UnitScript};
use core::ffi::{c_char, c_void, CStr};

#[link(wasm_import_module = "map")]
unsafe extern "C" {
    #[link_name = "GetGroundHeight"]
    pub safe fn ground_height(pos: &Vec3) -> i32;
    #[link_name = "CanPlaceUnitFootprint"]
    fn can_place_unit_footprint(def: u32, id: i32, cell: &[i16; 2], flags: i32) -> i32;
}

#[link(wasm_import_module = "los_radar")]
unsafe extern "C" {
    #[link_name = "IsUnitVisibleToPlayer"]
    pub safe fn is_unit_visible(player: Player, unit: Unit) -> i32;
}

#[link(wasm_import_module = "files")]
unsafe extern "C" {
    #[link_name = "LengthByName"]
    pub safe fn length_by_name(name: Text) -> i32;
    #[link_name = "ReadAt"]
    pub fn read_at(name: Text, buffer: u32, offset: i32, size: i32) -> u32;
}

#[link(wasm_import_module = "services")]
unsafe extern "C" {
    #[link_name = "RandomInt"]
    pub safe fn random_int(range: i32) -> i32;
    #[link_name = "SimAlloc"]
    safe fn sim_alloc(size: u32) -> u32;
    #[link_name = "SimAllocTagged"]
    fn sim_alloc_tagged(tag: *const c_char, size: u32) -> u32;
    #[link_name = "SimFree"]
    fn sim_free(address: u32);
    #[link_name = "SimRealloc"]
    pub fn sim_realloc(address: u32, size: u32) -> u32;
    #[link_name = "LoadAlloc"]
    pub safe fn load_alloc(size: u32) -> u32;
    #[link_name = "RecordSimEvent"]
    fn record_sim_event(kind: u32, flags: u32, args: *const c_void, count: u32);
    #[link_name = "Emit"]
    fn emit(effect: *const c_void, size: i32);
}

/// Whether a unit fits at `cell`.
pub fn can_place(unit: Unit, cell: [i16; 2]) -> bool {
    let def = address_or_null(follow(unit.def().get()));
    // SAFETY: the definition is a unit's.
    unsafe { can_place_unit_footprint(def, unit.id().get() as i32, &cell, 1) != 0 }
}

pub fn new_script() -> UnitScript {
    // SAFETY: the bytes are allocated for the record.
    unsafe { UnitScript::at(sim_alloc(UnitScript::SIZE)) }
}

/// The address of `size` new bytes.
pub fn alloc_tagged(tag: &'static CStr, size: u32) -> u32 {
    // SAFETY: the import reads the tag up to its NUL.
    unsafe { sim_alloc_tagged(tag.as_ptr(), size) }
}

/// Frees what is at `address`.
///
/// # Safety
/// The services allocated it, and nothing uses it after.
pub unsafe fn free(address: u32) {
    sim_free(address);
}

/// The words of a `T` that has no padding are the event's arguments.
pub fn record_event<T>(kind: u32, args: &T) {
    // SAFETY: the engine reads the arguments within the call.
    unsafe { record_sim_event(kind, 0, (&raw const *args).cast(), (size_of::<T>() / 4) as u32) }
}

/// The payload of every effect starts with these two words.
#[repr(C)]
pub struct Header {
    pub kind: i32,
    pub unit: BlockRef<Unit>,
}

/// Publishes a `T` that starts with a `Header`.
pub fn publish<T>(effect: &T) {
    // SAFETY: the engine reads the payload within the call.
    unsafe { emit((&raw const *effect).cast(), size_of::<T>() as i32) }
}
