//! The run of each kind of order (`specs/orders.md`, section 4, "The kinds"). An order's state is the step that it is at.
pub mod air_attack;
pub mod attack;
pub mod build;
pub mod capture;
pub mod ground_move;
pub mod guard;
pub mod idle;
pub mod landing;
pub mod patrol;
pub mod reclaim;
pub mod repair;
pub mod resurrect;
pub mod switch;
pub mod transport;

use crate::block::{def, has, on, unit_has, flag, Vec3};
use crate::event::Bounds;
use crate::import::nano_point;
use crate::run::{Outcome, Run};
use crate::vector::add;
use btm_abi::Unit;

/// Bits of `Unit.cobStateFlags`.
mod script {
    pub const IN_BUILD_STANCE: u8 = 1;
    pub const BUSY: u8 = 2;
}

/// Waits until the unit's script has it ready to build.
fn wait_for_stance(run: &Run, conditions: u32) -> Outcome {
    if has(run.unit.cob_state_flags().get() as u32, script::IN_BUILD_STANCE as u32) {
        return Outcome::Next;
    }
    run.wait_on(conditions | on::SCRIPT);
    Outcome::Stay
}

/// Waits until the unit's script has done what it does.
fn wait_for_script(run: &Run, conditions: u32) -> Outcome {
    if !has(run.unit.cob_state_flags().get() as u32, script::BUSY as u32) {
        return Outcome::Next;
    }
    run.wait_on(conditions | on::SCRIPT);
    Outcome::Stay
}

/// The box of a unit's model.
fn model_box(unit: Unit) -> Bounds {
    let def = def(unit);
    let pos = unit.pos().get();
    Bounds { low: add(pos, def.model_min().get()), high: add(pos, def.model_max().get()) }
}

/// The box of a unit's model from the unit's own height up.
fn target_box(unit: Unit) -> Bounds {
    let Bounds { low, high } = model_box(unit);
    Bounds { low: [low[0], unit.pos().get()[1], low[2]], high }
}

/// The heading of a place from the front of the unit.
fn turn_to(unit: Unit, pos: Vec3) -> u16 {
    crate::vector::heading(unit.pos().get(), pos).wrapping_sub(unit.heading().get() as i32) as u16
}

/// Turns the builder to a place and starts its script.
fn start_building(run: &Run, pos: Vec3) {
    crate::list::start_building_script(run.unit, run.order, turn_to(run.unit, pos));
}

fn stop_building(run: &Run) {
    crate::list::stop_building_script(run.unit, run.order);
}

fn spray_from(builder: Unit, bounds: impl FnOnce() -> Bounds) {
    let from = nano_point(builder);
    crate::event::spray(from, bounds());
}

/// What a builder of the unit's type builds in a tick.
fn build_amount(run: &Run) -> f32 {
    amount_of(run.def)
}

fn amount_of(def: btm_abi::UnitDef) -> f32 {
    (def.build_rate().get() / 30) as f32
}

/// Whether a unit is on its way.
fn is_moving(unit: Unit) -> bool {
    unit_has(unit, flag::MOVE_RATE)
}
