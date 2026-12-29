//! The grid of buckets: the chains of the units on each square of 8 by 8 cells, and the bucket of those off the map.
use crate::block::{block_base, chain, follow, game, table, Map, Position};
use crate::import;
use btm_abi::{Array, BlockRef, Bucket, Record, Table, Unit};

/// Cells to a bucket, as a shift.
pub const CELLS: u32 = 3;
/// Fixed-point units to a bucket, as a shift.
const FIXED: u32 = 23;

/// The bits of `Bucket.flags`.
mod edge {
    pub const TOP: u32 = 1;
    pub const BOTTOM: u32 = 2;
    pub const LEFT: u32 = 4;
    pub const RIGHT: u32 = 8;
    pub const OFF_MAP: u32 = 0x1f;
}

#[derive(Clone, Copy)]
pub struct Grid {
    columns: u32,
    rows: u32,
    first: BlockRef<Bucket>,
}

impl Grid {
    pub fn now() -> Self {
        let game = game();
        Grid { columns: game.bucket_columns().get(), rows: game.bucket_rows().get(), first: game.buckets().get() }
    }

    fn bucket(self, column: u32, row: u32) -> Bucket {
        table(self.first).nth(row.wrapping_mul(self.columns).wrapping_add(column))
    }

    /// The bucket of a column and a row, or `None` when they are not of the grid.
    pub fn get(self, column: i32, row: i32) -> Option<Bucket> {
        let (column, row) = (column as u32, row as u32);
        (column < self.columns && row < self.rows).then(|| self.bucket(column, row))
    }

    /// The bucket of a position, which may be none of the grid (Q3).
    pub fn at(self, [x, _, z]: [i32; 3]) -> Bucket {
        self.bucket((x >> FIXED) as u32, (z >> FIXED) as u32)
    }
}

/// Puts a unit in the chain of a bucket, and takes it out of the one it is in. A carried unit is in no bucket's chain.
pub fn file(unit: Unit, bucket: Bucket) {
    let bucket_ref = BlockRef::to(bucket, block_base());
    let current = unit.bucket().get();
    if current.offset() == bucket_ref.offset() {
        return;
    }
    if unit.carrier().get().is_null() {
        if let Some(current) = follow(current) {
            unlink(current, unit);
        }
        prepend(bucket, unit);
    }
    unit.bucket().set(bucket_ref);
}

pub fn prepend(bucket: Bucket, unit: Unit) {
    unit.cargo_next().set(bucket.head().get());
    bucket.head().set(BlockRef::to(unit, block_base()));
}

/// Takes a unit out of a chain, and leaves its own `cargo_next`.
pub fn unlink(bucket: Bucket, unit: Unit) {
    let mut link = bucket.head();
    while let Some(next) = follow(link.get()) {
        if next.addr() == unit.addr() {
            link.set(unit.cargo_next().get());
            return;
        }
        link = next.cargo_next();
    }
}

pub fn contains(bucket: Bucket, unit: Unit) -> bool {
    chain(bucket.head().get()).any(|other| other.addr() == unit.addr())
}

/// Writes the ids of the units within `range` of a position, after the first `skip`, and returns how many.
pub fn units_in_range(pos: Position, range: i32, mut skip: i32, ids: Array<u16>, capacity: i32) -> i32 {
    let grid = Grid::now();
    if grid.columns == 0 || grid.rows == 0 {
        return 0;
    }
    let (x, z) = (pos.x().get(), pos.z().get());
    let bucket_of = |coordinate: i32, count: u32| (coordinate >> FIXED).max(0).min((count - 1) as i32);
    let first_column = bucket_of(x.wrapping_sub(range), grid.columns);
    let last_column = bucket_of(x.wrapping_add(range), grid.columns);
    let first_row = bucket_of(z.wrapping_sub(range), grid.rows);
    let last_row = bucket_of(z.wrapping_add(range), grid.rows);
    let limit = square_high(range);
    let mut count = 0;
    for row in first_row..last_row + 1 {
        for column in first_column..last_column + 1 {
            for unit in chain(grid.bucket(column as u32, row as u32).head().get()) {
                let [unit_x, _, unit_z] = unit.pos().get();
                let distance = square_high(unit_x.wrapping_sub(x)).wrapping_add(square_high(unit_z.wrapping_sub(z)));
                if distance > limit {
                    continue;
                }
                if skip > 0 {
                    skip -= 1;
                    continue;
                }
                // A negative capacity is none (Q13).
                if count == capacity {
                    return count;
                }
                ids.nth(count as u32).set(unit.id().get());
                count += 1;
            }
        }
    }
    count
}

