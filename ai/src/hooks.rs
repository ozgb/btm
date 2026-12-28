//! The hooks ai raises in its mods build (specs/ai.md, "The hooks"; specs/hooks.md, section 4.9).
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

const AI_BUILD_RATING: u32 = 31;
const AI_BUILDER_LIMIT: u32 = 32;
const AI_STOCKPILE: u32 = 33;
const ALLOW_COMPUTER_PLAY: u32 = 37;
/// The most a changed build rating or a stockpile order can be.
const MOST_RATING: i32 = 1_000_000;
const MOST_ROUNDS: i32 = 200;
const BUILD_WEAPON: i32 = 13;
const WF_STOCKPILE: u32 = 1 << 28;
const U_LIST2: u32 = 96;
const W_STOCKPILE: u32 = 26;
const O_KIND: u32 = 4;
const O_TICKS: u32 = 54;
const O_NEXT: u32 = 74;

/// The test of specs/hooks.md, section 4.1: the hook-active word, then the subject's bit of the interest bitset.
fn wanted(hook: u32, subject: i32, range: u32) -> bool {
    // The mod region lies past the block.
    let word = |a: u32| unsafe { read_unaligned(a as *const u32) };
    let words = unsafe { read_volatile(&raw const g_hookWords) };
    if word(words + 4 * hook) == 0 {
        return false;
    }
    if subject < 0 || subject as u32 >= range {
        return true;
    }
    let bits = word(words + 4 * (word(words) + hook));
    let byte = unsafe { read_unaligned((bits + subject as u32 / 8) as *const u8) };
    byte >> (subject as u32 % 8) & 1 != 0
}

/// Raises a hook of one item and gives its answer word as `Raise` wrote it back.
fn ask<const N: usize>(hook: u32, args: [i32; N], engine: i32) -> i32 {
    let mut answer = [engine];
    unsafe {
        hooks_raise(hook as i32, args.as_ptr(), 1, answer.as_mut_ptr());
        read_volatile(&answer[0])
    }
}

fn unit_number(u: u32) -> i32 {
    ((u - ad(ru32(gm() + G_UNITS))) / USTRIDE) as i32
}

/// The rating of type `ty` in the build choice of `unit`.
pub fn build_rating(pl: u32, unit: u32, ty: i32, engine: i32) -> i32 {
    if !wanted(AI_BUILD_RATING, ty, 65536) {
        return engine;
    }
    let r = ask(AI_BUILD_RATING, [ru8(pl + P_INDEX) as i32, unit_number(unit), ty], engine);
    if r == engine {
        r
    } else {
        clamp_i(r, 0, MOST_RATING)
    }
}

/// Whether the game plays for this computer player. If not, ai treats its units as a person's.
pub fn plays(pl: u32) -> bool {
    let p = ru8(pl + P_INDEX) as i32;
    !wanted(ALLOW_COMPUTER_PLAY, p, 32) || ask(ALLOW_COMPUTER_PLAY, [p], 1) != 0
}

/// Below how many units that build a computer player's commander builds.
pub fn builder_limit(pl: u32, builders: i32) -> i32 {
    let p = ru8(pl + P_INDEX) as i32;
    if !wanted(AI_BUILDER_LIMIT, p, 32) {
        return 5;
    }
    ask(AI_BUILDER_LIMIT, [p, builders], 5)
}

/// Asks how many rounds to order for each stockpiled weapon of a computer player's unit, and publishes the orders.
pub fn stockpile(pl: u32, u: u32) {
    let f = ru32(u + U_FLAGS);
    if f & F_ALIVE == 0 || f & F_KILLPENDING != 0 || rf(u + U_BUILDLEFT) != 0.0 {
        return;
    }
    let ty = ru16(u + U_DEFIDX) as i32;
    for slot in 0..3 {
        let w = u + U_WEAPONS + 28 * slot;
        let wd = ad(ru32(w + 12));
        if wd == 0 || ru32(wd + W_FLAGS) & WF_STOCKPILE == 0 || !wanted(AI_STOCKPILE, ty, 65536) {
            continue;
        }
        // one order at a time: two orders for a weapon would both charge
        let mut o = ad(ru32(u + U_LIST2));
        while o != 0 && !(ru8(o + O_KIND) as i32 == BUILD_WEAPON && ru32(o + O_TICKS) == slot) {
            o = ad(ru32(o + O_NEXT));
        }
        if o != 0 {
            continue;
        }
        let held = ru8(w + W_STOCKPILE) as i32;
        let args = [ru8(pl + P_INDEX) as i32, unit_number(u), ty, slot as i32, held];
        let n = clamp_i(ask(AI_STOCKPILE, args, 0), 0, MOST_ROUNDS);
        if n > 0 {
            eff_add_order(u, BUILD_WEAPON, 1, 0, None, slot as i32, n);
        }
    }
}
