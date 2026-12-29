//! The guards of units and places.
use crate::block::{
    def, def_has, first_order, flag, first_weapon, is_aircraft, is_repaired, mark, on, same, trait1, unit_has, target, Vec3,
};
use crate::effect::{self, target_unit};
use crate::event::Text;
use crate::find::{ground_allies, visible_enemies};
use crate::goal::{approach, fly_to, release, return_to_map, take_off};
use crate::hooks;
use crate::import::{can_repair, random_int, weapon_can_reach, weapon_target, Place};
use crate::kind::{named, Named};
use crate::list::{add_tail, is_marked, Making};
use crate::order_type::{order_type, Mode};
use crate::otable::Kind;
use crate::own::{attacker_of, defend, divert_to_pad};
use crate::run::{Outcome, Run};
use crate::vector::{add, step, units};
use btm_abi::{Order, Unit};

use super::air_attack::{circle, start_circling};

/// Gives the guard work of its own, before it goes on.
fn work(run: &Run, making: Making) -> Outcome {
    hooks::guard_worked(run.order);
    release(run);
    run.go_first(making);
    run.wait_on_nothing();
    Outcome::Retry
}

/// What the unit guarded builds or repairs, when both are builders and it isn't the guard itself.
fn order_to_help(run: &Run, guarded: Unit, can_help: impl FnOnce(Order) -> bool) -> Option<Order> {
    let order = first_order(guarded)?;
    let helps = order.kind().get() != 0
        && def_has(run.def, trait1::BUILDER)
        && can_help(order)
        && def_has(def(guarded), trait1::BUILDER)
        && is_marked(order, mark::BUILDS)
        && !target(order).is_some_and(|target| same(target, run.unit));
    helps.then_some(order)
}

/// Whether an order has what it is about, so that another unit can have the same.
fn has_subject(order: Order) -> bool {
    (is_marked(order, mark::TARGET) && target(order).is_some()) || is_marked(order, mark::POSITION)
}

/// `Order.pos` is the unit's place beside the one guarded, and `Order.ticks` how far off that is.
pub fn follow_ground(run: &Run) -> Outcome {
    let unit = run.unit;
    let Some(guarded) = run.target() else {
        return Outcome::End;
    };
    if !unit.carrier().get().is_null() {
        return Outcome::EndAll;
    }
    if is_aircraft(def(guarded)) {
        return Outcome::End;
    }
    match run.state() {
        0 => {
            run.announce(Text::Guarding);
            effect::release(unit);
            let sizes = [unit, guarded].map(|unit| unit.footprint().get()[0] as i32);
            let far = (sizes[0] + sizes[1] + 2).wrapping_shl(4);
            run.set_ticks(far);
            let side = random_int(65536);
            run.order.pos().set(step(side, units(far)));
            Outcome::Next
        }
        1 => {
            if attacker_of(run, guarded).is_some_and(|attacker| defend(run, attacker)) {
                return Outcome::Retry;
            }
            if let Some(outcome) = help_on_ground(run, guarded) {
                return outcome;
            }
            if hooks::may_guard_move(unit, guarded, run.order) {
                approach(run, add(guarded.pos().get(), run.pos()), run.ticks() / 2);
            } else {
                release(run);
            }
            run.wake_in(30);
            run.also_on(on::TARGET_GONE | on::TARGET_HIT);
            Outcome::Stay
        }
        _ => Outcome::EndAll,
    }
}

/// Repairs the unit guarded, or helps it with what it does.
fn help_on_ground(run: &Run, guarded: Unit) -> Option<Outcome> {
    if !is_repaired(guarded) && def_has(run.def, trait1::BUILDER) {
        let kind = order_type(Mode::Repair, run.unit, Some(guarded), Place::NOWHERE);
        if kind != 0 {
            return Some(work(run, Making::numbered(kind).on(guarded)));
        }
    }
    let order = order_to_help(run, guarded, |_| true)?;
    let kind = order.kind().get();
    let is_building = || kind == Kind::MobileBuild.number() || kind == Kind::BuildingBuild.number();
    if !is_building() && has_subject(order) {
        return Some(work(run, Making::numbered(kind).on(target(order)).at(order.pos().get())));
    }
    if is_building() && target(order).is_some() {
        return Some(work(run, Making::new(Kind::HelpBuild).on(target(order)).at(order.pos().get())));
    }
    None
}

/// The kind with which an aircraft helps at the work of a unit on the ground.
fn kind_from_air(kind: Kind) -> Option<Kind> {
    match kind {
        Kind::RepairUnit => Some(Kind::VtolRepairUnit),
        Kind::Reclaim => Some(Kind::VtolReclaim),
        Kind::ReclaimUnit => Some(Kind::VtolReclaimUnit),
        Kind::HelpBuild => Some(Kind::VtolHelpBuild),
        _ => None,
    }
}

