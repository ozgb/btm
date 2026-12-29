//! What units do that wait for something to do.
use crate::block::{flag, is_aircraft, is_mobile, mode, on, unit_has};
use crate::effect::{self, ALL_WEAPONS};
use crate::find::sees_enemy;
use crate::goal::{cruise, fly_at};
use crate::import::{find_target, random_int};
use crate::list::Making;
use crate::otable::Kind;
use crate::own::{attack_order, start_here};
use crate::run::{Outcome, Run};
use crate::vector::{add, step, units};

use super::attack::self_destruct_now;

/// Waits at a factory for the units that are to have the order.
pub fn queued_move(run: &Run) -> Outcome {
    run.wake_in(60);
    Outcome::ToBack
}

/// Has the unit attack the target that it finds, if it may.
fn attack_found(run: &Run) -> bool {
    find_target(run.unit).is_some_and(|target| attack_order(run.unit, Some(run.order), target, false))
}

/// Looks again after a second or so.
fn look_again(run: &Run) {
    let more = random_int(30);
    run.also_on(on::TARGET_CLOAKED);
    run.wake_in(more.wrapping_add(30));
}

fn start_waiting(run: &Run) -> Outcome {
    effect::release(run.unit);
    run.also_on(on::TARGET_CLOAKED);
    run.wake_in(1);
    Outcome::Next
}

pub fn standby(run: &Run) -> Outcome {
    match run.state() {
        0 => {
            if !is_mobile(run.unit) {
                return Outcome::EndAll;
            }
            start_waiting(run)
        }
        1 => {
            if attack_found(run) {
                return Outcome::End;
            }
            look_again(run);
            Outcome::Stay
        }
        _ => Outcome::EndAll,
    }
}

/// Has a mine wait for a target on the ground.
pub fn standby_mine(run: &Run) -> Outcome {
    let unit = run.unit;
    match run.state() {
        0 => {
            if !unit_has(unit, flag::IMMOBILE) {
                return Outcome::EndAll;
            }
            start_waiting(run)
        }
        1 => {
            let is_near = find_target(unit).is_some_and(|target| mode(target) == flag::ON_GROUND);
            if is_near && unit_has(unit, flag::FIRE_ORDER) {
                run.go_first(self_destruct_now());
                return Outcome::End;
            }
            look_again(run);
            Outcome::Stay
        }
        _ => Outcome::EndAll,
    }
}

pub fn vtol_standby(run: &Run) -> Outcome {
    let unit = run.unit;
    match run.state() {
        0 => {
            if !run.can_fly() {
                return Outcome::EndAll;
            }
            effect::claim(unit, ALL_WEAPONS);
            run.wait_on(on::TARGET_CLOAKED);
            run.wake_in(1);
            start_here(run.order, unit);
            Outcome::Next
        }
        1 => {
            if attack_found(run) {
                run.wait_on_nothing();
                run.set_state(0);
                return Outcome::Retry;
            }
            Outcome::Next
        }
        2 => {
            if !is_aircraft(run.def) || mode(unit) != flag::IN_AIR {
                look_again(run);
                run.set_state(1);
                return Outcome::Stay;
            }
            if unit.cargo().get().is_null() {
                run.go_first(Making::new(Kind::VtolLandIfCan).at(run.pos()));
                return Outcome::End;
            }
            let side = random_int(0x10000);
            let more = random_int(0x20);
            let [x, z] = run.order.start().get().map(|at| units(at as i32));
            fly_at(run, add([x, 0, z], step(side, units(more.wrapping_add(8)))), cruise(run));
            let more = random_int(0xf);
            run.wake_in(more.wrapping_add(30));
            run.set_state(1);
            Outcome::Stay
        }
        _ => Outcome::EndAll,
    }
}

/// `Order.ticks` is for how long. With `Order.radius` an enemy seen that near ends the wait.
pub fn wait(run: &Run) -> Outcome {
    if run.radius() != 0 {
        if sees_enemy(run.unit, run.radius()) || run.ticks() <= 0 {
            return Outcome::End;
        }
        let more = random_int(30);
        let pause = more.wrapping_add(150);
        run.set_ticks(run.ticks().wrapping_sub(pause));
        run.wake_in(pause);
        return Outcome::Stay;
    }
    match run.state() {
        0 => {
            run.wake_in(run.ticks());
            Outcome::Next
        }
        1 => Outcome::End,
        _ => Outcome::EndAll,
    }
}

pub fn wait_for_attack(run: &Run) -> Outcome {
    if run.target().is_none() {
        return Outcome::End;
    }
    match run.state() {
        0 => {
            run.wait_on(on::TARGET_GONE | on::TARGET_HIT);
            Outcome::Next
        }
        1 => Outcome::End,
        _ => Outcome::EndAll,
    }
}
