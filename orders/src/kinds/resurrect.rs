//! The resurrection of a unit from its corpse, a feature.
use crate::block::{game, on, record_of, trait2, unit_type, Vec3};
use crate::effect;
use crate::event::{orders_dirty, Text, Voice};
use crate::hooks;
use crate::import::{
    cell_feature, create_unit, find_unit_type, game_type, map_cell_at, origin_cell_at, send_feature_reclaimed, Place, NET_GAME,
};
use crate::list::Making;
use crate::math::ftol;
use crate::order_type::{order_type, Mode, FEATURE_LIMIT};
use crate::run::{Outcome, Run};
use btm_abi::{Cell, Feature, Field, Record, Spot};

use super::reclaim::Site;
use super::{spray_from, wait_for_stance};

/// The unit type whose corpse a feature is: the one that the feature's name starts with, up to a `_`.
fn unit_type_of(feature: Feature) -> Option<u16> {
    const LONGEST: usize = 63;
    let mut name = [0; LONGEST + 1];
    for (to, index) in name[..LONGEST].iter_mut().zip(0..) {
        let byte = feature.name().item(index).get();
        if byte == 0 || byte == b'_' {
            break;
        }
        *to = byte;
    }
    find_unit_type(&name)
}

/// `Order.ticks` is the unit type, `Order.radius` how many ticks the work still takes.
pub fn resurrect(run: &Run) -> Outcome {
    let unit = run.unit;
    if run.state() == 6 {
        return help_new_unit(run);
    }
    if run.state() > 6 {
        return Outcome::EndAll;
    }
    let site = match Site::of(run, Text::ResurrectionFailed) {
        Ok(site) => site,
        Err(outcome) => return outcome,
    };
    match run.state() {
        0 => site.go_there(run, trait2::CAN_RESURRECT),
        1 => {
            if run.is_on(on::NO_ROUTE) {
                return Outcome::End;
            }
            site.start_work(run);
            Outcome::Next
        }
        2 => wait_for_stance(run, 0),
        3 => {
            let Some(built) = unit_type_of(site.feature) else {
                run.complain(Text::NoSuchCorpse);
                run.set_ticks(0);
                return Outcome::End;
            };
            run.speak(Voice::Working, Text::None);
            run.set_ticks(built as i32);
            let build_time = unit_type(built).build_time().get() as f64;
            let rate = (run.def.build_rate().get() / 30) as f64;
            run.set_radius(ftol(build_time * 0.3 / rate));
            Outcome::Next
        }
        4 => {
            if run.radius() == 0 {
                run.set_radius(-1);
                return Outcome::Next;
            }
            spray_from(unit, || site.bounds());
            run.busy_for(300);
            run.set_radius(run.radius().wrapping_sub(1));
            run.wake_in(1);
            Outcome::Stay
        }
        _ => raise(run),
    }
}

/// Puts the unit in the place of its corpse.
fn raise(run: &Run) -> Outcome {
    let unit = run.unit;
    let place: Field<Vec3> = run.order.pos();
    let built_type = run.ticks() as u16;
    if !hooks::can_build(unit, run.order, built_type) {
        run.complain(Text::None);
        return Outcome::End;
    }
    let raised = create_unit(unit, built_type, place);
    run.set_target(raised);
    let Some(raised) = raised else {
        run.complain(Text::NoMoreUnits);
        run.wake_in(300);
        return Outcome::Stay;
    };
    let origin = origin_cell_at(place);
    if cell_feature(origin) as u32 >= FEATURE_LIMIT as u32 {
        return Outcome::End;
    }
    effect::set_angles(raised, spot_of(origin).rotation().get());
    let under = map_cell_at(Place::from(place));
    effect::remove_feature(place_on_map(under.map_or(0, |cell| cell.addr())));
    if game_type() == NET_GAME {
        let [x, z] = place_on_map(origin.addr()).map(|at| at as i16 as i32);
        send_feature_reclaimed(unit, x, z);
    }
    effect::set_build_state(raised, 0.0, 1);
    orders_dirty(unit);
    Outcome::Next
}

/// Has the unit that was raised finished by the one that raised it.
fn help_new_unit(run: &Run) -> Outcome {
    run.speak(Voice::UnitComplete, Text::ResurrectionComplete);
    let target = run.target();
    let kind = order_type(Mode::Repair, run.unit, target, Place::NOWHERE);
    if kind != 0 {
        run.go_first(Making::numbered(kind).on(target));
    }
    Outcome::End
}

/// The spot of the feature whose first cell this is.
fn spot_of(cell: Cell) -> Spot {
    let first = record_of(game().spot_pool().spots().get());
    // SAFETY: the cell of a feature that stands has the number of its spot.
    unsafe { Spot::at(first.addr().wrapping_add(Spot::SIZE.wrapping_mul(cell.spot().get() as u32))) }
}

/// The column and the row of the cell at an address.
fn place_on_map(cell: u32) -> [i32; 2] {
    let number = (cell.wrapping_sub(record_of(game().cells().get()).addr()) / Cell::SIZE) as i32;
    let width = game().width().get();
    [number.checked_rem(width).unwrap_or(0), number.checked_div(width).unwrap_or(0)]
}
