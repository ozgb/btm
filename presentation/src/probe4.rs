//! A probe build (feature `probe4`, never part of a delivered module): finds the first tick at which the module's count of view-stream
//! draws differs from the stored `view` record of four scenarios, and says which by one `StopAll` request of the `sound` group in the
//! frame `tick + 3` (the frame of a tick when each frame runs one tick).
use crate::mem::*;
use crate::probe4_data::SCS;

static mut FIRST: i32 = 0;
static mut EXP: u32 = 0;

/// Called at the end of each tick stepped, with the tick and the draws made so far.
pub unsafe fn tick(t: i32, draws: u32) {
    let seed = g().view_seed;
    for sc in SCS.iter() {
        if sc.seed == seed {
            let i = (t - 1) as usize;
            if t >= 1 && i < sc.deltas.len() {
                if t == 1 {
                    EXP = 0;
                }
                EXP = EXP.wrapping_add(sc.deltas[i] as u32);
                if FIRST == 0 && draws != EXP {
                    FIRST = t;
                }
            }
        }
    }
}

pub unsafe fn emit(frame: i32) {
    if FIRST != 0 && frame == FIRST + 3 {
        crate::sound::StopAll();
    }
}
