//! The cursor pass: gives the weapons of a few of the player's units new targets in each call.
use crate::block::{activity, def, fires_at_will, flag, follow, game, has, is_allied, is_built, record_of, weapon};
use crate::effect;
use crate::import::{new_weapon_target, targetable_projectile, weapon_target};
use btm_abi::{Player, SquadManager, Unit};

/// The bits of a weapon slot: it has a weapon, and is free to take a target of its own.
const READY: u8 = 0x12;

/// Steps the manager's cursor over the units. Weapons that fire on command only are for `force`.
pub fn run(manager: SquadManager, player: Player, force: bool) {
    const PASSES: u16 = 30;
    for _ in 0..=game().max_units_setting().get() / PASSES {
        let (first, last) = (player.units_begin().get(), player.units_end().get());
        let cursor = manager.cursor().get();
        let next = if cursor.is_null() || cursor.offset() == last.offset() { first } else { cursor.nth(1) };
        manager.cursor().set(next);
        if let Some(unit) = follow(next).filter(|unit| unit.def_index().get() != 0) {
            aim(unit, force);
        }
    }
}

fn aim(unit: Unit, force: bool) {
    let flags = unit.flags().get();
    if !is_built(unit) || !has(flags, flag::ARMED) || !fires_at_will(flags) {
        return;
    }
    for slot in 0..3 {
        let state = unit.weapon(slot);
        if state.flags().get() & READY != READY {
            continue;
        }
        let Some(weapon) = follow(state.weapon().get()) else { continue };
        let flags = weapon.flags().get();
        if has(flags, weapon::DROPPED) || (has(flags, weapon::COMMAND_FIRE) && !force) {
            continue;
        }
        let target = weapon_target(unit, slot).filter(|target| is_wanted(unit, slot, flags, *target));
        if target.is_none() {
            retarget(unit, slot, flags);
        }
    }
}

/// Whether a weapon with these flags keeps its target.
fn is_wanted(unit: Unit, slot: u32, flags: u32, target: Unit) -> bool {
    let ignored = follow(def(unit).weapon_categories().item(slot as usize).get());
    let paralyzed = target.activate_flags().get() & activity::PARALYZED != 0;
    !is_allied(record_of(unit.player().get()), target.player_index().get())
        && !ignored.is_some_and(|types| types.contains(target.def_index().get()))
        && !(paralyzed && has(flags, weapon::PARALYZER))
}

fn retarget(unit: Unit, slot: u32, flags: u32) {
    if has(flags, weapon::INTERCEPTOR) {
        match targetable_projectile(unit, slot) {
            Some(projectile) => effect::target_place(unit, slot, projectile.pos().get()),
            None => effect::clear_target(unit, slot),
        }
    } else if fires_at_will(unit.flags().get()) {
        match new_weapon_target(unit, slot) {
            Some(target) => effect::target_unit(unit, slot, target),
            None => effect::clear_target(unit, slot),
        }
    }
}
