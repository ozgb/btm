//! The tests of a place for a unit, and the height of the ground.
use crate::block::{array, feature_flags, follow, game, sim, whole, Map, Position, Rect, MARKED};
use crate::claim::yard;
use btm_abi::{Array, Player, Unit, UnitDef};

/// The heights of the cells of a footprint that carry a building.
struct Level {
    /// 255 and 0 when no cell does.
    lowest: i32,
    highest: i32,
    ground: i32,
}

impl Level {
    fn of(map: &Map, def: UnitDef, site: Rect) -> Self {
        let yardmap = array(def.yardmap().get());
        let (mut lowest, mut highest) = (u8::MAX, 0);
        site.for_each(|k, x, y| {
            if yardmap.nth(k).get() & yard::LEVEL != 0 {
                let cell = map.cell(x, y);
                lowest = lowest.min(cell.low().get());
                highest = highest.max(cell.high().get());
            }
        });
        let ground = if highest < lowest { (map.sea_level as u8).wrapping_sub(def.draft().get()) } else { lowest };
        Level { lowest: lowest as i32, highest: highest as i32, ground: ground as i32 }
    }
}

fn is_seen(mask: u16, player_index: u8) -> bool {
    mask as u32 & 1u32.wrapping_shl(player_index as u32) != 0
}

/// Whether the units on a site that a player asks about count for them, or `None` when the player may not build there.
fn visibility(map: &Map, site: Rect, player: Player) -> Option<bool> {
    const HIDES_UNSEEN: u16 = 2;
    let half_cells = |first: i32, size: i32| whole(size.wrapping_add(first.wrapping_mul(2)).wrapping_mul(1 << 19));
    let height = map.cell(site.x, site.y).height().get() as i32;
    let x = half_cells(site.x, site.width) >> 5;
    let y = (half_cells(site.y, site.height) - height / 2) >> 5;
    let (width, height) = (player.explored_width().get(), player.explored_height().get());
    if x as u32 >= width as u32 || y as u32 >= height as u32 {
        return None;
    }
    let index = width.wrapping_mul(y).wrapping_add(x) as u32;
    if !is_seen(array(game().visibility_mask().get()).nth(index).get(), game().viewed_player().get()) {
        return None;
    }
    Some(game().map_flags().get() & HIDES_UNSEEN == 0 || array(player.explored().get()).nth(index).get() != 0)
}

/// Whether a unit type can be built at `cell`. The ground level and the metal of the site go to the placement record.
pub fn can_build(map: &Map, def: UnitDef, cell: [i16; 2], type_id: u16, player: Option<Player>) -> bool {
    let sim = sim();
    sim.last_place_height().set(0);
    sim.last_place_metal_sum().set(0);
    let site = Rect::of_type(def, cell);
    if site.x < 1 || site.y < 1 || !map.has_room_for(site) {
        return false;
    }
    let units_count = match player {
        Some(player) => match visibility(map, site, player) {
            Some(seen) => seen,
            None => return false,
        },
        None => true,
    };
    let yardmap = array(def.yardmap().get());
    let mut metal = 0i32;
    let cells_fit = site.all(|k, x, y| {
        let bits = yardmap.nth(k).get();
        let cell = map.cell(x, y);
        metal = metal.wrapping_add(cell.metal().get() as i32);
        let is_marked = || cell.flags().get() & MARKED != 0;
        let is_held = || !matches!(cell.unit().get(), id if id == 0 || id == type_id);
        !(bits & yard::MARKED != 0 && units_count && is_marked()
            || bits & (yard::HELD_OPEN | yard::HELD_CLOSED) != 0 && units_count && is_held()
            || bits & yard::NOT_BLOCKED != 0 && map.is_blocked(x, y)
            || bits & yard::NOT_INDESTRUCTIBLE != 0 && map.has_feature(x, y, feature_flags::INDESTRUCTIBLE))
    });
    sim.last_place_metal_sum().set(metal);
    if !cells_fit {
        return false;
    }
    let level = Level::of(map, def, site);
    if !level_fits(map, def, site, yardmap, &level) {
        return false;
    }
    sim.last_place_height().set(level.ground);
    true
}

fn level_fits(map: &Map, def: UnitDef, site: Rect, yardmap: Array<u8>, level: &Level) -> bool {
    let mut not_above = 0;
    let mut needs_vent = false;
    let mut has_vent = false;
    site.for_each(|k, x, y| {
        let bits = yardmap.nth(k).get();
        if bits & yard::NOT_ABOVE != 0 {
            not_above = map.cell(x, y).high().get().max(not_above);
        }
        if bits & yard::GEOTHERMAL != 0 {
            needs_vent = true;
            has_vent |= map.has_feature(x, y, feature_flags::GEOTHERMAL);
        }
    });
    let not_above = not_above as i32;
    let is_steep = level.highest >= level.lowest && level.highest - level.lowest > def.max_slope().get() as i32;
    (has_vent || !needs_vent)
        && !is_steep
        && not_above <= level.ground
        && level.lowest >= map.sea_level - def.max_water_depth().get() as i32
        && level.highest.max(not_above) <= map.sea_level - def.min_water_depth().get() as i32
}

