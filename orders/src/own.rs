//! The orders that a unit gives itself: attacks, repairs, and the way to a pad.
use crate::block::{def, first_order, flag, holds_ally, ignores, is_damaged, mark, on, same, slot, stance, unit_has, weapon, weapon_ignores, record_of};
use crate::effect;
use crate::find::air_bases;
use crate::goal;
use crate::hooks;
use crate::import::{random_int, weapon_can_reach, weapon_target, Place};
use crate::list::{add_marks, add_tail, insert_front, is_marked, Making};
use crate::order_type::{order_type, Mode};
use crate::otable::Kind;
use crate::run::Run;
use btm_abi::{Order, Unit};

/// The attack on `goal` that a unit gives itself: one it goes after only as far as its stance allows, unless it is `forced`.
pub fn attack_order(unit: Unit, from: Option<Order>, goal: Unit, forced: bool) -> bool {
    const HOLD_POSITION: u32 = 0;
    const MANEUVER: u32 = 1;
    const HOLD_FIRE: u32 = 0;
    let (move_order, fire_order) = stance(unit);
    if same(goal, unit) || (!forced && (move_order == HOLD_POSITION || fire_order == HOLD_FIRE)) {
        return false;
    }
    let kind = order_type(Mode::Attack, unit, Some(goal), Place::NOWHERE);
    if kind == 0 {
        return false;
    }
    let returns = !forced && move_order == MANEUVER;
    let mut making = Making::numbered(kind).on(goal);
    if returns {
        insert_return(unit);
        making = making.leash(def(unit).leash_length().get() as i32);
    }
    let order = making.make();
    if returns {
        start_here(order, unit);
    }
    hooks::mark_attack(order, from, goal);
    insert_front(unit, order);
    true
}

/// The order that brings the unit back to where it is, behind the one that follows.
fn insert_return(unit: Unit) {
    let kind = order_type(Mode::Move, unit, None, unit.pos().into());
    insert_front(unit, Making::numbered(kind).at(unit.pos().get()).make());
}

/// Measures the order's leash from the unit's place.
pub fn start_here(order: Order, unit: Unit) {
    let [x, _, z] = unit.pos().get();
    order.start().set([x, z].map(|at| (at >> 16) as i16));
}

/// The repair of `goal` that a patrolling unit gives itself, as far off as its stance allows.
pub fn repair_order(unit: Unit, goal: Unit) -> bool {
    let kind = order_type(Mode::Repair, unit, Some(goal), Place::NOWHERE);
    if kind == 0 {
        return false;
    }
    let making = Making::numbered(kind).on(goal);
    let def = def(unit);
    let leash = match stance(unit).0 {
        0 => def.range().get() as i32,
        1 => def.leash_length().get() as i32,
        2 => {
            insert_front(unit, making.make());
            return true;
        }
        _ => return false,
    };
    insert_return(unit);
    let order = making.leash(leash).make();
    start_here(order, unit);
    insert_front(unit, order);
    true
}

/// Turns the free weapons of a unit on its attacker, but for those with a target that they reach and may shoot at.
pub fn turn_free_weapons(unit: Unit, attacker: Unit, only_in_reach: bool) {
    let def = def(unit);
    for number in 0..effect::ALL_WEAPONS {
        let weapon_slot = unit.weapon(number);
        let flags = weapon_slot.flags().get();
        if flags & slot::HAS_WEAPON == 0 || flags & slot::FREE == 0 {
            continue;
        }
        if only_in_reach && !weapon_can_reach(unit, Some(attacker), number as i32) {
            continue;
        }
        let by_command = record_of(weapon_slot.weapon().get()).flags().get() & weapon::COMMAND_FIRE != 0;
        if by_command || !hooks::can_target(unit, number, attacker) {
            continue;
        }
        let keeps = weapon_target(unit, number as i32)
            .is_some_and(|target| weapon_can_reach(unit, Some(target), number as i32) && !weapon_ignores(def, number, target));
        if !keeps {
            effect::target_unit(unit, number, Some(attacker));
        }
    }
}

/// The unit that has hit the one that `run` guards, when it is an enemy that the guard would shoot at.
pub fn attacker_of(run: &Run, guarded: Unit) -> Option<Unit> {
    let attacker = crate::block::follow(guarded.attacker().get())?;
    (!holds_ally(attacker, run.unit) && run.is_on(on::TARGET_HIT) && !ignores(run.def, attacker)).then_some(attacker)
}

/// Defends the unit guarded against its attacker. True when the guard goes after it.
pub fn defend(run: &Run, attacker: Unit) -> bool {
    if hooks::can_attack(run.unit, attacker) && attack_order(run.unit, Some(run.order), attacker, true) {
        run.wait_on_nothing();
        return true;
    }
    if unit_has(run.unit, flag::FIRE_ORDER) {
        turn_free_weapons(run.unit, attacker, false);
    }
    false
}

/// Sends a damaged aircraft to one of the pads around. True when there is one.
pub fn divert_to_pad(run: &Run) -> bool {
    if !is_damaged(run.unit) {
        return false;
    }
    let pads = air_bases(run.unit);
    if pads.count == 0 {
        return false;
    }
    goal::release(run);
    let pad = pads.nth(random_int(pads.count as i32) as u32);
    run.go_first(Making::new(Kind::VtolLanding).on(pad));
    run.wait_on_nothing();
    true
}

/// Has a patrol come back to where it started: once, behind its other places.
pub fn add_patrol_return(run: &Run) {
    let has_return = crate::block::orders_from(first_order(run.unit)).any(|order| is_marked(order, mark::PATROL_RETURN));
    if !has_return {
        add_tail(run.unit, Making::numbered(run.order.kind().get()).at(run.unit.pos().get()).make());
    }
    add_marks(run.order, mark::PATROL_RETURN);
}
