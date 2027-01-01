//! The events of `Apply` and `ApplyPathEvent` (`specs/movement.md`, section 4).
use crate::block::{follow, is_aircraft, reference, valid_search_goal, valid_target, valid_unit, Class, Mode, Vec3, BLOCKED};
use crate::effect::{self, Progress};
use crate::goal::{search, Goal, LITE_CHANGED};
use crate::import::{allocate, free, path_cancel};
use crate::steer;
use crate::target::{path, report, set_altitude, Target};
use crate::traffic;
use btm_abi::{record, AiSearchGoal, BlockRef, Field, LiteGoal, OrderFx, PackedGoal, PathGoal, PatrolGoal, Unit, UnitMotion};

record! {
    /// An event of the inbox. The fields from 8 on are there when the event's size has them.
    pub struct Event: 48 {
        kind: i32 = 0,
        unit: BlockRef<Unit> = 4,
        target: BlockRef<OrderFx> = 8,
        mode: i32 = 8,
        speed: i32 = 8,
        value: i32 = 12,
        load_velocity: Vec3 = 8,
        load_p2: Vec3 = 20,
        load_speed: i32 = 32,
        load_turn: i32 = 36,
        load_mode: i32 = 40,
        load_blocked: i32 = 44,
    }

    /// An event of pathfinding. The fields from 20 on are there when the event's size has them.
    pub struct PathEvent: 28 {
        kind: i32 = 0,
        requester: BlockRef<PathGoal> = 8,
        target: BlockRef<OrderFx> = 12,
        tick: u32 = 16,
        /// Of a STARTED: 0 for a direct route.
        start: i32 = 20,
        /// Of a FINISHED.
        count: i32 = 24,
    }
}

/// Of `Player.controller`: a player of another machine.
const REMOTE: u8 = 3;

/// The size of the payload of an event of a known kind.
fn payload_size(kind: i32) -> Option<u32> {
    match kind {
        320 | 321 => Some(8),
        322 => Some(48),
        323 | 324 | 326..=328 => Some(12),
        329..=331 => Some(16),
        _ => None,
    }
}

/// Applies an event, or returns `None` for one that changes nothing.
pub fn apply(event: Event, size: u32) -> Option<()> {
    const HEADER: u32 = 8;
    if size < HEADER {
        return None;
    }
    let kind = event.kind().get();
    if size < payload_size(kind)? {
        return None;
    }
    match kind {
        327 | 329..=331 => apply_to_target(event, kind),
        _ => apply_to_unit(event, kind),
    }
}

fn apply_to_unit(event: Event, kind: i32) -> Option<()> {
    let unit = valid_unit(event.unit().get())?;
    if kind == 320 {
        create(unit);
        return Some(());
    }
    let motion = follow(unit.motion().get())?;
    match kind {
        321 => destroy(unit, motion),
        322 => load(event, motion)?,
        323 => Mode::new(event.mode().get())?.store(motion),
        324 => motion.speed().set(event.speed().get()),
        326 => {
            let target = event.target().get();
            let target = if target.is_null() { None } else { Some(valid_target(target)?) };
            if let Some(goal) = Goal::of_motion(motion) {
                goal.give(target);
            }
        }
        328 => set_flight_mode(unit, motion, Mode::new(event.mode().get())?),
        _ => return None,
    }
    Some(())
}

fn apply_to_target(event: Event, kind: i32) -> Option<()> {
    let value = event.value();
    match (kind, valid_target(event.target().get())?) {
        (327, target) => target.destroy(),
        (329, Target::Move(target)) => set_altitude(target, value.get()),
        (329, Target::Air(_)) => {}
        (330, Target::Move(target)) => {
            target.flags().update(|flags| flags | path::RADIUS_SET);
            target.approach_radius().set(value.get() as i16);
        }
        (331, Target::Move(target)) => {
            target.flags().update(|flags| flags | path::HEADING_SET);
            target.heading().set(value.get() as i16);
        }
        _ => return None,
    }
    Some(())
}

fn create(unit: Unit) {
    let Some(def) = follow(unit.def().get()) else { return };
    let motion: UnitMotion = allocate();
    let is_remote = follow(unit.player().get()).is_some_and(|player| player.active().get() != 0 && player.controller().get() == REMOTE);
    let goal: PathGoal = match (is_remote, is_aircraft(def)) {
        (true, true) => {
            let goal: PackedGoal = allocate();
            hold_place(goal, unit);
            new_goal(goal, Class::PackedPosGoal)
        }
        (true, false) => new_goal(allocate::<PatrolGoal>(), Class::PatrolGoal),
        (false, true) => {
            let goal: LiteGoal = allocate();
            hold_place(goal.into(), unit);
            goal.net_dirty_flags().set(LITE_CHANGED);
            new_goal(goal, Class::LiteGoal)
        }
        (false, false) => {
            let goal: AiSearchGoal = allocate();
            goal.flags().set(search::CHANGED);
            new_goal(goal, Class::AiSearchGoal)
        }
    };
    goal.owner().set(reference(unit));
    unit.motion().set(reference(motion));
    motion.obj().set(reference(goal));
    motion.movement_class().set(def.movement_class().get());
    Mode::GROUNDED.store(motion);
}

