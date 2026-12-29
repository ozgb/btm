//! What pathfinding asks of the cells of a movement class (`specs/engine.md`, 4.9): its pass map, and the terrain by itself.
use crate::block::{array, g_blockBase, game, sim, table};
use btm_abi::{Array, BlockRef, Cell, Feature, MovementClass, PassMap, Record, Table};

const CLASSES: u32 = 32;

/// The values of `Cell.feature` from here on are not the number of a feature.
const SPECIAL: u16 = 0xfffb;
/// The cell is a part of the feature whose first cell its offsets lead to.
const PART: u16 = 0xfffe;
const BARE: u16 = 0xffff;
/// The bit of `Feature.flags`.
const BLOCKING: u16 = 0x40;

/// The pass values, as the words of a pass map hold them.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
enum Pass {
    Closed = 0,
    Costly = 1,
    Open = 3,
}

/// A pass map with its size and its words: two bits a cell, 16 rows of a column in a word.
#[derive(Clone, Copy)]
struct Grid {
    width: u32,
    height: u32,
    words: Array<u32>,
}

impl Grid {
    fn of(pass_map: PassMap) -> Self {
        Grid { width: pass_map.width().get(), height: pass_map.height().get(), words: array(pass_map.words().get()) }
    }

    fn contains(&self, x: u32, y: u32) -> bool {
        x < self.width && y < self.height
    }

    fn get(&self, x: u32, y: u32) -> u32 {
        self.words.nth(self.width.wrapping_mul(y >> 4).wrapping_add(x)).get() >> (2 * (y & 15)) & 3
    }
}

/// The pass map of a movement class, or `None` for a reference to none of the 32.
fn pass_map(class: BlockRef<MovementClass>) -> Option<PassMap> {
    let first = BlockRef::to(sim().movement_classes().nth(0), g_blockBase.get());
    let index = class.offset().wrapping_sub(first.offset()) / MovementClass::SIZE;
    (index < CLASSES).then(|| sim().pass_map(index))
}

#[no_mangle]
pub extern "C" fn InBounds(class: BlockRef<MovementClass>, x: u32, y: u32) -> u32 {
    pass_map(class).is_some_and(|pass_map| Grid::of(pass_map).contains(x, y)) as u32
}

#[no_mangle]
pub extern "C" fn Pass(class: BlockRef<MovementClass>, x: u32, y: u32) -> u32 {
    pass_map(class).map_or(0, |pass_map| Grid::of(pass_map).get(x, y))
}

#[no_mangle]
pub extern "C" fn LineOfSight(class: BlockRef<MovementClass>, x0: i32, y0: i32, x1: i32, y1: i32) -> u32 {
    let Some(pass_map) = pass_map(class) else { return 0 };
    let grid = Grid::of(pass_map);
    let is_on_map = grid.contains(x0 as u32, y0 as u32) && grid.contains(x1 as u32, y1 as u32);
    (is_on_map && is_line_open(&grid, [x0, y0], [x1, y1])) as u32
}

/// Whether each cell that the segment between the centres of two cells crosses has a pass value that isn't 0.
fn is_line_open(grid: &Grid, [mut x, mut y]: [i32; 2], end: [i32; 2]) -> bool {
    let is_open = |x: i32, y: i32| grid.get(x as u32, y as u32) != 0;
    let [columns, rows] = [end[0] as i64 - x as i64, end[1] as i64 - y as i64].map(i64::abs);
    let (step_x, step_y) = (if end[0] >= x { 1 } else { -1 }, if end[1] >= y { 1 } else { -1 });
    if !is_open(x, y) {
        return false;
    }
    // The k-th crossing of a column line is at (2k - 1) / (2 columns) of the segment, the j-th of a row line at (2j - 1) / (2 rows).
    let (mut k, mut j) = (1i64, 1i64);
    while [x, y] != end {
        let (crosses_column, crosses_row) = if columns == 0 {
            (false, true)
        } else if rows == 0 {
            (true, false)
        } else {
            let (column_line, row_line) = ((2 * k - 1) * rows, (2 * j - 1) * columns);
            (column_line <= row_line, column_line >= row_line)
        };
        if crosses_column && crosses_row && !(is_open(x + step_x, y) && is_open(x, y + step_y)) {
            return false;
        }
        if crosses_column {
            x += step_x;
            k += 1;
        }
        if crosses_row {
            y += step_y;
            j += 1;
        }
        if !is_open(x, y) {
            return false;
        }
    }
    true
}

