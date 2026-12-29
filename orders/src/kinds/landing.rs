//! The landings of aircraft.
use crate::block::{def, def_has, first_weapon, follow, is_built, is_repaired, on, reference, sea_level, trait1};
use crate::effect::{self, attach_to_piece, end_transport, state};
use crate::event::Text;
use crate::goal::{attach, find_pad, fly_to, path_to, return_to_map, take_off};
use crate::import::{can_stand, ground_height, is_pad_free, new_path_order_to_piece, random_int};
use crate::list::Making;
use crate::otable::Kind;
use crate::run::{Outcome, Run};
use crate::vector::{add, snap, step, units, whole};
use btm_abi::{BlockRef, OrderFx, Unit};

/// Has an aircraft land where it is, or where there is room. `Order.ticks` is the side of the order's place that it goes to next.
pub fn land_if_can(run: &Run) -> Outcome {
    const ON_GROUND: u32 = 1;
    let unit = run.unit;
    if !run.is_last() || run.is_on(on::NO_ROUTE) {
        return Outcome::End;
    }
    if return_to_map(run) {
        return Outcome::Stay;
    }
    match run.state() {
        0 => {
            if !run.can_fly() {
                return Outcome::EndAll;
            }
            let side = random_int(0x10000);
            take_off(run);
            if run.pos() == crate::vector::ZERO {
                run.order.pos().set(unit.pos().get());
            }
            run.set_ticks(side);
            run.set_radius(side & 1);
            Outcome::Next
        }
        1 => {
            if can_stand(unit, unit.pos()) {
                end_transport(unit, true);
                land_here(run);
                return Outcome::Next;
            }
            if fly_to_free_place(run) {
                return Outcome::Stay;
            }
            if run.is_on(on::MOVED) {
                run.set_ticks(run.ticks().wrapping_sub(0x5555));
            }
            fly_to(run, add(run.pos(), step(run.ticks(), 0xa0_0000)), 0x40);
            run.also_on(on::MOVED);
            Outcome::Stay
        }
        2 => {
            if run.is_on(on::REACHED) {
                effect::flight_mode(unit, ON_GROUND);
            }
            Outcome::End
        }
        _ => Outcome::EndAll,
    }
}

/// Goes down to the ground, or to the water's surface.
fn land_here(run: &Run) {
    let unit = run.unit;
    let height = || ground_height(unit.pos().into());
    let path = path_to(run, unit.pos().get());
    // Each comparison asks for the height again.
    let depth = if height() > sea_level() && height() > sea_level() { 0 } else { height().wrapping_sub(sea_level()) };
    effect::altitude(unit, path, depth);
    attach(run, path);
    effect::set_state(unit, state::ACTIVE, false);
    run.wait_on(on::MOVED);
}

/// Flies to a place around with room for the unit, further off with each that has none. True when there is one.
fn fly_to_free_place(run: &Run) -> bool {
    let unit = run.unit;
    let footprint = unit.footprint().get();
    for reach in (0x40..=0xf0).step_by(0x10) {
        let aside = || units(random_int(2 * reach + 1).wrapping_sub(reach));
        let [x, y, z] = unit.pos().get();
        let x = x.wrapping_add(aside());
        let z = z.wrapping_add(aside());
        let pos = snap([x, y, z], footprint);
        if can_stand(unit, &pos) {
            attach(run, path_to(run, pos));
            run.wait_on(on::MOVED);
            return true;
        }
    }
    false
}

/// Has an aircraft land on a pad of its target. `Order.ticks` is the side it goes to while no pad is free, then the pad.
pub fn land_on_pad(run: &Run) -> Outcome {
    let unit = run.unit;
    let Some(base) = run.target() else {
        run.complain(Text::LandingAborted);
        return Outcome::End;
    };
    let range = first_weapon(unit).range().get();
    let path_to_pad = |pad: i32| new_path_order_to_piece(reference(run.order), base, pad);
    let approach = |path: BlockRef<OrderFx>, radius: i32| {
        effect::approach_radius(unit, path, radius);
        attach(run, path);
        run.wait_on(on::MOVED | on::TARGET_GONE);
    };
    match run.state() {
        0 => {
            if !run.can_fly() {
                return Outcome::EndAll;
            }
            run.announce(Text::Landing);
            take_off(run);
            run.set_ticks(random_int(0x10000));
            Outcome::Next
        }
        1 => {
            // The pad found is asked for again.
            let found = find_pad(base, None);
            if find_pad(base, found).is_some() {
                run.set_state(2);
                return Outcome::Stay;
            }
            let path = path_to(run, add(base.pos().get(), step(run.ticks(), units(range))));
            run.set_ticks(run.ticks().wrapping_add(0x4000));
            approach(path, 0x80);
            run.set_state(1);
            Outcome::Stay
        }
        2 => {
            approach(path_to_pad(-1), 0xa0);
            Outcome::Next
        }
        3 => {
            let Some(pad) = choose_pad(run, base, None) else {
                run.complain(Text::LandingFailed);
                return Outcome::Restart;
            };
            approach(path_to_pad(pad), 0x30);
            Outcome::Next
        }
        4 => Outcome::Next,
        5 => {
            if run.is_on(on::REACHED) {
                return Outcome::Next;
            }
            let Some(pad) = choose_pad(run, base, Some(run.ticks())) else {
                run.complain(Text::AllPadsOccupied);
                return Outcome::Restart;
            };
            let path = path_to_pad(pad);
            let height = follow(unit.cargo().get()).map_or(0, |cargo| whole(def(cargo).model_max().item(1).get()));
            effect::altitude(unit, path, height);
            end_transport(unit, true);
            attach(run, path);
            run.wake_in(15);
            run.set_state(5);
            run.also_on(on::MOVED | on::TARGET_GONE);
            Outcome::Stay
        }
        6 => {
            if run.is_on(on::NO_ROUTE) {
                return Outcome::End;
            }
            if !is_pad_free(base, run.ticks()) {
                run.complain(Text::NoPadsAvailable);
                return Outcome::Restart;
            }
            put_down(run, base);
            Outcome::End
        }
        _ => Outcome::EndAll,
    }
}

/// Finds a pad and keeps it, or -1, in `Order.ticks`.
fn choose_pad(run: &Run, base: Unit, wanted: Option<i32>) -> Option<i32> {
    let pad = find_pad(base, wanted);
    run.set_ticks(pad.unwrap_or(-1));
    pad
}

/// Puts the unit's cargo, or the unit itself, on a pad, where a builder's base repairs it.
fn put_down(run: &Run, base: Unit) {
    let unit = run.unit;
    if let Some(cargo) = follow(unit.cargo().get()) {
        end_transport(unit, false);
        attach_to_piece(cargo, Some(base), run.ticks(), 0);
        return;
    }
    attach_to_piece(unit, Some(base), run.ticks(), 0);
    let base_def = def(base);
    if !is_repaired(unit) && def_has(base_def, trait1::AIR_BASE) && def_has(base_def, trait1::BUILDER) && is_built(base) {
        crate::goal::release(run);
        run.go_first(Making::new(Kind::SelfRepair).on(base));
    }
}
