//! The attacks of aircraft.
use crate::block::{
    first_weapon, flag, is_damaged, off_map, on, or_block_start, record_of, reference, unit_has, Vec3,
};
use crate::effect::{self, clear_target, target_pos, target_unit};
use crate::event::Text;
use crate::goal::{self, attach, cruise, fly_to, is_past_leash, path_to, return_to_map, take_off};
use crate::hooks;
use crate::import::{
    find_target, gravity, new_air_maneuver, new_path_order_to_unit, new_path_order_to_unit_at, random_int, weapon_can_reach,
};
use crate::list::{add_tail, insert_front, Making};
use crate::math::{ftol, sqrt};
use crate::otable::Kind;
use crate::own::{attack_order, divert_to_pad};
use crate::run::{Outcome, Run};
use crate::vector::{add, distance, heading, step, sub, units, whole, ZERO};
use btm_abi::{BlockRef, OrderFx, Unit};

/// An aircraft's one weapon that orders aim.
const WEAPON: u32 = 0;
const QUARTER_TURN: i32 = 0x4000;

/// Has the unit look for other targets around a place, after all else.
fn seek_after(run: &Run, target: Option<Unit>, pos: Vec3) {
    let order = Making::new(Kind::VtolSeekAttack).on(target).at(pos).make();
    hooks::carry_mark(order, run.order);
    add_tail(run.unit, order);
}

/// Ends an attack that is over by one of the conditions, or whose target is gone.
fn end_attack(run: &Run, conditions: u32) -> Option<Outcome> {
    use crate::block::mark::TARGET;
    let target = run.target();
    if run.is_on(conditions) {
        if run.is_last() && unit_has(run.unit, flag::FIRE_ORDER) {
            seek_after(run, target, run.pos());
        }
        return Some(Outcome::End);
    }
    if target.is_none() && crate::list::is_marked(run.order, TARGET) {
        if run.is_last() {
            seek_after(run, None, run.unit.pos().get());
        }
        return Some(Outcome::End);
    }
    None
}

fn aim_at_target(run: &Run, target: Option<Unit>) {
    match target {
        Some(target) => target_unit(run.unit, WEAPON, Some(target)),
        None => target_pos(run.unit, WEAPON, run.pos()),
    }
}

/// Has the unit do nothing with its weapons but what the attack does with the first.
fn hold_first_weapon(run: &Run) {
    effect::release(run.unit);
    effect::claim(run.unit, WEAPON);
}

/// A place half way to the target, to either side.
fn fly_half_way(run: &Run, from: Vec3, way: i32, distance: i32, radius: i32) {
    let aside = random_int(QUARTER_TURN);
    let way = aside.wrapping_add(way).wrapping_sub(QUARTER_TURN / 2);
    fly_to(run, add(from, step(way, distance / 2)), radius);
    run.wait_on(on::TARGET_LOST | on::MOVED);
}

fn start(run: &Run) -> Outcome {
    if !run.can_fly() {
        return Outcome::EndAll;
    }
    run.announce(Text::Attacking);
    take_off(run);
    Outcome::Next
}

