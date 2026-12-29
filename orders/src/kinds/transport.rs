//! The loading and unloading of units.
use crate::block::{
    all_units, def, def_can, def_has, follow, is_mobile, on, or_block_start, record_of, reference, same, sea_level, trait1, trait2, Vec3,
};
use crate::effect::{self, attach_to_piece, end_transport, transport_script, ALL_WEAPONS};
use crate::event::{self, Text, Voice};
use crate::goal::{approach, attach, cruise, fly_at, path_to, release, take_off};
use crate::import::{
    can_place_unit, new_path_order_to_piece, new_path_order_to_unit, piece_offset, query_script, send_script_call_by_name,
};
use crate::math::ftol;
use crate::run::{Outcome, Run};
use crate::vector::{add, cell_of, sub, units, whole};
use btm_abi::Unit;

use super::{model_box, wait_for_script};

/// How often a transport on the ground tries.
const MOST_TRIES: i32 = 3;

pub fn be_carried(run: &Run) -> Outcome {
    if run.unit.carrier().get().is_null() {
        return Outcome::End;
    }
    match run.state() {
        0 => {
            effect::claim(run.unit, ALL_WEAPONS);
            Outcome::Next
        }
        1 => {
            run.wake_in(10);
            Outcome::Stay
        }
        _ => Outcome::EndAll,
    }
}

/// Whether the unit is wider than what the transport carries.
fn is_too_wide(run: &Run, cargo: Unit) -> bool {
    cargo.footprint().get()[0] as i32 > run.def.capacity().get() as i32
}

/// Starts a script of the transport for one more try.
fn try_script(run: &Run, start: impl FnOnce()) -> Outcome {
    start();
    run.set_ticks(run.ticks().wrapping_add(1));
    run.wake_in(15);
    Outcome::Next
}

/// `Order.ticks` counts the tries.
pub fn ground_pickup(run: &Run) -> Outcome {
    let unit = run.unit;
    let Some(cargo) = run.target().filter(|_| !run.is_on(on::TARGET_GONE)) else {
        run.complain(Text::TransportMissionFailed);
        return Outcome::End;
    };
    match run.state() {
        0 => {
            if !is_mobile(unit) || !def_can(run.def, trait2::CAN_LOAD) {
                return Outcome::EndAll;
            }
            if is_too_wide(run, cargo) {
                run.complain(Text::TooLargeToTransport);
                return Outcome::End;
            }
            run.announce(Text::LoadingUnit);
            Outcome::Next
        }
        1 | 3 => wait_for_script(run, on::TARGET_GONE),
        2 => try_script(run, || {
            transport_script(unit, c"TransportPickup", [cargo.id().get() as u32, 0]);
            run.speak(Voice::Load, Text::None);
        }),
        4 => {
            if !cargo.carrier().get().is_null() {
                return Outcome::End;
            }
            if run.ticks() >= MOST_TRIES {
                return Outcome::Repeat;
            }
            approach(run, cargo.pos().get(), 0);
            run.wait_on(on::MOVED | on::TARGET_GONE);
            Outcome::Next
        }
        5 => {
            release(run);
            Outcome::Restart
        }
        _ => Outcome::EndAll,
    }
}

/// `Order.ticks` counts the tries.
pub fn ground_unload(run: &Run) -> Outcome {
    let unit = run.unit;
    if run.is_on(on::TARGET_GONE) {
        run.complain(Text::UnloadingNonOptimally);
        return Outcome::End;
    }
    match run.state() {
        0 => {
            if !is_mobile(unit) || !def_can(run.def, trait2::CAN_LOAD) {
                return Outcome::EndAll;
            }
            run.set_target(follow(unit.cargo().get()));
            let Some(cargo) = run.target() else {
                return Outcome::End;
            };
            run.announce(Text::Unloading);
            let [x, _, z] = run.pos();
            let place = (x as u32 & 0xffff_0000).wrapping_add(whole(z) as u32);
            try_script(run, || transport_script(unit, c"TransportDrop", [cargo.id().get() as u32, place]))
        }
        1 => wait_for_script(run, on::TARGET_GONE),
        2 => {
            let carrier = record_of(or_block_start(run.target()).carrier().get());
            if !same(carrier, unit) {
                run.speak(Voice::Unload, Text::None);
                return Outcome::End;
            }
            if run.ticks() >= MOST_TRIES {
                return Outcome::Repeat;
            }
            let height = run.def.model_height().get() as f64;
            let radius = if def_has(run.def, trait1::CAN_HOVER) { ftol(height * 1.5) } else { 0 };
            approach(run, run.pos(), radius);
            run.wait_on(on::MOVED | on::TARGET_GONE);
            Outcome::Next
        }
        3 => Outcome::Restart,
        _ => Outcome::EndAll,
    }
}

