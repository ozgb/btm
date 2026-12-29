//! The orders of units (`specs/orders.md`).
#![no_std]

mod apply;
mod block;
mod effect;
mod event;
mod find;
mod goal;
mod group;
#[cfg(feature = "mods")]
mod hooks;
#[cfg(not(feature = "mods"))]
#[path = "nohooks.rs"]
mod hooks;
mod import;
mod kind;
mod kinds;
mod list;
mod math;
mod order_type;
mod otable;
mod own;
mod register;
mod run;
mod scratch;
mod tables;
mod vector;

use apply::Event;
use block::first_order;
use btm_abi::{Array, Record, Unit};
use group::GroupCommand;
use import::Place;
use order_type::Mode;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

/// Has the module import the engine's table of functions, as its manifest entry says.
#[used]
static TABLE_IMPORT: extern "C" fn(u32) -> i32 = GetOrderFlags;

/// The unit that the engine calls a slot for, or `None` for null.
fn unit_at(address: u32) -> Option<Unit> {
    // SAFETY: an address that is not null is of a unit.
    (address != 0).then(|| unsafe { Unit::at(address) })
}

#[no_mangle]
pub extern "C" fn Apply(event: u32, size: u32) -> i32 {
    // SAFETY: the engine passes the address of an event of `size` bytes, and `apply` reads no field past them.
    let event = unsafe { Event::at(event) };
    scratch::with(|| apply::apply(event, size).is_some() as i32)
}

#[no_mangle]
pub extern "C" fn RunOrders(unit: u32) {
    if let Some(unit) = unit_at(unit) {
        scratch::with(|| run::run_orders(unit));
    }
}

#[no_mangle]
pub extern "C" fn RunSecondaryOrders(unit: u32) {
    if let Some(unit) = unit_at(unit) {
        scratch::with(|| run::run_secondary_orders(unit));
    }
}

#[no_mangle]
pub extern "C" fn GetOrderFlags(unit: u32) -> i32 {
    unit_at(unit).and_then(first_order).map_or(0, |order| list::marks(order) as i32)
}

#[no_mangle]
pub extern "C" fn GetOrderType(mode: i32, unit: u32, target: u32, pos: u32) -> i32 {
    let Some(mode) = Mode::of(mode as u32) else {
        return 0;
    };
    // SAFETY: the engine passes a unit's address, and that of a place or null.
    let (unit, pos) = unsafe { (Unit::at(unit), Place::at(pos)) };
    scratch::with(|| order_type::order_type(mode, unit, unit_at(target), pos) as i32)
}

#[no_mangle]
pub extern "C" fn MissionTypeFromName(name: u32) -> i32 {
    // SAFETY: the engine passes the address of a name that ends in a zero.
    kind::number_by_name(unsafe { Array::at(name) }) as i32
}

#[no_mangle]
pub extern "C" fn RegisterAllOrderTypes() {
    register::register_all();
}

#[no_mangle]
pub extern "C" fn ExpandGroupCommand(command: u32, size: u32) -> i32 {
    // SAFETY: the engine passes the address of a command of `size` bytes, and `expand` reads none that is too short.
    let command = unsafe { GroupCommand::at(command) };
    scratch::with(|| group::expand(command, size))
}
