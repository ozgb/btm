//! Chapter 4.A.6 and 4.A.8: the order overlays (Shift held), the hit point bars and the group digits.
#![allow(dead_code)]

use crate::a::{st, UI};
use crate::defs;
use crate::display;
use crate::e;
use crate::formats::Gaf;
use crate::math::whole;
use crate::mem::*;
use crate::view::*;

// The order table (4.A.6): for the kinds 0 to 67 the draw mask and the marker animation, from the kind's number.
const MASK: [u8; 68] = [
    0, 0, 8, 8, 8, 8, 8, 8, 8, 8, 0, 0, 0, 0, 8, 0, 0, 0, 0x12, 0, 8, 8, 0, 0x18, 0, 0x13, 0x12, 0, 0, 0x12, 2, 2, 0x12, 0x12, 0x12,
    0x12, 0x18, 0x12, 0, 0, 0, 0x10, 0x10, 0, 0, 0, 8, 8, 0, 2, 0, 8, 0, 8, 3, 2, 2, 8, 2, 2, 2, 2, 0, 0, 0, 8, 0, 0,
];
const ANIM: [u8; 68] = [
    0, 0, 2, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 4, 0, 0, 0, 5, 0, 12, 13, 0, 6, 0, 0, 14, 0, 0, 7, 14, 7, 11, 11, 7, 6, 6, 11, 0, 0, 0,
    15, 15, 0, 0, 0, 1, 9, 0, 5, 0, 6, 0, 14, 0, 14, 7, 8, 11, 11, 7, 6, 0, 0, 0, 9, 0, 0,
];
const ANIM_NAMES: &[u8] = b"cursorattack cursorairstrike cursortoofar cursorcapture cursordefend cursorrepair cursorpatrol cursorpickup cursorteleport cursorrevive cursorreclamate cursorload cursorunload cursormove cursorselect cursorfindsite cursorred cursorgrn cursornormal cursorhourglass";

fn anim_name(n: usize) -> &'static [u8] {
    // names 1 to 20
    let mut i = 1;
    let mut start = 0;
    let s = ANIM_NAMES;
    let mut k = 0;
    while k <= s.len() {
        if k == s.len() || s[k] == b' ' {
            if i == n {
                return &s[start..k];
            }
            i += 1;
            start = k + 1;
        }
        k += 1;
    }
    b""
}

unsafe fn sx_of(wx: i32) -> i32 {
    whole(wx) - e::scroll_x() + 128
}
unsafe fn sy_of(wy: i32, wz: i32) -> i32 {
    whole(wz) - (whole(wy) >> 1) - e::scroll_y() + 32
}

