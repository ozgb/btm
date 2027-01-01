//! How the units of a player get past each other (`specs/movement.md`, "Units that get past each other"), which only the `mods`
//! build has, and only when a mod sets the option `pass_own_units`.
pub use rules::*;

#[cfg(feature = "mods")]
mod rules {
    use crate::block::{follow, g_blockBase, game, is_aircraft, reference, Mode};
    use crate::goal::{search, whole_pos, Goal};
    use crate::import;
    use crate::target::{cell_of, centre, Target};
    use btm_abi::{record, AiSearchGoal, ApproachRadius, Cell, Feature, Order, PathGoal, Record, Table, Unit, UnitDef, UnitMotion, Word};

    #[no_mangle]
    pub static g_modRegion: Word = Word::new(0);

    record! {
        /// The options record of `specs/mods.md`, section 3.3, which lies in the mods' region.
        struct ModRegion: 128 {
            pass_own_units: u32 = 124,
        }
    }

    /// How near to its spot a unit changes places, in cells.
    const NEAR: i32 = 24;
    /// How near to where it stops a unit doesn't start to go through others any more, in cells: it would stop inside one.
    const CLOSE: i32 = 8;
    /// How near to its spot a unit that can't get there settles for another place, in cells.
    const FARTHER: i32 = 6;

    /// Whether the ground units of this match get past each other.
    pub fn is_on(def: UnitDef) -> bool {
        let region = g_modRegion.get();
        // SAFETY: the engine sets `g_modRegion` to the mods' region, or to 0 when there is none.
        region != 0 && unsafe { ModRegion::at(region) }.pass_own_units().get() != 0 && !is_aircraft(def)
    }

    fn goal_is_on(goal: AiSearchGoal) -> Option<(Unit, UnitMotion)> {
        let unit = follow(PathGoal::from(goal).owner().get())?;
        let def = follow(unit.def().get())?;
        is_on(def).then_some((unit, follow(unit.motion().get())?))
    }

    // The bits of `UnitMotion.flags` that count how long a unit has been held up in its cell, in tens of ticks.
    const HELD_SHIFT: u8 = 3;
    const HELD_MAX: u8 = 31;
    const TENS_TO_PASS: u8 = 1;
    const TENS_TO_GIVE_UP_A_WAY: u8 = 3;
    const TENS_TO_SETTLE: u8 = 5;
    const TENS_TO_SETTLE_FARTHER: u8 = 30;

    fn held(motion: UnitMotion) -> u8 {
        motion.flags().get() >> HELD_SHIFT
    }

    fn set_held(motion: UnitMotion, tens: u8) {
        motion.flags().update(|flags| flags & ((1 << HELD_SHIFT) - 1) | tens << HELD_SHIFT);
    }

    /// The unit has changed its cell.
    pub fn moved_on(motion: UnitMotion) {
        set_held(motion, 0);
    }

    /// The unit has been given a target, or none.
    pub fn start_over(goal: AiSearchGoal) {
        if let Some((_, motion)) = goal_is_on(goal) {
            set_held(motion, 0);
        }
    }

    fn is_turn_of(unit: Unit, ticks: u32) -> bool {
        game().ticks().get().wrapping_add(unit.id().get() as u32).is_multiple_of(ticks)
    }

    fn cells() -> Table<Cell> {
        // SAFETY: the callers ask for cells of the map.
        unsafe { game().cells().get().table(g_blockBase.get()) }
    }

    fn units() -> Table<Unit> {
        // SAFETY: the callers ask for the ids that cells hold, which are of units in the table.
        unsafe { game().units().get().table(g_blockBase.get()) }
    }

    fn map_size() -> [i32; 2] {
        [game().width().get(), game().height().get()]
    }

    fn wide<const N: usize>(values: [i16; N]) -> [i32; N] {
        values.map(i32::from)
    }

    fn square_distance(a: [i16; 2], b: [i16; 2]) -> i32 {
        let ([ax, ay], [bx, by]) = (wide(a), wide(b));
        (ax - bx) * (ax - bx) + (ay - by) * (ay - by)
    }

