//! The moves to a place.
use crate::block::{is_aircraft, is_mobile, on};
use crate::effect;
use crate::event::{Text, Voice};
use crate::goal::{approach, approach_cells, attach, path_to, take_off};
use crate::list::change_kind;
use crate::otable::Kind;
use crate::run::{Outcome, Run};
use crate::vector::snap;

/// `Order.ticks` is how much further off than usual the unit may stop.
pub fn move_ground(run: &Run) -> Outcome {
    match run.state() {
        0 => {
            if !run.unit.carrier().get().is_null() {
                return Outcome::EndAll;
            }
            run.announce(Text::None);
            approach(run, run.pos(), run.ticks().wrapping_add(4));
            run.wait_on(on::MOVED);
            Outcome::Next
        }
        1 => {
            if !run.is_on(on::REACHED) {
                return Outcome::Repeat;
            }
            run.speak(Voice::Arrived, Text::None);
            Outcome::End
        }
        _ => Outcome::EndAll,
    }
}

/// Has a new unit move clear of its builder.
pub fn park(run: &Run) -> Outcome {
    let unit = run.unit;
    match run.state() {
        0 => {
            if !is_mobile(unit) {
                return Outcome::EndAll;
            }
            if is_aircraft(run.def) {
                run.order.pos().set(unit.pos().get());
                change_kind(run.order, Kind::VtolMove.number());
                return Outcome::Restart;
            }
            let mut size = unit.footprint().get()[0] as i32;
            if run.def.min_water_depth().get() >= 0 {
                size += 3;
            }
            let [x, _, z] = unit.pos().get().map(|at| (at as u32 >> 20) as i32);
            let cell = [(x - size * 4) as i16, (z - size * 3) as i16];
            approach_cells(run, &cell, &[(size * 8) as i16, (size * 6) as i16]);
            run.wait_on(on::MOVED);
            Outcome::Next
        }
        1 => {
            if run.is_on(on::REACHED) || !run.is_last() {
                return Outcome::End;
            }
            run.wake_in(30);
            Outcome::Restart
        }
        _ => Outcome::EndAll,
    }
}

pub fn vtol_move(run: &Run) -> Outcome {
    match run.state() {
        0 => {
            if !run.can_fly() {
                return Outcome::EndAll;
            }
            take_off(run);
            Outcome::Next
        }
        1 => {
            run.announce(Text::None);
            effect::release(run.unit);
            snap_place(run);
            attach(run, path_to(run, run.pos()));
            run.wait_on(on::MOVED);
            Outcome::Next
        }
        2 => {
            if run.is_last() {
                run.speak(Voice::Arrived, Text::None);
            }
            Outcome::End
        }
        _ => Outcome::EndAll,
    }
}

/// Moves the order's place to where the unit's cells are.
pub fn snap_place(run: &Run) {
    let footprint = run.unit.footprint().get();
    run.order.pos().update(|pos| snap(pos, footprint));
}