/// `Order.ticks` is the piece that takes the cargo.
pub fn vtol_pickup(run: &Run) -> Outcome {
    let unit = run.unit;
    let Some(cargo) = run.target().filter(|_| !run.is_on(on::TARGET_LOST | on::NO_ROUTE)) else {
        run.complain(Text::TransportMissionFailed);
        return Outcome::End;
    };
    let top = def(cargo).model_max().item(1).get();
    if top.wrapping_add(cargo.pos().item(1).get()) <= units(sea_level()) {
        run.complain(Text::TransportMissionFailed);
        return Outcome::End;
    }
    if !unit.cargo().get().is_null() {
        return Outcome::End;
    }
    match run.state() {
        0 => {
            if !run.can_fly() {
                return Outcome::EndAll;
            }
            if is_too_wide(run, cargo) {
                run.complain(Text::TooHeavyToTransport);
                return Outcome::End;
            }
            run.announce(Text::Loading);
            take_off(run);
            Outcome::Next
        }
        1 => {
            let path = new_path_order_to_unit(reference(run.order), cargo);
            effect::altitude(unit, path, cruise(run));
            effect::approach_radius(unit, path, 0x30);
            attach(run, path);
            run.wait_on(on::TARGET_LOST | on::MOVED);
            Outcome::Next
        }
        2 => {
            run.announce(Text::PreparingForTransport);
            run.set_ticks(-1);
            query_script(unit, c"QueryTransport", run.order.ticks());
            run.wait_on(on::TARGET_LOST | on::MOVED);
            Outcome::Next
        }
        3 => {
            transport_script(unit, c"BeginTransport", [top as u32, 0]);
            send_script_call_by_name(unit, c"BeginTransport", top);
            let hook = piece_offset(unit, run.ticks());
            let path = new_path_order_to_piece(reference(run.order), cargo, -1);
            effect::altitude(unit, path, -whole(hook[1]));
            attach(run, path);
            run.wait_on(on::TARGET_LOST | on::MOVED | on::DELETED);
            Outcome::Next
        }
        4 => {
            if run.is_on(on::DELETED) {
                end_transport(unit, false);
                return Outcome::End;
            }
            attach_to_piece(cargo, Some(unit), run.ticks(), 0);
            run.speak(Voice::Load, Text::None);
            let path = path_to(run, unit.pos().get());
            effect::altitude(unit, path, cruise(run));
            run.also_on(on::MOVED);
            Outcome::Next
        }
        5 => Outcome::End,
        _ => Outcome::EndAll,
    }
}

/// Whether the cargo has room at the order's place.
fn has_room(run: &Run) -> bool {
    const ON_GROUND: i32 = 1;
    let cargo = or_block_start(run.target());
    let cell = cell_of(run.pos(), cargo.footprint().get());
    can_place_unit(record_of(cargo.def().get()), cell, ON_GROUND)
}

pub fn vtol_unload(run: &Run) -> Outcome {
    let unit = run.unit;
    let Some(cargo) = follow(unit.cargo().get()) else {
        return Outcome::End;
    };
    match run.state() {
        0 => {
            if !run.can_fly() {
                return Outcome::EndAll;
            }
            run.announce(Text::Unloading);
            run.set_target(Some(cargo));
            let path = path_to(run, run.pos());
            effect::altitude(unit, path, cruise(run));
            effect::approach_radius(unit, path, 0x140);
            attach(run, path);
            run.wait_on(on::MOVED | on::TARGET_GONE);
            Outcome::Next
        }
        1 => {
            if !has_room(run) {
                run.complain(Text::UnableToUnload);
                return Outcome::Repeat;
            }
            fly_at(run, run.pos(), whole(def(cargo).model_max().item(1).get()));
            run.wait_on(on::MOVED | on::TARGET_GONE);
            Outcome::Next
        }
        2 => {
            if run.is_on(on::NO_ROUTE) {
                return Outcome::Repeat;
            }
            if !has_room(run) {
                run.complain(Text::UnableToUnload);
                return Outcome::Repeat;
            }
            end_transport(unit, false);
            attach_to_piece(cargo, None, -1, 1);
            fly_at(run, unit.pos().get(), cruise(run));
            run.wait_on(on::MOVED);
            Outcome::Next
        }
        3 => {
            run.speak(Voice::Unload, Text::None);
            Outcome::End
        }
        _ => Outcome::EndAll,
    }
}

/// Moves the units around a teleporter to the order's place.
pub fn teleport(run: &Run) -> Outcome {
    let bounds = model_box(run.unit);
    let from = run.unit.pos().get();
    let to = run.pos();
    for unit in all_units() {
        let pos: Vec3 = unit.pos().get();
        let is_inside = (0..3).all(|axis| (bounds.low[axis]..=bounds.high[axis]).contains(&pos[axis]));
        if is_inside && !same(unit, run.unit) {
            let place = sub(add(to, pos), from);
            event::teleport(pos, place);
            effect::set_position(unit, place);
        }
    }
    Outcome::End
}