    /// The first of the other units that hold the cells which `unit` would take at `cell`, row by row.
    fn holder(unit: Unit, cell: [i16; 2]) -> Option<Unit> {
        let [width, height] = map_size();
        let ([left, top], [columns, rows]) = (wide(cell), wide(unit.footprint().get()));
        let own = unit.id().get();
        for y in top.max(0)..(top + rows).min(height) {
            for x in left.max(0)..(left + columns).min(width) {
                let id = cells().nth((y * width + x) as u32).unit().get();
                if id != 0 && id != own {
                    return Some(units().nth(id as u32));
                }
            }
        }
        None
    }

    fn fits(unit: Unit, def: UnitDef, cell: [i16; 2]) -> bool {
        import::can_place(def, unit.id().get() as i32, &cell, Mode::GROUNDED.get() as i32) != 0
    }

    /// The motion and the goal of a unit on the ground that finds its own way, which no structure has.
    fn driver(unit: Unit) -> Option<(UnitMotion, AiSearchGoal)> {
        let motion = follow(unit.motion().get())?;
        match Goal::of_motion(motion)? {
            Goal::Search(goal) => Some((motion, goal)),
            _ => None,
        }
    }

    fn is_own(unit: Unit, other: Unit) -> bool {
        unit.player_index().get() == other.player_index().get()
    }

    fn has_target(goal: AiSearchGoal) -> bool {
        !PathGoal::from(goal).target().get().is_null()
    }

    fn has_route(goal: AiSearchGoal) -> bool {
        Goal::Search(goal).has_route()
    }

    /// Kinds of orders.
    const ATTACK_CHASE: u8 = 6;
    const MOVE_GROUND: u8 = 26;
    const PATROL: u8 = 29;
    const REPAIR_PATROL: u8 = 34;

    fn has_nothing_to_do(unit: Unit) -> bool {
        /// Of `Order.flags_42`: the order a unit has when it has no other.
        const IDLE: u32 = 0x20000;
        follow(unit.list().get()).is_none_or(|order| order.flags_42().get() & IDLE != 0)
    }

    fn is_going_nowhere(goal: AiSearchGoal) -> bool {
        !has_target(goal) && !has_route(goal)
    }

    /// Whether a unit stands with nothing to do.
    fn is_parked(unit: Unit) -> bool {
        driver(unit).is_some_and(|(_, goal)| is_going_nowhere(goal)) && has_nothing_to_do(unit)
    }

    fn holds_position(unit: Unit) -> bool {
        const STANCE: u32 = 3 << 18;
        unit.flags().get() & STANCE == 0
    }

    fn middle(unit: Unit, cell: [i16; 2]) -> [i16; 2] {
        centre(cell, unit.footprint().get()).map(|along| (along >> 16) as i16)
    }

    /// Gives a unit the straight way to a cell.
    fn go_straight(unit: Unit, goal: AiSearchGoal, cell: [i16; 2]) {
        goal.points().item(0).set(whole_pos(unit));
        goal.points().item(1).set(middle(unit, cell));
        goal.count().set(2);
        goal.flags().update(|flags| flags | search::HAS_ROUTE | search::CHANGED);
    }

    /// What tells the first order of a unit from every other: where it lies, and the tick it was made at.
    fn first_order(unit: Unit) -> [[i16; 2]; 2] {
        let list = unit.list().get();
        let created = follow(list).map_or(0, |order| order.created().get());
        [list.offset(), created].map(|word| [word as i16, (word >> 16) as i16])
    }

    /// Gives a unit without a target the straight way to a cell. The points after the way's two keep the unit's first order, for
    /// `has_other_order`.
    fn send(unit: Unit, goal: AiSearchGoal, cell: [i16; 2]) {
        go_straight(unit, goal, cell);
        let [at, created] = first_order(unit);
        goal.points().item(2).set(at);
        goal.points().item(3).set(created);
    }

    /// Whether the first order of a unit is another one than when it was sent on its way.
    fn has_other_order(unit: Unit, goal: AiSearchGoal) -> bool {
        first_order(unit) != [goal.points().item(2).get(), goal.points().item(3).get()]
    }

    /// Where a unit is to stand in the end.
    #[derive(Clone, Copy)]
    enum Spot {
        /// The cell of its last order, a move.
        Order(ApproachRadius),
        /// The end of the way that another unit has given it.
        Way,
    }

