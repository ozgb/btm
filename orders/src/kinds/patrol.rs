//! The patrols: to a place and back, and on the way what the unit finds to do.
use crate::block::{def_can, holds_ally, is_built, is_mobile, on, owner, trait2};
use crate::effect;
use crate::event::Text;
use crate::find::repairable_units;
use crate::goal::{approach, cruise, fly_at, fly_to, release, take_off};
use crate::hooks::{self, Work};
use crate::import::{can_repair, find_target, pick_reclaimable, random_int, Find, Place, Units};
use crate::list::Making;
use crate::order_type::{order_type, Mode};
use crate::otable::Kind;
use crate::own::{add_patrol_return, attack_order, divert_to_pad, repair_order};
use crate::run::{Outcome, Run};
use crate::vector::{add, heading, step, units};
use btm_abi::{Player, Unit};

use crate::block::Vec3;

pub fn patrol(run: &Run) -> Outcome {
    match run.state() {
        0 => {
            if !is_mobile(run.unit) {
                return Outcome::EndAll;
            }
            run.announce(Text::None);
            add_patrol_return(run);
            run.wake_in(1);
            Outcome::Next
        }
        1 => {
            effect::release(run.unit);
            approach(run, run.pos(), 0);
            run.wake_in(15);
            run.also_on(on::MOVED);
            Outcome::Next
        }
        2 => {
            if run.is_on(on::MOVED) {
                run.set_state(1);
                return Outcome::ToBack;
            }
            if attack_found(run) {
                run.set_state(1);
                return Outcome::Retry;
            }
            let more = random_int(30);
            run.wake_in(more.wrapping_add(30));
            run.set_state(1);
            Outcome::Stay
        }
        _ => Outcome::EndAll,
    }
}

/// Has the unit attack the target that it finds, if it may.
fn attack_found(run: &Run) -> bool {
    let attacks = find_target(run.unit).is_some_and(|target| attack_order(run.unit, Some(run.order), target, false));
    if attacks {
        run.wait_on_nothing();
    }
    attacks
}

pub fn vtol_patrol(run: &Run) -> Outcome {
    match run.state() {
        0 => {
            if !run.can_fly() {
                return Outcome::EndAll;
            }
            add_patrol_return(run);
            run.announce(Text::Patrolling);
            take_off(run);
            effect::release(run.unit);
            Outcome::Next
        }
        1 => {
            run.order.sub_flags().update(|flags| flags & !on::MOVED);
            Outcome::Next
        }
        2 => {
            if run.is_on(on::MOVED) {
                return Outcome::ToBack;
            }
            let to = run.pos();
            fly_to(run, add(to, step(heading(run.unit.pos().get(), to), 0x140_0000)), 0x150);
            run.also_on(on::MOVED);
            if divert_to_pad(run) {
                return Outcome::Restart;
            }
            if attack_found(run) {
                return Outcome::Retry;
            }
            run.wake_in(30);
            Outcome::Stay
        }
        _ => Outcome::EndAll,
    }
}

/// Whether a store is less than a fifth full.
fn is_low(store: f32, capacity: f32) -> bool {
    (store as f64) < capacity as f64 * 0.2
}

/// Whether the player has the energy to repair and to build.
fn has_energy(player: Player) -> bool {
    player.energy().get() as f64 >= player.energy_capacity().get() as f64 * 0.2
}

/// The unit that a patrol is to repair or to help to build, one of those around.
fn find_work(run: &Run, player: Player) -> Option<Unit> {
    if !has_energy(player) {
        return None;
    }
    let may_repair = hooks::may_work(run.unit, Work::Repair);
    let may_build = hooks::may_work(run.unit, Work::HelpBuild);
    if !may_repair && !may_build {
        return None;
    }
    let mut found: Units = repairable_units(run.unit, units(run.def.range().get() as i32));
    if !(may_repair && may_build) {
        found.retain(|unit| if is_built(unit) { may_repair } else { may_build });
    }
    (found.count > 0).then(|| found.nth(random_int(found.count as i32) as u32))
}

