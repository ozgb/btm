//! The goals of motions: being given a target, and the tick (`specs/movement.md`, section 4, "Goals").
use crate::block::{cruise_height, follow, game, is_blocked, reference, Class, Mode};
use crate::effect::Progress;
use crate::import;
use crate::math::ftol;
use crate::target::{distance, heading_between, report, Place, Target};
use crate::traffic;
use btm_abi::{AiSearchGoal, BlockRef, LiteGoal, Order, OrderFx, PackedGoal, PathGoal, PatrolGoal, Record, Unit, UnitMotion};

#[derive(Clone, Copy)]
pub enum Goal {
    Search(AiSearchGoal),
    Patrol(PatrolGoal),
    Lite(LiteGoal),
    Packed(PackedGoal),
}

/// Of `AiSearchGoal.flags`.
pub mod search {
    pub const HAS_ROUTE: u8 = 1;
    pub const WANTS_ROUTE: u8 = 2;
    pub const BLOCKED_SENT: u8 = 4;
    /// Changed since it was sent over the network.
    pub const CHANGED: u8 = 8;
}

/// Of `LiteGoal.net_dirty_flags`: changed since it was sent over the network. The flight mode that was sent follows it.
pub const LITE_CHANGED: u8 = 1;
const LITE_MODE_SHIFT: u8 = 1;

/// Of `Order.flags_42`: the order's unit takes no route that no search gave it.
const NO_STRAIGHT_ROUTE: u32 = 0x800000;

/// The goal area of a path request, a `PathGoalArea`.
#[repr(C)]
#[derive(Default)]
pub struct Area {
    kind: i32,
    centre: [i16; 2],
    radius: [i32; 2],
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
}

impl Area {
    pub fn circle(centre: [i16; 2], radius: i32) -> Self {
        Area { kind: 1, centre, radius: [radius, 0], ..Self::default() }
    }

    pub fn ring(centre: [i16; 2], inner: i32, outer: i32) -> Self {
        Area { kind: 2, centre, radius: [inner, outer], ..Self::default() }
    }

    pub fn outline(left: i32, right: i32, top: i32, bottom: i32) -> Self {
        Area { kind: 3, left, right, top, bottom, ..Self::default() }
    }
}

#[repr(C)]
pub struct PathRequest {
    unit: BlockRef<Unit>,
    not_before: u32,
    goal: Area,
    requester: BlockRef<PathGoal>,
    target: BlockRef<OrderFx>,
    use_start: i32,
    start: [i16; 2],
}

/// The place of a unit in the whole world units of a route.
pub fn whole_pos(unit: Unit) -> [i16; 2] {
    let [x, _, z] = unit.pos().get();
    [whole(x), whole(z)]
}

const fn whole(fixed: i32) -> i16 {
    (fixed >> 16) as i16
}

/// A point of a route as a position on the ground.
fn position([x, z]: [i16; 2]) -> [i32; 3] {
    [(x as i32) << 16, 0, (z as i32) << 16]
}

/// The place in a route of `count` points, of which there is room for `room`, of the point `index`.
fn point_index(index: i32, count: i32, room: usize) -> usize {
    index.min(count - 1).clamp(0, room as i32 - 1) as usize
}

impl Goal {
    pub fn of(goal: PathGoal) -> Option<Self> {
        let class = goal.class().get();
        let is = |kind: Class| class == kind.word();
        let addr = goal.addr();
        // SAFETY: a class word says which record it starts.
        unsafe {
            if is(Class::AiSearchGoal) {
                Some(Goal::Search(AiSearchGoal::at(addr)))
            } else if is(Class::LiteGoal) {
                Some(Goal::Lite(LiteGoal::at(addr)))
            } else if is(Class::PackedPosGoal) {
                Some(Goal::Packed(PackedGoal::at(addr)))
            } else if is(Class::PatrolGoal) {
                Some(Goal::Patrol(PatrolGoal::at(addr)))
            } else {
                None
            }
        }
    }

    pub fn of_motion(motion: UnitMotion) -> Option<Self> {
        Self::of(follow(motion.obj().get())?)
    }

    pub fn base(self) -> PathGoal {
        match self {
            Goal::Search(goal) => goal.into(),
            Goal::Patrol(goal) => goal.into(),
            Goal::Lite(goal) => goal.into(),
            Goal::Packed(goal) => goal.into(),
        }
    }

