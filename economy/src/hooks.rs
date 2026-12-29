//! The hook raise of `specs/economy.md`, "The hook": with the feature `mods` a player's handicap goes through `ResourceIncome`, and
//! without it the engine's stands.

/// The player last asked about in a settlement and the rate it was given: the handicap is read once for each unit.
pub type Asked = Option<(i32, i32)>;

#[cfg(feature = "mods")]
mod raise {
    use btm_abi::{Field, Word};

    #[link(wasm_import_module = "hooks")]
    unsafe extern "C" {
        #[link_name = "Raise"]
        fn hooks_raise(hook: i32, args: *const [i32; 3], count: i32, answers: *mut i32) -> i32;
    }

    // Exported for the manifest; nothing reads it.
    #[no_mangle]
    pub static g_modRegion: Word = Word::new(0);
    #[no_mangle]
    pub static g_hookWords: Word = Word::new(0);

    const HOOK: u32 = 19;

    /// The test of specs/hooks.md, section 4.1. A player's number is always in the subject's range.
    pub fn wanted(player: i32) -> bool {
        // SAFETY: the engine sets `g_hookWords` to the hook words, which hold a count and the addresses of the subjects' bits.
        let word = |addr| unsafe { Field::<u32>::at(addr) }.get();
        let words = g_hookWords.get();
        if word(words + 4 * HOOK) == 0 {
            return false;
        }
        let bits = word(words + 4 * (word(words) + HOOK));
        word(bits) >> (player as u32 & 31) & 1 != 0
    }

    pub fn ask(args: [i32; 3], engine: i32) -> i32 {
        let mut answer = engine;
        // SAFETY: the engine reads the arguments of one call and writes one answer word, within the call.
        unsafe { hooks_raise(HOOK as i32, &args, 1, &mut answer) };
        answer
    }
}

/// The handicap of the active player `q` in place of the engine's `h`.
#[inline(always)]
pub fn income(_q: i32, _controller: i32, h: Option<f64>, _asked: &mut Asked) -> Option<f64> {
    #[cfg(feature = "mods")]
    if raise::wanted(_q) {
        let engine = h.map_or(1000, |h| if h == 0.5 { 500 } else { 700 });
        let rate = match *_asked {
            Some((q, rate)) if q == _q => rate,
            _ => {
                let rate = raise::ask([_q, _controller, crate::world::difficulty()], engine).clamp(0, 1_000_000);
                *_asked = Some((_q, rate));
                rate
            }
        };
        if rate != engine {
            return Some(rate as f64 / 1000.0);
        }
    }
    h
}
