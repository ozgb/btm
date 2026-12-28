//! The world views of economy and pathfinding: what the host keeps answering.
//!
//! `econworld` and `pathworld` are answered by the engine module (`specs/engine.md`, section 4.9; `docs/module-abi.md`, section 9.2,
//! "A world view answered by a module"): `machine.rs` binds each import of the two groups to the engine module's slot of the same
//! name, so the importing module's call runs in the engine module, with no crossing to the host. Three calls stay the host's:
//! `econworld.Emit`, which publishes through the routes, and `pathworld.BeginSearch` and `pathworld.EndSearch`, which call the map
//! module's `RefreshMovedUnits` and `RefreshUnitIfStale` for the unit's movement class.
use super::host::*;
use super::layout_gen as L;
use super::machine::*;
use super::routes::Module;
use crate::wasm::Caller;

#[inline]
fn classes_off(h: &Host) -> u32 {
    h.off(h.sim).wrapping_add(L::SimGlobals::g_movementClasses)
}

/// The index 0..=31 of a movement class given as the block offset of its record.
#[inline]
fn class_index(h: &Host, cls: u32) -> Option<u32> {
    let d = cls.wrapping_sub(classes_off(h));
    if d % L::MovementClass::SIZE == 0 && d / L::MovementClass::SIZE < 32 {
        Some(d / L::MovementClass::SIZE)
    } else {
        None
    }
}

/// The class index of a unit's movement class (`UnitMotion.movementClass`, as `UnitState` takes it), None for a slot with no unit,
/// no motion or no class.
fn unit_class(h: &Host, unit: u32) -> Option<u32> {
    if unit == 0 {
        return None;
    }
    let a = h.blk(unit);
    if h.mem.r16(a + L::Unit::unitDefIndex) == 0 {
        return None;
    }
    let motion = h.mem.r32(a + L::Unit::motion);
    if motion == 0 {
        return None;
    }
    let cls = h.mem.r32(h.blk(motion) + L::UnitMotion::movementClass);
    if cls == 0 {
        return None;
    }
    class_index(h, cls)
}

/// `pathworld.BeginSearch(unit)`: the map module's `RefreshMovedUnits(class, unit)` for the unit's movement class (a unit with
/// no class or no motion does nothing).
fn begin_search(c: &mut Caller<'_, Host>, unit: u32) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    match unit_class(h, unit) {
        Some(k) if h.mem.r32(h.blk(unit) + L::Unit::motion) != 0 => {
            let u = h.blk(unit);
            call_void(c, Module::Map, "RefreshMovedUnits", &[k as i32, u as i32])
        }
        _ => Ok(()),
    }
}

/// `pathworld.EndSearch(unit)`: the map module's `RefreshUnitIfStale(class, unit)`.
fn end_search(c: &mut Caller<'_, Host>, unit: u32) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    match unit_class(h, unit) {
        Some(k) if h.mem.r32(h.blk(unit) + L::Unit::motion) != 0 => {
            let u = h.blk(unit);
            call_void(c, Module::Map, "RefreshUnitIfStale", &[k as i32, u as i32])
        }
        _ => Ok(()),
    }
}

pub fn resolve_econ(name: &str) -> Option<Native> {
    match name {
        // the effect goes out of the calling module's outbox, as services.Emit does
        "Emit" => super::services::resolve("Emit"),
        _ => None,
    }
}

pub fn resolve_path(name: &str) -> Option<Native> {
    Some(match name {
        "BeginSearch" => |c, p, _r| begin_search(c, au32(p, 0)),
        "EndSearch" => |c, p, _r| end_search(c, au32(p, 0)),
        _ => return None,
    })
}
