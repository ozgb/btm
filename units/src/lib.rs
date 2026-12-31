//! The units module (`specs/units.md`): the slots of its manifest entry.
#![no_std]

mod activation;
mod block;
mod construction;
mod create;
mod death;
mod event;
mod factories;
mod ground;
mod hooks;
mod import;
mod load;
mod math;
mod place;
mod query;
mod references;
mod sine;
mod types;
mod update;

use block::{is_in_memory, reference_or_null, Vec3};
use btm_abi::{address_or_null, record, Order, PathOrderAttach, PlayerId, Record, Text, Unit, UnitTypeSet, Word};

#[no_mangle]
pub static g_extTdf: Word = Word::new(0);

/// Keeps the table import (ABI 9.1), which the linker makes only for a module that has a function pointer.
#[cfg(not(test))]
#[used]
static IN_TABLE: extern "C" fn() = UpdateAllUnits;

#[cfg(not(test))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

record! {
    /// A `Vec3` of a caller.
    pub struct Position: 12 {
        xyz: Vec3 = 0,
    }
}

/// The record of an argument, or `None` for null.
fn present<R: Record>(record: R) -> Option<R> {
    (record.addr() != 0).then_some(record)
}

/// What a caller has at an address, or `None` when that is null or past the memory.
fn in_memory<R: Record>(record: R) -> Option<R> {
    is_in_memory(record.addr(), R::SIZE).then_some(record)
}

#[no_mangle]
pub extern "C" fn Apply(event: event::Header, size: u32) -> i32 {
    event::apply(event, size).is_some() as i32
}

record! {
    /// A 32-bit word of a caller.
    pub struct Answer: 4 {
        value: u32 = 0,
    }
}

#[no_mangle]
pub extern "C" fn UnitTypeSetAddTypeOrCategory(set: UnitTypeSet, text: Text, out: Answer) {
    if let (Some(set), Some(text), Some(out)) = (in_memory(set), in_memory(text), in_memory(out)) {
        load::add_type_or_category(set, text, out.value());
    }
}

#[no_mangle]
pub extern "C" fn KillAllUnits() {
    event::kill_all();
}

#[no_mangle]
pub extern "C" fn KillUnitsOfType(id: i32) {
    event::kill_of_type(id as u16);
}

#[no_mangle]
pub extern "C" fn ReloadUnitType(id: i32) {
    load::reload_type(id as u16 as u32);
}

#[no_mangle]
pub extern "C" fn FindMissionUnit(name: Text, units: u32, count: i32, after: u32) -> u32 {
    load::find_mission_unit(name, units, count, after)
}

#[no_mangle]
pub extern "C" fn UpdateAllUnits() {
    update::update_all();
}

#[no_mangle]
pub extern "C" fn UpdateUnitHead(unit: Unit) {
    if let Some(unit) = present(unit) {
        update::start_turn(unit);
    }
}

#[no_mangle]
pub extern "C" fn UpdateUnitBody(unit: Unit) -> i32 {
    present(unit).is_some_and(update::update) as i32
}

#[no_mangle]
pub extern "C" fn UpdateUnitTail(unit: Unit, moved: i32) {
    if let Some(unit) = present(unit) {
        update::end_turn(unit, moved != 0);
    }
}

#[no_mangle]
pub extern "C" fn KillUnit(unit: Unit, cause: i32) {
    if let Some(unit) = present(unit) {
        death::kill(unit, cause);
    }
}

#[no_mangle]
pub extern "C" fn CreateUnit(player: u32, unit_type: u32, pos: Position, finished: i32, layer: u32, id: u32) -> u32 {
    let Some(pos) = in_memory(pos) else { return 0 };
    let unit = create::create(create::NewUnit {
        player: player as u8,
        unit_type: unit_type as u16,
        pos: pos.xyz().get(),
        is_finished: finished != 0,
        layer,
        id: id as u16,
    });
    if let Some(unit) = unit {
        hooks::created(unit);
    }
    address_or_null(unit)
}

#[no_mangle]
pub extern "C" fn FindUnitType(name: Text) -> u32 {
    address_or_null(types::find_text(name).map(types::definition))
}

