//! Chapter 4.C.6a: the picture memory. The kept pictures of the units and of the features drawn as models, and the shadow pictures of
//! the structures among them, lie in one memory of `M` bytes, a row of stretches that cover it, each holding one picture or none, with
//! a position `c`. Only where each picture lies matters to the items: a picture lost to a later one reads `n` at its next item.
#![allow(dead_code)]

use crate::formats::{walk_parents, Tdo};
use crate::math::{s16, turn3, whole};
use crate::mem::*;

const CAP: usize = 1 << 16;
const NONE: u32 = u32::MAX;

// the state, in the header of chapter C's region
const P: usize = R_C + 0x40;
const P_ARR: usize = P; // the stretches: start, length, owner (u32 each)
const P_CNT: usize = P + 4;
const P_C: usize = P + 8;
const P_M: usize = P + 12;
const P_SHADOWS_OFF: usize = P + 16;

#[inline]
unsafe fn ent(i: usize) -> usize {
    r32(P_ARR) as usize + i * 12
}
#[inline]
unsafe fn cnt() -> usize {
    r32(P_CNT) as usize
}
#[inline]
unsafe fn start(i: usize) -> u32 {
    r32(ent(i))
}
#[inline]
unsafe fn len(i: usize) -> u32 {
    r32(ent(i) + 4)
}
#[inline]
unsafe fn own(i: usize) -> u32 {
    r32(ent(i) + 8)
}
unsafe fn set_own(i: usize, o: u32) {
    w32(ent(i) + 8, o);
}

/// The memory's size for a display of `w` by `h`: `trunc(w * h * 2 * 1.3)` times the factor 5 of a machine with 80 MB or more,
/// rounded up to a multiple of 4096.
pub fn memory_size(w: i32, h: i32) -> u32 {
    let b = (w as f64 * h as f64 * 2.0 * 1.3) as u64 * 5;
    (((b + 4095) / 4096) * 4096) as u32
}

/// The memory as a match starts (or as the console lines of 4.C.9 leave it): one stretch holding none, `c` 0.
pub unsafe fn reset() {
    w32(ent(0), 0);
    w32(ent(0) + 4, r32(P_M));
    w32(ent(0) + 8, 0);
    w32(P_CNT, 1);
    w32(P_C, 0);
}

/// A match is set up: the memory is made anew from the display size the match is shown at.
pub unsafe fn match_start() {
    let gg = g();
    let (w, h) = if gg.width > 0 && gg.height > 0 { (gg.width, gg.height) } else { (640, 480) };
    w32(P_M, memory_size(w, h));
    w32(P_ARR, alloc(CAP * 12) as u32);
    w32(P_SHADOWS_OFF, 0);
    reset();
}

pub unsafe fn shadows_on() -> bool {
    r32(P_SHADOWS_OFF) == 0
}
pub unsafe fn set_shadows(on: bool) {
    w32(P_SHADOWS_OFF, !on as u32);
}