pub fn air_strike(run: &Run) -> Outcome {
    if let Some(outcome) = end_attack(run, on::TARGET_LOST | on::DELETED) {
        return outcome;
    }
    let (unit, order) = (run.unit, run.order);
    let target = run.target();
    if let Some(target) = target {
        order.pos().set(target.pos().get());
    }
    if is_past_leash(run) {
        return Outcome::End;
    }
    let (from, to) = (unit.pos().get(), run.pos());
    let far = distance(to, from);
    let way = heading(from, to);
    match run.state() {
        0 => start(run),
        1 => {
            hold_first_weapon(run);
            if far < 0x1e0_0000 {
                fly_to(run, add(from, step(way, 0x8c0_0000)), 0x3c0);
                run.also_on(on::MOVED | on::DELETED);
            }
            Outcome::Next
        }
        2 => {
            fly_half_way(run, from, way, far, 0x1e0);
            Outcome::Next
        }
        3 => Outcome::Next,
        4 => {
            if run.is_on(on::MOVED) {
                return Outcome::Next;
            }
            let gravity = gravity();
            if gravity == 0 {
                return Outcome::EndAll;
            }
            let speed = whole(record_of(unit.motion().get()).speed().get());
            let fall = sqrt((2 * cruise(run)) as f64 / gravity as f64) * 30.0 * speed as f64;
            let radius = ftol(fall).wrapping_add(1).wrapping_add(run.def.attack_run_length().get() as i32);
            let path = match target {
                Some(target) => new_path_order_to_unit(reference(order), target),
                None => path_to(run, run.pos()),
            };
            effect::approach_radius(unit, path, radius as i16 as i32);
            attach(run, path);
            run.wake_in(1);
            run.also_on(on::TARGET_LOST | on::MOVED);
            Outcome::Stay
        }
        5 => {
            effect::claim(unit, WEAPON);
            target_pos(unit, WEAPON, run.pos());
            let run_length = run.def.attack_run_length().get() as i32;
            fly_to(run, add(from, step(way, units(run_length.wrapping_add(0x3c0)))), 0x3c0);
            run.wait_on(on::MOVED | on::DELETED);
            Outcome::Next
        }
        6 => {
            clear_target(unit, WEAPON);
            fly_to(run, add(from, step(unit.heading().get() as i32, 0x5a0_0000)), 0x80);
            run.wait_on(on::MOVED | on::DELETED);
            if is_damaged(unit) {
                divert_to_pad(run);
                Outcome::Restart
            } else {
                run.set_state(3);
                Outcome::Stay
            }
        }
        _ => Outcome::EndAll,
    }
}

pub fn air_to_air(run: &Run) -> Outcome {
    if let Some(outcome) = end_attack(run, on::TARGET_LOST) {
        return outcome;
    }
    if return_to_map(run) {
        return Outcome::Stay;
    }
    if is_past_leash(run) {
        return Outcome::End;
    }
    match run.state() {
        0 => {
            if !run.can_fly() {
                return Outcome::EndAll;
            }
            run.announce(Text::Attacking);
            take_off(run);
            run.wake_in(1);
            run.set_ticks(0);
            Outcome::Next
        }
        1 => chase_aircraft(run),
        _ => Outcome::EndAll,
    }
}

/// `Order.ticks` is for how long the target was not ahead.
fn chase_aircraft(run: &Run) -> Outcome {
    const PATIENCE: i32 = 0x5a;
    let unit = run.unit;
    let target = run.target();
    let quarry = or_block_start(target);
    let (from, to) = (unit.pos().get(), quarry.pos().get());
    let front = unit.heading().get() as i32;
    let toward = step(heading(from, to), 0x14_0000);
    let forward = step(front, 0x14_0000);
    let along = |axis: usize| whole(toward[axis]).wrapping_mul(whole(forward[axis]));
    let is_ahead = along(0).wrapping_add(along(2)) as i16 > 0;
    hold_first_weapon(run);
    target_unit(unit, WEAPON, target);
    if run.is_on(on::MOVED) && is_ahead {
        let speed = run.def.max_velocity().get();
        let pos = add(from, step(front, speed.wrapping_mul(30)));
        let maneuver = fly_maneuver(run, pos, step(front, speed));
        effect::altitude(unit, maneuver, cruise(run));
        attach(run, maneuver);
        let more = random_int(30);
        run.wake_in(more.wrapping_add(60));
        run.set_ticks(0);
        return Outcome::Stay;
    }
    if !run.is_on(on::MOVED) && run.ticks() < PATIENCE {
        const PAUSE: i32 = 45;
        run.set_ticks(if is_ahead { 0 } else { run.ticks().wrapping_add(PAUSE) });
        if whole(distance(unit.pos().get(), to)) > 0xa0 {
            let velocity = record_of(quarry.motion().get()).velocity().get();
            let pos = add(to, [velocity[0].wrapping_mul(PAUSE), 0, velocity[2].wrapping_mul(PAUSE)]);
            let top_speed = record_of(quarry.def().get()).max_velocity().get();
            let velocity = add(velocity, step(quarry.heading().get() as i32, top_speed / 2));
            attach(run, fly_maneuver(run, pos, velocity));
        }
        run.wake_in(PAUSE);
        run.also_on(on::TARGET_LOST | on::MOVED);
        return Outcome::Stay;
    }
    goal::release(run);
    let evasion = Making::new(Kind::VtolEvade).on(target).make();
    hooks::carry_mark(evasion, run.order);
    insert_front(unit, evasion);
    run.set_ticks(0);
    run.wait_on_nothing();
    Outcome::Restart
}

