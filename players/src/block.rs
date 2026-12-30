//! The state block as the module reads it: the data words, the module's region, and the units of a player.
use btm_abi::{record, BlockRef, Game, MissionConditions, Player, Record, SimGlobals, Unit, Word};

#[no_mangle]
pub static g_game: Word = Word::new(0);
#[no_mangle]
pub static g_simGlobals: Word = Word::new(0);
#[no_mangle]
pub static g_blockBase: Word = Word::new(0);
#[no_mangle]
pub static g_region: Word = Word::new(0);

record! {
    pub struct Region: 84 {
        /// The passes left until the match ends; below 0 it isn't running.
        countdown: i16 = 0,
        /// By player: the tick of its next update.
        update_clocks: [u32; 10] = 4,
        win_clocks: [u32; 10] = 44,
    }
}

/// A flag of a unit.
pub const ALIVE: u32 = 0x1000_0000;

pub fn game() -> Game {
    // SAFETY: the engine sets `g_game` to the game record before it calls a slot.
    unsafe { Game::at(g_game.get()) }
}

pub fn sim_globals() -> SimGlobals {
    // SAFETY: the engine sets `g_simGlobals` to its record before it calls a slot.
    unsafe { SimGlobals::at(g_simGlobals.get()) }
}

pub fn region() -> Region {
    // SAFETY: the engine sets `g_region` to the module's region for every slot after `Init`.
    unsafe { Region::at(g_region.get()) }
}

/// The record a field of the block refers to, or `None` for null.
pub fn follow<R: Record>(reference: BlockRef<R>) -> Option<R> {
    // SAFETY: the engine keeps the block's references null or good.
    unsafe { reference.get(g_blockBase.get()) }
}

pub fn reference<R: Record>(record: R) -> BlockRef<R> {
    BlockRef::to(record, g_blockBase.get())
}

pub fn conditions() -> Option<MissionConditions> {
    follow(game().conditions().get())
}

/// The unit an event names, or `None` when that is not a unit of the pool.
pub fn pool_unit(unit: BlockRef<Unit>) -> Option<Unit> {
    let first = game().units().get().offset();
    let end = game().units_end().get().offset();
    follow(unit).filter(|_| in_pool(unit.offset(), first, end))
}

/// Whether `offset` is `first` + `Unit::SIZE` k, up to and including `end` (never for `end` below `first`).
fn in_pool(offset: u32, first: u32, end: u32) -> bool {
    offset >= first && offset <= end && (offset - first).is_multiple_of(Unit::SIZE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_range_does_not_wrap() {
        let (first, size) = (1000, Unit::SIZE);
        assert!(in_pool(first, first, first + 3 * size));
        assert!(in_pool(first + 3 * size, first, first + 3 * size));
        assert!(!in_pool(first + 4 * size, first, first + 3 * size));
        assert!(!in_pool(first + 1, first, first + 3 * size));
        assert!(!in_pool(first - size, first, first + 3 * size));
        // `unitsEnd` below `units`, or 0.
        assert!(!in_pool(size, first, first - size));
        assert!(!in_pool(first, first, first - size));
        assert!(!in_pool(size, first, 0));
        assert!(!in_pool(first, first, 0));
        assert!(!in_pool(0, first, 0));
    }
}

/// The records of a player's slice of the pool, empty ones included.
pub fn slice(player: Player) -> impl Iterator<Item = Unit> {
    let mut next = player.units_begin().get();
    let last = player.units_end().get().offset();
    core::iter::from_fn(move || {
        let unit = follow(next).filter(|_| next.offset() <= last)?;
        next = after(next)?;
        Some(unit)
    })
}

/// The record after `unit`, or `None` at the end of the address space.
pub fn after(unit: BlockRef<Unit>) -> Option<BlockRef<Unit>> {
    unit.offset().checked_add(Unit::SIZE).map(BlockRef::new)
}

/// The units of a player's slice.
pub fn units(player: Player) -> impl Iterator<Item = Unit> {
    slice(player).filter(|unit| unit.def_index().get() != 0)
}
