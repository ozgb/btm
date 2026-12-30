//! The search: its start, the expansion of its nodes, its route, and the turns of a step.
use crate::events::{Outcome, PathEvent, MAX_POINTS};
use crate::goal::Goal;
use crate::grid::{Dir, Ground, Look, BLOCKED, CLOSED, GOAL, MARK, OPEN, PROBED, UNVISITED};
use crate::import::{self, PathClass, PathUnit, UnitState, PLAYERS};
use crate::open_list::NodeData;
use crate::probe::probe;
use crate::region::{Point, Pos, Region};
use core::ops::ControlFlow;

/// The steps after which a turn ends.
const TURN_STEPS: i32 = 100;
/// The steps that the start of a search costs.
const START_STEPS: i32 = 100;

const TURN_COST: [u8; Dir::COUNT] = [0, 40, 60, 80, 100, 80, 60, 40];
const STEP_COST: [u8; Dir::COUNT] = [16, 22, 16, 22, 16, 22, 16, 22];

impl Region {
    /// One turn of a step: a search goes on or ends, or the next unit that is due starts one.
    pub fn take_turn(self) {
        if self.object().get() == PathUnit::default() {
            self.visit_next_unit();
        } else if self.open_count() > 0 {
            self.search();
        } else {
            self.fail();
        }
    }

    fn visit_next_unit(self) {
        self.steps().set(1);
        let mut player = self.player().get() as usize % PLAYERS;
        while self.budget().item(player).get() <= 0 {
            player = (player + 1) % PLAYERS;
        }
        self.player().set(player as u8);
        let load = self.tick_load().item(player);
        load.set(load.get() + 1);

        let cursor = self.cursor().item(player);
        let last = import::last_unit(player as i32);
        let unit = if cursor.get() == last { import::first_unit(player as i32) } else { import::next_unit(cursor.get()) };
        cursor.set(unit);

        let Some(request) = self.request_for(unit) else { return };
        if import::tick() < request.not_before().get() {
            return;
        }
        let mut state = UnitState::default();
        if import::unit_state(unit, &mut state) == 0 {
            return;
        }
        self.path().set(request.requester().get());
        self.remove_request(request);
        self.object().set(unit);
        self.steps().set(self.steps().get() + START_STEPS);
        self.cost_scale().set(self.budget_cap().item(player).get());
        self.target().set(request.target().get());
        self.start_search(request.goal().get(), &state);
    }

    fn start_search(self, goal: Goal, state: &UnitState) {
        self.owner().set(state.class);
        self.goal().set(goal);
        self.footprint().set(state.footprint);
        let (width, height) = import::visibility_size();
        self.seen_width().set(width);
        self.seen_height().set(height);
        self.start().set(state.cell);
        import::begin_search(self.object().get());
        self.turn_cost().set(TURN_COST);
        self.step_cost().set(STEP_COST);
        self.clear_flags();

        let start = Pos::from(state.cell);
        self.mark_goal(goal, start);
        let estimate = self.look().estimate(start);
        let (direct, goes_on) = if goal.contains(start) {
            (true, false)
        } else if !self.look().on_grid(start) {
            (false, false)
        } else {
            let best = probe(self);
            self.probe().set(best);
            (best == 0, best == 0 || best < estimate)
        };
        self.add_event(PathEvent::Started { direct });
        if goes_on {
            self.open_start(start, estimate, Dir::of_heading(state.heading));
        } else {
            self.fail();
        }
    }

    /// Marks the goal's cells, and aims at the one nearest to the start.
    fn mark_goal(self, goal: Goal, start: Pos) {
        let mut left = self.goal_capacity().get();
        let mut nearest = None;
        let _ = goal.each_cell(|cell| {
            if left <= 0 {
                return ControlFlow::Break(());
            }
            left -= 1;
            let cell = Pos::from(Point::from(cell));
            let look = self.look();
            if look.on_grid(cell) {
                look.cell(cell).flags().set(GOAL);
                look.mark_dirty(cell);
            }
            let distance = start.square_distance(cell);
            if nearest.is_none_or(|nearest| distance < nearest) {
                nearest = Some(distance);
                self.aim().set(cell);
            }
            ControlFlow::Continue(())
        });
    }

    fn open_start(self, start: Pos, estimate: i32, dir: Dir) {
        self.clear_open_list();
        let look = self.look();
        look.mark_dirty(start);
        let cell = look.cell(start);
        cell.flags().set(cell.flags().get() | OPEN);
        cell.dir().set(dir);
        let node = self.push(NodeData { cell: start.into(), g: 0, f: estimate, penalty: 0, steps: 100 });
        cell.node().set(node.map_or(0, |node| self.number(node) as u16));
        self.range().set(4);
    }

