//! Where a unit is built.
use crate::block::{game, sim, unit_type, Cell2, Vec3};
use crate::heap::Heap;
use crate::import::{can_build, can_place, random, surface_metal};
use crate::math::{cell_of, centre_of, direction, length, minus, plus, resized, square_sum, units};
use crate::vector::cells;
use btm_abi::{PlayerAi, UnitDef};

/// The build position search: a place for the type near `start`, at height 0.
pub fn find(ai: PlayerAi, start: Vec3, number: u16) -> Option<Vec3> {
    let mut range = ai.search_radius().get();
    if range < game().base_x().get().max(game().base_y().get()) {
        range = range.wrapping_add(160);
        ai.search_radius().set(range);
    }
    let from = moved_toward(start, ai.centre().get(), units(range));
    let def = unit_type(number as u32);
    let surface_metal = surface_metal();
    let cell = if def.extracts_metal().get() != 0.0 && surface_metal < random(255) {
        find_metal(ai, def, from, range.wrapping_mul(4))
    } else {
        find_any(ai, def, from, range)
    }?;
    ai.search_radius().set(0);
    Some(centre_of(cell, def.footprint().get()))
}

/// The place at most `limit` from `start` on the way to another.
fn moved_toward(start: Vec3, end: Vec3, limit: i32) -> Vec3 {
    let way = minus(end, start);
    let length = length(way);
    if limit >= length { end } else { plus(start, resized(way, length, limit)) }
}

fn metal_sum() -> i32 {
    sim().last_place_metal_sum().get()
}

fn square_distance(a: Cell2, b: Cell2) -> i32 {
    square_sum(a[0] as i32 - b[0] as i32, a[1] as i32 - b[1] as i32)
}

/// The feature placement search: the cell with the most metal of those near the player's metal cells.
fn find_metal(ai: PlayerAi, def: UnitDef, pos: Vec3, range: i32) -> Option<Cell2> {
    /// How much farther than the first cell found, as a square, one may be.
    const FARTHER: i32 = 160;
    let cells = cells(ai);
    let count = cells.count();
    if count == 0 {
        return None;
    }
    let footprint = def.footprint().get();
    let origin = cell_of(pos, footprint);
    let most = range.wrapping_mul(range);
    let mut near = Heap::new(count);
    for place in 0..count {
        let cell = cells.values().nth(place).get().cell;
        let distance = square_distance(cell, origin);
        if distance <= most {
            near.add(cell, -(distance as f32));
        }
    }
    near.order();
    let mut best = 0;
    let mut found = None;
    let mut first = None;
    while let Some([x, y]) = near.take() {
        let corner = |at: i16, size: i16| at as i32 - (size as i32 - 3) / 2;
        let (x, y) = (corner(x, footprint[0]), corner(y, footprint[1]));
        let distance = square_sum(x.wrapping_sub(origin[0] as i32), y.wrapping_sub(origin[1] as i32));
        if first.is_some_and(|first: i32| distance > first.wrapping_add(FARTHER)) {
            break;
        }
        let cell = [x as i16, y as i16];
        if can_build(def, &cell) && metal_sum() > best {
            best = metal_sum();
            found = Some(cell);
            first = first.or(Some(distance));
        }
    }
    near.end();
    found
}

/// The random placement search.
fn find_any(ai: PlayerAi, def: UnitDef, pos: Vec3, range: i32) -> Option<Cell2> {
    const ATTEMPTS: u32 = 30;
    let surface_metal = surface_metal();
    let footprint = def.footprint().get();
    let (spacing, offset, margin) = if def.min_water_depth().get() < 0 {
        (ai.land_spacing().get(), ai.land_offset().get(), ai.land_margin().get())
    } else {
        (ai.water_spacing().get(), ai.water_offset().get(), ai.water_margin().get())
    };
    let on_grid = |cell: Cell2, axis: usize| {
        let spacing = spacing[axis] as i32;
        let place = random(spacing.wrapping_sub(margin).wrapping_sub(footprint[axis] as i32));
        (cell[axis] as i32 / spacing.max(1)).wrapping_mul(spacing).wrapping_add(offset[axis] as i32).wrapping_add(place) as i16
    };
    let most = surface_metal.wrapping_mul(footprint[1] as i32).wrapping_mul(footprint[0] as i32).wrapping_mul(2);
    (0..ATTEMPTS).find_map(|_| {
        let distance = units(random(range));
        let near = cell_of(plus(pos, direction(random(0x10000), distance)), footprint);
        let x = on_grid(near, 0);
        let cell = [x, on_grid(near, 1)];
        (can_place(def, &cell) && metal_sum() <= most).then_some(cell)
    })
}
