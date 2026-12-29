//! The hooks of `specs/players.md`, "The hooks". Without the feature `mods` nobody is asked and nobody is told.
use crate::ending::Outcome;
use btm_abi::PlayerId;

/// Asks what the match has come to for the local player, or gives `None` when no handler hears it.
pub fn match_result(_local: PlayerId, _engine: Outcome) -> Option<Outcome> {
    #[cfg(feature = "mods")]
    return raise::match_result(_local, _engine);
    #[cfg(not(feature = "mods"))]
    None
}

/// Whether a handler hears `MatchResult` for any player: the match then ends by its answers alone.
pub fn decides_matches() -> bool {
    #[cfg(feature = "mods")]
    return raise::decides_matches();
    #[cfg(not(feature = "mods"))]
    false
}

/// Tells that the match ends for the local player, before the end is written: once a match, and to nobody when no player is local.
pub fn match_ends(_outcome: Outcome) {
    #[cfg(feature = "mods")]
    raise::match_ends(_outcome);
}

#[cfg(feature = "mods")]
mod raise {
    use crate::block::game;
    use crate::ending::{self, Outcome};
    use btm_abi::{hook_wanted, Field, PlayerId, Word};
    use core::ptr::null_mut;

    #[link(wasm_import_module = "hooks")]
    unsafe extern "C" {
        #[link_name = "Raise"]
        fn hooks_raise(hook: u32, args: *const i32, count: i32, answers: *mut i32) -> i32;
    }

    // Exported for the manifest; nothing reads it.
    #[no_mangle]
    pub static g_modRegion: Word = Word::new(0);
    #[no_mangle]
    pub static g_hookWords: Word = Word::new(0);

    const MATCH_RESULT: u32 = 27;
    const MATCH_ENDED: u32 = 29;

    fn wanted(hook: u32, player: PlayerId) -> bool {
        // SAFETY: the engine sets `g_hookWords` to the hook words.
        unsafe { hook_wanted(&g_hookWords, hook, player.get(), 32) }
    }

    pub fn match_result(local: PlayerId, engine: Outcome) -> Option<Outcome> {
        if !wanted(MATCH_RESULT, local) {
            return None;
        }
        let mut answer = engine as i32;
        // SAFETY: the engine reads the arguments of one call and writes one answer, within the call.
        unsafe { hooks_raise(MATCH_RESULT, &local.get(), 1, &mut answer) };
        Some(match answer {
            1 => Outcome::Won,
            2 => Outcome::Lost,
            _ => Outcome::GoesOn,
        })
    }

    pub fn decides_matches() -> bool {
        // SAFETY: as in `wanted`; the hook's active word is one of them.
        unsafe { Field::<u32>::at(g_hookWords.get() + 4 * MATCH_RESULT) }.get() != 0
    }

    pub fn match_ends(outcome: Outcome) {
        let Some(local) = PlayerId::new(game().local_player().get() as i32) else { return };
        if ending::has_ended() || !wanted(MATCH_ENDED, local) {
            return;
        }
        let args = [local.get(), outcome as i32];
        // SAFETY: the engine reads the arguments of one call, within the call, and the hook has no answer.
        unsafe { hooks_raise(MATCH_ENDED, args.as_ptr(), 1, null_mut()) };
    }
}
