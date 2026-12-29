//! The hook raise of `specs/features.md`, "The hook": with the feature `mods` a feature that is destroyed raises `FeatureDestroyed`, and
//! without it nothing here does anything.
use crate::block::{block_base, feature_type, game, has, has_spot, type_flags, type_on};
use crate::pool::{spot_flags, SpotId};
use btm_abi::{BlockRef, Cell, Unit};
use core::ptr::null_mut;

/// What destroys a feature: the last three words of the raise.
#[derive(Clone, Copy)]
pub enum Cause {
    /// A hit by the weapon of this ID.
    Hit(u8),
    /// A fire that has burnt out.
    Fire,
    Reclaim(Unit),
}

/// The arguments of `FeatureDestroyed`.
#[repr(C)]
struct Destroyed {
    feature: i32,
    x: i32,
    z: i32,
    cause: i32,
    weapon: i32,
    unit: i32,
}

const HOOK: u32 = 22;

// The plain build has no call of it, so its module doesn't import it.
#[link(wasm_import_module = "hooks")]
unsafe extern "C" {
    #[link_name = "Raise"]
    fn hooks_raise(hook: u32, args: *const Destroyed, count: i32, answers: *mut i32) -> i32;
}

#[cfg(feature = "mods")]
mod words {
    use btm_abi::{hook_wanted, Word};

    // Exported for the manifest; nothing reads it.
    #[no_mangle]
    pub static g_modRegion: Word = Word::new(0);
    #[no_mangle]
    pub static g_hookWords: Word = Word::new(0);

    pub fn is_wanted(feature: u16) -> bool {
        // SAFETY: the engine sets `g_hookWords` to the hook words. A feature type's number is always in the subject's range.
        unsafe { hook_wanted(&g_hookWords, super::HOOK, feature as i32, u32::MAX) }
    }
}

#[cfg(not(feature = "mods"))]
mod words {
    pub fn is_wanted(_feature: u16) -> bool {
        false
    }
}

/// The feature whose origin is `cell`, at (x, z), is about to be destroyed: called before anything of it is written.
pub fn destroyed(cell: Cell, x: i32, z: i32, cause: Cause) {
    let Some(number) = type_on(cell) else { return };
    // an indestructible feature stays whatever is done to it
    if !words::is_wanted(number) || has(feature_type(number), type_flags::INDESTRUCTIBLE) {
        return;
    }
    let is_burning = || SpotId::new(cell.spot().get()).spot().flags().get() & spot_flags::BURNING != 0;
    // a sprite with a spot that doesn't burn is in its death animation, and was raised when that began
    if has(feature_type(number), type_flags::SPRITE) && has_spot(cell) && !is_burning() {
        return;
    }
    let (cause, weapon, unit) = match cause {
        Cause::Hit(weapon) => (0, weapon as i32, -1),
        Cause::Fire => (1, -1, -1),
        Cause::Reclaim(unit) => (2, -1, BlockRef::to(unit, block_base()).number(game().units().get())),
    };
    let args = Destroyed { feature: number as i32, x, z, cause, weapon, unit };
    // SAFETY: the engine reads the arguments of one call, within the call, and the hook has no answer.
    unsafe { hooks_raise(HOOK, &args, 1, null_mut()) };
}