    impl Spot {
        fn of(goal: AiSearchGoal) -> Option<Self> {
            /// A disc with a smaller radius has one cell.
            const CELL: i32 = 16;
            let Some(target) = follow(PathGoal::from(goal).target().get()) else {
                return (has_route(goal) && goal.count().get() == 2).then_some(Spot::Way);
            };
            let order = follow(target.source().get())?;
            let is_last_move = order.kind().get() == MOVE_GROUND && order.next().get().is_null();
            match Target::of(target)? {
                Target::Disc(disc) if is_last_move && disc.radius().get() < CELL => Some(Spot::Order(disc)),
                _ => None,
            }
        }

        fn cell(self, unit: Unit, goal: AiSearchGoal) -> [i16; 2] {
            match self {
                Spot::Order(disc) => disc.pos().get(),
                Spot::Way => {
                    let [x, z] = goal.points().item(1).get().map(|along| (along as i32) << 16);
                    cell_of(x, z, unit.footprint().get())
                }
            }
        }

        fn change(self, unit: Unit, goal: AiSearchGoal, cell: [i16; 2]) {
            if let Spot::Order(disc) = self {
                disc.pos().set(cell);
                // A search that is under way would lead to the old cell.
                import::path_cancel(reference(PathGoal::from(goal)));
                goal.flags().update(|flags| flags & !search::WANTS_ROUTE);
            }
            go_straight(unit, goal, cell);
        }
    }

    /// The cell that a unit goes on to along one axis when it can't take `cell`, which is a step along both.
    pub fn slide(unit: Unit, def: UnitDef, cell: [i16; 2]) -> Option<[i16; 2]> {
        let old = unit.cell().get();
        if cell[0] == old[0] || cell[1] == old[1] {
            return None;
        }
        [[cell[0], old[1]], [old[0], cell[1]]].into_iter().find(|cell| fits(unit, def, *cell))
    }

    /// Whether the ground of all the cells that a unit takes at `cell` is for it, and `may_share` holds for each other unit on them.
    fn is_open(unit: Unit, def: UnitDef, cell: [i16; 2], mut may_share: impl FnMut(Unit) -> bool) -> bool {
        let [width, height] = map_size();
        let ([left, top], [columns, rows]) = (wide(cell), wide(def.footprint().get()));
        if left < 0 || top < 0 || left + columns >= width || top + rows >= height {
            return false;
        }
        let own = unit.id().get();
        let mut last = 0;
        for y in top..top + rows {
            for x in left..left + columns {
                let cell = cells().nth((y * width + x) as u32);
                let id = cell.unit().get();
                if id != 0 && id != own && id != last {
                    if !may_share(units().nth(id as u32)) {
                        return false;
                    }
                    last = id;
                }
                if !has_ground_for(def, cell) || has_obstacle(x, y) {
                    return false;
                }
            }
        }
        true
    }

    /// Whether a unit that `cell` has no room for goes there all the same, through others of its player.
    pub fn passes(unit: Unit, motion: UnitMotion, def: UnitDef, cell: [i16; 2]) -> bool {
        let Some((_, goal)) = driver(unit) else { return false };
        let mut is_held = false;
        let mut is_inside = false;
        let is_open = is_open(unit, def, cell, |other| {
            let overlaps = overlaps(unit, other);
            is_held = true;
            is_inside |= overlaps;
            is_own(unit, other) && driver(other).is_some_and(|(_, other_goal)| overlaps || has_target(other_goal) && faces(unit, other))
        });
        is_open && is_held && (is_inside || held(motion) >= TENS_TO_PASS && !stops_soon(unit, goal))
    }

