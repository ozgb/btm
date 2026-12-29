//! The attacks of units on the ground.
use crate::block::{
    flag, is_aircraft, is_mobile, on, record_at, all_units, trait2, def_can, unit_has, Vec3,
};
use crate::effect::{self, target_pos, target_unit, ALL_WEAPONS};
use crate::event::{Text, Voice};
use crate::goal::{approach, approach_ring, is_past_leash, release};
use crate::import::{choose_weapon, random_int, weapon_can_reach, weapon_range, Place};
use crate::list::{change_kind, Making};
use crate::math::{scaled_cosine, scaled_sine};
use crate::order_type::{order_type, Mode};
use crate::otable::Kind;
use crate::run::{Outcome, Run};
use crate::vector::{distance_squared, heading, units};
use btm_abi::Unit;

/// The number of the weapon of the disintegrator, which only an order fires.
const COMMAND_WEAPON: i32 = 2;

/// `Order.ticks` is the weapon, `Order.radius` how the unit came nearer the last time.
pub fn chase(run: &Run) -> Outcome {
    let unit = run.unit;
    let weapon = run.ticks();
    let Some(target) = run.target() else {
        return Outcome::End;
    };
    if run.is_on(on::AIM_11 | on::TARGET_LOST) || is_past_leash(run) {
        return Outcome::End;
    }
    let reaches = || weapon_can_reach(unit, Some(target), weapon);
    let aim = || {
        effect::claim(unit, 0);
        effect::claim(unit, 2);
        target_unit(unit, weapon as u32, Some(target));
    };
    match run.state() {
        0 => {
            if !is_mobile(unit) || is_aircraft(run.def) || !unit_has(unit, flag::ARMED) {
                return Outcome::EndAll;
            }
            run.announce(Text::None);
            if weapon == 0 {
                run.set_ticks(choose_weapon(unit));
            }
            run.order.pos().set(unit.pos().get());
            run.set_radius(0);
            Outcome::Next
        }
        1 => {
            release(run);
            if run.is_on(on::AIM_12 | on::AIM_13) || !reaches() {
                return Outcome::Next;
            }
            aim();
            run.wait_on(on::TARGET_LOST | on::AIM_11 | on::AIM_12 | on::AIM_13);
            Outcome::Stay
        }
        2 => come_nearer(run, target, weapon_range(unit, weapon)),
        3 => {
            if run.is_on(on::MOVED | on::AIM_14) {
                run.set_state(1);
                return Outcome::Stay;
            }
            if reaches() {
                aim();
                run.wait_on(on::TARGET_LOST | on::MOVED | on::AIM_11 | on::AIM_14);
            } else {
                effect::release(unit);
                run.wait_on(on::TARGET_LOST | on::MOVED);
            }
            run.wake_in(30);
            Outcome::Stay
        }
        _ => Outcome::EndAll,
    }
}

/// Goes to the target in one way after another.
fn come_nearer(run: &Run, target: Unit, range: i32) -> Outcome {
    /// More than this above or below the target, going around it is no use.
    const LEVEL: i32 = 0x8_0000;
    let to = target.pos().get();
    let from = run.unit.pos().get();
    match run.radius() {
        0 => {
            approach(run, to, range);
            run.set_radius(1);
        }
        1..=4 if from[1].wrapping_sub(to[1]).wrapping_abs() <= LEVEL => {
            let more = random_int(0x8000);
            let way = heading(to, from).wrapping_add(more).wrapping_sub(0x4000);
            let aside: Vec3 = [scaled_sine(way, units(range)), 0, scaled_cosine(way, units(range))];
            approach(run, crate::vector::sub(to, aside), range / 4);
        }
        1..=5 => {
            approach(run, to, range / 2);
            run.set_radius(6);
        }
        6 => {
            approach(run, to, 0);
            run.set_radius(7);
        }
        7 => {
            approach_ring(run, to, range, range / 2);
            run.set_radius(8);
        }
        8 => {
            approach_ring(run, to, range.wrapping_mul(2), range);
            run.set_radius(0);
        }
        _ => return Outcome::EndAll,
    }
    Outcome::Next
}

/// Has the unit destroy itself at once.
pub fn self_destruct_now() -> Making {
    Making::new(Kind::SelfDestruct).ticks(1)
}

