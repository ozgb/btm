//! The pass maps: where the units of each movement class can stand, and the refresh of a part of them.
use crate::block::{array, block_base, game, sim, stamp, table, unit_flags, Map, Rect};
use crate::import::{Cause, CellsChanged, Effect};
use crate::passbuild::Pass;
use btm_abi::{Array, Field, PassMap, Record, Unit};

const CLASSES: u32 = 32;

/// A movement class, with what its pass map holds at the start of a refresh.
#[derive(Clone, Copy)]
pub struct Class {
    number: u32,
    pub columns: i32,
    pub rows: i32,
    /// The limits of a cell's heights.
    lowest: i32,
    highest: i32,
    max_slope: u8,
    bad_slope: u8,
    max_water_slope: u8,
    bad_water_slope: u8,
    /// Units that last moved before this tick block the class.
    window: u32,
    pub width: u32,
    pub height: u32,
    words: Option<Words>,
}

/// The words of a pass map: two bits a cell, 16 rows of a column in a word.
#[derive(Clone, Copy)]
pub struct Words {
    words: Array<u32>,
    width: u32,
}

impl Words {
    pub fn of(pass_map: PassMap) -> Self {
        Words { words: array(pass_map.words().get()), width: pass_map.width().get() }
    }

    fn place(self, x: u32, y: u32) -> (Field<u32>, u32) {
        (self.words.nth((y >> 4).wrapping_mul(self.width).wrapping_add(x)), 2 * (y & 15))
    }

    pub fn get(self, x: u32, y: u32) -> u32 {
        let (word, shift) = self.place(x, y);
        word.get() >> shift & 3
    }

    fn set(self, x: u32, y: u32, value: Pass) {
        let (word, shift) = self.place(x, y);
        word.set(word.get() & !(3 << shift) | (value as u32) << shift);
    }

    /// As `set`, for a cell whose bits are still 0.
    pub fn put(self, x: u32, y: u32, value: Pass) {
        let (word, shift) = self.place(x, y);
        word.set(word.get() | (value as u32) << shift);
    }
}

impl Class {
    pub fn now(map: &Map, number: u32) -> Self {
        let pass_map = sim().pass_map(number);
        let [columns, rows] = pass_map.footprint().get().map(i32::from);
        Class {
            number,
            columns,
            rows,
            lowest: map.sea_level - pass_map.max_water_depth().get() as i32,
            highest: map.sea_level - pass_map.min_water_depth().get() as i32,
            max_slope: pass_map.max_slope().get(),
            bad_slope: pass_map.bad_slope().get(),
            max_water_slope: pass_map.max_water_slope().get(),
            bad_water_slope: pass_map.bad_water_slope().get(),
            window: pass_map.last_tick().get(),
            width: pass_map.width().get(),
            height: pass_map.height().get(),
            words: (!pass_map.words().get().is_null()).then(|| Words::of(pass_map)),
        }
    }

    /// The value of a cell of the map by itself.
    pub fn pass(&self, map: &Map, x: i32, y: i32) -> Pass {
        if map.is_blocked(x, y) {
            return Pass::Closed;
        }
        let cell = map.cell(x, y);
        let holder = cell.unit().get();
        if holder != 0 && stamp(map.unit(holder)).is_none_or(|stamp| stamp.get() < self.window) {
            return Pass::Closed;
        }
        let (low, high) = (cell.low().get(), cell.high().get());
        if (low as i32) < self.lowest || high as i32 > self.highest {
            return Pass::Closed;
        }
        let slope = high.wrapping_sub(low);
        let (bad, max) =
            if (low as i32) < map.sea_level { (self.bad_water_slope, self.max_water_slope) } else { (self.bad_slope, self.max_slope) };
        if slope <= bad {
            Pass::Open
        } else if slope <= max {
            Pass::Costly
        } else {
            Pass::Closed
        }
    }

    /// The value of a footprint whose left top cell is (x, y).
    fn footprint_pass(&self, map: &Map, x: i32, y: i32) -> Pass {
        let block = Rect { x, y, width: self.columns, height: self.rows };
        if x < 0 || y < 0 || !map.has_room_for(block) || !block.all(|_, x, y| self.pass(map, x, y) != Pass::Closed) {
            return Pass::Closed;
        }
        // The full build has no such edge at the right and the bottom (Q4).
        let is_inside = x >= 1 && y >= 1 && x + self.columns <= map.width - 2 && y + self.rows <= map.height - 2;
        let grown = Rect { x: x - 1, y: y - 1, width: self.columns + 2, height: self.rows + 2 };
        if is_inside && grown.all(|_, x, y| self.pass(map, x, y) == Pass::Open) {
            Pass::Open
        } else {
            Pass::Costly
        }
    }

