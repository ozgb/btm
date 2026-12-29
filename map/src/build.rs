//! `BuildAllPassMaps`: the pass maps of a new map.
use crate::block::{array, block_base, game, sim, Map};
use crate::import;
use crate::pass_map::{Class, Words};
use crate::passbuild::{self, Pass};
use btm_abi::{record, Array, BlockArray, PassMap, Table};

record! {
    /// A `MapMoveLimits`.
    pub struct MoveLimits: 16 {
        class: u32 = 0,
        footprint: [i16; 2] = 4,
        max_water_depth: i16 = 8,
        min_water_depth: i16 = 10,
        max_slope: u8 = 12,
        bad_slope: u8 = 13,
        max_water_slope: u8 = 14,
        bad_water_slope: u8 = 15,
    }
}

pub fn build_all(limits: Table<MoveLimits>, count: i32) {
    for (_, pass_map) in sim().pass_maps() {
        pass_map.defined().set(0);
    }
    for index in 0..count {
        define(limits.nth(index as u32));
    }
    for (class, pass_map) in sim().pass_maps() {
        if pass_map.defined().get() != 0 {
            build(class, pass_map);
        }
    }
    game().load_progress().set(100);
}

fn define(limits: MoveLimits) {
    let class = limits.class().get();
    if class >= 32 {
        return;
    }
    let pass_map = sim().pass_map(class);
    pass_map.footprint().set(limits.footprint().get());
    pass_map.max_water_depth().set(limits.max_water_depth().get());
    pass_map.min_water_depth().set(limits.min_water_depth().get());
    pass_map.max_slope().set(limits.max_slope().get());
    pass_map.bad_slope().set(limits.bad_slope().get());
    pass_map.max_water_slope().set(limits.max_water_slope().get());
    pass_map.bad_water_slope().set(limits.bad_water_slope().get());
    pass_map.defined().set(1);
}

fn build(number: u32, pass_map: PassMap) {
    let (width, height) = (game().width().get() as u32, game().height().get() as u32);
    pass_map.width().set(width);
    pass_map.height().set(height);
    let count = (height.wrapping_add(15) >> 4).wrapping_mul(width);

    let old = pass_map.words().get();
    if !old.is_null() {
        // SAFETY: the last build allocated them, and the field is written next.
        unsafe { import::free(array(old).nth(0).addr()) }
    }
    let words = if count != 0 { import::alloc(count.wrapping_mul(4)).wrapping_sub(block_base()) } else { 0 };
    pass_map.words().set(BlockArray::new(words));

    let [columns, rows] = pass_map.footprint().get().map(|size| size as u32);
    let scratch = import::alloc(width.wrapping_add(columns).max(rows.wrapping_add(height)).wrapping_add(3));
    if count != 0 {
        // SAFETY: the build uses the first `width + columns + 1` bytes.
        full_build(number, Words::of(pass_map), unsafe { Array::at(scratch) });
    }
    // SAFETY: allocated above, and not used after.
    unsafe { import::free(scratch) }
}

/// Fills the words of a class, which are all 0.
fn full_build(number: u32, words: Words, scratch: Array<u8>) {
    let map = Map::now();
    let class = Class::now(&map, number);
    let (width, height) = (class.width as i32, class.height as i32);
    if class.columns < 1 || class.rows < 1 {
        return;
    }
    if class.rows > passbuild::MAX_ROWS {
        tall_build(&map, &class, words, scratch);
        return;
    }
    passbuild::build(
        (width, height),
        (class.columns, class.rows),
        #[inline(always)]
        |x, y| class.pass(&map, x, y),
        #[inline(always)]
        |x| scratch.nth(x as u32).get(),
        #[inline(always)]
        |x, runs| scratch.nth(x as u32).set(runs),
        #[inline(always)]
        |x, y, value| words.put(x as u32, y as u32, value),
    );
}

/// The build for a footprint of too many rows for `passbuild`: what is wrong with each column of a block, and then the blocks.
fn tall_build(map: &Map, class: &Class, words: Words, scratch: Array<u8>) {
    /// A cell of the block is closed, or one of the grown block isn't open.
    const CLOSED: u8 = 1;
    const NOT_OPEN: u8 = 2;
    let (width, height) = (class.width as i32, class.height as i32);
    // The scratch starts at column -1.
    let column = |x: i32| scratch.nth((x + 1) as u32);
    for y in 0..height {
        for x in -1..width + class.columns {
            let mut wrong = 0;
            for row in y - 1..y + class.rows + 1 {
                let on_map = x >= 0 && x < width && row >= 0 && row < height;
                let pass = if on_map { class.pass(map, x, row) } else { Pass::Closed };
                if pass != Pass::Open {
                    wrong |= NOT_OPEN;
                }
                if pass == Pass::Closed && row >= y && row < y + class.rows {
                    wrong |= CLOSED;
                }
            }
            column(x).set(wrong);
        }
        for x in 0..width {
            let value = if (x..x + class.columns).any(|x| column(x).get() & CLOSED != 0) {
                Pass::Closed
            } else if (x - 1..x + class.columns + 1).any(|x| column(x).get() & NOT_OPEN != 0) {
                Pass::Costly
            } else {
                Pass::Open
            };
            words.put(x as u32, y as u32, value);
        }
    }
}