fn new_goal(goal: impl Into<PathGoal>, class: Class) -> PathGoal {
    let goal = goal.into();
    goal.class().set(class.word());
    goal
}

fn hold_place(goal: PackedGoal, unit: Unit) {
    goal.pos().set(unit.pos().get());
    goal.heading().set(unit.heading().get());
}

fn destroy(unit: Unit, motion: UnitMotion) {
    if let Some(record) = follow(motion.obj().get()) {
        match Goal::of(record) {
            Some(Goal::Search(_)) => path_cancel(reference(record)),
            Some(Goal::Packed(_)) => {
                if let Some(target) = follow(record.target().get()) {
                    if let Some(target) = Target::of(target) {
                        target.destroy();
                    }
                    record.target().set(BlockRef::new(0));
                }
            }
            _ => {}
        }
        free(record);
    }
    free(motion);
    unit.motion().set(BlockRef::new(0));
}

fn load(event: Event, motion: UnitMotion) -> Option<()> {
    let mode = Mode::new(event.load_mode().get())?;
    let blocked = match event.load_blocked().get() {
        0 => 0,
        1 => BLOCKED,
        _ => return None,
    };
    motion.velocity().set(event.load_velocity().get());
    motion.p2().set(event.load_p2().get());
    motion.speed().set(event.load_speed().get());
    motion.turn().set(event.load_turn().get() as i16);
    motion.flags().update(|flags| flags & !BLOCKED | blocked);
    mode.store(motion);
    Some(())
}

fn set_flight_mode(unit: Unit, motion: UnitMotion, mode: Mode) {
    /// Of the unit's script state.
    const IN_FLIGHT: i32 = 1;
    if Mode::of(motion) == mode {
        return;
    }
    if mode == Mode::GROUNDED {
        steer::stop(motion);
        if let Some(def) = follow(unit.def().get()) {
            steer::tilt(unit, motion, def, [0; 3]);
        }
        effect::set_state_bits(unit, IN_FLIGHT, 0);
    } else {
        effect::set_state_bits(unit, IN_FLIGHT, 1);
    }
    mode.store(motion);
}

/// Applies an event of pathfinding, whose waypoints start at `waypoints`, or returns `None` for one that changes nothing.
pub fn apply_path(event: PathEvent, size: u32, waypoints: u32) -> Option<()> {
    const HEADER: u32 = 20;
    if size < HEADER {
        return None;
    }
    let kind = event.kind().get();
    let is_started = kind == 0 && size >= 24;
    let is_finished = kind == 2 && size >= 28;
    if !is_started && !is_finished {
        return None;
    }
    let goal = valid_search_goal(event.requester().get())?;
    if is_started {
        let target = valid_target(event.target().get())?;
        goal.repath_claim_tick().set(event.tick().get());
        let progress = if event.start().get() == 0 { Progress::StartedDirect } else { Progress::StartedSearch };
        report(target.base(), progress);
        return Some(());
    }
    let count = event.count().get();
    if count < 0 {
        return None;
    }
    if count == 0 && traffic::goes_on(goal) {
        goal.flags().update(|flags| flags & !search::WANTS_ROUTE | search::CHANGED);
        return Some(());
    }
    if count == 0 {
        report_no_route(goal.into());
    } else {
        take_route(goal, count, waypoints);
    }
    let route = if count == 0 { 0 } else { search::HAS_ROUTE };
    goal.flags().update(|flags| flags & !(search::HAS_ROUTE | search::WANTS_ROUTE) | route | search::CHANGED);
    Some(())
}

fn report_no_route(goal: PathGoal) {
    let Some(target) = follow(goal.target().get()) else { return };
    let Some(unit) = follow(goal.owner().get()) else { return };
    if !Target::of(target).is_some_and(|target| target.is_reached(unit)) {
        report(target, Progress::NoRoute);
    }
}

fn take_route(goal: AiSearchGoal, count: i32, waypoints: u32) {
    let points = goal.points();
    let count = count.min(20);
    goal.count().set(count);
    for i in 0..count as usize {
        // SAFETY: the caller has `count` waypoints there.
        let waypoint = unsafe { Field::at(waypoints.wrapping_add(4 * i as u32)) };
        points.item(i).set(waypoint.get());
    }
}
