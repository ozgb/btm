//! The hooks players raises and the change that only its mods build takes (specs/players.md, "The hooks").
use crate::*;

#[link(wasm_import_module = "hooks")]
extern "C" {
    #[link_name = "Raise"]
    fn hooks_raise(hook: i32, args: *const i32, count: i32, answers: *mut i32) -> i32;
}

#[no_mangle]
pub static mut g_modRegion: u32 = 0;
#[no_mangle]
pub static mut g_hookWords: u32 = 0;

const MATCH_RESULT: u32 = 27;
const MATCH_ENDED: u32 = 29;
/// What a match has come to for a player.
const GOES_ON: i32 = 0;
const WON: i32 = 1;
const LOST: i32 = 2;
const SET_ALLIED: u32 = 65536;

/// A word of the mod region, which lies past the block.
fn word(a: u32) -> u32 {
    unsafe { read_unaligned(a as *const u32) }
}

fn hook_words() -> u32 {
    unsafe { read_volatile(&raw const g_hookWords) }
}

/// The test of specs/hooks.md, section 4.1, for a player 0 to 9.
fn wanted(hook: u32, player: u32) -> bool {
    let words = hook_words();
    word(words + 4 * hook) != 0 && word(word(words + 4 * (word(words) + hook))) >> player & 1 != 0
}

/// Whether a handler hears `MatchResult` for any player: the match then ends by its answers alone.
pub fn decides() -> bool {
    word(hook_words() + 4 * MATCH_RESULT) != 0
}

/// Asks what the match has come to for the local player and acts on it; false when no handler hears it.
pub unsafe fn decided(l: u32, g: i32) -> bool {
    if l > 9 || !wanted(MATCH_RESULT, l) {
        return false;
    }
    let watches = g != 1 && r32(player(l) + P_ACTIVE) != 0 && info_flag40(l);
    let engine = match g {
        1 if check(true, l) => WON,
        1 if check(false, l) => LOST,
        1 => GOES_ON,
        _ if !watches && check(false, l) => LOST,
        _ if check(true, l) => WON,
        _ => GOES_ON,
    };
    let mut answer = [engine];
    let args = [l as i32];
    hooks_raise(MATCH_RESULT as i32, args.as_ptr(), 1, answer.as_mut_ptr());
    match read_volatile(&answer[0]) {
        WON => advance(1),
        // the engine's own defeat may bring the commander back or go on to watching; one that only a mod sees ends the match
        LOST if g == 1 || watches || engine != LOST => advance(0),
        LOST => defeat(l),
        _ => set_countdown(-1),
    }
    true
}

/// Tells that the match has ended for the local player, before the end is written: once a match, and to nobody when no player is local.
pub unsafe fn ended(won: bool) {
    let l = r8(game() + LOCAL);
    if l > 9 || r16(game() + END_FLAGS) & 4 != 0 || !wanted(MATCH_ENDED, l) {
        return;
    }
    let args = [l as i32, if won { WON } else { LOST }];
    hooks_raise(MATCH_ENDED as i32, args.as_ptr(), 1, core::ptr::null_mut());
}

/// `PLAYERS_SET_ALLIED`: player `from` holds player `to` an ally, or doesn't. The other way round is an effect of its own.
pub unsafe fn apply(kind: u32, event: u32, size: u32) -> i32 {
    if kind != SET_ALLIED || size < 20 {
        return 0;
    }
    let (from, to, on) = (r32(event + 8), r32(event + 12), r32(event + 16));
    if from > 9 || to > 9 || from == to || on > 1 || !plays(from) || !plays(to) {
        return 0;
    }
    w8(player(from) + P_ALLIED + to, on);
    w8(player(to) + P_ALLIED_BY + from, on);
    1
}