/// Whether a unit type can be placed at `cell`, where units of the type `other` don't count.
pub fn can_place(map: &Map, def: UnitDef, other: u16, cell: [i16; 2], flags: i32) -> bool {
    const TEST_MOVE: i32 = 1;
    const OFF_MAP_FITS: i32 = 2;
    let site = Rect::of_type(def, cell);
    if site.x < 0 || site.y < 0 || !map.has_room_for(site) {
        return flags == OFF_MAP_FITS;
    }
    if def.mobile().get() == 0 {
        return can_build(map, def, cell, 0, None);
    }
    if flags != TEST_MOVE {
        return true;
    }
    let lowest = map.sea_level - def.max_water_depth().get() as i32;
    let highest = map.sea_level - def.min_water_depth().get() as i32;
    let max_slope = def.max_slope().get() as i32;
    let max_water_slope = def.max_water_slope().get() as i32;
    site.all(|_, x, y| {
        let cell = map.cell(x, y);
        let (low, high) = (cell.low().get() as i32, cell.high().get() as i32);
        let slope = high - low;
        let holder = cell.unit().get();
        !map.is_blocked(x, y)
            && (holder == 0 || holder == other)
            && low >= lowest
            && high <= highest
            && (slope <= max_slope || low < map.sea_level && slope <= max_water_slope)
    })
}

/// The first cell of a footprint of `size` cells around a coordinate.
fn snap(center: i32, size: i32) -> i32 {
    (center.wrapping_sub(size.wrapping_mul(1 << 19)).wrapping_add(1 << 19) >> 20) as i16 as i32
}

fn snapped(pos: Position, [width, height]: [i16; 2]) -> Rect {
    let (width, height) = (width as i32, height as i32);
    Rect { x: snap(pos.x().get(), width), y: snap(pos.z().get(), height), width, height }
}

/// Moves a position to the middle of the cells that a structure would take there, on their ground.
pub fn snap_to_footprint(def: UnitDef, pos: Position) {
    if def.mobile().get() != 0 {
        return;
    }
    let map = Map::now();
    let site = snapped(pos, def.footprint().get());
    let is_on_map = site.x >= 1 && site.y >= 1 && map.has_room_for(site);
    let ground = if is_on_map { Level::of(&map, def, site).ground } else { 0 };
    let middle = |first: i32, size: i32| size.wrapping_add(first.wrapping_mul(2)).wrapping_mul(1 << 19);
    pos.x().set(middle(site.x, site.width));
    pos.y().set(ground.wrapping_mul(1 << 16));
    pos.z().set(middle(site.y, site.height));
}

/// Whether a unit can stand at a position, as far as its player sees.
pub fn can_stand(unit: Unit, pos: Position) -> bool {
    /// Of `UnitDef.flags1`: the spec has no names for them.
    const BIT_11: u32 = 1 << 11;
    const BIT_21: u32 = 1 << 21;
    let map = Map::now();
    let site = snapped(pos, unit.footprint().get());
    if site.x < 0 || site.y < 0 || !map.has_room_for(site) {
        return false;
    }
    // Both halves use the width (Q19).
    let half = site.width >> 2;
    let index = (site.y >> 1).wrapping_add(half).wrapping_mul(map.width >> 1).wrapping_add(site.x >> 1).wrapping_add(half);
    if !is_seen(array(game().visibility_mask().get()).nth(index as u32).get(), unit.player_index().get()) {
        return true;
    }
    let Some(def) = follow(unit.def().get()) else { return false };
    let mut lowest = map.sea_level - def.max_water_depth().get() as i32;
    let highest = map.sea_level - def.min_water_depth().get() as i32;
    if def.flags1().get() & (BIT_11 | BIT_21) == BIT_11 {
        lowest = lowest.max(map.sea_level);
    }
    let max_slope = def.max_slope().get() as i32;
    let id = unit.id().get();
    let is_free = |holder: u16| holder == 0 || holder == id;
    site.all(|_, x, y| {
        let cell = map.cell(x, y);
        let (low, high) = (cell.low().get() as i32, cell.high().get() as i32);
        !map.is_blocked(x, y)
            && cell.flags().get() & MARKED == 0
            && is_free(cell.unit().get())
            && is_free(cell.unit2().get())
            && low >= lowest
            && high <= highest
            && high - low <= max_slope
    })
}

/// The middle of the heights of the cell at a position, or `None` off the map.
pub fn mean_height(pos: Position) -> Option<i32> {
    let map = Map::now();
    // Toward zero: a position just off the left or the top is on the first cell (Q14).
    let (x, y) = (whole(pos.x().get()) / 16, whole(pos.z().get()) / 16);
    map.contains(x, y).then(|| {
        let cell = map.cell(x, y);
        (cell.low().get() as i32 + cell.high().get() as i32) >> 1
    })
}

/// The height of the ground at a position, between the four cells around it, or `None` off the map.
pub fn ground_height(pos: Position) -> Option<i32> {
    let map = Map::now();
    let (east, south) = (whole(pos.x().get()), whole(pos.z().get()));
    let (x, y) = (east >> 4, south >> 4);
    if x < 0 || x + 1 >= map.width || y < 0 || y + 1 >= map.height {
        return None;
    }
    let height = |x: i32, y: i32| map.cell(x, y).height().get() as i32;
    let between = |a: i32, b: i32, sixteenths: i32| a + (b - a) * sixteenths / 16;
    let north_side = between(height(x, y), height(x + 1, y), east & 15);
    let south_side = between(height(x, y + 1), height(x + 1, y + 1), east & 15);
    Some(between(north_side, south_side, south & 15))
}