/// The terrain and the features of the map, as a movement class sees them.
struct Terrain {
    width: i32,
    height: i32,
    sea_level: i32,
    cells: Table<Cell>,
    features: Table<Feature>,
    feature_count: i32,
    class: PassMap,
}

impl Terrain {
    fn of(class: PassMap) -> Self {
        let game = game();
        Terrain {
            width: game.width().get(),
            height: game.height().get(),
            sea_level: game.sea_level().get() as i32,
            cells: table(game.cells().get()),
            features: table(game.features().get()),
            feature_count: game.feature_count().get(),
            class,
        }
    }

    /// Whether a feature blocks the cell `index`.
    fn is_blocked(&self, index: i32) -> bool {
        let is_blocking = |feature: u16| self.features.nth(feature as u32).flags().get() & BLOCKING != 0;
        let cell = self.cells.nth(index as u32);
        match cell.feature().get() {
            BARE => false,
            PART => {
                let back = (cell.offset_y().get() as i32).wrapping_mul(self.width).wrapping_add(cell.offset_x().get() as i32);
                let feature = self.cells.nth(index.wrapping_sub(back) as u32).feature().get();
                // Not checked against the count, as in the map module.
                feature < SPECIAL && is_blocking(feature)
            }
            SPECIAL.. => true,
            feature => feature as i32 >= self.feature_count || is_blocking(feature),
        }
    }

    /// The value of a cell (`specs/map.md`, "The pass value of a cell for class k"), without the unit on it.
    fn cell_pass(&self, x: i32, y: i32) -> Pass {
        let index = y.wrapping_mul(self.width).wrapping_add(x);
        if self.is_blocked(index) {
            return Pass::Closed;
        }
        let cell = self.cells.nth(index as u32);
        let (low, high, class) = (cell.low().get(), cell.high().get(), self.class);
        let lowest = self.sea_level - class.max_water_depth().get() as i32;
        let highest = self.sea_level - class.min_water_depth().get() as i32;
        if (low as i32) < lowest || high as i32 > highest {
            return Pass::Closed;
        }
        let (bad_slope, max_slope) = if (low as i32) < self.sea_level {
            (class.bad_water_slope().get(), class.max_water_slope().get())
        } else {
            (class.bad_slope().get(), class.max_slope().get())
        };
        let slope = high.wrapping_sub(low);
        if slope <= bad_slope {
            Pass::Open
        } else if slope <= max_slope {
            Pass::Costly
        } else {
            Pass::Closed
        }
    }

    /// The value of the class's footprint whose left top cell is (x, y).
    fn footprint_pass(&self, x: i32, y: i32) -> Pass {
        let [columns, rows] = self.class.footprint().get().map(i32::from);
        let (right, bottom) = (x + columns, y + rows);
        if x < 0 || y < 0 || right >= self.width || bottom >= self.height {
            return Pass::Closed;
        }
        // The cells around the footprint count only while every cell was open.
        let mut all_open = x >= 1 && y >= 1 && right <= self.width - 2 && bottom <= self.height - 2;
        let margin = all_open as i32;
        for cell_y in y - margin..bottom + margin {
            for cell_x in x - margin..right + margin {
                let is_inside = (x..right).contains(&cell_x) && (y..bottom).contains(&cell_y);
                if !is_inside && !all_open {
                    continue;
                }
                match self.cell_pass(cell_x, cell_y) {
                    Pass::Closed if is_inside => return Pass::Closed,
                    Pass::Open => {}
                    _ => all_open = false,
                }
            }
        }
        if all_open {
            Pass::Open
        } else {
            Pass::Costly
        }
    }
}

#[no_mangle]
pub extern "C" fn TerrainPass(class: BlockRef<MovementClass>, x: u32, y: u32) -> u32 {
    let pass = match pass_map(class) {
        Some(pass_map) if Grid::of(pass_map).contains(x, y) => Terrain::of(pass_map).footprint_pass(x as i32, y as i32),
        _ => Pass::Closed,
    };
    pass as u32
}
