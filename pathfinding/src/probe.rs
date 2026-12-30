//! The probe: a walk straight at the goal that follows the walls it meets.
use crate::grid::{Dir, Ground, Look, PROBED};
use crate::region::{Pos, Region};

struct Probe {
    region: Region,
    look: Look,
    /// The best estimate so far.
    best: i32,
}

/// One of the two that walk along a wall from the same place.
#[derive(Clone, Copy)]
struct Walker {
    at: Pos,
    dir: Dir,
    /// 1, or -1 for the one that turns the other way and walks backwards.
    side: i32,
}

enum WallEnd {
    Goal,
    /// The walkers met, or one has nowhere to go.
    Stuck,
    /// A walker is back on the way to the goal, there.
    Passed(Pos),
}

/// The best estimate on the way from the search's start to its aim, 0 when the way reaches a goal cell.
pub fn probe(region: Region) -> i32 {
    let mut at = region.start().get().into();
    let look = region.look();
    let mut probe = Probe { region, look, best: look.estimate(at) };
    if look.ground(at) == Ground::Blocked {
        return probe.best;
    }
    loop {
        let Some(blocked) = probe.walk_straight(&mut at) else { return 0 };
        match probe.follow_wall(at, blocked) {
            WallEnd::Goal => return 0,
            WallEnd::Stuck => return probe.best,
            WallEnd::Passed(place) => at = place,
        }
    }
}

impl Probe {
    /// Walks at the aim, and returns the direction that is blocked, or `None` at a goal cell.
    fn walk_straight(&mut self, at: &mut Pos) -> Option<Dir> {
        loop {
            self.count_turn();
            if self.best == 0 {
                return None;
            }
            let aim = self.region.aim().get();
            let dir = if aim.x < at.x {
                Dir::LEFT
            } else if aim.x > at.x {
                Dir::RIGHT
            } else if aim.y > at.y {
                Dir::DOWN
            } else {
                Dir::UP
            };
            let next = at.plus(dir.step());
            if self.look.ground(next) == Ground::Blocked {
                return Some(dir);
            }
            *at = next;
            if self.visit(next, dir) {
                return None;
            }
            self.note(next);
        }
    }

    fn follow_wall(&mut self, from: Pos, blocked: Dir) -> WallEnd {
        let mut a = Walker { at: from, dir: blocked.turned(2), side: 1 };
        let mut b = Walker { side: -1, ..a };
        let mut started = false;
        loop {
            self.count_turn();
            if !a.face_open(&self.look) || (started && a.meets(b)) {
                return WallEnd::Stuck;
            }
            started = true;
            if let Some(end) = self.advance(&mut a, from) {
                return end;
            }
            if !b.face_open(&self.look) || a.meets(b) {
                return WallEnd::Stuck;
            }
            if let Some(end) = self.advance(&mut b, from) {
                return end;
            }
        }
    }

    #[inline(always)]
    fn advance(&mut self, walker: &mut Walker, from: Pos) -> Option<WallEnd> {
        walker.at = walker.next();
        if self.visit(walker.at, walker.dir) {
            return Some(WallEnd::Goal);
        }
        if on_line(from, walker.at, self.region.aim().get()) {
            return Some(WallEnd::Passed(walker.at));
        }
        self.note(walker.at);
        None
    }

    fn count_turn(&self) {
        let steps = self.region.steps();
        steps.set(steps.get() + 1);
    }

    /// Marks a cell as probed, and returns whether it is a goal cell.
    fn visit(&self, at: Pos, dir: Dir) -> bool {
        self.look.mark_dirty(at);
        let cell = self.look.cell(at);
        cell.dir().set(dir);
        cell.flags().set(cell.flags().get() | PROBED);
        cell.is_goal()
    }

    fn note(&mut self, at: Pos) {
        self.best = self.best.min(self.look.estimate(at));
    }
}

impl Walker {
    #[inline]
    fn next(self) -> Pos {
        let step = self.dir.step();
        if self.side > 0 {
            self.at.plus(step)
        } else {
            self.at.minus(step)
        }
    }

    /// Turns towards the wall, then away from it until the way is open. Returns false when no way is.
    #[inline(always)]
    fn face_open(&mut self, look: &Look) -> bool {
        let last = self.dir.turned(-3 * self.side);
        self.dir = self.dir.turned(-2 * self.side);
        while look.ground(self.next()) == Ground::Blocked {
            if self.dir == last {
                return false;
            }
            self.dir = self.dir.turned(self.side);
        }
        true
    }

    fn meets(self, other: Walker) -> bool {
        self.at == other.at && self.dir == other.dir
    }
}

/// Whether `to` is on the way that the straight walk takes from `from`: along the row, then along the column.
fn on_line(from: Pos, to: Pos, aim: Pos) -> bool {
    let mut goal = aim.minus(from);
    let mut place = to.minus(from);
    if goal.x < 0 {
        goal.x = goal.x.wrapping_neg();
        place.x = place.x.wrapping_neg();
    }
    if goal.y < 0 {
        goal.y = goal.y.wrapping_neg();
        place.y = place.y.wrapping_neg();
    }
    (place.y == 0 && 0 < place.x && place.x <= goal.x) || (place.x == goal.x && 0 < place.y && place.y <= goal.y)
}