fn fly_maneuver(run: &Run, pos: Vec3, velocity: Vec3) -> BlockRef<OrderFx> {
    new_air_maneuver(reference(run.order), (&pos).into(), &velocity)
}

pub fn air_to_ground(run: &Run) -> Outcome {
    let unit = run.unit;
    let range = first_weapon(unit).range().get();
    if let Some(outcome) = end_attack(run, on::TARGET_LOST | on::DELETED) {
        return outcome;
    }
    let target = run.target();
    if let Some(target) = target {
        run.order.pos().set(target.pos().get());
    }
    if off_map(unit) {
        run.wake_in(30);
        run.set_state(2);
    }
    if is_past_leash(run) {
        return Outcome::End;
    }
    let (from, to) = (unit.pos().get(), run.pos());
    let way = heading(from, to);
    match run.state() {
        0 => start(run),
        1 => {
            effect::release(unit);
            fly_half_way(run, from, way, distance(to, from), 0x80);
            Outcome::Next
        }
        2 => {
            effect::claim(unit, WEAPON);
            aim_at_target(run, target);
            fly_to(run, to, range);
            run.wait_on(on::TARGET_LOST | on::MOVED);
            Outcome::Next
        }
        3 => {
            let path = path_to(run, add(to, step(way, range.wrapping_mul(0x3_0000))));
            let more = random_int(0x80);
            effect::approach_radius(unit, path, more.wrapping_add(0x80));
            attach(run, path);
            run.wait_on(on::TARGET_LOST | on::MOVED | on::DELETED);
            Outcome::Next
        }
        4 => {
            if divert_to_pad(run) {
                return Outcome::Restart;
            }
            let is_left = random_int(2) != 0;
            let front = unit.heading().get() as i32;
            let aside = if is_left { front + QUARTER_TURN } else { front - QUARTER_TURN };
            fly_to(run, add(from, step(aside, units(range))), 0x80);
            run.wait_on(on::TARGET_LOST | on::MOVED | on::DELETED);
            Outcome::Next
        }
        5 => {
            run.set_state(2);
            Outcome::Stay
        }
        _ => Outcome::EndAll,
    }
}

pub fn air_to_ground_hover(run: &Run) -> Outcome {
    let unit = run.unit;
    let range = first_weapon(unit).range().get();
    if let Some(outcome) = end_attack(run, on::TARGET_LOST) {
        return outcome;
    }
    let target = run.target();
    if return_to_map(run) {
        return Outcome::Stay;
    }
    if is_past_leash(run) {
        return Outcome::End;
    }
    let (from, to) = (unit.pos().get(), or_block_start(target).pos().get());
    match run.state() {
        0 => start(run),
        1 => {
            effect::release(unit);
            fly_half_way(run, from, heading(from, to), distance(to, from), 0x80);
            Outcome::Next
        }
        2 => {
            effect::claim(unit, WEAPON);
            target_unit(unit, WEAPON, target);
            fly_to(run, to, range);
            run.wait_on(on::TARGET_LOST | on::MOVED);
            run.set_ticks(0);
            run.set_radius(0);
            Outcome::Next
        }
        3 => hover_around(run, target, range),
        _ => Outcome::EndAll,
    }
}

