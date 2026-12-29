//! The builders: of units at factories and on sites, and of weapons.
use crate::block::{
    def, def_has, first_order, flag, has, is_built, is_live, is_mobile, mode, next, on, owner, record_at, stance, trait1, unit_has, unit_type, Cell2,
    HUMAN,
};
use crate::effect::{self, state, Damage};
use crate::event::{build_menu_update, orders_dirty, Text, Voice};
use crate::goal::{self, approach_cells, approach_ring, fly_to, is_out_of_build_range, path_to, take_off};
use crate::hooks;
use crate::import::{
    add_build_progress, can_place_unit, create_unit, piece_position, query_build_piece, request_granted, snap_to_footprint, Resources,
};
use crate::kind::{named, Named};
use crate::list::{add_order, Making};
use crate::math::{ftol, sqrt};
use crate::order_type::{order_type, Mode};
use crate::otable::Kind;
use crate::run::{Outcome, Run};
use crate::vector::{cell_of, centre_of, heading, snap, step, sub, units};
use btm_abi::Unit;

use super::{build_amount, model_box, script, spray_from, start_building, target_box, wait_for_stance};

/// The number of the unit type that a building order is for.
fn built_type(run: &Run) -> u16 {
    run.ticks() as u16
}

/// Gives a unit that was just started the order that has it wait for its end.
fn add_get_built(unit: Unit, builder: Unit) {
    add_order(unit, Making::new(Kind::GetBuilt).on(builder), true);
}

/// Starts a unit at the order's place, and makes it the order's target.
fn start_unit(run: &Run, built_type: u16) -> Option<Unit> {
    let unit = create_unit(run.unit, built_type, run.order.pos());
    run.set_target(unit);
    unit
}

/// Builds units at a factory. `Order.ticks` is their type and `Order.radius` how many are left.
pub fn building_build(run: &Run) -> Outcome {
    let unit = run.unit;
    if run.is_on(on::DELETED) {
        if let Some(built) = run.target() {
            let left = built.build_left().get() as f64;
            let cost = def(built).metal_cost().get() as f64;
            effect::metal_income(unit, ftol((1.0 - left) * cost) as u32 as f32);
            effect::finish_construction(Some(built), unit);
            effect::damage(built, unit, 30000, Damage::Cancel);
        }
        effect::set_state(unit, state::ACTIVE | state::BUILDING, false);
        build_menu_update(unit);
        return Outcome::End;
    }
    if run.is_on(on::TARGET_GONE) {
        run.complain(Text::ConstructionStopped);
        build_menu_update(unit);
        count_built(run);
        return Outcome::Restart;
    }
    match run.state() {
        0 => {
            run.set_target(None);
            if !unit_has(unit, flag::IMMOBILE) {
                return Outcome::EndAll;
            }
            let is_done = run.radius() <= 0;
            effect::set_state(unit, state::ACTIVE, !is_done);
            if is_done {
                Outcome::End
            } else {
                Outcome::Next
            }
        }
        1 => wait_for_stance(run, on::DELETED),
        2 => start_at_factory(run),
        3 => {
            let Some(built) = run.target() else {
                return Outcome::EndAll;
            };
            if add_build_progress(unit, built, build_amount(run)) {
                spray_from(unit, || target_box(built));
            }
            wait_until_built(run, built, Outcome::Next)
        }
        4 => {
            run.speak(Voice::UnitComplete, Text::None);
            effect::set_state(unit, state::BUILDING, false);
            effect::finish_construction(run.target(), unit);
            run.set_target(None);
            build_menu_update(unit);
            count_built(run);
            Outcome::Restart
        }
        _ => Outcome::EndAll,
    }
}

fn count_built(run: &Run) {
    run.set_radius(run.radius().wrapping_sub(1));
}

fn start_at_factory(run: &Run) -> Outcome {
    let unit = run.unit;
    let built_type = built_type(run);
    let built_def = unit_type(built_type);
    let piece = query_build_piece(unit);
    let pos = piece_position(unit, piece);
    run.order.pos().set(pos);
    let cell = cell_of(pos, built_def.footprint().get());
    if !can_place_unit(built_def, cell, mode(unit) as i32) {
        run.wake_in(15);
        run.also_on(on::DELETED);
        return Outcome::Stay;
    }
    if !hooks::can_build(unit, run.order, built_type) {
        run.complain(Text::None);
        effect::set_state(unit, state::ACTIVE, false);
        build_menu_update(unit);
        return Outcome::End;
    }
    start_unit(run, built_type);
    let Some(built) = run.target() else {
        run.complain(Text::NoMoreUnits);
        run.wake_in(300);
        run.also_on(on::DELETED);
        return Outcome::Stay;
    };
    run.speak(Voice::Build, Text::StartingConstruction);
    effect::attach_to_piece(built, Some(unit), piece, 1);
    effect::set_stance(built, stance(unit));
    add_get_built(built, unit);
    effect::set_state(unit, state::BUILDING, true);
    build_menu_update(unit);
    Outcome::Next
}

