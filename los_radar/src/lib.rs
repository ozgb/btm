//! The los_radar module (`specs/los_radar.md`): the slots of its manifest entry.
#![no_std]

mod block;
mod cells;
mod event;
mod eye;
mod full_sensors;
mod height_grid;
mod import;
mod index;
mod load;
mod los_tables;
mod picture;
mod sensors;
mod share;
mod sight;
mod tdf;
mod visible;

use block::{game, Position};
use btm_abi::{address_or_null, record, Array, BlockRef, Player, PlayerId, Record, Unit};
use event::Event;
use sight::Sight;

// A function pointer in the data keeps the table import and its element segment (ABI 9.1).
#[used]
static TABLE_IMPORT: extern "C" fn() = ExpireEyeballs;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

record! {
    /// A `LosRadarMapInfo`.
    pub struct MapInfo: 4 {
        unit_slots: i32 = 0,
    }
}

#[no_mangle]
pub extern "C" fn Apply(event: Event, size: i32) -> i32 {
    event::apply(event, size).is_some() as i32
}

#[no_mangle]
pub extern "C" fn GetMapCell(x: i32, y: i32) -> u32 {
    address_or_null(cells::Map::now().get(x, y))
}

#[no_mangle]
pub extern "C" fn GetMapCellAtPosition(pos: Position) -> u32 {
    address_or_null(cells::at_position(pos))
}

#[no_mangle]
pub extern "C" fn GetOriginCellAtPosition(pos: Position) -> u32 {
    address_or_null(cells::origin_at_position(pos))
}

#[no_mangle]
pub extern "C" fn ClampWorldPosToTerrain(x: i32, y: i32, out: Position) {
    out.whole().set(cells::on_terrain(x, y));
}

#[no_mangle]
pub extern "C" fn IsUnitVisibleToPlayer(player: Player, unit: Unit) -> i32 {
    visible::sees_unit(player, unit) as i32
}

#[no_mangle]
pub extern "C" fn SoundHeardMask(at: Position) -> i32 {
    visible::hearers(at.whole().get())
}

#[no_mangle]
pub extern "C" fn IsPointVisible(player: Player, pos: Position) -> i32 {
    visible::has_seen(player, pos.whole().get()) as i32
}

#[no_mangle]
pub extern "C" fn UpdateUnitLineOfSight(unit: Unit) {
    if block::slot_of(unit) < game().pool_count().get() as u32 {
        if let Some(sight) = Sight::of_unit(unit) {
            sight.update();
        }
    }
}

#[no_mangle]
pub extern "C" fn RecordRadarUnits() {
    picture::record_units();
}

#[no_mangle]
pub extern "C" fn RecordRadarMapped() {
    picture::record_mapped();
}

#[no_mangle]
pub extern "C" fn UpdateSensorRadarAndCloak() {
    sensors::update();
}

#[no_mangle]
pub extern "C" fn ExpireEyeballs() {
    eye::expire();
}

#[no_mangle]
pub extern "C" fn CreateUnitIndex(player: i32) {
    if let Some(player) = PlayerId::new(player) {
        index::create(player);
    }
}

#[no_mangle]
pub extern "C" fn FreeUnitIndex(player: i32) {
    if let Some(entry) = index::entry(player) {
        index::free(entry);
    }
}

#[no_mangle]
pub extern "C" fn RefreshUnitIndex(player: i32) {
    index::refresh(player);
}

#[no_mangle]
pub extern "C" fn GetVisibleEnemiesInRadius(player: i32, pos: Position, radius: i32, _flags: i32, out: u32, capacity: i32) -> i32 {
    // SAFETY: the caller's buffer, of `capacity` references.
    let out: Array<BlockRef<Unit>> = unsafe { Array::at(out) };
    index::visible_enemies(player, pos.on_ground(), radius, out, capacity)
}

#[no_mangle]
pub extern "C" fn GetSeenUnitsInRadius(player: i32, pos: Position, radius: i32, out: u32, capacity: i32) -> i32 {
    // SAFETY: as in `GetVisibleEnemiesInRadius`.
    let out: Array<BlockRef<Unit>> = unsafe { Array::at(out) };
    index::seen_units(player, pos.on_ground(), radius, out, capacity)
}

#[no_mangle]
pub extern "C" fn HasReadyUnitInRange(player: i32, pos: Position, range: i32) -> i32 {
    index::has_ready_unit(player, pos.on_ground(), range) as i32
}

#[no_mangle]
pub extern "C" fn RegionSize(map: MapInfo) -> i32 {
    let slots = map.unit_slots().get();
    slots.wrapping_mul(block::SightCache::SIZE as i32).wrapping_add(full_sensors::region_bytes(slots)).wrapping_add(share::region_bytes())
}

#[no_mangle]
pub extern "C" fn Init(_map: MapInfo, _region: u32, _size: i32) {}

#[no_mangle]
pub extern "C" fn Shutdown() -> u32 {
    block::g_region.get()
}

#[no_mangle]
pub extern "C" fn LoadTntMap() {
    load::load_map();
}

#[no_mangle]
pub extern "C" fn InitRadar() {
    const VIEW_DIRTY: u16 = 1;
    game().view_dirty_flags().update(|flags| flags & !VIEW_DIRTY | block::MAP_CHANGED);
}
