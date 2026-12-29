//! The weapons module (`specs/weapons.md`): the slots of its manifest entry.
#![no_std]

mod block;
mod damage;
mod debris;
mod detonate;
mod event;
mod explosion;
mod fire;
mod flight;
mod hooks;
mod import;
mod kmath;
mod load;
mod math;
mod projectile;
mod reach;
mod sine;

use btm_abi::{address_or_null, record, Text, Unit, Word};

#[no_mangle]
pub static g_extTdf: Word = Word::new(0);

#[cfg(not(test))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

record! {
    /// A `Vec3` of a caller.
    pub struct Position: 12 {
        xyz: block::Vec3 = 0,
    }
}

/// The weapon slot that an argument names with its low byte.
fn slot_index(weapon: u32) -> u32 {
    weapon & 0xff
}

#[no_mangle]
pub extern "C" fn Apply(event: event::Header, size: i32) -> i32 {
    event::apply(event, size) as i32
}

#[no_mangle]
pub extern "C" fn UpdateProjectiles() {
    flight::update();
}

#[no_mangle]
pub extern "C" fn UpdateExplosions() {
    explosion::update();
}

#[no_mangle]
pub extern "C" fn UpdateUnitWeapons(unit: Unit) {
    fire::update_slots(unit);
}

#[no_mangle]
pub extern "C" fn FindWeaponByName(name: Text) -> u32 {
    address_or_null(load::find_weapon(name))
}

#[no_mangle]
pub extern "C" fn GetWeaponRange(unit: Unit, weapon: u32) -> i32 {
    reach::range(unit, slot_index(weapon))
}

#[no_mangle]
pub extern "C" fn WeaponCanReachUnit(shooter: Unit, target: Unit, weapon: u32) -> i32 {
    reach::reaches_unit(shooter, target, slot_index(weapon)) as i32
}

#[no_mangle]
pub extern "C" fn FindTargetableProjectile(unit: Unit, weapon: u32) -> u32 {
    address_or_null(reach::targetable_projectile(unit, slot_index(weapon)))
}

#[no_mangle]
pub extern "C" fn WeaponCanReachPos(unit: Unit, from: Position, to: Position, weapon: u32) -> i32 {
    reach::reaches_position(unit, from.xyz().get(), to.xyz().get(), slot_index(weapon)) as i32
}

#[no_mangle]
pub extern "C" fn AllocWeaponArray() {
    load::allocate_projectiles();
}

#[no_mangle]
pub extern "C" fn LoadWeaponTypes() {
    load::load_weapons();
}

#[no_mangle]
pub extern "C" fn InitExplosions() {
    load::set_up_explosions();
}