/// Goes on with `done` when the unit is finished, else builds again in the next tick.
fn wait_until_built(run: &Run, built: Unit, done: Outcome) -> Outcome {
    if is_built(built) {
        return done;
    }
    run.wake_in(1);
    run.also_on(on::DELETED | on::TARGET_GONE);
    Outcome::Stay
}

/// Builds a weapon for a stockpile. `Order.ticks` is the weapon, `Order.radius` how many are left and `Order.progress` the ticks done.
pub fn build_weapon(run: &Run) -> Outcome {
    const FULL: u8 = 200;
    let unit = run.unit;
    let number = run.ticks() as u32 & 3;
    let slot = unit.weapon(number);
    match run.state() {
        0 => {
            if run.radius() <= 0 {
                return Outcome::End;
            }
            if slot.stockpile().get() >= FULL {
                run.wake_in(300);
                return Outcome::Stay;
            }
            run.order.progress().set(0);
            Outcome::Next
        }
        1 => {
            const PULSE: i32 = 5;
            let weapon = record_at(slot.weapon().get());
            let is_granted = request_granted(unit, Resources::EnergyAndMetal);
            let done = run.order.progress().get();
            let whole = weapon.reload_time().get() as i32;
            let then = done.wrapping_add(PULSE).min(whole);
            // What the pulse costs: the difference of the whole costs up to its start and its end.
            let cost = |per_shot: f32| {
                let up_to = |ticks: i32| ftol(ticks as f32 as f64 * per_shot as f64 / (whole as f32 as f64));
                up_to(then).wrapping_sub(up_to(done)) as f32
            };
            let metal = cost(weapon.metal_per_shot().get());
            let energy = cost(weapon.energy_per_shot().get());
            effect::request(unit, energy, metal);
            if !is_granted {
                run.wake_in(10);
                return Outcome::Stay;
            }
            run.order.progress().set(then);
            if then >= whole {
                return Outcome::Next;
            }
            run.wake_in(PULSE);
            Outcome::Stay
        }
        2 => {
            effect::add_stockpile(unit, number);
            build_menu_update(unit);
            count_built(run);
            Outcome::Restart
        }
        _ => Outcome::EndAll,
    }
}

/// Has a unit wait until it is built, and wastes it when nobody builds it.
pub fn get_built(run: &Run) -> Outcome {
    const DECAY: i32 = 11;
    let unit = run.unit;
    if is_built(unit) {
        orders_dirty(unit);
        if is_mobile(unit) {
            leave_builder(run);
        }
        return Outcome::End;
    }
    match run.state() {
        0 => {
            effect::claim(unit, effect::ALL_WEAPONS);
            run.wake_in(300);
            run.also_on(on::BUILT_ON);
            Outcome::Next
        }
        1 => {
            run.wake_in(30);
            run.also_on(on::BUILT_ON);
            Outcome::Next
        }
        2 => {
            if run.is_on(on::BUILT_ON) {
                run.wake_in(30);
            } else if run.is_on(on::WAKE) {
                effect::build_decay(unit, DECAY);
                run.wake_in(DECAY);
            }
            run.also_on(on::BUILT_ON);
            Outcome::Stay
        }
        _ => Outcome::EndAll,
    }
}

/// Gives a finished unit the orders that wait for it at its builder, or has it move out of the way.
fn leave_builder(run: &Run) {
    let unit = run.unit;
    let mut has_order = false;
    if let Some(builder) = run.target() {
        let mut queued = first_order(builder);
        while let Some(order) = queued {
            let mode = match named(order.kind().get()) {
                Named::Kind(Kind::QMove) => Some(Mode::Move),
                Named::Kind(Kind::QPatrol) => Some(Mode::Patrol),
                _ => None,
            };
            let kind = mode.map_or(0, |mode| order_type(mode, unit, None, order.pos().into()));
            if kind != 0 {
                add_order(unit, Making::numbered(kind).at(order.pos().get()), true);
                has_order = true;
            }
            queued = next(order);
        }
        if is_live(unit) && is_live(builder) {
            effect::set_stance(unit, stance(builder));
            let player = owner(unit);
            if player.active().get() != 0 && player.controller().get() == HUMAN {
                effect::set_group(unit, builder.group().get());
            }
        }
    }
    if !has_order {
        add_order(unit, Making::new(Kind::Park), true);
    }
}