/// The place of a feature that the player's stores have room for, metal before energy, and first what is low.
fn choose_feature(player: Player, [energy, metal]: [Option<Find>; 2]) -> Option<Vec3> {
    let fits = |store: f32, find: &Find, capacity: f32| store as f64 + find.amount as f64 <= capacity as f64;
    let (energy_store, energy_capacity) = (player.energy().get(), player.energy_capacity().get());
    let (metal_store, metal_capacity) = (player.metal().get(), player.metal_capacity().get());
    let find = metal
        .filter(|_| is_low(metal_store, metal_capacity))
        .or_else(|| energy.filter(|_| is_low(energy_store, energy_capacity)))
        .or_else(|| metal.filter(|find| fits(metal_store, find, metal_capacity)))
        .or_else(|| energy.filter(|find| fits(energy_store, find, energy_capacity)))?;
    Some(find.pos)
}

/// Has the unit take in a feature around, if there is one of use. True when it goes.
fn reclaim_around(run: &Run, player: Player, radius: i32, kind: Kind) -> bool {
    let pos = pick_reclaimable(run.unit.pos().get(), radius).and_then(|finds| choose_feature(player, finds));
    let Some(pos) = pos else {
        return false;
    };
    release(run);
    run.go_first(Making::new(kind).at(pos));
    true
}

/// Goes to repair the unit, and then on behind the other orders.
fn repair_found(run: &Run, target: Unit) -> Outcome {
    if repair_order(run.unit, target) {
        Outcome::ToBack
    } else {
        Outcome::Retry
    }
}

/// Moves the patrol's place to its target, when it has one.
fn go_to_target(run: &Run) {
    if let Some(target) = run.target() {
        run.order.pos().set(target.pos().get());
    }
}

pub fn repair_patrol(run: &Run) -> Outcome {
    let unit = run.unit;
    match run.state() {
        0 => {
            go_to_target(run);
            add_patrol_return(run);
            Outcome::Next
        }
        1 => {
            if run.is_on(on::MOVED) {
                return Outcome::ToBack;
            }
            approach(run, run.pos(), 16);
            run.wake_in(60);
            run.also_on(on::MOVED);
            let player = owner(unit);
            let is_short = is_low(player.energy().get(), player.energy_capacity().get()) || is_low(player.metal().get(), player.metal_capacity().get());
            let found = find_work(run, player)
                .filter(|found| holds_ally(unit, *found) && order_type(Mode::Repair, unit, Some(*found), Place::NOWHERE) != 0);
            if let Some(found) = found {
                return repair_found(run, found);
            }
            let radius = units(run.def.range().get() as i32);
            if is_short && hooks::may_work(unit, Work::Reclaim) && reclaim_around(run, player, radius, Kind::Reclaim) {
                // The spec has the target let go a second time.
                release(run);
                run.wait_on_nothing();
                return Outcome::Retry;
            }
            Outcome::Stay
        }
        _ => Outcome::EndAll,
    }
}

pub fn vtol_repair_patrol(run: &Run) -> Outcome {
    let unit = run.unit;
    if run.is_on(on::TARGET_GONE | on::NO_ROUTE) {
        run.wake_in(30);
        return Outcome::Restart;
    }
    match run.state() {
        0 => {
            if !run.can_fly() || !def_can(run.def, trait2::CAN_REPAIR_PATROL) {
                return Outcome::EndAll;
            }
            go_to_target(run);
            add_patrol_return(run);
            run.announce(Text::Patrolling);
            take_off(run);
            Outcome::Next
        }
        1 => {
            const RADIUS: i32 = 0xf0_0000;
            if run.is_on(on::MOVED) {
                return Outcome::ToBack;
            }
            fly_at(run, run.pos(), cruise(run));
            run.wake_in(45);
            run.also_on(on::MOVED);
            let player = owner(unit);
            if divert_to_pad(run) {
                return Outcome::Restart;
            }
            if let Some(found) = find_work(run, player) {
                if can_repair(unit, Some(found)) && is_built(found) {
                    return repair_found(run, found);
                }
                // The spec asks again unless the unit is to be repaired.
                if can_repair(unit, Some(found)) && !is_built(found) {
                    release(run);
                    run.go_first(Making::new(Kind::VtolHelpBuild).on(found));
                    run.wait_on_nothing();
                    return Outcome::Retry;
                }
            }
            if hooks::may_work(unit, Work::Reclaim) && reclaim_around(run, player, RADIUS, Kind::VtolReclaim) {
                run.wait_on_nothing();
                return Outcome::Retry;
            }
            Outcome::Stay
        }
        _ => Outcome::EndAll,
    }
}