/// The index of the stretch that starts at `s`.
unsafe fn find(s: u32) -> Option<usize> {
    let (mut lo, mut hi) = (0usize, cnt());
    while lo < hi {
        let mid = (lo + hi) / 2;
        let st = start(mid);
        if st == s {
            return Some(mid);
        }
        if st < s {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    None
}

/// The owner word of a picture of the memory record `rec`: its record number, doubled, plus 1 for a shadow, plus 1 again.
#[inline]
fn owner_of(rec: usize, shadow: bool) -> u32 {
    (((rec - crate::c::UREC) / crate::c::REC) as u32) * 2 + shadow as u32 + 1
}

/// The stretch that holds the picture of `rec` goes on holding none (the unit's picture went some other way than by a later one).
pub unsafe fn free(rec: usize, shadow: bool) {
    let at = if shadow { crate::c::R_SHAD } else { crate::c::R_PIC };
    let p = r32(rec + at);
    if p != 0 {
        if let Some(i) = find(p - 1) {
            set_own(i, 0);
        }
        w32(rec + at, 0);
    }
}

/// The length of the stretch that holds `rec`'s kept picture, 0 for none.
unsafe fn own_len(rec: usize) -> u32 {
    let p = r32(rec + crate::c::R_PIC);
    if p == 0 {
        return 0;
    }
    match find(p - 1) {
        Some(i) => len(i),
        None => 0,
    }
}

/// Makes a picture of `n` bytes for the record `rec` (4.C.6a, "Making a picture"): a kept picture, or its shadow picture.
pub unsafe fn make(rec: usize, n: u32, shadow: bool) {
    let m = r32(P_M);
    if n == 0 || n > m {
        return;
    }
    let me = owner_of(rec, shadow);
    // 1. a kept picture that already has a stretch of at least `n` bytes keeps it
    if !shadow {
        let p = r32(rec + crate::c::R_PIC);
        if p != 0 {
            if let Some(i) = find(p - 1) {
                if len(i) >= n {
                    return;
                }
                // 2. the stretch that held it holds none from now on
                set_own(i, 0);
            }
            w32(rec + crate::c::R_PIC, 0);
        }
    }
    let mut c = r32(P_C);
    let s;
    if c + n > m {
        // every picture in the stretches from `c` to the end of the memory is lost
        if let Some(i0) = find(c) {
            for i in i0..cnt() {
                lose(i);
            }
        }
        s = 0;
    } else {
        s = c;
    }
    // 3. the stretches from `s` on are taken until their lengths add up to `T >= n`, and every picture in them is lost
    let i0 = match find(s) {
        Some(i) => i,
        None => {
            // `c` is always the start of a stretch; recover by emptying the memory
            reset();
            0
        }
    };
    let mut t = 0u32;
    let mut j = i0;
    while t < n && j < cnt() {
        lose(j);
        t += len(j);
        j += 1;
    }
    let taken = j - i0;
    let at = if shadow { crate::c::R_SHAD } else { crate::c::R_PIC };
    if t - n > 8 {
        replace(i0, taken, &[(s, n, me), (s + n, t - n, 0)]);
        c = s + n;
    } else {
        replace(i0, taken, &[(s, t, me)]);
        c = s + t;
        if c == m {
            c = 0;
        }
    }
    w32(P_C, c);
    w32(rec + at, s + 1);
}

/// The picture in stretch `i` is lost (the stretch keeps its length and holds none).
unsafe fn lose(i: usize) {
    let o = own(i);
    if o != 0 {
        crate::c::pic_lost((o - 1) >> 1, (o - 1) & 1 != 0);
        set_own(i, 0);
    }
}

/// Replaces `taken` stretches from index `i0` by the `new` ones.
unsafe fn replace(i0: usize, taken: usize, new: &[(u32, u32, u32)]) {
    let n = cnt();
    let delta = new.len() as isize - taken as isize;
    let tail = n - (i0 + taken);
    if delta != 0 && tail > 0 {
        copy(ent((i0 as isize + new.len() as isize) as usize), ent(i0 + taken), tail * 12);
    }
    for (k, e) in new.iter().enumerate() {
        w32(ent(i0 + k), e.0);
        w32(ent(i0 + k) + 4, e.1);
        w32(ent(i0 + k) + 8, e.2);
    }
    w32(P_CNT, (n as isize + delta) as u32);
}

// ---------------------------------------------------------------------------------------------------------------------
// The sizes of the pictures.

/// A posed model item as chapter C writes it for the `Model` call: pieces at `it + 88`, 60 bytes each, the pose angles `ax ay az` at
/// `it + 28`; `pose[i]` is the file offset of the item's piece `i`.
pub struct Posed {
    pub it: usize,
    pub tdo: Tdo,
    pub pose: usize,
    pub n: usize,
}

const PC: usize = 60;
const I_SIZE: usize = 88;

/// For each piece of the pose list, its parent's pose list position (or `NONE`).
unsafe fn parents(p: &Posed, out: usize) {
    for i in 0..p.n {
        w32(out + i * 4, NONE);
    }
    walk_parents(&p.tdo, &mut |off, par| {
        let mut me = NONE;
        let mut pr = NONE;
        for i in 0..p.n {
            let o = r32(p.pose + i * 4) as usize;
            if o == off {
                me = i as u32;
            }
            if par != usize::MAX && o == par {
                pr = i as u32;
            }
        }
        if me != NONE {
            w32(out + me as usize * 4, pr);
        }
    });
}

/// The bounds `(w, h)` of the picture of a posed model, `shadow` taking the picture point `(px + (py >> 2), pz - (py >> 2))` of the
/// shadow measure, and `0` the shown pieces only for the kept picture (the shadow measure takes every visible piece too, and so does
/// the kept picture: 4.C.6a "The size of a kept picture"). Returns `(width, height)` of the pixels, 4 more than the extent.
pub unsafe fn measure(p: &Posed, shadow: bool) -> (i32, i32) {
    let tm = tmp_mark();
    let par = tmp_alloc(p.n * 4 + 4);
    parents(p, par);
    let (ax, ay, az) = (ri32(p.it + 28), ri32(p.it + 32), ri32(p.it + 36));
    let mut min = (0i32, 0i32);
    let mut max = (0i32, 0i32);
    for q in 0..p.n {
        let pc = p.it + I_SIZE + q * PC;
        if r32(pc + 32) & 1 == 0 {
            continue;
        }
        let piece = crate::formats::Piece { off: r32(p.pose + q * 4) as usize, tdo: p.tdo };
        let vc = piece.vertex_count();
        for v in 0..vc.max(0) as usize {
            let (x, y, z) = piece.vertex(v);
            let mut pt = (x.wrapping_neg(), y, z.wrapping_neg());
            let mut cur = q as u32;
            let mut guard = 0;
            loop {
                let ec = p.it + I_SIZE + cur as usize * PC;
                let (tx, ty, tz) = (ri32(ec + 36), ri32(ec + 40), ri32(ec + 44));
                let parent = r32(par + cur as usize * 4);
                let (bank, heading, pitch) = if parent == NONE {
                    (s16(tz.wrapping_add(ax)), s16(ty.wrapping_add(ay)), s16(tx.wrapping_add(az)))
                } else {
                    (tz, ty, tx)
                };
                pt = turn3(pt, bank, heading, pitch);
                let o = crate::formats::Piece { off: r32(p.pose + cur as usize * 4) as usize, tdo: p.tdo }.offset();
                let (mx, my, mz) = (ri32(ec + 48), ri32(ec + 52), ri32(ec + 56));
                pt = (
                    pt.0.wrapping_add(mx.wrapping_sub(o.0)),
                    pt.1.wrapping_add(my.wrapping_add(o.1)),
                    pt.2.wrapping_add(mz.wrapping_sub(o.2)),
                );
                if parent == NONE {
                    break;
                }
                cur = parent;
                guard += 1;
                if guard > 64 {
                    break;
                }
            }
            let (px, py, pz) = (whole(pt.0), whole(pt.1), whole(pt.2.wrapping_neg()));
            let (qx, qy) = if shadow { (px + (py >> 2), pz - (py >> 2)) } else { (px, pz - (py >> 1)) };
            // the shadow measure projects with `pz` itself, the kept picture with `-p.z` taken in 32 bits before `whole`
            if qx > max.0 {
                max.0 = qx;
            }
            if qx < min.0 {
                min.0 = qx;
            }
            if qy > max.1 {
                max.1 = qy;
            }
            if qy < min.1 {
                min.1 = qy;
            }
        }
    }
    tmp_release(tm);
    (max.0 - min.0 + 4, max.1 - min.1 + 4)
}

/// The bytes of a kept picture: `w * h + 32`, twice the pixels for a full one.
pub fn kept_bytes(w: i32, h: i32, full: bool) -> u32 {
    let px = (w as i64 * h as i64) as u32;
    if full {
        2u32.wrapping_mul(px).wrapping_add(32)
    } else {
        px.wrapping_add(32)
    }
}
