//! The hooks `CobGetValue` and `CobSetValue` (`specs/hooks.md`, section 4.9).
use crate::block::{game, reference};
use btm_abi::{hook_wanted, Unit, Word};

#[link(wasm_import_module = "hooks")]
unsafe extern "C" {
    #[link_name = "Raise"]
    fn hooks_raise(hook: u32, args: *const i32, count: i32, answers: *mut i32) -> i32;
}

#[no_mangle]
pub static g_hookWords: Word = Word::new(0);

const COB_GET_VALUE: u32 = 2;
const COB_SET_VALUE: u32 = 3;

fn wanted(hook: u32, number: i32) -> bool {
    // SAFETY: the engine sets `g_hookWords` to the hook words.
    unsafe { hook_wanted(&g_hookWords, hook, number, 65536) }
}

/// A unit's number (section 1), -1 for no unit.
fn unit_number(unit: Option<Unit>) -> i32 {
    unit.map_or(-1, |unit| reference(unit).number(game().units().get()))
}

/// The mods' answer for a value that the module has none for, 0 without a handler.
pub fn cob_get_value(unit: Option<Unit>, number: i32, [a, b, c, d]: [i32; 4]) -> i32 {
    let mut answer = 0;
    if wanted(COB_GET_VALUE, number) {
        let args = [unit_number(unit), number, a, b, c, d];
        // SAFETY: the engine reads the arguments of one call and writes one answer, within the call.
        unsafe { hooks_raise(COB_GET_VALUE, args.as_ptr(), 1, &mut answer) };
    }
    answer
}

/// Tells the mods of a value set that isn't one of the engine's own, 1 to 20.
pub fn cob_set_value(unit: Option<Unit>, number: i32, value: i32) {
    if (1..=20).contains(&number) || !wanted(COB_SET_VALUE, number) {
        return;
    }
    let args = [unit_number(unit), number, value];
    // SAFETY: the engine reads the arguments within the call, and the hook has no answer.
    unsafe { hooks_raise(COB_SET_VALUE, args.as_ptr(), 1, core::ptr::null_mut()) };
}