/// Builds on at a unit for a tick.
fn build_on(run: &Run) -> Outcome {
    // The kinds that get here have a target; with none it is the record at address 0.
    let built = crate::block::record_of(run.order.target().get());
    if add_build_progress(run.unit, built, build_amount(run)) {
        spray_from(run.unit, || model_box(built));
    }
    run.busy_for(300);
    wait_until_built(run, built, Outcome::Next)
}

pub fn help_build(run: &Run) -> Outcome {
    let unit = run.unit;
    if run.is_on(on::DELETED) {
        orders_dirty(unit);
        return Outcome::End;
    }
    let Some(target) = run.target() else {
        run.complain(Text::ConstructionTerminated);
        return Outcome::End;
    };
    match run.state() {
        0 => {
            if !is_mobile(unit) || !def_has(run.def, trait1::BUILDER) {
                return Outcome::EndAll;
            }
            let [x, z] = def(target).footprint().get().map(f64::from);
            // The sum is as the spec has it: the second size is not squared.
            let half = ftol(sqrt(x * x + z + z) * 16.0) / 2;
            let reach = run.def.build_range().get() as i32;
            approach_ring(run, target.pos().get(), reach.wrapping_add(half), half);
            run.wait_on(on::MOVED | on::TARGET_GONE);
            Outcome::Next
        }
        1 => {
            if run.is_on(on::NO_ROUTE) {
                run.complain(Text::CantGetThere);
                return Outcome::End;
            }
            if is_built(target) {
                return Outcome::End;
            }
            hooks::claim_for_work(run);
            start_building(run, target.pos().get());
            orders_dirty(unit);
            Outcome::Next
        }
        2 => wait_for_stance(run, on::TARGET_GONE | on::DELETED),
        3 => build_on(run),
        4 => {
            run.speak(Voice::UnitComplete, Text::BuildingComplete);
            run.also_on(on::DELETED);
            Outcome::End
        }
        _ => Outcome::EndAll,
    }
}

/// Waits for a site that is not clear, up to so many times. `Order.progress` counts them.
fn wait_for_site(run: &Run, built_type: u16, cell: Cell2, footprint: Cell2) -> Outcome {
    const MOST_TRIES: i32 = 10;
    let tries = run.order.progress().get();
    // None is sent off for a builder that gives up in this run.
    if tries <= MOST_TRIES {
        hooks::clear_site(run.unit, built_type, cell, footprint, tries);
    }
    if tries == 0 {
        run.complain(Text::WaitingForTargetArea);
    } else if tries > MOST_TRIES {
        run.complain(Text::TargetAreaBlocked);
        return Outcome::End;
    }
    run.order.progress().set(tries.wrapping_add(1));
    run.wake_in(30);
    Outcome::Stay
}

/// What keeps the unit from being started at a site, if anything.
fn check_site(run: &Run, built_type: u16) -> Option<Outcome> {
    const ON_GROUND: i32 = 1;
    let built_def = unit_type(built_type);
    let footprint = built_def.footprint().get();
    let cell = cell_of(run.pos(), footprint);
    if !can_place_unit(built_def, cell, ON_GROUND) {
        return Some(wait_for_site(run, built_type, cell, footprint));
    }
    if !hooks::can_build(run.unit, run.order, built_type) {
        run.complain(Text::None);
        return Some(Outcome::End);
    }
    None
}

/// Builds a unit at the order's place. `Order.ticks` is its type.
pub fn mobile_build(run: &Run) -> Outcome {
    let unit = run.unit;
    if run.is_on(on::TARGET_GONE) {
        run.complain(Text::ConstructionTerminated);
        orders_dirty(unit);
        return Outcome::End;
    }
    if run.is_on(on::DELETED) {
        orders_dirty(unit);
        return Outcome::End;
    }
    let built_type = built_type(run);
    let built_def = unit_type(built_type);
    let footprint = built_def.footprint().get();
    match run.state() {
        0 => {
            let cell = cell_of(run.pos(), footprint);
            approach_cells(run, &cell, &footprint);
            run.order.pos().update(|pos| centre_of(cell, footprint, pos));
            run.order.progress().set(0);
            run.wait_on(on::MOVED);
            Outcome::Next
        }
        1 => {
            if run.is_on(on::NO_ROUTE) && is_out_of_build_range(run, run.pos(), footprint) {
                run.complain(Text::CantReachSite);
                return Outcome::End;
            }
            if let Some(outcome) = check_site(run, built_type) {
                return outcome;
            }
            hooks::claim_for_work(run);
            run.order.pos().update(|pos| snap_to_footprint(built_def, pos));
            let Some(built) = start_unit(run, built_type) else {
                run.complain(Text::NoMoreUnits);
                run.wake_in(300);
                return Outcome::Stay;
            };
            run.speak(Voice::Build, Text::StartingConstruction);
            orders_dirty(unit);
            add_get_built(built, unit);
            start_building(run, built.pos().get());
            Outcome::Next
        }
        2 => wait_for_stance(run, on::TARGET_GONE | on::DELETED),
        3 => build_on(run),
        4 => finish_building(run),
        _ => Outcome::EndAll,
    }
}

