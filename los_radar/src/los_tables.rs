//! The tables of the true line of sight, from `gamedata\los.TDF`.
use crate::block::{offset_of, sim, table};
use crate::import::{read_file, sim_alloc, sim_free, text};
use crate::tdf::{Ints, Name, Section, Tdf};
use btm_abi::{BlockRef, BlockVector, LosStep, Record, Table};
use core::slice;

/// The four quarter turns of a step, each of which gives a table one line for a line of the file.
#[derive(Clone, Copy)]
enum Turn {
    North,
    East,
    South,
    West,
}

impl Turn {
    const ALL: [Self; 4] = [Turn::North, Turn::East, Turn::South, Turn::West];

    fn apply(self, p: i32, q: i32) -> [i32; 2] {
        match self {
            Turn::North => [p, q.wrapping_neg()],
            Turn::East => [q, p],
            Turn::South => [p.wrapping_neg(), q],
            Turn::West => [q.wrapping_neg(), p.wrapping_neg()],
        }
    }
}

/// Gives a vector new storage of `count` elements, all in use.
fn allocate<R: Record>(vector: BlockVector, count: i32) -> Table<R> {
    let size = R::SIZE as i32 * count;
    let first = offset_of(sim_alloc(size));
    vector.first().set(first);
    vector.last().set(first.wrapping_add(size as u32));
    vector.end().set(first.wrapping_add(size as u32));
    table(BlockRef::new(first))
}

/// The address of a vector's storage.
fn storage(vector: BlockVector) -> u32 {
    table::<BlockVector>(BlockRef::new(vector.first().get())).nth(0).addr()
}

/// The lengths of the file are signed 16-bit numbers. `None` is for one that leaves its list empty.
fn length(number: i32) -> Option<i32> {
    let number = number as i16 as i32;
    (number > 0).then_some(number)
}

pub fn build() {
    let Some((address, size)) = read_file(text(c"gamedata\\los.TDF")) else { return };
    // SAFETY: the buffer is the module's own until the slot returns.
    let file = Tdf::new(unsafe { slice::from_raw_parts_mut(address as usize as *mut u8, size) });
    let Some(count) = file.section(b"tableinfo").and_then(|info| length(info.int(b"numtables"))) else { return };
    let tables = allocate::<BlockVector>(sim().los_tables(), count);
    for index in 0..count as u32 {
        allocate::<BlockVector>(tables.nth(index), 0);
    }
    for index in 0..count as u32 {
        if let Some(section) = file.section(Name::numbered(b"table", index + 1).as_bytes()) {
            fill_table(tables.nth(index), section);
        }
    }
}

fn fill_table(table: BlockVector, section: Section) {
    let Some(count) = length(section.int(b"numlines")) else { return };
    let empty = storage(table);
    let line_count = Turn::ALL.len() as i32 * count;
    let lines = allocate::<BlockVector>(table, line_count);
    for index in 0..line_count as u32 {
        allocate::<LosStep>(lines.nth(index), 0);
    }
    // SAFETY: the table has its new storage.
    unsafe { sim_free(empty) };
    for index in 0..count as u32 {
        let Some(steps) = section.field(Name::numbered(b"line", index + 1).as_bytes()) else { continue };
        for turn in Turn::ALL {
            fill_line(lines.nth(turn as u32 * count as u32 + index), steps, turn);
        }
    }
}

fn fill_line(line: BlockVector, text: &[u8], turn: Turn) {
    const TEXT_MAX: usize = 511;
    let mut numbers = Ints(&text[..text.len().min(TEXT_MAX)]);
    let Some(count) = length(numbers.take()) else { return };
    let empty = storage(line);
    let steps = allocate::<LosStep>(line, count);
    // SAFETY: the line has its new storage.
    unsafe { sim_free(empty) };
    for index in 0..count as u32 {
        let (p, q) = (numbers.take(), numbers.take());
        let [x, y] = turn.apply(p, q);
        let step = steps.nth(index);
        step.x().set(x as u16);
        step.y().set(y as u16);
    }
}