pub fn kamikaze(run: &Run) -> Outcome {
    const NEAREST: i32 = 16;
    if run.is_on(on::TARGET_LOST) {
        return Outcome::End;
    }
    if let Some(target) = run.target() {
        run.order.pos().set(target.pos().get());
    }
    match run.state() {
        0 => {
            if !run.unit.carrier().get().is_null() {
                return Outcome::EndAll;
            }
            run.announce(Text::None);
            approach(run, run.pos(), NEAREST.max(run.def.kamikaze_distance().get() as i32));
            run.wake_in(60);
            run.also_on(on::MOVED);
            Outcome::Next
        }
        1 => {
            if run.is_on(on::REACHED) {
                run.speak(Voice::Arrived, Text::None);
                run.go_first(self_destruct_now());
                Outcome::End
            } else if run.is_on(on::NO_ROUTE) {
                Outcome::End
            } else {
                run.set_state(0);
                Outcome::Stay
            }
        }
        _ => Outcome::EndAll,
    }
}

pub fn no_move(run: &Run) -> Outcome {
    let target = run.target();
    if target.is_none() || run.is_on(on::TARGET_LOST | on::AIM_11) {
        return Outcome::End;
    }
    match run.state() {
        0 => {
            run.announce(Text::None);
            Outcome::Next
        }
        1 => {
            effect::claim(run.unit, 0);
            target_unit(run.unit, 0, target);
            run.wait_on(on::TARGET_LOST | on::AIM_11 | on::AIM_12);
            Outcome::Next
        }
        2 => {
            effect::release(run.unit);
            Outcome::Repeat
        }
        _ => Outcome::EndAll,
    }
}

/// Becomes the attack of the unit's type, with the command weapon.
pub fn special(run: &Run) -> Outcome {
    change_kind(run.order, order_type(Mode::Attack, run.unit, run.target(), Place::NOWHERE));
    run.set_ticks(COMMAND_WEAPON);
    Outcome::Stay
}

/// Attacks an enemy of the unit type in `Order.ticks`, rather one near.
pub fn unit_type(run: &Run) -> Outcome {
    let unit = run.unit;
    match run.state() {
        0 => {
            if !def_can(run.def, trait2::CAN_ATTACK) {
                return Outcome::EndAll;
            }
            let more = random_int(90);
            run.wake_in(more.wrapping_add(1));
            Outcome::Next
        }
        1 => {
            let wanted = run.ticks() as u32;
            let own = crate::block::owner(unit);
            let mut best = None;
            let mut best_score = i32::MAX;
            // The pool's first record is no unit's.
            for other in all_units().skip(1) {
                if other.def_index().get() as u32 != wanted || crate::block::is_allied(own, record_at(other.player().get()).index().get()) {
                    continue;
                }
                let far = distance_squared(other.pos().get(), unit.pos().get());
                let score = far.wrapping_sub(random_int(far >> 1));
                if score <= best_score {
                    best_score = score;
                    best = Some(other);
                }
            }
            let Some(target) = best else {
                return Outcome::End;
            };
            let kind = order_type(Mode::Attack, unit, best, Place::NOWHERE);
            run.go_first(Making::numbered(kind).on(target));
            Outcome::Restart
        }
        _ => Outcome::EndAll,
    }
}

/// Fires at a place. `Order.ticks` is the weapon, `Order.radius` how near the unit goes.
pub fn suppress(run: &Run) -> Outcome {
    let unit = run.unit;
    if run.is_on(on::AIM_11) {
        return Outcome::End;
    }
    let weapon = run.ticks() & 0xff;
    match run.state() {
        0 => {
            if is_aircraft(run.def) {
                return Outcome::End;
            }
            run.announce(Text::None);
            run.set_radius(weapon_range(unit, weapon));
            Outcome::Next
        }
        1 => {
            if run.ticks() == COMMAND_WEAPON {
                effect::claim(unit, ALL_WEAPONS);
                target_pos(unit, COMMAND_WEAPON as u32, run.pos());
            } else {
                effect::claim(unit, 0);
                effect::claim(unit, 1);
                target_pos(unit, 0, run.pos());
                target_pos(unit, 1, run.pos());
            }
            run.wait_on(on::AIM_10 | on::AIM_11 | on::AIM_12);
            Outcome::Next
        }
        2 => {
            let is_done = !is_mobile(unit) || run.radius() <= 0;
            effect::release(unit);
            if run.is_on(on::AIM_10) {
                run.set_state(1);
                return Outcome::ToBack;
            }
            if is_done {
                return Outcome::Repeat;
            }
            approach(run, run.pos(), run.radius());
            let range = weapon_range(unit, weapon);
            let nearer = random_int(range / 3);
            run.wait_on(on::MOVED);
            run.set_radius(run.radius().wrapping_sub(nearer));
            run.set_state(1);
            Outcome::Stay
        }
        _ => Outcome::EndAll,
    }
}
