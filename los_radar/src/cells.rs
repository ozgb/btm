//! The cells of the map, and positions on its terrain.
use crate::block::{game, screen_row, sea_level, table, Position, Vec3};
use crate::import::ground_height;
use btm_abi::{Cell, Table};

/// The values of `Cell.feature` that a border cell loses.
const BARE: u16 = 0xffff;
/// The cell is a part of the feature whose first cell its offsets lead to.
const PART: u16 = 0xfffe;
const BORDER: u16 = 0xfffd;

/// The screen rows from a row of cells to the next.
pub const ROW_HEIGHT: i32 = 16;

/// The map, with what `Game` holds of it at the start of a call.
#[derive(Clone, Copy)]
pub struct Map {
    pub width: i32,
    pub height: i32,
    cells: Table<Cell>,
}

impl Map {
    pub fn now() -> Self {
        let game = game();
        Map { width: game.width().get(), height: game.height().get(), cells: table(game.cells().get()) }
    }

    /// The cell of a column and row on the map.
    pub fn cell(&self, x: i32, y: i32) -> Cell {
        self.nth(y.wrapping_mul(self.width).wrapping_add(x))
    }

    /// The cell by its number, row by row.
    pub fn nth(&self, index: i32) -> Cell {
        self.cells.nth(index as u32)
    }

    pub fn get(&self, x: i32, y: i32) -> Option<Cell> {
        ((0..self.width).contains(&x) && (0..self.height).contains(&y)).then(|| self.cell(x, y))
    }

    /// Sets the height range of a cell from its height and those of the cells right of it and below.
    pub fn fold_heights(&self, x: i32, y: i32) {
        let cell = self.cell(x, y);
        let (mut low, mut high) = (cell.height().get(), cell.height().get());
        let mut take = |x: i32, y: i32| {
            let height = self.cell(x, y).height().get();
            low = low.min(height);
            high = high.max(height);
        };
        let (has_right, has_below) = (x < self.width - 1, y < self.height - 1);
        if has_right {
            take(x + 1, y);
        }
        if has_below {
            take(x, y + 1);
        }
        if has_right && has_below {
            take(x + 1, y + 1);
        }
        cell.low().set(low);
        cell.high().set(high);
    }
}

/// Leaves a cell of the border for no feature to stand on.
pub fn close(cell: Cell) {
    if matches!(cell.feature().get(), BARE | PART) {
        cell.feature().set(BORDER);
    }
}

pub fn make_bare(cell: Cell) {
    cell.feature().set(BARE);
}

pub fn at_position(pos: Position) -> Option<Cell> {
    Map::now().get(pos.x().get() >> 20, pos.z().get() >> 20)
}

/// The cell under a position, or for a part of a feature that feature's first cell.
pub fn origin_at_position(pos: Position) -> Option<Cell> {
    let map = Map::now();
    let (x, y) = (pos.x().get() >> 20, pos.z().get() >> 20);
    let cell = map.get(x, y)?;
    if cell.feature().get() != PART {
        return Some(cell);
    }
    map.get(x - cell.offset_x().get() as i32, y - cell.offset_y().get() as i32)
}

/// The height of the terrain or the sea. Terrain above the sea is asked for twice, and the second answer counts (Q1).
fn surface(pos: &Vec3) -> i32 {
    let sea = sea_level();
    let height = if ground_height(pos) > sea { ground_height(pos) } else { sea };
    height.wrapping_mul(65536)
}

/// The position on the terrain that the map shows at `x` and `y`, clamped to the map.
pub fn on_terrain(x: i32, y: i32) -> Vec3 {
    let x = x.min(game().base_x().get() - 1).max(0);
    let y = y.min(game().base_y().get() - 1).max(0);
    let mut pos = [x.wrapping_mul(65536), 0, 0];
    let row = y & !15;
    let mut step = 128;
    let first = loop {
        pos[2] = (row + step).wrapping_mul(65536);
        pos[1] = surface(&pos);
        let shown = screen_row(pos);
        if shown <= y {
            break shown;
        }
        if step == 0 {
            return pos;
        }
        step -= 16;
    };
    let mut next = pos;
    next[2] = pos[2].wrapping_add(0x10_0000);
    next[1] = surface(&next);
    let second = screen_row(next);
    if (first < second || y <= second) && second != first {
        pos[2] = pos[2].wrapping_add((y - first).wrapping_mul(1 << 20).wrapping_div(second - first));
        pos[1] = surface(&pos);
    }
    pos
}
