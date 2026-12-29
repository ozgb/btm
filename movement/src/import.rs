//! The imports of the manifest entry.
use crate::block::Vec3;
use crate::goal::PathRequest;
use btm_abi::{address_or_null, BlockRef, Field, PathGoal, PathOrder, PathOrderAttach, Record, Unit, UnitDef};
use core::ffi::c_void;

#[link(wasm_import_module = "units")]
unsafe extern "C" {
    #[link_name = "UnitRefUnlink"]
    pub safe fn unit_ref_unlink(attach: PathOrderAttach);
    #[link_name = "UnitRefInit"]
    fn unit_ref_init(attach: PathOrderAttach, unit: u32, value: u32);
    #[link_name = "UnitRefSetUnit"]
    fn unit_ref_set_unit(attach: PathOrderAttach, unit: Unit);
}

// No slot calls it: the manifest entry lists it, so the module must import it. The function pointer also gives the module the table
// the ABI requires.
#[used]
static UNIT_REF_SET_UNIT: unsafe extern "C" fn(PathOrderAttach, Unit) = unit_ref_set_unit;

#[link(wasm_import_module = "map")]
unsafe extern "C" {
    #[link_name = "CanPlaceUnitFootprint"]
    pub safe fn can_place(def: UnitDef, id: i32, cell: &[i16; 2], mode: i32) -> i32;
    #[link_name = "GetGroundHeight"]
    fn get_ground_height(pos: u32) -> i32;
}

#[link(wasm_import_module = "scripts")]
unsafe extern "C" {
    #[link_name = "GetPiecePosition"]
    safe fn get_piece_position(unit: Unit, piece: i32, out: &mut Vec3);
    #[link_name = "GetPieceAngles"]
    safe fn get_piece_angles(unit: Unit, piece: i32, out: &mut Angles);
}

#[link(wasm_import_module = "pathfinding")]
unsafe extern "C" {
    #[link_name = "Submit"]
    pub safe fn path_submit(request: &PathRequest);
    #[link_name = "Cancel"]
    pub safe fn path_cancel(requester: BlockRef<PathGoal>);
}

#[link(wasm_import_module = "services")]
unsafe extern "C" {
    #[link_name = "SimAlloc"]
    safe fn sim_alloc(size: u32) -> u32;
    #[link_name = "SimFree"]
    fn sim_free(record: u32);
    #[link_name = "Emit"]
    pub fn emit(effect: *const c_void, size: i32);
}

/// An `Angles16`.
#[repr(C)]
#[derive(Default)]
pub struct Angles {
    pub bank: i16,
    pub heading: u16,
    pub pitch: i16,
}

/// Makes the reference of a new move target to the unit it follows.
pub fn attach(target: PathOrder, unit: Option<Unit>) {
    // SAFETY: the reference is in a new record, and the unit is null or good.
    unsafe { unit_ref_init(target.attach(), address_or_null(unit), 0) }
}

pub fn ground_height(pos: Field<Vec3>) -> i32 {
    // SAFETY: the field is a position in the block, which the import only reads.
    unsafe { get_ground_height(pos.addr()) }
}

pub fn piece_position(unit: Unit, piece: i32) -> Vec3 {
    let mut pos = [0; 3];
    get_piece_position(unit, piece, &mut pos);
    pos
}

pub fn piece_angles(unit: Unit, piece: i32) -> Angles {
    let mut angles = Angles::default();
    get_piece_angles(unit, piece, &mut angles);
    angles
}

/// A new record of the block, all zeros.
pub fn allocate<R: Record>() -> R {
    // SAFETY: the engine gives `SIZE` bytes of the block.
    unsafe { R::at(sim_alloc(R::SIZE)) }
}

pub fn free<R: Record>(record: R) {
    // SAFETY: the callers free a record of this module that nothing uses after.
    unsafe { sim_free(record.addr()) }
}
