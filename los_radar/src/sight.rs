//! Sights: what a unit or an eyeball puts on the map, counted by cell, and marks there as seen.
use crate::block::{above_sea, array, follow, game, half_size, has_map_flag, map_flags, mask_bit, sight_cache, sim, slot_of, table};
use crate::block::{viewed_player, Vec3, MAP_CHANGED};
use crate::import::gaf_frame;
use crate::share;
use btm_abi::{record, Array, BlockRef, BlockVector, Eye, Field, HeightCell, LosStep, Player, Record, Table, Unit};

record! {
    /// A `FrameTable`, of which `Game.losTable` is the address.
    struct MaskTable: 44 {
        count: u16 = 0,
    }

    /// A `GafFrame`: the cells of a circle of sight.
    struct Mask: 24 {
        width: u16 = 0,
        height: u16 = 2,
        x_offset: i16 = 4,
        y_offset: i16 = 6,
        /// The value of the pixels that the sight doesn't cover.
        transparency: u8 = 8,
        /// The address of the pixels.
        pixels: u32 = 16,
    }
}

#[derive(Clone, Copy)]
pub struct Sight {
    pub player: Player,
    /// Where the sight is on the map: its cell, and the number of its mask or the height of its eye.
    x: Field<i16>,
    y: Field<i16>,
    frame: Field<u8>,
    distance: i32,
    eye_height: i32,
    pos: Vec3,
}

impl Sight {
    /// The sight of a unit, or `None` for one without a type or a player.
    #[inline(always)]
    pub fn of_unit(unit: Unit) -> Option<Self> {
        let def = follow(unit.def().get())?;
        let player = follow(unit.player().get())?;
        let cache = sight_cache(slot_of(unit));
        let [x, y, z] = unit.pos().get();
        Some(Sight {
            player,
            x: cache.x(),
            y: cache.y(),
            frame: cache.frame(),
            distance: def.range().get() as i32,
            eye_height: def.model_max_y().get() >> 16 & 0xff,
            pos: [x, above_sea(y), z],
        })
    }

    #[inline(always)]
    pub fn of_eye(eye: Eye) -> Option<Self> {
        Some(Sight {
            player: follow(eye.player().get())?,
            x: eye.cell().item(0),
            y: eye.cell().item(1),
            frame: eye.frame(),
            distance: eye.sight_distance().get() as i32,
            eye_height: eye.eye_height().get() as i32,
            pos: eye.pos().get(),
        })
    }

    /// The same sight as another player's.
    #[cfg(feature = "mods")]
    pub fn of_player(&self, player: Player) -> Self {
        Sight { player, ..*self }
    }

    fn cell(&self) -> (i32, i32) {
        (self.x.get() as i32, self.y.get() as i32)
    }

    fn move_to(&self, (x, y): (i32, i32), frame: i32) {
        self.x.set(x as i16);
        self.y.set(y as i16);
        self.frame.set(frame as u8);
    }

    fn mask_number(&self) -> i32 {
        // SAFETY: the engine sets `Game.losTable` to the frame table before the first tick.
        let masks = unsafe { MaskTable::at(game().sight_masks().get()) };
        (self.distance / 32 - 5).max(0).min(masks.count().get() as i32 - 1)
    }

    /// The left top cell of the mask of a circle around the sight's position.
    fn circle_cell(&self) -> (i32, i32) {
        let (left, top) = mask(self.mask_number()).map_or((0, 0), |mask| (mask.x_offset().get() as i32, mask.y_offset().get() as i32));
        let [x, y, z] = self.pos;
        (x / 0x20_0000 - left, z / 0x20_0000 - (y >> 16) / 64 - top)
    }

    #[inline(always)]
    pub fn put_on(&self) {
        share::each_viewer(self, |sight| sight.count(1));
    }

    #[inline(always)]
    pub fn take_off(&self) {
        share::each_viewer(self, |sight| sight.count(-1));
    }

