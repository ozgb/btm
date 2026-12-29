//! The repairs of units.
use crate::block::{def, def_has, flag, is_built, is_mobile, is_repaired, mode, on, or_block_start, record_of, trait1};
use crate::effect::{self, ALL_WEAPONS};
use crate::event::{Text, Voice};
use crate::goal::{approach_unit, cruise, fly_at, is_out_of_build_range, is_past_leash, take_off};
use crate::hooks;
use crate::import::{add_repair_progress, can_repair, linked_unit, random_int};
use crate::run::{Outcome, Run};
use btm_abi::Unit;

use super::{amount_of, build_amount, is_moving, spray_from, start_building, stop_building, target_box, wait_for_stance};

fn say_repaired(run: &Run) -> Outcome {
    run.speak(Voice::Repair, Text::UnitRepaired);
    Outcome::End
}

fn repair_again(run: &Run) -> Outcome {
    run.wake_in(1);
    run.also_on(on::TARGET_GONE);
    Outcome::Stay
}

pub fn repair_unit(run: &Run) -> Outcome {
    let unit = run.unit;
    let Some(target) = run.target() else {
        run.complain(Text::RepairsUnsuccessful);
        return Outcome::End;
    };
    if is_past_leash(run) {
        return Outcome::End;
    }
    if mode(target) != flag::ON_GROUND {
        run.complain(Text::RepairsUnsuccessful);
        return Outcome::End;
    }
    match run.state() {
        0 => {
            if !is_mobile(unit) || !def_has(run.def, trait1::BUILDER) || !is_built(target) {
                return Outcome::EndAll;
            }
            run.announce(Text::Repairing);
            Outcome::Next
        }
        1 => {
            if run.is_on(on::NO_ROUTE) {
                return Outcome::End;
            }
            let pos = target.pos().get();
            if is_out_of_build_range(run, pos, target.footprint().get()) {
                approach_unit(run, target);
                let more = random_int(30);
                run.wake_in(more.wrapping_add(30));
                run.also_on(on::MOVED | on::TARGET_GONE);
                return Outcome::Stay;
            }
            hooks::claim_for_work(run);
            start_building(run, pos);
            Outcome::Next
        }
        2 => wait_for_stance(run, on::TARGET_GONE),
        3 => {
            if is_repaired(target) {
                return Outcome::Next;
            }
            if is_moving(target) {
                stop_building(run);
                run.wake_in(15);
                return Outcome::Restart;
            }
            run.busy_for(150);
            if add_repair_progress(unit, target, build_amount(run)) {
                spray_from(unit, || target_box(target));
            }
            repair_again(run)
        }
        4 => say_repaired(run),
        _ => Outcome::EndAll,
    }
}

/// Whether the unit is switched on.
fn is_active(unit: Unit) -> bool {
    unit.activate_flags().get() & 1 != 0
}

/// Has a base repair a unit on it.
pub fn repair_unit_no_move(run: &Run) -> Outcome {
    let unit = run.unit;
    let Some(target) = linked_unit(run.order) else {
        run.complain(Text::RepairsUnsuccessful);
        return Outcome::End;
    };
    match run.state() {
        0 => {
            if !def_has(run.def, trait1::BUILDER) {
                return Outcome::EndAll;
            }
            if !is_built(target) || !is_active(unit) {
                return Outcome::End;
            }
            hooks::claim_for_work(run);
            Outcome::Next
        }
        1 => {
            if is_repaired(target) || is_moving(target) {
                return Outcome::Next;
            }
            run.busy_for(150);
            if add_repair_progress(unit, target, build_amount(run)) {
                spray_from(unit, || target_box(or_block_start(linked_unit(run.order))));
            }
            repair_again(run)
        }
        2 => say_repaired(run),
        _ => Outcome::EndAll,
    }
}

/// Has a unit on a base be repaired by it, which is the order's target.
pub fn self_repair(run: &Run) -> Outcome {
    let unit = run.unit;
    let Some(base) = run.target() else {
        run.complain(Text::RepairAborted);
        return Outcome::End;
    };
    match run.state() {
        0 => {
            if !def_has(def(base), trait1::BUILDER) {
                return Outcome::EndAll;
            }
            if !is_built(base) || !is_active(unit) {
                return Outcome::End;
            }
            effect::claim(unit, ALL_WEAPONS);
            Outcome::Next
        }
        1 => {
            if is_repaired(unit) {
                return Outcome::Next;
            }
            run.busy_for(150);
            if add_repair_progress(base, unit, amount_of(def(base))) {
                spray_from(base, || target_box(unit));
            }
            repair_again(run)
        }
        2 => say_repaired(run),
        _ => Outcome::EndAll,
    }
}

pub fn vtol_get_repaired(run: &Run) -> Outcome {
    if run.target().is_none() {
        run.complain(Text::RepairAborted);
        return Outcome::End;
    }
    match run.state() {
        0 => {
            if is_repaired(run.unit) {
                return Outcome::Next;
            }
            run.wake_in(30);
            run.also_on(on::TARGET_GONE);
            Outcome::Stay
        }
        1 => say_repaired(run),
        _ => Outcome::EndAll,
    }
}

pub fn vtol_repair_unit(run: &Run) -> Outcome {
    let unit = run.unit;
    let Some(target) = run.target() else {
        run.complain(Text::RepairsUnsuccessful);
        return Outcome::End;
    };
    if is_past_leash(run) {
        return Outcome::End;
    }
    if mode(target) != flag::ON_GROUND {
        run.complain(Text::RepairsUnsuccessful);
        return Outcome::End;
    }
    run.order.pos().set(target.pos().get());
    match run.state() {
        0 => {
            if !run.can_fly() {
                return Outcome::EndAll;
            }
            if !can_repair(unit, Some(target)) {
                run.complain(Text::RepairMissionFailed);
                return Outcome::End;
            }
            run.announce(Text::Repairing);
            take_off(run);
            Outcome::Next
        }
        1 => {
            fly_at(run, run.pos(), cruise(run));
            run.wait_on(on::MOVED | on::TARGET_GONE);
            Outcome::Next
        }
        2 => {
            if run.is_on(on::NO_ROUTE) {
                return Outcome::End;
            }
            if is_moving(target) {
                run.wake_in(15);
                return Outcome::Restart;
            }
            if is_repaired(target) {
                return Outcome::Next;
            }
            effect::repair(target, unit, build_amount(run));
            spray_from(record_of(run.order.unit().get()), || target_box(target));
            repair_again(run)
        }
        3 => say_repaired(run),
        _ => Outcome::EndAll,
    }
}
