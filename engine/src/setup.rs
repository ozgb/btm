//! The slots `Setup` and `Next` (`specs/engine.md`, 4.11 and 4.12), over `scenario.rs` and `plan.rs`.
use crate::alloc::SETUP_AT;
use crate::block::{game_if_any, head};
use crate::fail::fail;
use crate::plan::{self, Env};
use crate::scenario::{self, State};
use btm_abi::Record;

const SCRATCH_SIZE: u32 = 327_680;
const CAP_LEAST: u32 = 44;

fn state() -> &'static mut State {
    // SAFETY: the setup area follows the head's lists, is not given to any allocation, and is reached from this module's slots only,
    // which the host calls one at a time.
    unsafe { &mut *((head().addr() + SETUP_AT) as *mut State) }
}

struct BlockEnv;

impl Env for BlockEnv {
    fn alloc(&mut self, size: u32) -> u32 {
        head().alloc(size) - head().addr()
    }

    fn write(&mut self, offset: u32, bytes: &[u8]) {
        // SAFETY: the offset is that of an allocation made for these bytes.
        unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), (head().addr() + offset) as *mut u8, bytes.len()) };
    }

    fn map(&self) -> (u32, u32, u32) {
        match game_if_any() {
            Some(game) => (game.width().get() as u32, game.height().get() as u32, game.pool_count().get() as u32),
            None => (0, 0, 0),
        }
    }
}

#[no_mangle]
pub extern "C" fn Setup(scenario: u32, len: u32, seat: i32) -> i32 {
    if len > SCRATCH_SIZE {
        fail(b"Setup: the scenario is larger than the scratch area.");
    }
    // SAFETY: the host put `len` bytes at the scratch base, which nothing else of this module touches.
    let text = unsafe { core::slice::from_raw_parts(scenario as *const u8, len as usize) };
    let state = state();
    match scenario::read(text, seat, state) {
        Ok(()) => {
            if state.sets_up_match() {
                if let Some(game) = game_if_any() {
                    game.local_player().set(state.seat as u8);
                    game.viewed_player().set(state.seat as u8);
                }
            }
            0
        }
        Err(line) => {
            // SAFETY: the first word of the scratch area, after the text was read.
            unsafe { (scenario as *mut u32).write_unaligned(line) };
            2
        }
    }
}

#[no_mangle]
pub extern "C" fn Next(out: u32, cap: u32) -> i32 {
    let words = cap.clamp(CAP_LEAST, SCRATCH_SIZE) / 4;
    // SAFETY: `cap` bytes at the scratch base, where the host left the result word.
    let out = unsafe { core::slice::from_raw_parts_mut(out as *mut u32, words as usize) };
    plan::next(state(), &mut BlockEnv, out, cap.clamp(CAP_LEAST, SCRATCH_SIZE)) as i32
}
