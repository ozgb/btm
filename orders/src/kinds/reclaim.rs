//! The reclaims of features and of units.
use crate::block::{def, def_can, is_mobile, on, or_block_start, trait2, Cell2};
use crate::effect::{self, Damage};
use crate::event::{reverse_spray, Bounds, Text, Voice};
use crate::goal::{approach_cells, approach_unit, attach, path_to, take_off};
use crate::hooks;
use crate::import::{can_reclaim, feature_at, ground_height, linked_unit, nano_point, random_int};
use crate::math::ftol;
use crate::order_type::{feature_kind, is_reclaimable};
use crate::run::{Outcome, Run};
use crate::vector::{centre_of, corner_of, distance_squared, units, ZERO};
use btm_abi::{Feature, Unit};

use super::ground_move::snap_place;
use super::{start_building, stop_building, target_box, wait_for_stance};

/// A feature with its place on the map.
pub struct Site {
    pub feature: Feature,
    pub cell: Cell2,
    pub size: Cell2,
}

impl Site {
    /// The feature at the order's place, or for one that is of no use the end of the order. With none the unit says so.
    pub fn of(run: &Run, complaint: Text) -> Result<Self, Outcome> {
        let Some((number, cell, size)) = feature_at(run.order.pos()) else {
            run.complain(complaint);
            return Err(Outcome::End);
        };
        let feature = feature_kind(number);
        if is_reclaimable(feature) {
            Ok(Site { feature, cell, size })
        } else {
            Err(Outcome::End)
        }
    }

    /// Goes to the feature's edge, for a unit that can do this work.
    pub fn go_there(&self, run: &Run, needed: u32) -> Outcome {
        if !is_mobile(run.unit) || !def_can(run.def, needed) {
            return Outcome::EndAll;
        }
        approach_cells(run, &self.cell, &self.size);
        run.wait_on(on::MOVED);
        Outcome::Next
    }

    /// Turns to a point at some height of the feature and starts the unit's script.
    pub fn start_work(&self, run: &Run) {
        let [x, _, z] = centre_of(self.cell, self.size, ZERO);
        let above = random_int(self.feature.height().get() as i32);
        let ground = ground_height((&[x, 0, z]).into());
        start_building(run, [x, units(above.wrapping_add(ground)), z]);
    }

    pub fn bounds(&self) -> Bounds {
        let mut low = corner_of(self.cell);
        low[1] = units(ground_height((&low).into()));
        let footprint = self.feature.footprint().get().map(i32::from);
        let size = [footprint[0] << 20, units(self.feature.height().get() as i32), footprint[1] << 20];
        Bounds { low, high: crate::vector::add(low, size) }
    }

    /// How many ticks it takes to take the feature in, on top of `least`.
    fn work(&self, least: f64) -> i32 {
        ftol(least + (self.feature.energy().get() as f64 + self.feature.metal().get() as f64) * 0.5)
    }

    fn spray_twice(&self, run: &Run) {
        let to = nano_point(run.unit);
        let bounds = self.bounds();
        reverse_spray(bounds, to);
        reverse_spray(bounds, to);
    }
}

/// How many ticks a run of the work is for.
const PULSE: i32 = 2;

/// `Order.ticks` is how many ticks the work still takes.
pub fn reclaim(run: &Run) -> Outcome {
    const LAST_TICKS: i32 = 15;
    let site = match Site::of(run, Text::ReclamationFailed) {
        Ok(site) => site,
        Err(outcome) => return outcome,
    };
    let state = run.state();
    match state {
        0 => site.go_there(run, trait2::CAN_RECLAIM),
        1 => {
            if run.is_on(on::NO_ROUTE) {
                return Outcome::End;
            }
            site.start_work(run);
            run.set_ticks(site.work(15.0));
            Outcome::Next
        }
        2 => wait_for_stance(run, 0),
        3 | 4 => {
            let left = run.ticks().wrapping_sub(PULSE);
            if state == 3 {
                run.speak(Voice::Working, Text::None);
            }
            if left > 0 {
                run.busy_for(300);
                if left > LAST_TICKS {
                    site.spray_twice(run);
                }
            }
            run.set_ticks(left);
            run.wake_in(PULSE);
            if left > 0 {
                Outcome::Stay
            } else {
                Outcome::Next
            }
        }
        5 => take_in(run),
        _ => Outcome::EndAll,
    }
}

fn take_in(run: &Run) -> Outcome {
    effect::reclaim_feature(run.unit, run.pos());
    Outcome::End
}

/// `Order.ticks` is how many ticks the work still takes.
pub fn vtol_reclaim(run: &Run) -> Outcome {
    const LAST_TICKS: i32 = 30;
    let site = match Site::of(run, Text::ReclamationFailed) {
        Ok(site) => site,
        Err(outcome) => return outcome,
    };
    match run.state() {
        0 => {
            if !run.can_fly() || !def_can(run.def, trait2::CAN_RECLAIM) {
                return Outcome::EndAll;
            }
            run.announce(Text::Reclaiming);
            take_off(run);
            Outcome::Next
        }
        1 => {
            attach(run, path_to(run, run.pos()));
            run.wait_on(on::MOVED);
            Outcome::Next
        }
        2 => {
            if run.is_on(on::NO_ROUTE) {
                return Outcome::End;
            }
            run.set_ticks(site.work(30.0));
            run.speak(Voice::Working, Text::None);
            Outcome::Next
        }
        3 => {
            run.wake_in(PULSE);
            let left = run.ticks().wrapping_sub(PULSE);
            run.set_ticks(left);
            if left <= 0 {
                return Outcome::Next;
            }
            run.busy_for(300);
            if left > LAST_TICKS {
                site.spray_twice(run);
            }
            Outcome::Stay
        }
        4 => take_in(run),
        _ => Outcome::EndAll,
    }
}