/// `Order.ticks` is the side of the one guarded that the unit is to fly to next.
pub fn vtol_follow(run: &Run) -> Outcome {
    let unit = run.unit;
    let target = run.target();
    let Some(guarded) = target.filter(|_| !run.is_on(on::TARGET_GONE | on::NO_ROUTE)) else {
        if run.is_last() {
            add_tail(unit, Making::new(Kind::VtolSeekGuard).on(target).at(run.pos()).make());
        }
        return Outcome::End;
    };
    if return_to_map(run) {
        return Outcome::Stay;
    }
    run.order.pos().set(guarded.pos().get());
    let range = first_weapon(unit).range().get();
    match run.state() {
        0 => {
            if !run.can_fly() {
                return Outcome::EndAll;
            }
            run.announce(Text::Guarding);
            take_off(run);
            let side = random_int(0x10000);
            run.set_ticks(side);
            run.set_radius(side & 1);
            Outcome::Next
        }
        1 => {
            effect::release(unit);
            Outcome::Next
        }
        2 => {
            if attacker_of(run, guarded).is_some_and(|attacker| defend(run, attacker)) {
                return Outcome::Retry;
            }
            if let Some(outcome) = help_from_air(run, guarded) {
                return outcome;
            }
            if !hooks::may_guard_move(unit, guarded, run.order) {
                // An aircraft with no goal flies on, so it is given the place where it is: with a radius of 0 that goal is never
                // reached and let go.
                fly_to(run, unit.pos().get(), 0);
                run.wake_in(30);
                // The timer only, so that no report of the movement asks again before its time.
                run.also_on(on::TARGET_GONE | on::TARGET_HIT);
                return Outcome::Stay;
            }
            if run.is_on(on::MOVED) {
                let more = random_int(0x2000);
                run.set_ticks(run.ticks().wrapping_sub(more).wrapping_sub(0x4000));
            }
            let far = if unit_has(unit, flag::ARMED) { units(range.wrapping_add(160)) } else { 0x140_0000 };
            let pos: Vec3 = guarded.pos().get();
            fly_to(run, add(pos, step(run.ticks(), far)), 128);
            run.wake_in(30);
            run.also_on(on::MOVED | on::TARGET_GONE | on::TARGET_HIT);
            Outcome::Stay
        }
        _ => Outcome::EndAll,
    }
}

/// As [`help_on_ground`], from the air.
fn help_from_air(run: &Run, guarded: Unit) -> Option<Outcome> {
    let unit = run.unit;
    if can_repair(unit, Some(guarded)) {
        let kind = order_type(Mode::Repair, unit, Some(guarded), Place::NOWHERE);
        if kind != 0 {
            return Some(work(run, Making::numbered(kind).on(guarded)));
        }
    }
    let order = order_to_help(run, guarded, |order| can_repair(unit, target(order)))?;
    let kind = named(order.kind().get());
    let subject = target(order);
    let making = if matches!(kind, Named::Kind(Kind::MobileBuild | Kind::BuildingBuild | Kind::VtolMobileBuild)) {
        subject?;
        Making::new(Kind::VtolHelpBuild)
    } else {
        if !has_subject(order) {
            return None;
        }
        let from_air = if let Named::Kind(kind) = kind { kind_from_air(kind) } else { None };
        from_air.map_or_else(|| Making::numbered(order.kind().get()), Making::new)
    };
    Some(work(run, making.on(subject).at(order.pos().get())))
}

/// Has an aircraft look for a unit on the ground to guard.
pub fn seek_guard(run: &Run) -> Outcome {
    if run.is_on(on::NO_ROUTE) {
        return Outcome::End;
    }
    if return_to_map(run) {
        return Outcome::Stay;
    }
    let unit = run.unit;
    let range = first_weapon(unit).range().get();
    match run.state() {
        0 => {
            if !run.can_fly() {
                return Outcome::EndAll;
            }
            start_circling(run);
            Outcome::Next
        }
        1 => {
            if divert_to_pad(run) {
                return Outcome::Restart;
            }
            let allies = ground_allies(unit, units(run.def.range().get() as i32));
            if allies.count > 0 {
                let ally = allies.nth(0);
                release(run);
                let kind = order_type(Mode::Guard, unit, Some(ally), Place::NOWHERE);
                run.go_first(Making::numbered(kind).on(ally));
                run.wait_on_nothing();
                return Outcome::Retry;
            }
            circle(run, 0x4000, range);
            run.wake_in(30);
            run.also_on(on::MOVED | on::TARGET_GONE | on::TARGET_HIT);
            Outcome::Stay
        }
        _ => Outcome::EndAll,
    }
}

/// Has a unit that stays where it is guard that place. `Order.ticks` is how often the target was out of reach, of `Order.radius` times.
pub fn guard_no_move(run: &Run) -> Outcome {
    let unit = run.unit;
    if run.is_on(on::TARGET_LOST) {
        run.set_state(3);
        return Outcome::Stay;
    }
    match run.state() {
        0 => {
            effect::release(unit);
            run.wake_in(30);
            Outcome::Next
        }
        1 => {
            let found = weapon_target(unit, 0);
            run.set_target(found);
            let Some(found) = found.filter(|found| unit_has(*found, flag::ALIVE)) else {
                run.wake_in(30);
                return Outcome::Stay;
            };
            effect::claim(unit, 0);
            target_unit(unit, 0, run.target());
            let more = random_int(3);
            run.order.pos().set(found.pos().get());
            run.set_ticks(0);
            run.set_radius(more.wrapping_add(3));
            Outcome::Next
        }
        2 => {
            let count = if run.is_on(on::AIM_14) { 0 } else { run.ticks().wrapping_add(1) };
            if count <= run.radius() && weapon_can_reach(unit, run.target(), 0) {
                run.set_ticks(count);
                run.also_on(on::TARGET_GONE | on::AIM_12 | on::AIM_13 | on::AIM_14);
                return Outcome::Stay;
            }
            let chance = random_int(100);
            run.set_ticks(count);
            if chance < 80 {
                run.set_ticks(0);
                Outcome::Next
            } else {
                Outcome::Restart
            }
        }
        3 => {
            let enemies = visible_enemies(unit, run.order.pos(), 0x280);
            if enemies.count == 0 {
                return Outcome::Restart;
            }
            let enemy = enemies.nth(random_int(enemies.count as i32) as u32);
            run.set_target(Some(enemy));
            target_unit(unit, 0, run.target());
            run.set_state(1);
            Outcome::Stay
        }
        _ => Outcome::EndAll,
    }
}
