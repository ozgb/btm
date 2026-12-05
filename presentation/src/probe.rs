//! A probe build (feature `probe`, never part of a delivered module): checks the module's own tables against the view it is given
//! and says which checks failed by one `StopAll` request of the `sound` group at frame `4 + mask`.
use crate::mem::*;
use crate::view::*;
use crate::{b, defs, e};

static mut MASK: u32 = 0;

/// Run once, when the first view's tables are built.
pub unsafe fn checks() {
    let v = g().view;
    let mut m = 0u32;
    let n = r32(v + V_FEATURE_COUNT) as usize;
    let count = b::feature_count();
    for i in 0..n {
        let a = v + V_FEATURES + i * F_SIZE;
        let idx = r16(a + F_FEATURE_INDEX) as usize;
        if idx >= count {
            m |= 1;
            continue;
        }
        if r8(a + F_DRAWN) == 1 {
            let has_obj = b::feature_def_names(idx as u32).is_some();
            if (r8(a + F_MODEL) != 0) != has_obj {
                m |= 2;
            }
        }
    }
    let un = r32(v + V_UNIT_COUNT) as usize;
    for i in 0..un {
        let u = v + V_UNITS + i * U_SIZE;
        let def = r16(u + U_UNIT_DEF_INDEX);
        if def != 0 && (defs::unit(def).is_none() || defs::model(def).is_none()) {
            m |= 4;
        }
        // the piece count of the definition's script against the view's `pieceCount` of the unit
        if def != 0 {
            if let Some(ud) = defs::unit(def) {
                let mut pb = Sb::new();
                pb.s(b"scripts\\").s(ud.name()).s(b".cob");
                if let Some(c) = crate::formats::Cob::open(pb.bytes()) {
                    let vp = r32(u + U_PIECE_COUNT) as usize;
                    if vp != 0 && vp != c.piece_count() {
                        m |= 32;
                    }
                }
            }
        }
    }
    if defs::d().schema == 0 {
        m |= 8;
    }
    if r8(v + V_GAME_TYPE) == 1 && e::start_pos(0).is_none() {
        m |= 16;
    }
    MASK = m;
}

/// At the end of each frame.
pub unsafe fn emit(frame: i32) {
    // the four scenarios of `probe4` are judged by its own request
    #[cfg(feature = "probe4")]
    if matches!(g().view_seed, 2464 | 2465 | 2466 | 2445) {
        return;
    }
    if MASK != 0 && frame == 4 + MASK as i32 {
        crate::sound::StopAll();
    }
}