    /// Whether a unit is near the place that it stops at.
    fn stops_soon(unit: Unit, goal: AiSearchGoal) -> bool {
        let here = unit.cell().get();
        let is_near = |cell: [i16; 2], radius: i32| square_distance(here, cell) <= (radius / 16 + CLOSE) * (radius / 16 + CLOSE);
        let Some(target) = follow(PathGoal::from(goal).target().get()) else {
            return Spot::of(goal).is_some_and(|spot| is_near(spot.cell(unit, goal), 0));
        };
        let is_patrol = |order: Order| matches!(order.kind().get(), PATROL | REPAIR_PATROL);
        let is_move = |order: Order| order.kind().get() == MOVE_GROUND;
        let goes_on_after = |order: Order| {
            is_patrol(order) || is_move(order) && follow(order.next().get()).is_some_and(|next| is_move(next) || is_patrol(next))
        };
        if follow(target.source().get()).is_some_and(goes_on_after) {
            return false;
        }
        match Target::of(target) {
            Some(Target::Disc(disc)) => is_near(disc.pos().get(), disc.radius().get()),
            Some(Target::Ring(ring)) => is_near(ring.pos().get(), ring.outer().get()),
            Some(Target::Marker(marker)) => {
                let is_beside = |at: i16, first: i32, last: i32| (first - CLOSE..=last + CLOSE).contains(&(at as i32));
                is_beside(here[0], marker.x1().get(), marker.x2().get()) && is_beside(here[1], marker.y1().get(), marker.y2().get())
            }
            Some(Target::Move(order)) => {
                let [x, _, z] = order.pos().get();
                is_near(cell_of(x, z, unit.footprint().get()), order.approach_radius().get() as i32)
            }
            _ => false,
        }
    }

    fn overlaps(a: Unit, b: Unit) -> bool {
        let ([ax, ay], [bx, by]) = (wide(a.cell().get()), wide(b.cell().get()));
        let ([a_columns, a_rows], [b_columns, b_rows]) = (wide(a.footprint().get()), wide(b.footprint().get()));
        ax < bx + b_columns && bx < ax + a_columns && ay < by + b_rows && by < ay + a_rows
    }

    /// Whether the headings of two units are at least 112.5 degrees apart.
    fn faces(unit: Unit, other: Unit) -> bool {
        const APART: i32 = 0x5000;
        (other.heading().get().wrapping_sub(unit.heading().get()) as i32).abs() >= APART
    }

    /// Whether the heights of a cell are for a unit type, as `map.CanPlaceUnitFootprint` has it.
    fn has_ground_for(def: UnitDef, cell: Cell) -> bool {
        let sea = game().sea_level().get() as i32;
        let (low, high) = (cell.low().get() as i32, cell.high().get() as i32);
        let slope = high - low;
        low >= sea - def.max_water_depth().get() as i32
            && high <= sea - def.min_water_depth().get() as i32
            && (slope <= def.max_slope().get() as i32 || low < sea && slope <= def.max_water_slope().get() as i32)
    }

    /// Whether a feature blocks a cell of the map, or a number that no feature has.
    fn has_obstacle(x: i32, y: i32) -> bool {
        const BLOCKING: u16 = 0x40;
        /// The values from here on are no feature's number.
        const SPECIAL: u16 = 0xfffb;
        /// The cell is a part of the feature whose first cell its offsets lead to.
        const PART: u16 = 0xfffe;
        const BARE: u16 = 0xffff;
        let [width, _] = map_size();
        let index = y * width + x;
        let cell = cells().nth(index as u32);
        let number = match cell.feature().get() {
            BARE => return false,
            PART => {
                let back = cell.offset_y().get() as i32 * width + cell.offset_x().get() as i32;
                match cells().nth(index.wrapping_sub(back) as u32).feature().get() {
                    number if number < SPECIAL => number,
                    _ => return false,
                }
            }
            number if number < SPECIAL && (number as i32) < game().feature_count().get() => number,
            _ => return true,
        };
        // SAFETY: the number is one of the table's.
        let features: Table<Feature> = unsafe { game().features().get().table(g_blockBase.get()) };
        features.nth(number as u32).flags().get() & BLOCKING != 0
    }

    /// `unit` can't go on to `cell`.
    pub fn hold_up(unit: Unit, motion: UnitMotion, cell: [i16; 2]) {
        if is_turn_of(unit, 10) {
            set_held(motion, (held(motion) + 1).min(HELD_MAX));
        }
        let Some((_, goal)) = driver(unit) else { return };
        let Some(spot) = Spot::of(goal) else { return };
        if matches!(spot, Spot::Order(_)) && settles(unit, motion, goal, spot) {
            return;
        }
        if let Some(other) = holder(unit, cell).filter(|other| is_own(unit, *other) && is_parked(*other) && !holds_position(*other)) {
            change_places(unit, motion, goal, spot, other);
        }
    }

