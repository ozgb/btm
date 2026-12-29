//! The state block as the module reads it: the data words, references and class words.
use crate::goal::Goal;
use crate::target::Target;
use btm_abi::{AiSearchGoal, BlockRef, Field, Game, OrderFx, PathGoal, Record, Unit, UnitDef, UnitMotion, Word};

pub type Vec3 = [i32; 3];

#[no_mangle]
pub static g_game: Word = Word::new(0);
#[no_mangle]
pub static g_blockBase: Word = Word::new(0);

const BLOCK_MAX: u64 = 268435456;
/// The word of the block that holds the offset of its extension (`specs/engine.md`, section 3).
const EXTENSION: u32 = 0x3c;
const EXTENSION_HEADER: u64 = 16;

pub fn game() -> Game {
    // SAFETY: the engine sets `g_game` to the game record before it calls a slot.
    unsafe { Game::at(g_game.get()) }
}

/// The record a field of the block refers to, or `None` for null.
pub fn follow<R: Record>(reference: BlockRef<R>) -> Option<R> {
    // SAFETY: the engine keeps the block's references null or good.
    unsafe { reference.get(g_blockBase.get()) }
}

pub fn reference<R: Record>(record: R) -> BlockRef<R> {
    BlockRef::to(record, g_blockBase.get())
}

/// A class of goal or target, by its place in the table of class words.
#[derive(Clone, Copy)]
pub enum Class {
    AiSearchGoal = 0,
    AirManeuverOrder = 1,
    ApproachRadius = 2,
    LiteGoal = 18,
    PackedPosGoal = 20,
    PathOrder = 21,
    PatrolGoal = 23,
    PointMarker = 26,
    RingApproach = 27,
}

impl Class {
    pub fn word(self) -> u32 {
        const CLASS_WORDS: u32 = 0x1010_0000;
        // SAFETY: the table starts the `load_data` region, which the host fills before it calls a slot.
        unsafe { Field::<u32>::at(CLASS_WORDS + 4 * self as u32) }.get()
    }
}

/// Whether `size` bytes at the block offset `offset` lie in the block, or in its extension in a match that has one.
fn in_block(offset: u32, size: u32) -> bool {
    let end = offset as u64 + size as u64;
    if end <= BLOCK_MAX {
        return true;
    }
    // SAFETY: both words are the block's own, the second where the first says the extension is.
    let word = |offset: u32| unsafe { Field::<u32>::at(g_blockBase.get().wrapping_add(offset)) }.get();
    let extension = word(EXTENSION);
    let first = extension as u64 + EXTENSION_HEADER;
    extension != 0 && offset as u64 >= first && end <= first + word(extension) as u64
}

/// The target an event names, or `None` when the record there is not a target in the block.
pub fn valid_target(target: BlockRef<OrderFx>) -> Option<Target> {
    const CLASS_WORD: u32 = 4;
    if !in_block(target.offset(), CLASS_WORD) {
        return None;
    }
    Target::of(follow(target)?).filter(|kind| in_block(target.offset(), kind.size()))
}

/// The search goal an event names, or `None` when the record there is not one in the block.
pub fn valid_search_goal(goal: BlockRef<PathGoal>) -> Option<AiSearchGoal> {
    if !in_block(goal.offset(), AiSearchGoal::SIZE) {
        return None;
    }
    match Goal::of(follow(goal)?)? {
        Goal::Search(goal) => Some(goal),
        _ => None,
    }
}

/// The unit an event names, or `None` when that is not a unit of the pool.
pub fn valid_unit(unit: BlockRef<Unit>) -> Option<Unit> {
    let first = game().units().get().offset();
    let last = game().units_end().get().offset();
    let place = unit.offset().checked_sub(first)?;
    let in_pool = unit.offset() <= last && place.is_multiple_of(Unit::SIZE);
    follow(unit).filter(|_| in_pool)
}

/// Of `UnitDef.flags1`.
const FLYING: u32 = 1 << 11;
const SEA_UNIT: u32 = 1 << 22;

pub fn is_aircraft(def: UnitDef) -> bool {
    def.flags1().get() & FLYING != 0
}

pub fn is_off_map(unit: Unit) -> bool {
    unit.bucket().get().offset() == game().overflow_bucket().get().offset()
}

pub fn sea_level() -> i32 {
    game().sea_level().get() as i32
}

/// The height at which a unit flies.
pub fn cruise_height(unit: Unit) -> i32 {
    let Some(def) = follow(unit.def().get()) else { return 0 };
    let ground = if def.flags1().get() & SEA_UNIT != 0 {
        sea_level()
    } else {
        follow(unit.bucket().get()).map_or(0, |bucket| bucket.highest_near().get() as i32)
    };
    (def.altitude().get() as i32).wrapping_add(ground).wrapping_shl(16)
}

/// The flight mode of a motion, 0 to 3.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Mode(u8);

impl Mode {
    pub const GROUNDED: Self = Mode(1);
    pub const FLYING: Self = Mode(2);
    const BITS: u8 = 3;

    pub fn new(mode: i32) -> Option<Self> {
        (0..=3).contains(&mode).then_some(Mode(mode as u8))
    }

    pub fn of(motion: UnitMotion) -> Self {
        Mode(motion.flags().get() & Self::BITS)
    }

    pub fn of_unit(unit: Unit) -> Self {
        Mode(unit.flags().get() as u8 & Self::BITS)
    }

    pub fn store(self, motion: UnitMotion) {
        motion.flags().update(|flags| flags & !Self::BITS | self.0);
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

/// Of `UnitMotion.flags`: the unit's last change of cell did not fit.
pub const BLOCKED: u8 = 4;

pub fn is_blocked(motion: UnitMotion) -> bool {
    motion.flags().get() & BLOCKED != 0
}