fn finish_building(run: &Run) -> Outcome {
    run.speak(Voice::UnitComplete, Text::BuildingComplete);
    Outcome::End
}

/// Builds on at a unit for a tick, from the air: every few seconds from another side.
fn build_from_air(run: &Run, done: Outcome) -> Outcome {
    let unit = run.unit;
    // The spec leaves this case of `VTOL_MobileBuild` open: it ends as in the state before.
    let Some(target) = run.target() else {
        return Outcome::End;
    };
    if crate::block::ticks().is_multiple_of(150) {
        let way = heading(unit.pos().get(), target.pos().get()).wrapping_add(0xdb6e);
        let reach = run.def.build_range().get() as i32;
        let path = path_to(run, sub(target.pos().get(), step(way, units(reach))));
        effect::heading(unit, path, way as i16 as i32);
        goal::attach(run, path);
    }
    if add_build_progress(unit, target, build_amount(run)) {
        spray_from(unit, || model_box(target));
    }
    wait_until_built(run, target, done)
}

pub fn vtol_help_build(run: &Run) -> Outcome {
    let unit = run.unit;
    let target = run.target().filter(|_| !run.is_on(on::TARGET_GONE));
    let Some(target) = target else {
        run.complain(Text::ConstructionTerminatedByHostileAction);
        orders_dirty(unit);
        return Outcome::End;
    };
    if run.is_on(on::DELETED) {
        orders_dirty(unit);
        return Outcome::End;
    }
    match run.state() {
        0 => {
            if !run.can_fly() || run.def.build_ids().get() == 0 {
                return Outcome::EndAll;
            }
            run.announce(Text::Building);
            take_off(run);
            Outcome::Next
        }
        1 => {
            run.order.progress().set(0);
            fly_to(run, target.pos().get(), run.def.build_range().get() as i32);
            run.wait_on(on::MOVED);
            Outcome::Next
        }
        2 => {
            if run.is_on(on::NO_ROUTE) || is_built(target) {
                return Outcome::End;
            }
            let way = heading(unit.pos().get(), target.pos().get());
            crate::list::start_building_script(unit, run.order, way as u16);
            orders_dirty(unit);
            Outcome::Next
        }
        3 => build_from_air(run, Outcome::End),
        _ => Outcome::EndAll,
    }
}

/// Builds a unit at the order's place. `Order.ticks` is its type.
pub fn vtol_mobile_build(run: &Run) -> Outcome {
    let unit = run.unit;
    if run.is_on(on::DELETED) {
        orders_dirty(unit);
        return Outcome::End;
    }
    if run.is_on(on::TARGET_GONE) {
        run.complain(Text::ConstructionTerminated);
        orders_dirty(unit);
        return Outcome::End;
    }
    let built_type = built_type(run);
    match run.state() {
        0 => {
            if !run.can_fly() {
                return Outcome::EndAll;
            }
            run.announce(Text::Building);
            take_off(run);
            Outcome::Next
        }
        1 => {
            let footprint = unit_type(built_type).footprint().get();
            run.order.pos().update(|pos| snap(pos, footprint));
            fly_to(run, run.pos(), run.def.build_range().get() as i32);
            run.order.progress().set(0);
            run.wait_on(on::MOVED);
            Outcome::Next
        }
        2 => {
            if run.is_on(on::NO_ROUTE) {
                return Outcome::End;
            }
            let built_def = unit_type(built_type);
            if let Some(outcome) = check_site(run, built_type) {
                return outcome;
            }
            run.order.pos().update(|pos| snap_to_footprint(built_def, pos));
            start_unit(run, built_type);
            let Some(built) = run.target() else {
                run.complain(Text::NoMoreUnits);
                return Outcome::End;
            };
            run.speak(Voice::Build, Text::StartingConstruction);
            add_get_built(built, unit);
            start_building(run, built.pos().get());
            orders_dirty(unit);
            Outcome::Next
        }
        3 => {
            if !has(unit.cob_state_flags().get() as u32, script::IN_BUILD_STANCE as u32) {
                run.wait_on(on::DELETED | on::SCRIPT | on::TARGET_GONE);
            }
            build_from_air(run, Outcome::Next)
        }
        4 => build_from_air(run, Outcome::Next),
        5 => finish_building(run),
        _ => Outcome::EndAll,
    }
}