/// `Order.ticks` is the side it goes to next, `Order.radius` how often the target was out of reach.
fn hover_around(run: &Run, target: Option<Unit>, range: i32) -> Outcome {
    const EIGHTH_TURN: i32 = 0x2000;
    let unit = run.unit;
    let (from, to) = (unit.pos().get(), or_block_start(target).pos().get());
    if !weapon_can_reach(unit, target, WEAPON as i32) {
        run.set_radius(run.radius().wrapping_add(1));
    }
    if run.radius() >= 2 {
        run.set_radius(0);
        let way = random_int(0x10000);
        let path = path_to(run, add(to, step(way, units(range))));
        effect::approach_radius(unit, path, 0x80);
        run.also_on(on::TARGET_LOST | on::MOVED | on::AIM_12);
        return Outcome::Stay;
    }
    let way = heading(from, to);
    let is_second_side = run.ticks() != 0;
    run.set_ticks(!is_second_side as i32);
    let aside = if is_second_side { way + EIGHTH_TURN } else { way - EIGHTH_TURN };
    let pos = sub(to, step(aside, units(range.wrapping_mul(2) / 3)));
    let path = new_path_order_to_unit_at(reference(run.order), target, &pos);
    effect::approach_radius(unit, path, 0x10);
    effect::altitude(unit, path, cruise(run));
    attach(run, path);
    run.wait_on(on::TARGET_LOST | on::MOVED);
    if divert_to_pad(run) {
        Outcome::Restart
    } else {
        Outcome::Stay
    }
}

/// `Order.ticks` is the side to which the unit evades.
pub fn evade(run: &Run) -> Outcome {
    const RADIUS: i32 = 128;
    let unit = run.unit;
    let range = first_weapon(unit).range().get();
    if run.target().is_none() || run.is_on(on::TARGET_LOST) {
        return Outcome::End;
    }
    let evade_by = |length: i32| {
        let front = unit.heading().get() as i32;
        let aside = if run.ticks() != 0 { front - QUARTER_TURN } else { front + QUARTER_TURN };
        fly_to(run, add(unit.pos().get(), step(aside, length)), RADIUS);
        run.wait_on(on::TARGET_LOST | on::MOVED);
        Outcome::Next
    };
    match run.state() {
        0 => {
            if !run.can_fly() {
                return Outcome::EndAll;
            }
            run.set_ticks(random_int(2));
            evade_by(units(range))
        }
        1 => evade_by(range.wrapping_shl(17)),
        2 => Outcome::End,
        _ => Outcome::EndAll,
    }
}

/// `Order.ticks` is the side of the order's place that the unit is to go to next.
pub fn seek_attack(run: &Run) -> Outcome {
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
            if let Some(target) = run.target() {
                if !hooks::is_refused(unit, run.order) && attack_order(unit, Some(run.order), target, false) {
                    run.wait_on_nothing();
                    return Outcome::Restart;
                }
                return Outcome::Next;
            }
            start_circling(run);
            take_off(run);
            Outcome::Next
        }
        1 => {
            effect::release(unit);
            if divert_to_pad(run) {
                return Outcome::Restart;
            }
            if find_target(unit).is_some_and(|target| attack_order(unit, Some(run.order), target, false)) {
                return Outcome::End;
            }
            circle(run, 0x5555, range);
            let more = random_int(30);
            run.wake_in(more.wrapping_add(30));
            run.also_on(on::MOVED);
            Outcome::Stay
        }
        _ => Outcome::EndAll,
    }
}

/// Has an aircraft circle around the order's place, or where it is when the order has none.
pub fn start_circling(run: &Run) {
    if run.pos() == ZERO {
        run.order.pos().set(run.unit.pos().get());
    }
    let side = random_int(0x10000);
    run.set_ticks(side);
    run.set_radius(side & 1);
}

/// Goes on around the order's place, a turn further once the unit is at the last place.
pub fn circle(run: &Run, turn: i32, range: i32) {
    if run.is_on(on::MOVED) {
        let more = random_int(0x2000);
        run.set_ticks(run.ticks().wrapping_sub(more).wrapping_sub(turn));
    }
    fly_to(run, add(run.pos(), step(run.ticks(), units(range.wrapping_add(160)))), 128);
}
