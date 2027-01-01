//! The module's region of the block, at the offsets of `specs/pathfinding.md`, section 3.
use crate::goal::Goal;
use crate::grid::{Cell, Dir};
use crate::import::{PathClass, PathHandle, PathUnit, PLAYERS};
use crate::open_list::Node;
use btm_abi::{record, BlockRef, Field, Game, Pod, Record, Word};

// 1, not 0: see `g_simGlobals`.
#[no_mangle]
pub static g_game: Word = Word::new(1);
#[no_mangle]
pub static g_blockBase: Word = Word::new(1);
/// The address of the region that `Init` was given.
#[no_mangle]
pub static g_region: Word = Word::new(1);

pub fn game() -> Game {
    // SAFETY: the engine sets `g_game` to the game record before it calls a slot.
    unsafe { Game::at(g_game.get()) }
}

/// A place on the cell grid.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Pos {
    pub x: i32,
    pub y: i32,
}

/// A place as the records store it.
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Point {
    pub x: i16,
    pub y: i16,
}

// SAFETY: integers with no padding between them.
unsafe impl Pod for Pos {}
unsafe impl Pod for Point {}

impl From<Point> for Pos {
    fn from(point: Point) -> Self {
        Pos { x: point.x as i32, y: point.y as i32 }
    }
}

impl From<Pos> for Point {
    /// The low halves of the coordinates.
    fn from(pos: Pos) -> Self {
        Point { x: pos.x as i16, y: pos.y as i16 }
    }
}

impl Pos {
    pub fn plus(self, other: Pos) -> Self {
        Pos { x: self.x.wrapping_add(other.x), y: self.y.wrapping_add(other.y) }
    }

    pub fn minus(self, other: Pos) -> Self {
        Pos { x: self.x.wrapping_sub(other.x), y: self.y.wrapping_sub(other.y) }
    }

    pub fn square_distance(self, other: Pos) -> i32 {
        let Pos { x, y } = self.minus(other);
        x.wrapping_mul(x).wrapping_add(y.wrapping_mul(y))
    }
}

record! {
    /// The head and the settings, with which the region starts. The pool follows them, and the settings hold the offsets in
    /// the region of all its parts.
    pub struct Region: 408 {
        pool: BlockRef<Node> = 0,
        items: BlockRef<Item> = 4,
        free_head: i32 = 8,
        used: i32 = 12,
        capacity: i32 = 16,
        count: i32 = 20,
        top_popped: i32 = 24,
        cells: BlockRef<Cell> = 28,
        width: i32 = 32,
        height: i32 = 36,
        cell_count: i32 = 40,
        dirty: BlockRef<DirtyWord> = 44,
        start: Point = 48,
        found: Point = 52,
        aim: Pos = 56,
        probe: i32 = 64,
        range: i32 = 68,
        steps_per_tick: i32 = 72,
        steps: i32 = 76,
        cost_scale: i32 = 80,
        base_scale: i32 = 84,
        object: PathUnit = 88,
        path: PathHandle = 92,
        target: PathHandle = 96,
        owner: PathClass = 100,
        turn_cost: [u8; Dir::COUNT] = 104,
        step_cost: [u8; Dir::COUNT] = 112,
        player: u8 = 120,
        cursor: [PathUnit; PLAYERS] = 121,
        budget: [i32; PLAYERS] = 161,

        node_limit: i32 = 208,
        goal_capacity: i32 = 212,
        request_capacity: i32 = 216,
        request_count: i32 = 220,
        first_free: u32 = 224,
        bucket_mask: u32 = 228,
        event_capacity: i32 = 232,
        event_count: i32 = 236,
        next_event: i32 = 240,
        seen_width: i32 = 244,
        seen_height: i32 = 248,
        footprint: Pos = 252,
        parts: Parts = 260,
        pool_at: u32 = 260,
        items_at: u32 = 264,
        cells_at: u32 = 268,
        dirty_at: u32 = 272,
        requests_at: u32 = 276,
        requester_buckets_at: u32 = 280,
        unit_buckets_at: u32 = 284,
        events_at: u32 = 288,
        goal: Goal = 292,
        budget_cap: [i32; PLAYERS] = 324,
        tick_load: [i32; PLAYERS] = 364,
        refresh_counter: i32 = 404,
    }

    /// An item of the open list.
    pub struct Item: 4 {
        node: BlockRef<Node> = 0,
    }

    /// A bit for every 8 of 256 cells: whether they may hold flags.
    pub struct DirtyWord: 4 {
        bits: u32 = 0,
    }

    /// The first entry of a chain of requests, 0 for none.
    pub struct Bucket: 4 {
        first: u32 = 0,
    }
}

/// Where the region's parts start.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Parts {
    pub pool: u32,
    pub items: u32,
    pub cells: u32,
    pub dirty: u32,
    pub requests: u32,
    pub requester_buckets: u32,
    pub unit_buckets: u32,
    pub events: u32,
}

// SAFETY: `u32`s with no padding between them.
unsafe impl Pod for Parts {}

impl Region {
    /// The region of the running match, or `None` when there is none.
    pub fn current() -> Option<Self> {
        // SAFETY: `g_region` holds the region's address from `Init` on, and `Shutdown` clears `pathfinder`.
        (game().pathfinder().get() != 0).then(|| unsafe { Region::at(g_region.get()) })
    }

    /// The record `index` of the part at the offset `part`.
    #[inline]
    pub fn part<R: Record>(self, part: Field<u32>, index: u32) -> R {
        self.part_at(part.get(), index)
    }

    /// As `part`, with the part's offset already read.
    #[inline]
    pub fn part_at<R: Record>(self, offset: u32, index: u32) -> R {
        // SAFETY: the callers ask for records that the part has.
        unsafe { R::at(self.addr().wrapping_add(offset).wrapping_add(R::SIZE.wrapping_mul(index))) }
    }

    /// The reference to the part that starts `offset` into the region.
    #[inline]
    pub fn reference<R: Record>(self, offset: u32) -> BlockRef<R> {
        BlockRef::new(self.addr().wrapping_sub(g_blockBase.get()).wrapping_add(offset))
    }
}
