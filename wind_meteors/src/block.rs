//! The state block: the data words the engine sets, and the records at them.
use btm_abi::{BlockRef, Game, Record, SimGlobals, WeaponDef, Word};

#[no_mangle]
pub static g_game: Word = Word::new(0);
#[no_mangle]
pub static g_simGlobals: Word = Word::new(0);
#[no_mangle]
pub static g_blockBase: Word = Word::new(0);

pub fn game() -> Game {
    // SAFETY: the engine sets `g_game` to the game record before it calls a slot.
    unsafe { Game::at(g_game.get()) }
}

pub fn sim() -> SimGlobals {
    // SAFETY: as for `g_game`.
    unsafe { SimGlobals::at(g_simGlobals.get()) }
}

pub fn follow(weapon: BlockRef<WeaponDef>) -> Option<WeaponDef> {
    // SAFETY: the reference is null or one that `reference` made.
    unsafe { weapon.get(g_blockBase.get()) }
}

pub fn reference(weapon: WeaponDef) -> BlockRef<WeaponDef> {
    BlockRef::to(weapon, g_blockBase.get())
}
