//! The height grid: for each two by two cells of the map as the screen shows it, an upper and a lower height.
use crate::block::{game, offset_of, sea_level, table};
use crate::cells::{Map, ROW_HEIGHT};
use crate::import::sim_alloc;
use btm_abi::{BlockRef, HeightCell, Record, Table};

struct Grid {
    columns: i32,
    rows: i32,
    cells: Table<HeightCell>,
}

impl Grid {
    fn get(&self, x: i32, y: i32) -> Option<HeightCell> {
        let is_inside = (0..self.columns).contains(&x) && (0..self.rows).contains(&y);
        is_inside.then(|| self.cells.nth((y * self.columns + x) as u32))
    }
}

/// Widens the range of a cell to a height.
fn take(cell: Option<HeightCell>, height: i32) {
    if let Some(cell) = cell {
        cell.upper().update(|upper| upper.max(height as u8));
        cell.lower().update(|lower| lower.min(height as u8));
    }
}

pub fn build() {
    const CELL_ROWS: i32 = 32;
    let map = Map::now();
    let (columns, rows) = (map.width / 2, map.height / 2);
    let count = (columns * rows + 7) as u32 & !7;
    let first = BlockRef::new(offset_of(sim_alloc((HeightCell::SIZE * count) as i32)));
    let grid = Grid { columns, rows, cells: table(first) };
    game().heights().set(first);
    game().height_columns().set(columns as u32);
    game().height_rows().set(rows as u32);
    game().height_count().set(count);
    for index in 0..count {
        let cell = grid.cells.nth(index);
        cell.upper().set(0);
        cell.lower().set(0xff);
    }
    for x in 0..map.width {
        let (left, right) = ((x - 1) >> 1, x >> 1);
        // The grid's cells that the column was last shown in.
        let (mut first, mut second) = (None, None);
        for y in 0..map.height {
            let height = map.cell(x, y).height().get() as i32;
            let shown = ROW_HEIGHT * y - (height >> 1);
            let row = shown >> 5;
            if row >= 0 {
                let edge = ((row * CELL_ROWS + CELL_ROWS - 1) * height) / (shown + CELL_ROWS - 1);
                take(first, edge);
                take(second, edge);
                first = grid.get(left, row);
                second = if left != right { grid.get(right, row) } else { None };
                take(first, edge);
                take(second, edge);
            }
            take(first, height);
            take(second, height);
        }
    }
    let sea = sea_level() as u32;
    for index in 0..count {
        let cell = grid.cells.nth(index);
        let (upper, lower) = (cell.upper().get() as u32, cell.lower().get() as u32);
        cell.upper().set(((2 * upper + lower) / 3).max(sea) as u8);
        cell.lower().set(((upper + 2 * lower) / 3).max(sea) as u8);
    }
}