/// For how many ticks of work one pulse of damage stands.
const DAMAGE_TICKS: i32 = 15;

/// The damage that a builder does to a unit in a pulse.
fn pulse_damage(builder: Unit, target: Unit) -> i32 {
    const LEAST_COST: f64 = 10.0;
    let target_def = def(target);
    let metal = target_def.metal_cost().get() as f64;
    let cost = if metal > LEAST_COST { metal } else { LEAST_COST };
    let factor = hooks::reclaim_factor(builder);
    let work = (def(builder).build_rate().get() as i32)
        .wrapping_mul(factor)
        .wrapping_mul(target_def.max_health().get() as i32)
        .wrapping_mul(DAMAGE_TICKS);
    ftol(work as u32 as f64 / (cost * 300.0)).max(1)
}

/// Does the pulse of damage in `Order.ticks` when `Order.radius` has counted enough ticks.
fn damage_in_time(run: &Run, target: Unit) {
    if run.radius() >= DAMAGE_TICKS {
        effect::damage(target, run.unit, run.ticks(), Damage::Reclaim);
        run.set_radius(0);
    }
}

pub fn reclaim_unit(run: &Run) -> Outcome {
    let unit = run.unit;
    let Some(target) = linked_unit(run.order).filter(|_| !run.is_on(on::TARGET_LOST)) else {
        return Outcome::End;
    };
    match run.state() {
        0 => {
            if !is_mobile(unit) || !def_can(run.def, trait2::CAN_RECLAIM) {
                run.complain(Text::ReclamationFailed);
                return Outcome::EndAll;
            }
            if !can_reclaim(unit, target) {
                run.complain(Text::CannotBeReclaimed);
                run.complain(Text::ReclamationFailed);
                return Outcome::End;
            }
            run.announce(Text::Reclaiming);
            hooks::claim_for_work(run);
            Outcome::Next
        }
        1 => {
            if run.is_on(on::REACHED) {
                return Outcome::Next;
            }
            approach_unit(run, target);
            run.also_on(on::TARGET_LOST | on::MOVED);
            run.wake_in(15);
            run.set_ticks(pulse_damage(unit, target));
            run.set_radius(0);
            Outcome::Stay
        }
        2 => {
            if run.is_on(on::NO_ROUTE) {
                return Outcome::Repeat;
            }
            start_building(run, target.pos().get());
            Outcome::Next
        }
        3 => wait_for_stance(run, on::TARGET_LOST),
        4 => {
            run.speak(Voice::Working, Text::None);
            Outcome::Next
        }
        5 => {
            let reach = (run.def.build_range().get() as i32).wrapping_add(def(target).model_radius().get() as i32);
            if !is_near(unit, target, reach) || !can_reclaim(unit, target) {
                stop_building(run);
                run.wake_in(15);
                return Outcome::Restart;
            }
            damage_in_time(run, target);
            run.busy_for(900);
            let to = nano_point(unit);
            // The damage may have ended the target.
            reverse_spray(target_box(or_block_start(linked_unit(run.order))), to);
            work_on(run);
            Outcome::Stay
        }
        _ => Outcome::EndAll,
    }
}

fn is_near(unit: Unit, target: Unit, reach: i32) -> bool {
    distance_squared(unit.pos().get(), target.pos().get()) <= reach.wrapping_mul(reach)
}

fn work_on(run: &Run) {
    run.wake_in(PULSE);
    run.set_radius(run.radius().wrapping_add(PULSE));
}

pub fn vtol_reclaim_unit(run: &Run) -> Outcome {
    let unit = run.unit;
    let Some(target) = run.target().filter(|_| !run.is_on(on::TARGET_LOST)) else {
        return Outcome::End;
    };
    match run.state() {
        0 => {
            if !run.can_fly() {
                return Outcome::EndAll;
            }
            if !def_can(run.def, trait2::CAN_RECLAIM) {
                run.complain(Text::ReclamationFailed);
                return Outcome::EndAll;
            }
            if !can_reclaim(unit, target) {
                run.complain(Text::CannotBeReclaimed);
                return Outcome::End;
            }
            run.announce(Text::Reclaiming);
            take_off(run);
            Outcome::Next
        }
        1 => {
            run.set_ticks(pulse_damage(unit, target));
            run.set_radius(0);
            snap_place(run);
            attach(run, path_to(run, target.pos().get()));
            run.also_on(on::TARGET_LOST | on::MOVED);
            run.speak(Voice::Working, Text::None);
            Outcome::Next
        }
        2 => {
            if run.is_on(on::NO_ROUTE) {
                return Outcome::Repeat;
            }
            run.also_on(on::TARGET_LOST);
            if !is_near(unit, target, run.def.build_range().get() as i32) || !can_reclaim(unit, target) {
                run.wake_in(30);
                return Outcome::Restart;
            }
            damage_in_time(run, target);
            let to = nano_point(unit);
            reverse_spray(target_box(target), to);
            work_on(run);
            Outcome::Stay
        }
        _ => Outcome::EndAll,
    }
}