    pub fn has_route(self) -> bool {
        match self {
            Goal::Search(goal) => goal.flags().get() & search::HAS_ROUTE != 0,
            Goal::Patrol(goal) => goal.count().get() >= 2,
            Goal::Lite(_) | Goal::Packed(_) => false,
        }
    }

    /// The first three points of the route. A shorter one repeats its last.
    pub fn waypoints(self) -> [[i32; 3]; 3] {
        let point = |index| match self {
            Goal::Search(goal) => goal.points().item(point_index(index, goal.count().get(), 20)).get(),
            Goal::Patrol(goal) => goal.points().item(point_index(index, goal.count().get(), 3)).get(),
            Goal::Lite(_) | Goal::Packed(_) => [0; 2],
        };
        [position(point(0)), position(point(1)), position(point(2))]
    }

    pub fn give(self, target: Option<Target>) {
        if let Goal::Search(goal) = self {
            return give_search(goal, target);
        }
        replace_target(self.base(), target);
        if let Goal::Lite(goal) = self {
            goal.net_dirty_flags().update(|flags| flags | LITE_CHANGED);
        }
    }

    pub fn tick(self, motion: UnitMotion) {
        match self {
            Goal::Search(goal) => tick_search(goal, motion),
            Goal::Lite(goal) => {
                let sent = goal.net_dirty_flags().get() >> LITE_MODE_SHIFT & 3;
                if Mode::of(motion).get() != sent {
                    goal.net_dirty_flags().update(|flags| flags | LITE_CHANGED);
                }
                tick_packed(self, goal.into());
            }
            Goal::Packed(goal) => tick_packed(self, goal),
            Goal::Patrol(_) => {}
        }
    }

    /// Reports a target that `unit` has reached, and lets it go unless it stays.
    fn finish_reached(self, target: Target, unit: Unit) {
        if !target.is_reached(unit) {
            return;
        }
        report(target.base(), Progress::Reached);
        if !target.stays() {
            self.give(None);
        }
    }
}

fn replace_target(goal: PathGoal, target: Option<Target>) {
    if let Some(old) = follow(goal.target().get()) {
        report(old, Progress::Replaced);
    }
    goal.target().set(target.map_or(BlockRef::new(0), |target| reference(target.base())));
}

fn ask(goal: AiSearchGoal, target: Option<Target>) {
    let base = PathGoal::from(goal);
    import::path_submit(&PathRequest {
        unit: base.owner().get(),
        not_before: goal.repath_claim_tick().get().wrapping_add(60),
        goal: target.map_or_else(Area::default, Target::area),
        requester: reference(base),
        target: base.target().get(),
        use_start: 0,
        start: [0; 2],
    });
}

fn give_search(goal: AiSearchGoal, target: Option<Target>) {
    let base = PathGoal::from(goal);
    import::path_cancel(reference(base));
    replace_target(base, target);
    traffic::start_over(goal);
    let last = last_point(goal);
    let route_ends_in = |target: Target| last.is_some_and(|[x, y]| target.contains(x as i32 >> 4, y as i32 >> 4));
    let (has_route, wants_route) = match target {
        None => (false, false),
        Some(target) if route_ends_in(target) => (true, false),
        Some(target) => (follow(base.owner().get()).is_some_and(|unit| has_makeshift_route(goal, unit, target, last)), true),
    };
    if goal.repath_claim_tick().get() <= game().ticks().get().wrapping_sub(10) {
        goal.repath_claim_tick().set(0);
    }
    let route = if has_route { search::HAS_ROUTE } else { 0 };
    let wants = if wants_route { search::WANTS_ROUTE } else { 0 };
    goal.flags().update(|flags| flags & !(search::HAS_ROUTE | search::WANTS_ROUTE) | route | wants | search::CHANGED);
    if wants_route {
        ask(goal, target);
    }
}

/// The last point of a route of three or more.
fn last_point(goal: AiSearchGoal) -> Option<[i16; 2]> {
    let count = goal.count().get();
    (count >= 3).then(|| goal.points().item(point_index(count, count, 20)).get())
}

