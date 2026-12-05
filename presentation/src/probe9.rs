//! A probe build (feature `probe9`, never part of a delivered module): the sizes of the first eight shadow pictures of `view-fleet`
//! against the ones the spec gives (4.C.6a, "Evidence": 511 bytes five times and 437 bytes three times, in the order of the frames 5,
//! 103, 124, 128, 145, 150, 174 and 181). The index of the first one that differs is said by one `StopAll` request of the `sound` group in
//! frame `205 + index`.
use crate::mem::*;

static mut SIZES: [u32; 8] = [0; 8];
static mut N: usize = 0;
const WANT: [u32; 8] = [511, 511, 511, 437, 511, 437, 511, 437];

pub unsafe fn record(n: u32) {
    if g().view_seed == 7004 && N < 8 {
        SIZES[N] = n;
        N += 1;
    }
}

pub unsafe fn emit(frame: i32) {
    if g().view_seed != 7004 || frame < 205 {
        return;
    }
    for i in 0..8 {
        if SIZES[i] != WANT[i] {
            if frame == 205 + i as i32 {
                crate::sound::StopAll();
            }
            return;
        }
    }
}