    /// Refreshes the values that the cells of `rect` have a part in.
    fn rebuild(&self, map: &Map, rect: Rect) {
        let Some(words) = self.words else { return };
        let left = rect.x.wrapping_sub(self.columns).max(0);
        let top = rect.y.wrapping_sub(self.rows).max(0);
        let right = (rect.x.wrapping_add(rect.width).wrapping_add(1) as u32).min(self.width) as i32;
        let bottom = (rect.y.wrapping_add(rect.height).wrapping_add(1) as u32).min(self.height) as i32;
        for y in top..bottom {
            for x in left..right {
                words.set(x as u32, y as u32, self.footprint_pass(map, x, y));
            }
        }
    }

    /// Tells pathfinding of a rebuild.
    fn report(&self, rect: Rect, cause: Cause) {
        let left = rect.x.wrapping_sub(self.columns).max(0);
        let top = rect.y.wrapping_sub(self.rows).max(0);
        let right = rect.x.wrapping_add(rect.width).min((self.width as i32).wrapping_sub(1));
        let bottom = rect.y.wrapping_add(rect.height).min((self.height as i32).wrapping_sub(1));
        CellsChanged::new([left, top, right, bottom], self.number, cause).publish();
    }
}

fn refresh(map: &Map, number: u32, rect: Rect) {
    let class = Class::now(map, number);
    class.rebuild(map, rect);
    class.report(rect, Cause::Units);
}

/// Refreshes `rect` in the map of every defined class, and then reports each.
pub fn refresh_defined(map: &Map, rect: Rect, cause: Cause) {
    let defined = || sim().pass_maps().filter(|(_, pass_map)| pass_map.defined().get() != 0).map(|(number, _)| Class::now(map, number));
    defined().for_each(|class| class.rebuild(map, rect));
    defined().for_each(|class| class.report(rect, cause));
}

/// Stamps a unit that leaves its cells, and refreshes them for the classes that it blocked.
pub fn refresh_left(map: &Map, unit: Unit) {
    let rect = Rect::of(unit);
    let Some(stamp) = stamp(unit) else {
        refresh_defined(map, rect, Cause::Units);
        return;
    };
    let moved = stamp.get();
    stamp.set(game().ticks().get());
    // Whether the class is defined isn't looked at (Q6).
    for (number, pass_map) in sim().pass_maps() {
        if pass_map.last_tick().get() > moved {
            refresh(map, number, rect);
        }
    }
}

/// Moves the window of a class up to 30 ticks ago, and refreshes the units that fall out of it.
pub fn refresh_moved(class: u32, unit: Unit) {
    const WINDOW: u32 = 30;
    let class = class % CLASSES;
    let Some(own_stamp) = stamp(unit) else { return };
    let map = Map::now();
    let now = game().ticks().get();
    let last_tick = sim().pass_map(class).last_tick();
    let (before, after) = (last_tick.get(), now.saturating_sub(WINDOW));
    let moved = own_stamp.get();
    last_tick.set(after);
    // Until the end of the call the unit moves now (Q27).
    own_stamp.set(now);
    if moved < before {
        refresh(&map, class, Rect::of(unit));
    }
    if after != before {
        let units = table(game().units().get());
        let last = block_base().wrapping_add(game().units_end().get().offset());
        let mut index = 1;
        while units.nth(index).addr() <= last {
            let other = units.nth(index);
            index += 1;
            if other.flags().get() & unit_flags::ALIVE == 0 {
                continue;
            }
            if stamp(other).is_some_and(|stamp| (before..after).contains(&stamp.get())) {
                refresh(&map, class, Rect::of(other));
            }
        }
    }
    own_stamp.set(moved);
}

/// Refreshes the cells of a unit that is out of the window of a class.
pub fn refresh_if_stale(class: u32, unit: Unit) {
    let class = class % CLASSES;
    let window = sim().pass_map(class).last_tick().get();
    if stamp(unit).is_some_and(|stamp| stamp.get() < window) {
        refresh(&Map::now(), class, Rect::of(unit));
    }
}