#[no_mangle]
pub extern "C" fn FindUnitTypeId(name: Text) -> u32 {
    types::find_text(name).map_or(0, |number| types::definition(number).id().get() as u32)
}

#[no_mangle]
pub extern "C" fn AddBuildProgress(builder: Unit, unit: Unit, amount: f32) -> i32 {
    present(unit).is_some_and(|unit| construction::build(present(builder), unit, amount)) as i32
}

#[no_mangle]
pub extern "C" fn AddRepairProgress(builder: Unit, unit: Unit, amount: f32) -> i32 {
    present(unit).is_some_and(|unit| construction::repair(present(builder), unit, amount)) as i32
}

#[no_mangle]
pub extern "C" fn CanLoad(unit: Unit, target: Unit) -> i32 {
    both(unit, target).is_some_and(|(unit, target)| query::can_load(unit, target)) as i32
}

#[no_mangle]
pub extern "C" fn CanReclaim(unit: Unit, target: Unit) -> i32 {
    both(unit, target).map_or(0, |(unit, target)| query::can_reclaim(unit, target))
}

#[no_mangle]
pub extern "C" fn CanRepair(unit: Unit, target: Unit) -> i32 {
    both(unit, target).is_some_and(|(unit, target)| query::can_repair(unit, target)) as i32
}

fn both(unit: Unit, target: Unit) -> Option<(Unit, Unit)> {
    present(unit).zip(present(target))
}

#[no_mangle]
pub extern "C" fn UnitRefInit(link: PathOrderAttach, unit: Unit, value: Order) {
    if let Some(link) = in_memory(link) {
        references::set_up(link, present(unit), present(value));
    }
}

#[no_mangle]
pub extern "C" fn UnitRefSetUnit(link: PathOrderAttach, unit: Unit) {
    if let Some(link) = in_memory(link) {
        references::unlink(link);
        references::link(link, present(unit));
    }
}

#[no_mangle]
pub extern "C" fn UnitRefGet(link: PathOrderAttach) -> u32 {
    address_or_null(in_memory(link).and_then(|link| block::follow(link.owner().get())))
}

#[no_mangle]
pub extern "C" fn UnitRefSetValue(link: PathOrderAttach, value: Order) {
    if let Some(link) = in_memory(link) {
        link.value().set(reference_or_null(present(value)));
    }
}

#[no_mangle]
pub extern "C" fn UnitRefUnlink(link: PathOrderAttach) {
    if let Some(link) = in_memory(link) {
        references::unlink(link);
    }
}

#[no_mangle]
pub extern "C" fn CreateFactoryIndex(player: i32) {
    if let Some(player) = PlayerId::new(player) {
        factories::create(player);
    }
}

#[no_mangle]
pub extern "C" fn FreeFactoryIndex(player: i32) {
    if let Some(entry) = PlayerId::new(player).and_then(factories::entry) {
        factories::free(entry);
    }
}

#[no_mangle]
pub extern "C" fn RefreshFactoryIndex(player: i32) {
    if let Some(player) = PlayerId::new(player) {
        factories::refresh(player);
    }
}

#[no_mangle]
pub extern "C" fn GetFactoriesInRadius(player: i32, pos: Position, radius: i32, out: u32, capacity: i32) -> i32 {
    let entry = PlayerId::new(player).and_then(factories::entry);
    entry.zip(in_memory(pos)).map_or(0, |(entry, pos)| factories::find_in_radius(entry, pos.xyz().get(), radius, out, capacity))
}

#[no_mangle]
pub extern "C" fn InitUnitCategories() {
    load::forget_categories();
}

#[no_mangle]
pub extern "C" fn RefreshUnitInfo() {
    load::refresh_unit_info();
}

#[no_mangle]
pub extern "C" fn LoadUnitTypes() {
    load::load_types();
}

#[no_mangle]
pub extern "C" fn LoadDownloadMenus() {
    load::load_menus();
}

#[no_mangle]
pub extern "C" fn AllocateUnitMemory() {
    load::allocate_units();
}

#[no_mangle]
pub extern "C" fn GetMovementLimits(out: u32, capacity: i32) -> i32 {
    load::movement_limits(out, capacity)
}