    #[inline(always)]
    fn reveal_to_all(&self) {
        share::each_viewer(self, Sight::reveal);
    }

    /// Adds `change` to the count of each cell that the sight covers where it is on the map.
    fn count(&self, change: i8) {
        let player = self.player;
        if player.index().get() == viewed_player() {
            redraw_view();
        }
        let explored = player.explored().get();
        if explored.is_null() {
            return;
        }
        let explored = array(explored);
        let columns = player.explored_width().get();
        let wide = share::wide_counts(player);
        self.for_each_cell(
            || self.frame.get() as i32,
            |x, y| {
                let index = y.wrapping_mul(columns).wrapping_add(x) as u32;
                let count = explored.nth(index);
                match wide {
                    // The byte follows the wide count up to 255: a team has more units than a byte counts.
                    Some(wide) => {
                        let wide = wide.nth(index);
                        wide.update(|sights| sights.wrapping_add_signed(change as i16));
                        count.set(wide.get().min(255) as u8);
                    }
                    None => count.update(|sights| sights.wrapping_add_signed(change)),
                }
            },
        );
    }

    /// Marks each cell that the sight covers as seen by its player.
    fn reveal(&self) {
        let bit = mask_bit(self.player.index().get());
        let mask = array(game().visibility_mask().get());
        let [columns, _] = half_size();
        let mut changed = false;
        // The number of the mask is that of the distance here, not the cached one (Q7).
        self.for_each_cell(
            || self.mask_number(),
            |x, y| {
                let seen = mask.nth(columns.wrapping_mul(y).wrapping_add(x) as u32);
                let before = seen.get();
                if before & bit != bit {
                    changed = true;
                    seen.set(before | bit);
                }
            },
        );
        if changed && self.player.index().get() == viewed_player() {
            redraw_view();
        }
    }

    /// Calls `visit` with each cell that the sight covers from its cached cell. A cell of true sight can come more than once.
    #[inline(always)]
    fn for_each_cell(&self, mask_number: impl Fn() -> i32, mut visit: impl FnMut(i32, i32)) {
        let (x, y) = self.cell();
        if has_map_flag(map_flags::TRUE_SIGHT) {
            let heights = Heights::now();
            if heights.contains(x, y) {
                visit(x, y);
                self.for_each_true_cell(&heights, x, y, visit);
            }
        } else if let Some(mask) = mask(mask_number()) {
            let [columns, rows] = half_size();
            let (width, height) = (mask.width().get() as i32, mask.height().get() as i32);
            let transparency = mask.transparency().get();
            // SAFETY: the pixels of a mask are `width` by `height` bytes.
            let pixels: Array<u8> = unsafe { Array::at(mask.pixels().get()) };
            for row in 0..height {
                for column in 0..width {
                    let (x, y) = (x + column, y + row);
                    let covered = pixels.nth((width * row + column) as u32).get() != transparency;
                    if covered && x >= 0 && x < columns && y >= 0 && y < rows {
                        visit(x, y);
                    }
                }
            }
        }
    }

    /// Follows each line of the sight's table outwards, and visits the cells that no terrain nearer on the line hides.
    #[inline(always)]
    fn for_each_true_cell(&self, heights: &Heights, x: i32, y: i32, mut visit: impl FnMut(i32, i32)) {
        let Some(lines) = true_table(self.distance) else { return };
        let eye = self.frame.get() as i32;
        let (lines, line_count) = elements::<BlockVector>(lines);
        for line in 0..line_count {
            let (steps, step_count) = elements::<LosStep>(lines.nth(line as u32));
            // The steepest height so far, as `rise` over `run`.
            let (mut run, mut rise) = (0i32, -1i32);
            for number in 1..step_count + 1 {
                let step = steps.nth(number as u32 - 1);
                let x = (step.x().get() as i32).wrapping_add(x) as i16 as i32;
                let y = (step.y().get() as i32).wrapping_add(y) as i16 as i32;
                // A `continue` here would make two loops of this one, and cost a pass more for each cell.
                if heights.contains(x, y) {
                    let cell = heights.cell(x, y);
                    let upper = cell.upper().get() as i32 - eye;
                    let lower = cell.lower().get() as i32 - eye;
                    if upper.wrapping_mul(run) > rise.wrapping_mul(number) {
                        visit(x, y);
                        if lower.wrapping_mul(run) > rise.wrapping_mul(number) {
                            (run, rise) = (number, lower);
                        }
                    }
                }
            }
        }
    }

