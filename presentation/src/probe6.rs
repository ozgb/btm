//! A probe build (feature `probe6`, never part of a delivered module): checks how the module's unit table lines up with the view's
//! `pieceCount` of the units of the first view. For each shift `s` from -3 to 3 it asks whether every unit of the first view with
//! a `pieceCount` has that count in the script of the module's definition number `unitDefIndex + s`; the set of shifts that fit is
//! said by one `StopAll` request of the `sound` group in frame `4 + set` (the set as 7 bits, bit `s + 3`); no request when shift 0 fits.
use crate::mem::*;
use crate::view::*;
use crate::{defs, formats::Cob};

static mut CODE: u32 = 0;

unsafe fn cob_count(def: i32) -> i32 {
    if def < 1 {
        return -1;
    }
    match defs::unit(def as u32) {
        Some(ud) => {
            let mut pb = Sb::new();
            pb.s(b"scripts\\").s(ud.name()).s(b".cob");
            match Cob::open(pb.bytes()) {
                Some(c) => c.piece_count() as i32,
                None => -1,
            }
        }
        None => -1,
    }
}

pub unsafe fn checks() {
    let v = g().view;
    let un = r32(v + V_UNIT_COUNT) as usize;
    let mut fit = [true; 7];
    for i in 0..un {
        let u = v + V_UNITS + i * U_SIZE;
        let def = r16(u + U_UNIT_DEF_INDEX) as i32;
        let vp = r32(u + U_PIECE_COUNT) as i32;
        if def == 0 || vp == 0 {
            continue;
        }
        for k in 0..7 {
            if fit[k] && cob_count(def + k as i32 - 3) != vp {
                fit[k] = false;
            }
        }
    }
    let mut code = 0u32;
    for k in 0..7 {
        if fit[k] {
            code |= 1 << k;
        }
    }
    CODE = if fit[3] { 0 } else { code | 128 };
}

pub unsafe fn emit(frame: i32) {
    if CODE != 0 && frame == 4 + CODE as i32 {
        crate::sound::StopAll();
    }
}