    /// A unit that has got nowhere for a while beside its spot stays there, and one a little farther away looks for another place after
    /// ten seconds.
    fn settles(unit: Unit, motion: UnitMotion, goal: AiSearchGoal, spot: Spot) -> bool {
        const BESIDE: i32 = 2;
        let to = spot.cell(unit, goal);
        let away = square_distance(unit.cell().get(), to);
        if held(motion) >= TENS_TO_SETTLE && away <= BESIDE * BESIDE {
            spot.change(unit, goal, unit.cell().get());
            true
        } else if held(motion) >= TENS_TO_SETTLE_FARTHER && away <= FARTHER * FARTHER {
            spot.change(unit, goal, next_place(unit, to));
            set_held(motion, 0);
            true
        } else {
            false
        }
    }

    /// Near its spot, a unit that finds a parked one in its way takes that one's place, and the parked one goes on to the spot. When a
    /// parked unit has the spot already, it takes a place beside it.
    fn change_places(unit: Unit, motion: UnitMotion, goal: AiSearchGoal, spot: Spot, parked: Unit) {
        let to = spot.cell(unit, goal);
        let (here, there) = (unit.cell().get(), parked.cell().get());
        let away = square_distance(here, to);
        if away > NEAR * NEAR {
            return;
        }
        if let Some(taker) = holder(unit, to) {
            if held(motion) >= TENS_TO_SETTLE && is_own(unit, taker) && is_parked(taker) {
                spot.change(unit, goal, next_place(unit, to));
                set_held(motion, 0);
            }
            return;
        }
        let Some((parked_motion, parked_goal)) = driver(parked) else { return };
        let Some(def) = follow(parked.def().get()) else { return };
        let is_nearer = unit.footprint().get() == parked.footprint().get() && square_distance(there, to) < away;
        if is_nearer && fits(parked, def, to) && has_only_own_units_before(parked, to) {
            spot.change(unit, goal, there);
            send(parked, parked_goal, to);
            set_held(parked_motion, 0);
        }
    }

    /// The place for a unit whose spot `to` is taken: of the rows and columns round it, a free one that is nearer to it than the unit,
    /// or the unit's own cell when there is none.
    fn next_place(unit: Unit, to: [i16; 2]) -> [i16; 2] {
        const RINGS: i32 = 4;
        let here = unit.cell().get();
        let Some(def) = follow(unit.def().get()) else { return here };
        let [columns, rows] = wide(unit.footprint().get()).map(|cells| cells + 1);
        let [x, y] = wide(to);
        let away = square_distance(here, to);
        for ring in 1..=RINGS {
            let mut best = None;
            for i in -ring..=ring {
                for j in -ring..=ring {
                    if i.abs().max(j.abs()) != ring {
                        continue;
                    }
                    let cell = [(x + i * columns) as i16, (y + j * rows) as i16];
                    let way = square_distance(here, cell);
                    if square_distance(cell, to) < away && best.is_none_or(|(least, _)| way < least) && fits(unit, def, cell) {
                        best = Some((way, cell));
                    }
                }
            }
            if let Some((_, cell)) = best {
                return cell;
            }
        }
        here
    }

    /// Whether a unit that a search has found no route for goes on all the same, as units that wait for each other are no walls: near its
    /// spot straight at it, when only units of its player are between, and otherwise by the route it has. One that has neither, but is
    /// almost there, waits, and stays there in the end.
    pub fn goes_on(goal: AiSearchGoal) -> bool {
        /// How long a search takes at least, in tens of ticks.
        const TENS_OF_A_SEARCH: u8 = 6;
        let Some((unit, motion)) = goal_is_on(goal) else { return false };
        let Some(spot @ Spot::Order(_)) = Spot::of(goal) else { return false };
        let (here, to) = (unit.cell().get(), spot.cell(unit, goal));
        let away = square_distance(here, to);
        if away == 0 {
            return false;
        }
        if away <= NEAR * NEAR && has_only_own_units_before(unit, to) {
            go_straight(unit, goal, to);
            return true;
        }
        // A way of two points may be a straight one that no search has given.
        let is_way_open = || has_only_own_units_before(unit, Spot::Way.cell(unit, goal));
        if has_route(goal) && (goal.count().get() > 2 || goal.count().get() == 2 && is_way_open()) {
            return true;
        }
        if away > FARTHER * FARTHER {
            return false;
        }
        set_held(motion, (held(motion) + TENS_OF_A_SEARCH).min(HELD_MAX));
        if held(motion) >= TENS_TO_SETTLE_FARTHER {
            spot.change(unit, goal, here);
        }
        true
    }

