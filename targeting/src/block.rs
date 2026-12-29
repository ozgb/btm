//! The state block as the module reads it: the data words, and what a weapon slot aims at.
use crate::import::{self, Vec3};
use btm_abi::{BlockRef, Game, Record, Unit, WeaponSlot, Word};

#[no_mangle]
pub static g_game: Word = Word::new(0);
#[no_mangle]
pub static g_blockBase: Word = Word::new(0);

pub fn game() -> Game {
    // SAFETY: the engine sets `g_game` to the game record before it calls a slot.
    unsafe { Game::at(g_game.get()) }
}

/// The record a field of the block refers to, or `None` for null.
pub fn follow<R: Record>(reference: BlockRef<R>) -> Option<R> {
    // SAFETY: the engine keeps the block's references null or good.
    unsafe { reference.get(g_blockBase.get()) }
}

pub fn reference(unit: Unit) -> BlockRef<Unit> {
    BlockRef::to(unit, g_blockBase.get())
}

/// The unit an event names, or `None` when that is not a unit of the pool.
pub fn pool_unit(unit: BlockRef<Unit>) -> Option<Unit> {
    let first = game().units().get().offset();
    let offset = unit.offset().checked_sub(first)?;
    let in_pool = offset % Unit::SIZE == 0 && offset / Unit::SIZE < game().pool_count().get() as u32;
    follow(unit).filter(|_| in_pool)
}

/// The `target_z` of a slot that aims at a unit or at nothing.
const NOT_GROUND: i16 = i16::MIN;

pub enum Target {
    /// The number of a unit.
    Unit(u16),
    /// A place on the ground, in map units.
    Ground { x: i16, z: i16 },
}

impl Target {
    pub fn of(slot: WeaponSlot) -> Option<Self> {
        match (slot.target_x().get(), slot.target_z().get()) {
            (0, NOT_GROUND) => None,
            (number, NOT_GROUND) => Some(Target::Unit(number as u16)),
            (x, z) => Some(Target::Ground { x, z }),
        }
    }

    pub fn store(self, slot: WeaponSlot) {
        let (x, z) = match self {
            Target::Unit(number) => (number as i16, NOT_GROUND),
            // The z that means no ground target is stored as its neighbour (Q1).
            Target::Ground { x, z } => (x, z.max(NOT_GROUND + 1)),
        };
        slot.target_x().set(x);
        slot.target_z().set(z);
    }
}

pub fn unit_by_number(number: u16) -> Option<Unit> {
    follow(game().units().get().nth(number as u32))
}

pub fn clear(slot: WeaponSlot) {
    slot.target_x().set(0);
    slot.target_z().set(NOT_GROUND);
}

/// Clears a slot, and then tells the engine: a subscriber sees it cleared.
pub fn clear_and_publish(unit: Unit, weapon: u32) {
    clear(unit.weapon(weapon));
    import::emit_cleared(reference(unit), weapon);
}

pub const fn whole(fixed: i32) -> i16 {
    (fixed >> 16) as i16
}

pub const fn fixed(whole: i16) -> i32 {
    (whole as i32) << 16
}

pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0].wrapping_sub(b[0]), a[1].wrapping_sub(b[1]), a[2].wrapping_sub(b[2])]
}