/// The high half of the square of `a`.
fn square_high(a: i32) -> i32 {
    ((a as i64 * a as i64) >> 32) as i32
}

/// Allocates the grid and the off-map bucket, for the size of the map.
pub fn allocate() {
    const TO_FIXED: i32 = 1 << 16;
    const ROUND_UP: i32 = (1 << FIXED) - 1;
    let game = game();
    let width_fixed = game.base_x().get().wrapping_mul(TO_FIXED);
    let height_fixed = game.base_y().get().wrapping_mul(TO_FIXED);
    let columns = width_fixed.wrapping_add(ROUND_UP) >> FIXED;
    let rows = height_fixed.wrapping_add(ROUND_UP) >> FIXED;
    // Outside the contract: a grid that does not fit is not allocated.
    let (columns, rows) = if columns > 0 && rows > 0 { (columns as u32, rows as u32) } else { (0, 0) };
    let count = (columns * rows).next_multiple_of(8);

    // SAFETY: a new bucket.
    let off_map = unsafe { Bucket::at(import::alloc(Bucket::SIZE)) };
    free(game.buckets().get());
    let first = if count != 0 { BlockRef::new(import::alloc(count * Bucket::SIZE).wrapping_sub(block_base())) } else { BlockRef::new(0) };

    reset(off_map, 0, edge::OFF_MAP);
    game.overflow_bucket().set(BlockRef::to(off_map, block_base()));
    game.bucket_width_fixed().set(width_fixed);
    game.bucket_height_fixed().set(height_fixed);
    game.bucket_columns().set(columns);
    game.bucket_rows().set(rows);
    game.bucket_count().set(count);
    game.buckets().set(first);
    if count != 0 {
        fill(Grid { columns, rows, first }, count);
    }
}

fn reset(bucket: Bucket, highest: u8, flags: u32) {
    bucket.highest().set(highest);
    bucket.highest_near().set(0);
    bucket.flags().set(flags);
    bucket.head().set(BlockRef::new(0));
}

fn fill(grid: Grid, count: u32) {
    let buckets: Table<Bucket> = table(grid.first);
    let map = Map::now();
    for index in 0..count {
        reset(buckets.nth(index), map.sea_level as u8, 0);
    }
    for y in 0..map.height {
        for x in 0..map.width {
            // A cell past the last bucket of a row is in the next row's first (X40).
            let index = (y as u32 >> CELLS) * grid.columns + (x as u32 >> CELLS);
            if index < grid.columns * grid.rows {
                let highest = buckets.nth(index).highest();
                highest.set(highest.get().max(map.cell(x, y).high().get()));
            }
        }
    }
    for row in 0..grid.rows {
        for column in 0..grid.columns {
            let flag = |on: bool, flag: u32| if on { flag } else { 0 };
            let bucket = grid.bucket(column, row);
            bucket.flags().set(
                flag(row == 0, edge::TOP)
                    | flag(row == grid.rows - 1, edge::BOTTOM)
                    | flag(column == 0, edge::LEFT)
                    | flag(column == grid.columns - 1, edge::RIGHT),
            );
            bucket.highest_near().set(highest_near(grid, column, row));
        }
    }
}

/// The highest cell of a bucket and those around it, or 0 in a grid of one row or column (Q25).
fn highest_near(grid: Grid, column: u32, row: u32) -> u8 {
    let mut highest = 0;
    if grid.columns >= 2 && grid.rows >= 2 {
        for near_row in row.saturating_sub(1)..(row + 2).min(grid.rows) {
            for near_column in column.saturating_sub(1)..(column + 2).min(grid.columns) {
                highest = highest.max(grid.bucket(near_column, near_row).highest().get());
            }
        }
    }
    highest
}

pub fn free_all() {
    let game = game();
    free(game.buckets().get());
    free(game.overflow_bucket().get());
    game.bucket_columns().set(0);
    game.bucket_rows().set(0);
    game.bucket_count().set(0);
    game.buckets().set(BlockRef::new(0));
    game.overflow_bucket().set(BlockRef::new(0));
}

/// Frees the buckets that a field of `Game` refers to, if any. The caller then writes the field.
fn free(buckets: BlockRef<Bucket>) {
    if let Some(first) = follow(buckets) {
        // SAFETY: `allocate` allocated them, and the callers forget them.
        unsafe { import::free(first.addr()) }
    }
}