/// The units' row of a unit id in the view (binary search), or 0.
unsafe fn find_unit(id: u32) -> usize {
    let v = view();
    let n = r32(v + V_UNIT_COUNT) as usize;
    let (mut lo, mut hi) = (0usize, n);
    while lo < hi {
        let mid = (lo + hi) / 2;
        let u = v + V_UNITS + mid * U_SIZE;
        let uid = r16(u + U_ID);
        if uid == id {
            return u;
        }
        if uid < id {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    0
}

/// The order's place and the last seen place of its target (4.A.6.2); `oi` is the order's row.
unsafe fn place(oi: usize, o: usize) -> (i32, i32, i32) {
    let s = st();
    let target = r16(o + O_TARGET);
    if target != 0 {
        let t = find_unit(target - 1);
        let seen = s.seen as usize + oi.min(65535) * 8;
        let flag = s.seen as usize + 65536 * 8 + oi.min(65535);
        if t != 0 {
            let (x, y, z) = (ri32(t + U_X), ri32(t + U_Y), ri32(t + U_Z));
            wi32(seen, whole(x));
            wi32(seen + 4, whole(z));
            w8(flag, 1);
            return (x, y, z);
        }
        if r8(flag) != 0 {
            return (ri32(seen).wrapping_shl(16), ri32(o + O_Y), ri32(seen + 4).wrapping_shl(16));
        }
    }
    (ri32(o + O_X), ri32(o + O_Y), ri32(o + O_Z))
}

unsafe fn cursor_entry(n: usize) -> Option<(crate::formats::Gaf, crate::formats::GafEntry)> {
    let g = Gaf::open(b"anims\\cursors.gaf")?;
    let e = g.entry(anim_name(n))?;
    Some((g, e))
}

unsafe fn marker(anim: usize, p: (i32, i32, i32), tick: i32) {
    if anim == 0 {
        return;
    }
    if let Some((_, en)) = cursor_entry(anim) {
        if en.frames == 0 {
            return;
        }
        let dur = (en.duration(0) as i32).max(1);
        let nn = (tick / (2 * dur)) % en.frames as i32;
        let mut nb = Sb::new();
        nb.s(b"anims/cursors.gaf:").s(en.name()).c(b':').i(nn);
        display::SpriteBlend(nb.ptr(), sx_of(p.0), sy_of(p.1, p.2));
    }
}

unsafe fn trail(base: (i32, i32, i32), end: (i32, i32, i32), created: u32, tick: i32) {
    let g = match Gaf::open(b"anims\\cursors.gaf") {
        Some(g) => g,
        None => return,
    };
    let en = match g.entry(b"pathicon") {
        Some(e) => e,
        None => return,
    };
    if en.frames == 0 {
        return;
    }
    let dur = (en.duration(0) as i64).max(1);
    let d = (end.0.wrapping_sub(base.0), end.1.wrapping_sub(base.1), end.2.wrapping_sub(base.2));
    let t = (tick as i64 - created as i64).max(0);
    let (fx, fy, fz) = (d.0 as f64, d.1 as f64, d.2 as f64);
    let dist = crate::math::sqrt(fx * fx + fy * fy + fz * fz) as i64;
    if dist < 65536 {
        return;
    }
    let mut p = (t % 30) * 0x300000 / 30;
    let nf = en.frames as i64;
    let mut idx = (t / dur) % nf;
    while p < dist {
        let f = (p << 16) / dist;
        let q = (
            base.0.wrapping_add(((d.0 as i64 * f) >> 16) as i32),
            base.1.wrapping_add(((d.1 as i64 * f) >> 16) as i32),
            base.2.wrapping_add(((d.2 as i64 * f) >> 16) as i32),
        );
        let mut nb = Sb::new();
        nb.s(b"anims/cursors.gaf:pathicon:").i(idx as i32);
        display::Sprite(nb.ptr(), sx_of(q.0), sy_of(q.1, q.2));
        idx = (idx + 1) % nf;
        p += 0x300000;
    }
}

/// 4.A.6.1: the build footprint of an order.
unsafe fn footprint(o: usize, pos: (i32, i32, i32), selected: bool, tick: i32) {
    let def = r16(o + O_BUILD_DEF_INDEX);
    if def == 0 {
        return;
    }
    let (fx, fz, hh) = crate::c::bounds(def);
    let _ = hh;
    let lo = (pos.0.wrapping_sub(fx.wrapping_mul(0x80000)), pos.1, pos.2.wrapping_sub(fz.wrapping_mul(0x80000)));
    let hi = (pos.0.wrapping_add(fx.wrapping_mul(0x80000)), pos.1.wrapping_add(hh), pos.2.wrapping_add(fz.wrapping_mul(0x80000)));
    let l = sx_of(lo.0);
    let t = sy_of(lo.1, lo.2);
    let rr = sx_of(hi.0);
    let b = sy_of(lo.1, hi.2);
    let level = (tick - r32(o + O_CREATED) as i32).clamp(0, 10);
    let dx = (rr - l) * level / 10;
    let dy = (b - t) * level / 10;
    let (outer, inner) = if selected { (UI[3] as i32, UI[10] as i32) } else { (UI[1] as i32, UI[9] as i32) };
    display::Line(l + dx - 1, t - 1, l + dx - 1, b + 1, outer);
    display::Line(rr - dx + 1, t - 1, rr - dx + 1, b + 1, outer);
    display::Line(l - 1, t + dy - 1, rr + 1, t + dy - 1, outer);
    display::Line(l - 1, b - dy + 1, rr + 1, b - dy + 1, outer);
    display::Line(l + dx, t, l + dx, b, inner);
    display::Line(rr - dx, t, rr - dx, b, inner);
    display::Line(l, t + dy, rr, t + dy, inner);
    display::Line(l, b - dy, rr, b - dy, inner);
}

/// Whether the unit's definition lists builds (the key `builder`).
unsafe fn has_build_menu(id: u32) -> bool {
    let u = find_unit(id);
    if u == 0 {
        return false;
    }
    match defs::unit(r16(u + U_UNIT_DEF_INDEX)) {
        Some(d) => d.int(b"builder") != 0,
        None => false,
    }
}

/// Stage 14: the order overlays, while Shift is held.
pub unsafe fn draw() {
    let v = view();
    let n = r32(v + V_UNIT_COUNT) as usize;
    let tick = r32(v + V_TICK) as i32;
    let followed = e::followed_unit();
    let primary = crate::primary_selected();
    let hovered = crate::hovered_unit();
    let ctx_builder = [followed, primary, hovered].iter().any(|x| match x {
        Some(id) => has_build_menu(*id),
        None => false,
    });
    for i in 0..n {
        let u = v + V_UNITS + i * U_SIZE;
        if r8(u + U_RELATION) & 4 == 0 {
            continue;
        }
        let fl = r32(u + U_FLAGS);
        if fl & 0x1000_0000 == 0 || fl & 0x4000 != 0 {
            continue;
        }
        let id = r16(u + U_ID);
        let sel = crate::sel_has(id);
        let special = [followed, primary, hovered].iter().any(|x| *x == Some(id));
        let (mask, tr) = if special {
            (0x1f, true)
        } else if sel {
            (0x1f, false)
        } else if ctx_builder {
            (0x01, true)
        } else {
            continue;
        };
        let oc = r32(u + U_ORDER_COUNT) as usize;
        let fo = r32(u + U_FIRST_ORDER) as usize;
        let mut base = (ri32(u + U_X), ri32(u + U_Y), ri32(u + U_Z));
        let mut rings_done = false;
        for k in 0..oc {
            let oi = fo + k;
            let o = v + V_ORDERS + oi * O_SIZE;
            let kind = r8(o + O_KIND) as usize;
            if kind >= 68 {
                continue;
            }
            let m = (MASK[kind] & mask) as u32;
            let pl = place(oi, o);
            if m & 1 != 0 {
                footprint(o, (ri32(o + O_X), ri32(o + O_Y), ri32(o + O_Z)), sel, tick);
            }
            if m & 2 != 0 {
                marker(ANIM[kind] as usize, pl, tick);
                if tr {
                    trail(base, pl, r32(o + O_CREATED), tick);
                }
            }
            if m & 8 != 0 {
                marker(ANIM[kind] as usize, pl, tick);
            }
            if m & 0x10 != 0 && !rings_done {
                rings_done = true;
            }
            base = pl;
        }
    }
}

/// Stage 15: the hit point bars and group digits of the viewer's units (the option is off by default).
pub unsafe fn draw_bars() {
    let v = view();
    let s = st();
    let n = s.vis_n as usize;
    let viewer = r8(v + V_VIEWER);
    for i in 0..n {
        let u = find_unit(s.vis[i] as u32);
        if u == 0 || r8(u + U_OWNER) != viewer {
            continue;
        }
        let x = whole(ri32(u + U_X)) - e::scroll_x() + 128;
        let y = whole(ri32(u + U_Z)) - e::scroll_y() - (whole(ri32(u + U_Y)) >> 1) + 32;
        let health = ri16(u + U_HEALTH);
        if health <= 0 {
            continue;
        }
        let max = match defs::unit(r16(u + U_UNIT_DEF_INDEX)) {
            Some(d) => d.int(b"maxdamage"),
            None => 0,
        };
        display::Fill(x - 17, y + 8, x + 18, y + 13, UI[0] as i32);
        let width = if max != 0 { health * 32 / max } else { 0 };
        let col = if health > (max / 3) * 2 {
            UI[10]
        } else if health > max / 3 {
            UI[14]
        } else {
            UI[12]
        };
        display::Fill(x - 16, y + 9, x - 16 + width + 1, y + 12, col as i32);
        let mut grp = crate::group_of(r16(u + U_ID));
        if grp == 0 {
            grp = r8(u + U_GROUP);
        }
        if grp != 0 {
            let mut t = Sb::new();
            t.c(b'0' + grp as u8);
            display::Text(cs(b"console"), UI[15] as i32, 254, 254, x, y + 14, t.ptr());
        }
    }
}
