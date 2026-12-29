//! Building and repairing (`specs/units.md`, "Definitions": Finish, Build and Repair).
use crate::activation::change;
use crate::block::{
    activation_flags, damage_kind, definition, dirty_flags, follow, game, has, is_alive, is_simulated, set_flags, type_flags,
    unit_flags, FATAL,
};
use crate::hooks::{self, Work};
use crate::import::{request_granted, send_builder_link, Effect, Resources, SimEvent};
use crate::math::truncate;
use crate::place::detach;
use btm_abi::{Record, Unit};

/// A builder is done with a unit.
pub fn finish(builder: Unit, unit: Unit) {
    if !is_alive(builder) || definition(builder).build_ids().get() == 0 || !is_alive(unit) {
        return;
    }
    if let Some(state) = follow(unit.state().get()) {
        state.bitmap().set(0);
    }
    unit.build_left().set(0.0);
    set_flags(unit, unit_flags::BUILD_LEFT_CHANGED);
    if is_simulated(unit) {
        if has(unit, unit_flags::IMMOBILE) {
            SimEvent::GuiChanged.record();
        } else if !unit.carrier().get().is_null() {
            detach(unit);
        }
    }
    let flags = definition(unit).flags1().get();
    if flags & type_flags::ACTIVATE_WHEN_BUILT != 0 {
        change(unit, activation_flags::ON, true);
    }
    SimEvent::BuildMenuUpdate(builder).record();
    if flags & type_flags::IS_FEATURE != 0 {
        become_feature(unit);
    }
    if is_simulated(unit) {
        send_builder_link(builder, unit);
    }
    if has(builder, unit_flags::SELECTED) || has(unit, unit_flags::SELECTED) {
        const REFRESH: u16 = 0x10;
        game().orders_panel_flags().update(|flags| flags | REFRESH);
    }
    hooks::finished(unit, builder);
}

/// The unit dies in its next turn, and leaves its corpse.
pub fn become_feature(unit: Unit) {
    unit.last_damage_kind().set(damage_kind::FEATURE as u8);
    set_flags(unit, unit_flags::KILL_PENDING);
}

/// Takes `amount` of the build time off what is left to build, or adds to it when that is below 0. Whether the builder worked.
pub fn build(builder: Option<Unit>, unit: Unit, amount: f32) -> bool {
    let old_left = unit.build_left().get();
    if old_left == 0.0 {
        return false;
    }
    if amount >= 0.0 {
        unit.net_dirty_flags().update(|flags| flags | dirty_flags::BUILD);
        if amount == 0.0 {
            return false;
        }
    }
    let mut amount = amount;
    if amount > 0.0 {
        match hooks::work_steps(builder, unit, Work::Build) {
            None => return false,
            Some(0) => return request_granted(builder, Resources::EnergyAndMetal),
            Some(1) => (),
            Some(steps) => amount *= steps as f32,
        }
    }
    let unit_type = definition(unit);
    let max_health = unit_type.max_health().get();
    let left = old_left as f64 - amount as f64 / unit_type.build_time().get() as f64;
    let left = if left < 0.0 { 0.0 } else { left };
    let left = if left > 1.0 { 1.0 } else { left } as f32;
    let step = old_left - left;
    let energy = unit_type.energy_cost().get() * step;
    let metal = unit_type.metal_cost().get() * step;
    let health_at = |left: f32| truncate(left as f64 * max_health as f64);
    let health = health_at(old_left).wrapping_sub(health_at(left));
    let set = |health: i32| {
        unit.health().set(health as i16);
        unit.build_left().set(left);
        set_flags(unit, unit_flags::BUILD_LEFT_CHANGED);
    };
    let finish_if_built = || {
        if let Some(builder) = builder.filter(|_| left == 0.0) {
            finish(builder, unit);
        }
    };
    if amount < 0.0 {
        Effect::MetalIncome { unit, metal: -metal }.publish();
        set(health.wrapping_add(unit.health().get() as i32).max(0));
        if left >= 1.0 {
            Effect::Damage { source: Some(unit), unit, amount: FATAL, kind: damage_kind::BUILD_DECAY }.publish();
        }
        finish_if_built();
        return false;
    }
    let is_granted = request_granted(builder, Resources::EnergyAndMetal);
    Effect::Request { builder, resources: Resources::EnergyAndMetal, energy, metal }.publish();
    if is_granted {
        // compared unsigned: a sum below 0 gives the most health
        set((health.wrapping_add(unit.health().get() as i32) as u32).min(max_health) as i32);
        finish_if_built();
    }
    is_granted
}

/// Heals a unit by a step. Whether the builder worked.
pub fn repair(builder: Option<Unit>, unit: Unit, amount: f32) -> bool {
    let unit_type = definition(unit);
    let max_health = unit_type.max_health().get() as i32;
    if unit.health().get() as i32 >= max_health {
        return false;
    }
    let build_time = unit_type.build_time().get() as f64;
    let part_of = |whole: f64| truncate((whole * amount as f64 - 1.0) / build_time + 1.0).min(1);
    let mut healed = part_of(max_health as f64);
    let mut energy = part_of(unit_type.energy_cost().get() as f64);
    let is_healing_itself = builder.is_some_and(|builder| builder.addr() == unit.addr());
    match hooks::work_steps(builder, unit, if is_healing_itself { Work::HealItself } else { Work::Repair }) {
        None => return false,
        Some(0) => return request_granted(builder, Resources::Energy),
        Some(steps) => {
            // a step heals one point at most, and none is paid for that the unit doesn't need
            let steps = steps.min(max_health - unit.health().get() as i32);
            healed *= steps;
            energy *= steps;
        }
    }
    let is_granted = request_granted(builder, Resources::Energy);
    Effect::Request { builder, resources: Resources::Energy, energy: energy as f32, metal: 0.0 }.publish();
    if is_granted {
        Effect::Damage { source: builder, unit, amount: healed, kind: damage_kind::REPAIR }.publish();
    }
    is_granted
}

/// Takes back a part of a build that nobody goes on with.
#[inline(always)]
pub fn decay(unit: Unit, work: i32) {
    let unit_type = definition(unit);
    let work = unit_type.build_time().get().wrapping_mul(work);
    let amount = -((work as f64 / unit_type.energy_cost().get() as f64) as f32);
    build(Some(unit), unit, amount);
}
