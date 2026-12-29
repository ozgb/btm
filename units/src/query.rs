//! What a unit can do to another.
use crate::block::{
    definition, is_built, is_in_air, list, model_height, refers_to, sea_level, type_flags, type_flags2 as flags2, whole_height,
};
use crate::hooks;
use btm_abi::Unit;

/// Whether the unit can carry the target too.
pub fn can_load(unit: Unit, target: Unit) -> bool {
    let (carrier, cargo) = (definition(unit), definition(target));
    if cargo.flags2().get() & flags2::CANT_BE_TRANSPORTED != 0 || carrier.flags2().get() & flags2::CAN_LOAD == 0 {
        return false;
    }
    let count = list(unit.cargo().get(), Unit::cargo_next).filter(|carried| refers_to(carried.carrier().get(), unit)).count();
    let top = target.pos().item(1).get().wrapping_add(cargo.model_max_y().get());
    count < carrier.transport_capacity().get() as usize
        && !target.motion().get().is_null()
        && cargo.footprint().item(0).get() as i32 <= carrier.capacity().get() as i32
        && !is_in_air(target)
        && (carrier.flags1().get() & type_flags::CAN_FLY != 0 || cargo.min_water_depth().get() < 0)
        && top > sea_level() << 16
        && is_built(target)
}

/// Whether the unit can reclaim the target, 1 or 0. A mod's answer may be another number.
pub fn can_reclaim(unit: Unit, target: Unit) -> i32 {
    let can_reclaim = definition(unit).flags2().get() & flags2::CAN_RECLAIM != 0;
    let resists = definition(target).flags2().get() & flags2::CAN_CAPTURE != 0;
    let is_in_reach = !is_in_air(target);
    hooks::allow_reclaim(unit, target, is_in_reach, can_reclaim && !resists)
}

pub fn can_repair(unit: Unit, target: Unit) -> bool {
    let (repairer, repaired) = (definition(unit), definition(target));
    if repairer.flags2().get() & flags2::CAN_REPAIR == 0
        || target.health().get() as u32 == repaired.max_health().get()
        || is_in_air(target)
    {
        return false;
    }
    let top = whole_height(target).get() as i32 + model_height(repaired);
    if repairer.flags1().get() & type_flags::CAN_FLY != 0 {
        repairer.flags1().get() & type_flags::AMPHIBIOUS != 0 || top >= sea_level()
    } else {
        top >= sea_level() - repairer.max_water_depth().get() as i32
    }
}