    /// Moves the sight on the map to its position.
    pub fn update(&self) {
        let flags = game().map_flags().get();
        let counts = flags & map_flags::LINE_OF_SIGHT != 0;
        let frame = self.frame.get() as i32;
        if flags & map_flags::TRUE_SIGHT != 0 {
            let [x, y, z] = self.pos;
            let eye = (self.eye_height + (y >> 16)).clamp(0, 255);
            let cell = ((x >> 16) >> 5, ((z >> 16) - (eye >> 1)) >> 5);
            if self.cell() == cell && (frame - eye).abs() <= 5 {
                return;
            }
            if frame != 0 && counts {
                self.take_off();
            }
            if !Heights::now().contains(cell.0, cell.1) {
                self.move_to(cell, 0);
                return;
            }
            self.move_to(cell, eye);
        } else {
            let (cell, number) = (self.circle_cell(), self.mask_number());
            if self.cell() == cell && frame == number {
                return;
            }
            if counts {
                self.take_off();
            }
            self.move_to(cell, number);
        }
        if counts {
            self.put_on();
        }
        if flags & map_flags::MAPPING != 0 {
            self.reveal_to_all();
        }
    }

    /// Puts a new sight on the map.
    pub fn place(&self) {
        if !has_map_flag(map_flags::LINE_OF_SIGHT) {
            return;
        }
        self.frame.set(0);
        if has_map_flag(map_flags::TRUE_SIGHT) {
            self.update();
        } else {
            self.move_to(self.circle_cell(), self.mask_number());
            self.put_on();
            self.reveal_to_all();
        }
    }
}

/// Asks for the fog and the map's picture of the viewed player to be made again.
pub fn redraw_view() {
    game().map_flags().update(|flags| flags & !map_flags::REDRAW_FOG);
    game().view_dirty_flags().update(|flags| flags | MAP_CHANGED);
}

fn mask(number: i32) -> Option<Mask> {
    let address = gaf_frame(game().sight_masks().get(), number);
    // SAFETY: the import gives a frame of the load region, or 0.
    (address != 0).then(|| unsafe { Mask::at(address) })
}

/// The elements of a vector, and how many are in use.
fn elements<R: Record>(vector: BlockVector) -> (Table<R>, i32) {
    let first = vector.first().get();
    let bytes = vector.last().get().wrapping_sub(first) as i32;
    (table(BlockRef::new(first)), bytes / R::SIZE as i32)
}

/// The lines of the true sight of a distance.
fn true_table(distance: i32) -> Option<BlockVector> {
    let (tables, count) = elements::<BlockVector>(sim().los_tables());
    // The count is a signed 16-bit number here, and the table is the one before the distance's (Q2).
    let number = (distance / 32).max(0).min(count as i16 as i32 - 1) - 1;
    (0..count).contains(&number).then(|| tables.nth(number as u32))
}

/// The height grid.
struct Heights {
    columns: u32,
    rows: u32,
    cells: Table<HeightCell>,
}

impl Heights {
    fn now() -> Self {
        let game = game();
        Heights { columns: game.height_columns().get(), rows: game.height_rows().get(), cells: table(game.heights().get()) }
    }

    fn contains(&self, x: i32, y: i32) -> bool {
        (x as u32) < self.columns && (y as u32) < self.rows
    }

    fn cell(&self, x: i32, y: i32) -> HeightCell {
        self.cells.nth((y as u32).wrapping_mul(self.columns).wrapping_add(x as u32))
    }
}
