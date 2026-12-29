//! The imports of the manifest entry, and the effects the module publishes.
use btm_abi::{BlockRef, Cell, Unit};
use core::ffi::c_void;
use core::num::NonZeroU32;

pub type Vec3 = [i32; 3];

/// The address of a cell that a query gave.
pub type CellAddress = NonZeroU32;

#[link(wasm_import_module = "los_radar")]
unsafe extern "C" {
    #[link_name = "GetMapCell"]
    pub safe fn map_cell(x: i32, y: i32) -> Cell;
    #[link_name = "GetMapCellAtPosition"]
    pub safe fn map_cell_at_position(pos: &Vec3) -> Option<CellAddress>;
}

#[link(wasm_import_module = "features")]
unsafe extern "C" {
    #[link_name = "GetCellFeature"]
    pub safe fn cell_feature(cell: CellAddress) -> i32;
}

#[link(wasm_import_module = "services")]
unsafe extern "C" {
    #[link_name = "RandomInt"]
    pub safe fn random_int(range: u32) -> u32;
    /// The address of `size` new bytes, all 0. Never null.
    #[link_name = "SimAlloc"]
    pub safe fn alloc(size: u32) -> u32;
    /// Frees what `alloc` gave: nothing may use it after.
    #[link_name = "SimFree"]
    pub fn free(address: u32);
    #[link_name = "Emit"]
    fn emit(effect: *const c_void, size: i32);
}

/// An effect of the module, which `Emit` takes with its size.
pub trait Effect: Sized {
    fn publish(self) {
        // SAFETY: the engine reads the payload within the call.
        unsafe { emit((&raw const self).cast(), size_of::<Self>() as i32) }
    }
}

/// Why a pass map changed: a `PathChange`.
#[derive(Clone, Copy)]
#[repr(i32)]
pub enum Cause {
    Terrain = 1,
    Units = 2,
}

/// The effect CELLS_CHANGED, of pathfinding.
#[repr(C)]
pub struct CellsChanged {
    kind: i32,
    unit: BlockRef<Unit>,
    /// Left, top, right and bottom, all in the rectangle.
    rect: [i32; 4],
    classes: u32,
    cause: Cause,
}

impl CellsChanged {
    pub fn new(rect: [i32; 4], class: u32, cause: Cause) -> Self {
        CellsChanged { kind: 176, unit: BlockRef::new(0), rect, classes: 1 << class, cause }
    }
}

/// The effect CELL_HEIGHTS, of los_radar.
#[repr(C)]
pub struct CellHeights {
    kind: i32,
    cell: [i32; 2],
    size: [i32; 2],
}

impl CellHeights {
    pub fn new(cell: [i16; 2], size: [i16; 2]) -> Self {
        CellHeights { kind: 132, cell: cell.map(i32::from), size: size.map(i32::from) }
    }
}

impl Effect for CellsChanged {}
impl Effect for CellHeights {}
