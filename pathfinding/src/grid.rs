//! The cells of the search, the directions between them, and what the world view says of the ground.
use crate::goal::Goal;
use crate::import::{self, PathClass};
use crate::region::{DirtyWord, Pos, Region};
use btm_abi::{record, Pod};

/// One of the eight directions, counted against the clock from up. A stored one counts modulo 8.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct Dir(u8);

// SAFETY: a transparent `u8`.
unsafe impl Pod for Dir {}

impl Dir {
    pub const COUNT: usize = 8;
    pub const UP: Dir = Dir(0);
    pub const LEFT: Dir = Dir(2);
    pub const DOWN: Dir = Dir(4);
    pub const RIGHT: Dir = Dir(6);

    /// The direction nearest to a unit's heading.
    pub fn of_heading(heading: u16) -> Self {
        Dir((heading.wrapping_add(0x1000) >> 13) as u8)
    }

    #[inline]
    pub fn turned(self, by: i32) -> Self {
        Dir((self.0 as i32).wrapping_add(by) as u8 & 7)
    }

    #[inline]
    pub fn index(self) -> usize {
        self.0 as usize & 7
    }

    #[inline]
    pub fn step(self) -> Pos {
        const X: [i32; Dir::COUNT] = [0, -1, -1, -1, 0, 1, 1, 1];
        const Y: [i32; Dir::COUNT] = [-1, -1, 0, 1, 1, 1, 0, -1];
        Pos { x: X[self.index()], y: Y[self.index()] }
    }
}

record! {
    pub struct Cell: 4 {
        flags: u8 = 0,
        /// The direction in which the cell was entered.
        dir: Dir = 1,
        /// The number of the cell's node while it is open.
        node: u16 = 2,
    }
}

// The flags of a cell: its mark, and two bits.
pub const MARK: u8 = 3;
pub const UNVISITED: u8 = 0;
pub const OPEN: u8 = 1;
pub const CLOSED: u8 = 2;
pub const BLOCKED: u8 = 3;
pub const GOAL: u8 = 4;
pub const PROBED: u8 = 8;

impl Cell {
    #[inline]
    pub fn is_goal(self) -> bool {
        self.flags().get() & GOAL != 0
    }
}

/// What a cell is to the searching unit.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ground {
    Blocked,
    Costly,
    Free,
}

/// What the cells of a search are looked up with: the words of the head and the settings that stay the same while a search
/// probes or expands (the imports only read the block, and the module writes none of them then). Held in locals, they are not
/// read again for every neighbour after each import call.
#[derive(Clone, Copy)]
pub struct Look {
    region: Region,
    width: i32,
    height: i32,
    cells_at: u32,
    dirty_at: u32,
    class: PathClass,
    footprint: Pos,
    seen_width: i32,
    seen_height: i32,
    player: i32,
    goal: Goal,
    cost_scale: i32,
}

impl Look {
    #[inline]
    fn cell_index(&self, pos: Pos) -> u32 {
        self.width.wrapping_mul(pos.y).wrapping_add(pos.x) as u32
    }

    #[inline]
    pub fn cell(&self, pos: Pos) -> Cell {
        self.region.part_at(self.cells_at, self.cell_index(pos))
    }

    #[inline]
    pub fn on_grid(&self, pos: Pos) -> bool {
        (pos.x as u32) < self.width as u32 && (pos.y as u32) < self.height as u32
    }

    #[inline]
    pub fn mark_dirty(&self, pos: Pos) {
        let index = self.cell_index(pos);
        let bits = self.region.part_at::<DirtyWord>(self.dirty_at, index / 256).bits();
        bits.set(bits.get() | 1 << (index / 8 % 32));
    }

    pub fn ground(&self, pos: Pos) -> Ground {
        let Pos { x, y } = pos;
        if import::in_bounds(self.class, x, y) == 0 {
            return Ground::Blocked;
        }
        let seen_x = (x >> 1).wrapping_add(self.footprint.x >> 2);
        let seen_y = (y >> 1).wrapping_add(self.footprint.y >> 2);
        if seen_x >= self.seen_width || seen_y >= self.seen_height {
            return Ground::Blocked;
        }
        if import::seen(self.player, seen_x, seen_y) == 0 {
            return Ground::Free;
        }
        match import::pass(self.class, x, y) {
            0 => Ground::Blocked,
            1 => Ground::Costly,
            _ => Ground::Free,
        }
    }

    /// The estimated cost from a cell to the goal.
    #[inline]
    pub fn estimate(&self, pos: Pos) -> i32 {
        ((self.cost_scale as i64 * self.goal.distance(pos) as i64) >> 16) as i32
    }
}

impl Region {
    /// The values of the running search, read once.
    #[inline]
    pub fn look(self) -> Look {
        Look {
            region: self,
            width: self.width().get(),
            height: self.height().get(),
            cells_at: self.cells_at().get(),
            dirty_at: self.dirty_at().get(),
            class: self.owner().get(),
            footprint: self.footprint().get(),
            seen_width: self.seen_width().get(),
            seen_height: self.seen_height().get(),
            player: self.player().get() as i32,
            goal: self.goal().get(),
            cost_scale: self.cost_scale().get(),
        }
    }

    /// Clears the flags of the cells that may hold any.
    pub fn clear_flags(self) {
        for word in 0..(self.cell_count().get() as u32).wrapping_add(255) / 256 {
            let bits = self.part::<DirtyWord>(self.dirty_at(), word).bits();
            let mut left = bits.get();
            if left == 0 {
                continue;
            }
            bits.set(0);
            while left != 0 {
                let first = 256 * word + 8 * left.trailing_zeros();
                left &= left - 1;
                for index in first..first + 8 {
                    self.part::<Cell>(self.cells_at(), index).flags().set(0);
                }
            }
        }
    }
}