/// Whether there is a route to follow until the search gives one: the old one, when it ends much nearer to the target than the unit is,
/// or a straight one, which this makes.
fn has_makeshift_route(goal: AiSearchGoal, unit: Unit, target: Target, last: Option<[i16; 2]>) -> bool {
    let Some(Place { x, z, .. }) = target.place() else { return false };
    let place = [x, 0, z];
    let ends_near = last.is_some_and(|last| {
        let left = ftol(distance(position(last), place));
        left.wrapping_mul(2) < ftol(distance(unit.pos().get(), place))
    });
    let may_go_straight = |order: Order| order.flags_42().get() & NO_STRAIGHT_ROUTE == 0;
    if ends_near {
        return true;
    }
    if !follow(unit.list().get()).is_some_and(may_go_straight) {
        return false;
    }
    goal.count().set(2);
    goal.points().item(0).set(whole_pos(unit));
    goal.points().item(1).set([whole(x), whole(z)]);
    true
}

fn tick_search(goal: AiSearchGoal, motion: UnitMotion) {
    let base = PathGoal::from(goal);
    let Some(unit) = follow(base.owner().get()) else { return };
    if let Some(target) = follow(base.target().get()).and_then(Target::of) {
        Goal::Search(goal).finish_reached(target, unit);
    }
    let count = goal.count().get();
    if count >= 2 && is_at(unit, goal.points().item(1).get()) {
        drop_first_point(goal, count);
    }
    if let Some(target) = follow(base.target().get()) {
        if is_blocked(motion) || goal.count().get() < 2 {
            goal.flags().update(|flags| flags | search::WANTS_ROUTE);
            ask(goal, Target::of(target));
        }
    } else {
        traffic::tick_without_target(goal);
    }
}

fn is_at(unit: Unit, point: [i16; 2]) -> bool {
    let [x, z] = whole_pos(unit);
    let dx = (x as i32).wrapping_sub(point[0] as i32);
    let dz = (z as i32).wrapping_sub(point[1] as i32);
    dx.wrapping_mul(dx).wrapping_add(dz.wrapping_mul(dz)) <= 25
}

/// Moves the points of a route down by one. The old last one stays in the array (Q6).
fn drop_first_point(goal: AiSearchGoal, count: i32) {
    let left = count - 1;
    let points = goal.points();
    for i in 0..left.min(19) as usize {
        points.item(i).set(points.item(i + 1).get());
    }
    goal.count().set(left);
    let ended = if left < 2 { search::HAS_ROUTE } else { 0 };
    goal.flags().update(|flags| flags & !ended | search::CHANGED);
}

fn tick_packed(goal: Goal, state: PackedGoal) {
    let base = goal.base();
    let Some(record) = follow(base.target().get()) else { return };
    let Some(unit) = follow(base.owner().get()) else { return };
    let target = Target::of(record);
    let old = state.pos().get();
    let mut pos = old;
    if let Some(Place { x, y, z }) = target.and_then(Target::place) {
        pos = [x, y.unwrap_or(old[1]), z];
        state.pos().set(pos);
    }
    state.vel().set([pos[0].wrapping_sub(old[0]), pos[1].wrapping_sub(old[1]), pos[2].wrapping_sub(old[2])]);
    let unit_pos = unit.pos().get();
    let distance = ftol(distance(unit_pos, pos));
    if distance > 0xa00000 {
        state.pos().item(1).set(cruise_height(unit));
    }
    let towards = || heading_between(unit_pos, pos);
    let heading = if distance > 0x1400000 {
        Some(towards())
    } else {
        target.and_then(Target::wanted_heading).or_else(|| (distance > 0x100000).then(towards))
    };
    if let Some(heading) = heading {
        state.heading().set(heading);
    }
    if let Some(target) = target {
        goal.finish_reached(target, unit);
    }
}

/// Whether a goal's state has changed since it was sent over the network.
pub fn has_net_state(goal: Goal, motion: UnitMotion) -> bool {
    match goal {
        Goal::Search(goal) => {
            let flags = goal.flags().get();
            flags & search::CHANGED != 0 || is_blocked(motion) != (flags & search::BLOCKED_SENT != 0)
        }
        Goal::Lite(goal) => goal.net_dirty_flags().get() & LITE_CHANGED != 0,
        Goal::Patrol(_) | Goal::Packed(_) => false,
    }
}
