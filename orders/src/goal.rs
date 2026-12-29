//! The targets that orders give to movement, and the ways to them.
use crate::block::{game, is_aircraft, is_mobile, off_map, on, reference, Cell2, Vec3};
use crate::effect::{self, state, ALL_WEAPONS};
use crate::import::{self, new_approach_radius, new_path_order_at, new_point_marker, new_ring_approach, CellPlace};
use crate::list::NO_TARGET;
use crate::run::Run;
use crate::vector::{add, heading, step};
use btm_abi::{BlockRef, OrderFx, Unit};

/// Lets go of the target the order has.
pub fn release(run: &Run) {
    let attached = run.order.attached().get();
    if is_mobile(run.unit) && !attached.is_null() {
        effect::set_target(run.unit, NO_TARGET);
        effect::destroy_target(run.unit, attached);
        run.order.attached().set(NO_TARGET);
    }
}

/// Has the unit go to a target, or with none stay.
pub fn attach(run: &Run, target: BlockRef<OrderFx>) {
    if !is_mobile(run.unit) {
        return;
    }
    release(run);
    if !target.is_null() {
        run.order.sub_flags().update(|flags| flags & !on::MOVEMENT);
        effect::set_target(run.unit, target);
        run.order.attached().set(target);
    }
}

/// Goes to a target of the ground's movement, which an aircraft has none of.
fn attach_on_ground(run: &Run, target: impl FnOnce() -> BlockRef<OrderFx>) {
    if is_aircraft(run.def) {
        release(run);
    } else {
        attach(run, target());
    }
}

/// Goes within a radius of a place.
pub fn approach(run: &Run, pos: Vec3, radius: i32) {
    attach_on_ground(run, || new_approach_radius(reference(run.order), pos[0], pos[2], radius));
}

/// Goes between two radii of a place.
pub fn approach_ring(run: &Run, pos: Vec3, outer: i32, inner: i32) {
    attach_on_ground(run, || new_ring_approach(reference(run.order), pos[0], pos[2], outer, inner));
}

/// Goes to the edge of a footprint.
pub fn approach_cells<'a>(run: &Run, cell: impl Into<CellPlace<'a>>, size: impl Into<CellPlace<'a>>) {
    attach_on_ground(run, || new_point_marker(reference(run.order), cell.into(), size.into()));
}

pub fn approach_unit(run: &Run, unit: Unit) {
    approach_cells(run, unit.cell(), unit.footprint());
}

pub fn path_to(run: &Run, pos: Vec3) -> BlockRef<OrderFx> {
    new_path_order_at(reference(run.order), (&pos).into())
}

/// Flies within a radius of a place.
pub fn fly_to(run: &Run, pos: Vec3, radius: i32) {
    let path = path_to(run, pos);
    effect::approach_radius(run.unit, path, radius as i16 as i32);
    attach(run, path);
}

/// Flies to a place at a height.
pub fn fly_at(run: &Run, pos: Vec3, altitude: i32) {
    let path = path_to(run, pos);
    effect::altitude(run.unit, path, altitude);
    attach(run, path);
}

/// The height at which the type flies.
pub fn cruise(run: &Run) -> i32 {
    run.def.altitude().get() as i32
}

/// Sends an aircraft that has left the map back to its middle. True when it had.
pub fn return_to_map(run: &Run) -> bool {
    if !off_map(run.unit) {
        return false;
    }
    let game = game();
    let middle = |size: i32| (size / 2) << 16;
    let middle = [middle(game.map_width().get()), 0, middle(game.map_height().get())];
    let pos = run.unit.pos().get();
    fly_to(run, add(pos, step(heading(pos, middle), 0x320_0000)), 0x80);
    run.also_on(on::MOVED);
    true
}

/// Takes an aircraft off the ground, or from its carrier.
pub fn take_off(run: &Run) {
    const LANDED: u8 = 1;
    const FLYING: u32 = 2;
    let unit = run.unit;
    effect::claim(unit, ALL_WEAPONS);
    if !unit.carrier().get().is_null() {
        effect::attach_to_piece(unit, None, -1, 2);
    }
    effect::set_state(unit, state::ACTIVE, true);
    if crate::block::follow(unit.motion().get()).is_some_and(|motion| motion.flags().get() & 3 == LANDED) {
        effect::flight_mode(unit, FLYING);
        fly_at(run, unit.pos().get(), cruise(run) / 2);
        run.also_on(on::MOVED);
    }
}

/// How far a builder's spray falls short of the edge of a footprint, compared with its reach.
pub fn is_out_of_build_range(run: &Run, pos: Vec3, footprint: Cell2) -> bool {
    use crate::math::{ftol, length};
    let unit = run.unit.pos().get();
    let own = run.unit.footprint().get();
    let between = ftol(length(unit[0].wrapping_sub(pos[0]), unit[2].wrapping_sub(pos[2])));
    let half = ftol(length(own[0] as i32, own[1] as i32) * 8.0);
    let other_half = ftol(length(footprint[0] as i32, footprint[1] as i32) * -8.0);
    (between >> 16).wrapping_sub(half).wrapping_add(other_half) > run.def.build_range().get() as i32
}

/// Whether the unit has gone as far from its place as the order lets it.
pub fn is_past_leash(run: &Run) -> bool {
    use crate::math::{ftol, length};
    let leash = run.order.progress().get();
    if leash == 0 {
        return false;
    }
    let [x, _, z] = run.unit.pos().get();
    let start = run.order.start().get();
    ftol(length((x >> 16) - start[0] as i32, (z >> 16) - start[1] as i32)) >= leash
}

/// A pad of a carrier that is free: `wanted` if it is, else the first that the carrier's script names.
pub fn find_pad(base: Unit, wanted: Option<i32>) -> Option<i32> {
    let is_free = |pad: &i32| *pad != -1 && import::is_pad_free(base, *pad);
    wanted.filter(is_free).or_else(|| import::query_landing_pads(base).into_iter().find(is_free))
}
