//! The streams of random words (`specs/engine.md`, 4.1, 4.2 and 5).
use crate::block::{head, sim};

#[no_mangle]
pub extern "C" fn GameRand(stream: i32) -> i32 {
    let word = match stream {
        0 => head().main_stream(),
        1 => head().load_stream(),
        _ => return 0,
    };
    let next = word.get().wrapping_mul(214013).wrapping_add(2531011);
    word.set(next);
    ((next >> 16) & 0x7fff) as i32
}

#[no_mangle]
pub extern "C" fn RandomInt(range: i32) -> i32 {
    const MODULUS: u32 = 0x7fff_ffff;
    if range < 2 {
        return 0;
    }
    let seed = sim().random_seed();
    let word = seed.get();
    let mut next = word.wrapping_mul(16807).wrapping_sub((word / 127773).wrapping_mul(MODULUS));
    if next as i32 <= 0 {
        next = next.wrapping_add(MODULUS);
    }
    seed.set(next);
    (next % range as u32) as i32
}
