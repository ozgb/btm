//! The full build of one class's pass map, as a sliding window: each cell's pass value is asked for once.
//!
//! It touches the cells, the scratch and the words only through what the caller passes in, so `map/buildtest` runs it
//! on a host and compares it with the definition of specs/map.md ("The full build of class k").

/// The most rows of a footprint that the sliding window takes: a run of rows is counted in four bits.
pub const MAX_ROWS: i32 = 13;

/// A pass value, as the pass maps store it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Pass {
    Closed = 0,
    /// Passable at a cost, or at an edge.
    Costly = 1,
    Open = 3,
}

/// Calls `put(x, y, value)` for each cell of a `width` by `height` map whose value in the full build isn't `Closed`.
/// `columns` and `rows` are the footprint, `columns` at least 1 and `rows` from 1 to `MAX_ROWS`. `pass(x, y)` is the pass
/// value of a cell on the map. `get` and `set` reach the `width` bytes of scratch, which this clears first.
///
/// Byte x of the scratch holds two runs of rows of column x that end at the row above the current one: in the high half
/// how many weren't `Closed` (up to `rows`), in the low half how many were `Open` (up to `rows` + 2). Along a row,
/// `block` counts the columns whose rows are a block's, `grown` those whose rows are a grown block's. A cell that is
/// the lower right corner of a grown block settles the value of that block's cell.
#[inline(always)]
pub fn build(
    (width, height): (i32, i32),
    (columns, rows): (i32, i32),
    pass: impl Fn(i32, i32) -> Pass,
    get: impl Fn(i32) -> u8,
    set: impl Fn(i32, u8),
    mut put: impl FnMut(i32, i32, Pass),
) {
    for x in 0..width {
        set(x, 0);
    }
    let (rows_block, rows_grown) = (rows as u8, rows as u8 + 2);
    // The row below the map is the last a grown block can end at with its block still on the map.
    for y in 0..height + 1 {
        let mut block = 0;
        let mut grown = 0;
        for x in 0..width {
            let runs = get(x);
            let (passable, open) = (runs >> 4, runs & 15);
            let value = if y < height { pass(x, y) } else { Pass::Closed };
            let passable_now = if value == Pass::Closed { 0 } else { passable + (passable < rows_block) as u8 };
            let open_now = if value == Pass::Open { open + (open < rows_grown) as u8 } else { 0 };
            set(x, passable_now << 4 | open_now);
            grown = if open_now == rows_grown { grown + 1 } else { 0 };
            if block >= columns {
                put(x - columns, y - rows, if grown >= columns + 2 { Pass::Open } else { Pass::Costly });
            }
            block = if passable == rows_block { block + 1 } else { 0 };
        }
        // The column right of the map.
        if block >= columns {
            put(width - columns, y - rows, Pass::Costly);
        }
    }
}
