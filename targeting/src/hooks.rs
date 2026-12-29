//! The hooks `CanTarget` and `VeterancyLevel` of `specs/targeting.md`. Without the feature `mods` the engine's answers stand.
use btm_abi::{BlockRef, Unit};

/// Whether a unit has the kills to lead its target.
pub fn is_veteran(unit: Unit) -> bool {
    let engine = unit.kill_count().get() > 5;
    #[cfg(feature = "mods")]
    let engine = raise::veterancy(unit, engine);
    engine
}

/// Marks each candidate that `CanTarget` refuses.
pub fn mark_refused(_unit: Unit, _weapon: u32, _candidates: &mut [BlockRef<Unit>]) {
    #[cfg(feature = "mods")]
    raise::can_target(_unit, _weapon, _candidates);
}

/// A candidate without its mark, and whether it had one.
pub fn unmark(candidate: BlockRef<Unit>) -> (BlockRef<Unit>, bool) {
    #[cfg(feature = "mods")]
    let candidate = (BlockRef::new(candidate.offset() & !raise::REFUSED), candidate.offset() & raise::REFUSED != 0);
    #[cfg(not(feature = "mods"))]
    let candidate = (candidate, false);
    candidate
}

#[cfg(feature = "mods")]
mod raise {
    use crate::block::{follow, game, reference};
    use btm_abi::{hook_wanted, BlockRef, Static, Unit, Word};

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

    const CAN_TARGET: u32 = 1;
    const VETERANCY_LEVEL: u32 = 9;

    /// The mark of a refused candidate: a block offset stays below it.
    pub const REFUSED: u32 = 0x8000_0000;

    const CHUNK: usize = 64;

    /// One raise of `CanTarget`: its arguments, which end in the candidates' numbers, and its answers.
    #[repr(C)]
    struct Chunk {
        unit: i32,
        weapon: u32,
        weapon_id: i32,
        candidates: [i32; CHUNK],
        answers: [i32; CHUNK],
    }

    const EMPTY: Chunk = Chunk { unit: 0, weapon: 0, weapon_id: 0, candidates: [0; CHUNK], answers: [0; CHUNK] };

    /// Off the stack, whose room the plain build's search needs, and empty between calls, as the candidates are.
    static AREA: Static<Chunk> = Static::new(EMPTY);

    fn wanted(hook: u32, subject: i32, range: u32) -> bool {
        // SAFETY: the engine sets `g_hookWords` to the hook words.
        unsafe { hook_wanted(&g_hookWords, hook, subject, range) }
    }

    pub fn veterancy(unit: Unit, engine: bool) -> bool {
        const USE_LEAD: i32 = 4;
        let unit_type = unit.def_index().get() as i32;
        if !wanted(VETERANCY_LEVEL, unit_type, 65536) {
            return engine;
        }
        let args = [reference(unit).number(game().units().get()), USE_LEAD, unit_type];
        let mut answer = engine as i32;
        // SAFETY: the engine reads the arguments of one call and writes one answer, within the call.
        unsafe { hooks_raise(VETERANCY_LEVEL, args.as_ptr(), 1, &mut answer) };
        answer > 0
    }

    pub fn can_target(unit: Unit, weapon: u32, candidates: &mut [BlockRef<Unit>]) {
        let weapon_id = follow(unit.weapon(weapon).weapon().get()).and_then(|weapon| game().weapon_id(weapon));
        let weapon_id = weapon_id.map_or(-1, |id| id as i32);
        if candidates.is_empty() || !wanted(CAN_TARGET, weapon_id, 256) {
            return;
        }
        let pool = game().units().get();
        // SAFETY: the one borrow of the area, in a function that doesn't call itself.
        let area = unsafe { AREA.borrow() };
        for chunk in candidates.chunks_mut(CHUNK) {
            area.unit = reference(unit).number(pool);
            area.weapon = weapon;
            area.weapon_id = weapon_id;
            for ((number, answer), candidate) in area.candidates.iter_mut().zip(&mut area.answers).zip(&*chunk) {
                *number = candidate.number(pool);
                *answer = 1;
            }
            let answers = area.answers.as_mut_ptr();
            // SAFETY: the arguments run on from `unit` through the chunk's candidates, and each candidate has an answer.
            unsafe { hooks_raise(CAN_TARGET, (&raw const *area).cast(), chunk.len() as i32, answers) };
            for (candidate, answer) in chunk.iter_mut().zip(area.answers) {
                if answer == 0 {
                    *candidate = BlockRef::new(candidate.offset() | REFUSED);
                }
            }
            *area = EMPTY;
        }
    }
}
