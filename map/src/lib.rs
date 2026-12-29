//! The map module (`specs/map.md`): the slots of its manifest entry.
#![no_std]

mod apply;
mod block;
mod buckets;
mod build;
mod claim;
mod import;
mod pass_map;
mod passbuild;
mod reclaim;
mod site;

use apply::Event;
use block::{follow, sim, Map, Position};
use btm_abi::{record, Array, Field, Player, Record, Table, Unit, UnitDef, Word};
use build::MoveLimits;
use pass_map::Words;
use reclaim::Find;

/// The bytes `tdf\0`.
#[no_mangle]
pub static g_extTdf: Word = Word::new(u32::from_le_bytes(*b"tdf\0"));

// A function pointer in the data keeps the table import and its element segment (ABI 2.3, 9.1).
#[used]
static TABLE_IMPORT: extern "C" fn() = FreeBuckets;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

record! {
    /// A `Point16`: a cell of the map.
    pub struct CellPoint: 4 {
        at: [i16; 2] = 0,
    }
}

#[no_mangle]
pub extern "C" fn Apply(event: Event, size: u32) -> i32 {
    apply::apply(event, size).is_some() as i32
}

#[no_mangle]
pub extern "C" fn UnitsInRange(pos: Position, range: i32, skip: i32, ids: u32, capacity: i32) -> i32 {
    // SAFETY: the caller's buffer, of `capacity` ids.
    buckets::units_in_range(pos, range, skip, unsafe { Array::at(ids) }, capacity)
}

#[no_mangle]
pub extern "C" fn GetCellMeanHeight(pos: Position) -> i32 {
    site::mean_height(pos).unwrap_or(-1)
}

#[no_mangle]
pub extern "C" fn GetGroundHeight(pos: Position) -> i32 {
    site::ground_height(pos).unwrap_or(-1)
}

#[no_mangle]
pub extern "C" fn PassMapGet(class: u32, x: u32, y: u32) -> i32 {
    Words::of(sim().pass_map(class)).get(x, y) as i32
}

#[no_mangle]
pub extern "C" fn PassMapInBounds(class: u32, x: u32, y: u32) -> i32 {
    let pass_map = sim().pass_map(class);
    (x < pass_map.width().get() && y < pass_map.height().get()) as i32
}

#[no_mangle]
pub extern "C" fn CanBuildAt(def: UnitDef, cell: CellPoint, type_id: i32, player: u32) -> i32 {
    // SAFETY: the caller's player, or null.
    let player = (player != 0).then(|| unsafe { Player::at(player) });
    site::can_build(&Map::now(), def, cell.at().get(), type_id as u16, player) as i32
}

#[no_mangle]
pub extern "C" fn CanPlaceUnitFootprint(def: UnitDef, other: i32, cell: CellPoint, flags: i32) -> i32 {
    site::can_place(&Map::now(), def, other as u16, cell.at().get(), flags) as i32
}

#[no_mangle]
pub extern "C" fn SnapWorldPosToFootprint(def: UnitDef, pos: Position) {
    site::snap_to_footprint(def, pos);
}

#[no_mangle]
pub extern "C" fn CanPlaceFootprintAt(unit: Unit, pos: Position) -> i32 {
    site::can_stand(unit, pos) as i32
}

#[no_mangle]
pub extern "C" fn IsPadSlotFree(pad: Unit, piece: i32) -> i32 {
    if !pad.carrier().get().is_null() {
        return 0;
    }
    let mut next = pad.cargo().get();
    while let Some(unit) = follow(next) {
        if unit.transport_piece().get() as i32 == piece {
            return 0;
        }
        next = unit.cargo_next().get();
    }
    1
}

#[no_mangle]
pub extern "C" fn BuildAllPassMaps(limits: u32, count: i32) {
    // SAFETY: the caller's `count` records.
    build::build_all(unsafe { Table::<MoveLimits>::at(limits) }, count);
}

#[no_mangle]
pub extern "C" fn RefreshMovedUnits(class: u32, unit: Unit) {
    pass_map::refresh_moved(class, unit);
}

#[no_mangle]
pub extern "C" fn RefreshUnitIfStale(class: u32, unit: Unit) {
    pass_map::refresh_if_stale(class, unit);
}

#[no_mangle]
pub extern "C" fn AllocateBuckets() {
    buckets::allocate();
}

#[no_mangle]
pub extern "C" fn FreeBuckets() {
    buckets::free_all();
}

record! {
    /// Where the caller of the reclaim pick wants a place: a pointer to its position, which becomes null when there is no pick.
    pub struct Place: 4 {
        pos: u32 = 0,
    }

    pub struct Amount: 4 {
        amount: f32 = 0,
    }
}

#[no_mangle]
pub extern "C" fn PickRandomReclaimableResourcesInRadius(
    pos: Position,
    range: i32,
    energy: Place,
    energy_amount: Amount,
    metal: Place,
    metal_amount: Amount,
) -> i32 {
    let finds = reclaim::pick(pos, range);
    write_find(finds.energy.as_ref(), energy, energy_amount);
    write_find(finds.metal.as_ref(), metal, metal_amount);
    (finds.energy.is_some() || finds.metal.is_some()) as i32
}

fn write_find(find: Option<&Find>, place: Place, amount: Amount) {
    match find {
        Some(find) => {
            // SAFETY: the caller's position.
            unsafe { Field::at(place.pos().get()) }.set(find.pos);
            amount.amount().set(find.amount);
        }
        None => {
            place.pos().set(0);
            amount.amount().set(0.0);
        }
    }
}