    /// Whether nothing but units of its player that can drive stands between a unit and a cell, in a straight line.
    fn has_only_own_units_before(unit: Unit, to: [i16; 2]) -> bool {
        let Some(def) = follow(unit.def().get()) else { return false };
        let (from, to) = (wide(unit.cell().get()), wide(to));
        let steps = (to[0] - from[0]).abs().max((to[1] - from[1]).abs());
        (1..=steps).all(|step| {
            let cell = [0, 1].map(|axis| (from[axis] + (to[axis] - from[axis]) * step / steps) as i16);
            is_open(unit, def, cell, |other| is_own(unit, other) && driver(other).is_some())
        })
    }

    /// The tick of a unit without a target: it ends the way that another unit has given it, and leaves the cells of others.
    pub fn tick_without_target(goal: AiSearchGoal) {
        let Some((unit, motion)) = goal_is_on(goal) else { return };
        if has_route(goal) && goal.count().get() >= 2 {
            let is_there = middle(unit, unit.cell().get()) == goal.points().item(1).get();
            let is_told_otherwise = has_other_order(unit, goal) || !unit.carrier().get().is_null();
            if is_there || is_told_otherwise || held(motion) >= TENS_TO_GIVE_UP_A_WAY {
                goal.count().set(0);
                goal.flags().update(|flags| flags & !search::HAS_ROUTE | search::CHANGED);
                set_held(motion, 0);
            }
        } else if motion.speed().get() == 0 && is_turn_of(unit, 8) {
            step_off(unit, goal);
        }
    }

    /// Has a unit that has stopped on another one's cells, with nothing to do or to shoot from there, go to the nearest cell with room that
    /// it can drive to in a straight line.
    fn step_off(unit: Unit, goal: AiSearchGoal) {
        /// Of `Unit.flags`: the unit waits for cells that another one holds.
        const CLAIM_PENDING: u32 = 0x0800_0000;
        const FARTHEST: i32 = 6;
        /// From up, against the clock.
        const WAYS: [[i32; 2]; 8] = [[0, -1], [-1, -1], [-1, 0], [-1, 1], [0, 1], [1, 1], [1, 0], [1, -1]];
        let attacks = || follow(unit.list().get()).is_some_and(|order| order.kind().get() == ATTACK_CHASE);
        if unit.flags().get() & CLAIM_PENDING == 0 || !is_going_nowhere(goal) || !(has_nothing_to_do(unit) || attacks()) {
            return;
        }
        let Some(def) = follow(unit.def().get()) else { return };
        let [x, y] = wide(unit.cell().get());
        let mut is_way_open = [true; WAYS.len()];
        for steps in 1..=FARTHEST {
            for ([dx, dy], is_way_open) in WAYS.into_iter().zip(&mut is_way_open).filter(|(_, is_way_open)| **is_way_open) {
                let cell = [(x + dx * steps) as i16, (y + dy * steps) as i16];
                if fits(unit, def, cell) {
                    return send(unit, goal, cell);
                }
                *is_way_open = is_open(unit, def, cell, |other| is_own(unit, other) && driver(other).is_some() && overlaps(unit, other));
            }
        }
    }
}

#[cfg(not(feature = "mods"))]
mod rules {
    use btm_abi::{AiSearchGoal, Unit, UnitDef, UnitMotion};

    #[inline(always)]
    pub fn is_on(_def: UnitDef) -> bool {
        false
    }

    pub fn moved_on(_motion: UnitMotion) {}

    #[inline(always)]
    pub fn start_over(_goal: AiSearchGoal) {}

    #[inline(always)]
    pub fn slide(_unit: Unit, _def: UnitDef, _cell: [i16; 2]) -> Option<[i16; 2]> {
        None
    }

    #[inline(always)]
    pub fn passes(_unit: Unit, _motion: UnitMotion, _def: UnitDef, _cell: [i16; 2]) -> bool {
        false
    }

    #[inline(always)]
    pub fn hold_up(_unit: Unit, _motion: UnitMotion, _cell: [i16; 2]) {}

    #[inline(always)]
    pub fn goes_on(_goal: AiSearchGoal) -> bool {
        false
    }

    #[inline(always)]
    pub fn tick_without_target(_goal: AiSearchGoal) {}
}
