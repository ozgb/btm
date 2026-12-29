//! The capture of a unit.
use crate::block::{def, def_can, game, is_built, is_mobile, on, owner, trait2};
use crate::effect;
use crate::event::{reverse_spray, Text, Voice};
use crate::goal::{approach_unit, is_out_of_build_range};
use crate::hooks;
use crate::import::{linked_unit, nano_point};
use crate::math::ftol;
use crate::run::{Outcome, Run};
use btm_abi::{PlayerId, Unit};

use super::{is_moving, start_building, stop_building, target_box, wait_for_stance};

/// How many ticks the capture of a unit takes: for longer the more it costs, the healthier it is and the more it has killed.
fn capture_time(unit: Unit) -> i32 {
    const LONGEST: i32 = 1800;
    let def = def(unit);
    let energy = (def.energy_cost().get() * 30.0) as f64;
    let metal = (def.metal_cost().get() * 30.0) as f64;
    let by_cost = ftol(energy / 2000.0 + metal / 140.0 + 150.0).min(LONGEST);
    let most = def.max_health().get();
    let health = unit.health().get() as u32;
    let by_health = health.wrapping_add(most).wrapping_mul(by_cost as u32).checked_div(most.wrapping_mul(2)).unwrap_or(0);
    let level = hooks::capture_level(unit);
    (level + 10).wrapping_mul(by_health as i32).wrapping_mul(10) / 100
}

/// `Order.ticks` is for how long the unit has worked, `Order.radius` for how long it must.
pub fn capture(run: &Run) -> Outcome {
    const PULSE: i32 = 2;
    let unit = run.unit;
    let target = linked_unit(run.order).filter(|_| !run.is_on(on::TARGET_LOST));
    let Some(target) = target else {
        run.complain(Text::CaptureFailed);
        return Outcome::End;
    };
    match run.state() {
        0 => {
            if !is_mobile(unit) || !def_can(run.def, trait2::CAN_CAPTURE) {
                return Outcome::EndAll;
            }
            if def_can(def(target), trait2::CAN_CAPTURE) {
                run.complain(Text::CannotBeCaptured);
                return Outcome::End;
            }
            if !is_built(target) {
                run.complain(Text::CloudOfVapor);
                return Outcome::End;
            }
            run.announce(Text::Capturing);
            hooks::claim_for_work(run);
            approach_unit(run, target);
            run.set_radius(capture_time(target));
            run.wait_on(on::TARGET_LOST | on::MOVED);
            Outcome::Next
        }
        1 => {
            if run.is_on(on::NO_ROUTE) {
                return Outcome::End;
            }
            let pos = target.pos().get();
            if is_out_of_build_range(run, pos, target.footprint().get()) {
                return Outcome::Restart;
            }
            start_building(run, pos);
            Outcome::Next
        }
        2 => wait_for_stance(run, on::TARGET_LOST),
        3 => {
            run.speak(Voice::Working, Text::None);
            Outcome::Next
        }
        4 => {
            if is_mobile(target) && is_moving(target) {
                stop_building(run);
                run.wake_in(30);
                return Outcome::Restart;
            }
            if run.ticks() >= run.radius() {
                return Outcome::Next;
            }
            let to = nano_point(unit);
            reverse_spray(target_box(target), to);
            run.busy_for(900);
            run.set_ticks(run.ticks().wrapping_add(PULSE));
            run.wake_in(PULSE);
            Outcome::Stay
        }
        5 => {
            let player = game().player_id(owner(unit)).map_or(PlayerId::COUNT as u32, |player| player.get() as u32);
            effect::give_unit(target, player);
            run.speak(Voice::Capture, Text::None);
            Outcome::End
        }
        _ => Outcome::EndAll,
    }
}
