//! A probe build (feature `probe8`): says which steps of the game type 1 unit table the module took, by one `StopAll` request of
//! the `sound` group in frame `4 + bits` (`defs::Defs::uo_bits`); nothing outside game type 1.
use crate::defs;
use crate::mem::*;

pub unsafe fn emit(frame: i32) {
    if g().game_type == 1 && defs::d().uo_bits & 8 == 0 && frame == 5 + defs::d().uo_bits as i32 {
        crate::sound::StopAll();
    }
}