    fn end_search(self) {
        import::end_search(self.object().get());
        self.object().set(PathUnit::default());
        self.owner().set(PathClass::default());
    }

    fn fail(self) {
        self.add_event(PathEvent::Finished(Outcome::Failed));
        self.end_search();
    }

    fn search(self) {
        let look = self.look();
        while self.open_count() > 0 {
            self.steps().set(self.steps().get() + 1);
            let node = self.take().data().get();
            let at = Pos::from(node.cell);
            if look.cell(at).is_goal() {
                self.finish(at);
                return;
            }
            self.expand(&look, at, node);
            self.range().set(2);
            if self.steps().get() >= TURN_STEPS {
                return;
            }
        }
    }

    fn expand(self, look: &Look, at: Pos, node: NodeData) {
        const SHORT_RUN: i16 = 5;
        let from = look.cell(at);
        from.flags().set(CLOSED);
        let range = self.range().get();
        let probe = self.probe().get();
        for turn in -range..=range {
            let turned = Dir::UP.turned(turn);
            let dir = from.dir().get().turned(turn);
            let to = at.plus(dir.step());
            if !look.on_grid(to) {
                continue;
            }
            let straight = turned == Dir::UP;
            let steps = if straight { node.steps.wrapping_add(1) } else { 1 };
            let mut cost = self.turn_cost().item(turned.index()).get() as i32 + self.step_cost().item(dir.index()).get() as i32;
            if !straight && node.steps < SHORT_RUN {
                cost += 75;
            }
            let cell = look.cell(to);
            let flags = cell.flags().get();
            match flags & MARK {
                UNVISITED => {
                    look.mark_dirty(to);
                    let ground = look.ground(to);
                    if ground == Ground::Blocked && flags & PROBED == 0 {
                        cell.flags().set(flags | BLOCKED);
                        continue;
                    }
                    let estimate = look.estimate(to);
                    // Near enough is a goal (Q4).
                    cell.flags().set(flags | if estimate <= probe { OPEN | GOAL } else { OPEN });
                    cell.dir().set(dir);
                    let penalty = if ground == Ground::Free { 0 } else { 30 };
                    let g = node.g.wrapping_add(cost).wrapping_add(penalty as i32);
                    let node = self.push(NodeData { cell: to.into(), g, f: g.wrapping_add(estimate), penalty, steps });
                    // A full pool leaves the cell with node 0 (Q6).
                    cell.node().set(node.map_or(0, |node| self.number(node) as u16));
                }
                OPEN => {
                    let open = self.node(cell.node().get() as u32);
                    let g = node.g.wrapping_add(cost).wrapping_add(open.penalty().get() as i32);
                    let old = open.g().get();
                    if g < old {
                        cell.dir().set(dir);
                        open.f().set(open.f().get().wrapping_add(g.wrapping_sub(old)));
                        open.g().set(g);
                        open.steps().set(steps);
                        self.lower(open);
                    }
                }
                _ => {}
            }
        }
    }

    /// Traces the route back from the cell where the search found it, and ends the search.
    fn finish(self, found: Pos) {
        self.found().set(found.into());
        let start = Pos::from(self.start().get());
        // The last corners of the walk back, which are the first of the route.
        let mut corners = [Pos::default(); MAX_POINTS];
        let mut count = 0;
        let mut add = |corner| {
            corners[count % MAX_POINTS] = corner;
            count += 1;
        };
        add(found);
        let look = self.look();
        let mut at = found;
        let mut dir = look.cell(found).dir().get();
        while at != start {
            let entered = look.cell(at).dir().get();
            if entered != dir {
                dir = entered;
                add(at);
            }
            at = at.minus(dir.step());
        }
        add(start);

        let outcome = if count > MAX_POINTS { Outcome::Partial } else { Outcome::Found };
        if let Some(event) = self.add_event(PathEvent::Finished(outcome)) {
            let kept = count.min(MAX_POINTS);
            event.count().set(kept as i32);
            let footprint = self.footprint().get();
            for i in 0..kept {
                let corner = corners[(count - 1 - i) % MAX_POINTS];
                let world = |cell: i32, footprint: i32| cell.wrapping_mul(2).wrapping_add(footprint).wrapping_mul(8) as i16;
                event.points().item(i).set(Point { x: world(corner.x, footprint.x), y: world(corner.y, footprint.y) });
            }
        }
        self.end_search();
    }
}
