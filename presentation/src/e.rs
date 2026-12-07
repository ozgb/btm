//! Chapter 4.E: the camera (4.E.1 to 4.E.8 and the `Scroll` record of 4.E.15). The minimap is another file's.
//!
//! What this part owns and what the other parts call:
//!
//! * `scroll_x()`, `scroll_y()`: the camera, as the frame's drawing sees it.
//! * the frame's input (4.E.6): `frame_start()` takes in the inputs the frame handles (the current mouse event, the button
//!   queue, the held keys, the key queue, the interface type) and applies the drag and the mouse-scroll; `frame_keys()` takes
//!   **one key** a frame from the key queue after the last tick step. The frame part's keys are chapter A's: this part offers
//!   each key to `a::key(is_char, code, ctrl)` first and acts on it only when that says no. `a::inputs()` keeps the Pause key
//!   and the chat's characters from the raw list and does not read the queue.
//! * `cursor_world()` (4.E.8), `mouse_pos()` (the position of the frame's mouse event), `cursor_pos()` (the cursor of the
//!   mouse-scroll and of the last mouse input), `interface_type()`, `followed_unit()`, `minimap_rect()`.
//! * for #1288's part: `place`, `focus`, `focus_point`, `follow`, `stop_follow`, the visit marks (`mark`, `marks_clear`,
//!   `marks_set_visible`), `keys_clear`, `set_shake`, `box_in_progress`.

use crate::frame::*;
use crate::math::{s16, whole};
use crate::mem::*;
use crate::view::*;

const HX: i32 = 256;
const HY: i32 = 208;
const NQ: usize = 19;
const NK: usize = 29;
const NPEND: usize = 96;

// held bits
const H_L: i32 = 1;
const H_R: i32 = 2;
const H_CTRL: i32 = 4;
const H_SHIFT: i32 = 8;
const H_ALT: i32 = 16;

// mouse event kinds
const M_MOVE: i32 = 1;
const M_LDOWN: i32 = 2;
const M_LUP: i32 = 3;
const M_RDOWN: i32 = 4;
const M_RUP: i32 = 5;

/// The state of the part (3.E), at the start of `R_E`.
#[repr(C)]
pub struct E {
    tx: i32,
    ty: i32,
    follow_set: i32,
    follow: i32,
    pinned: i32,
    pin: [i32; 3],
    // the followed structure's shot (E-U3): its weapon `ID`, owner and spawn tick, and where it was last seen
    shot_on: i32,
    shot_weapon: i32,
    shot_owner: i32,
    shot_spawn: i32,
    shot_last: [i32; 3],
    run: i32,
    strength: i32,
    counter: i32,
    sum_x: i32,
    sum_y: i32,
    shake_off: i32,
    saved: [i32; 8],
    drag: i32,
    drag_next: i32,
    ms: i32,
    ms_sx: i32,
    ms_sy: i32,
    ms_start_x: i32,
    ms_start_y: i32,
    itype: i32,
    new_itype: i32,
    cur_kind: i32,
    cur_x: i32,
    cur_y: i32,
    cur_held: i32,
    held: i32,
    qn: i32,
    q: [[i32; 4]; NQ],
    kn: i32,
    keys: [u32; NK],
    pend_n: i32,
    pend: [[i32; 3]; NPEND],
    prev_stopped: i32,
    cursor_x: i32,
    cursor_y: i32,
    ptr_x: i32,
    ptr_y: i32,
    cw: [i32; 3],
    box_active: i32,
    last_valid: i32,
    last_x: i32,
    last_z: i32,
    mw: i32,
    mh: i32,
    marks: [u32; 256],
}

#[inline(always)]
fn st() -> &'static mut E {
    unsafe { &mut *(R_E as *mut E) }
}

/// The camera's scroll (the `sx sy` of the frame's `terrain` item).
pub static mut SCROLL: [i32; 2] = [0, 0];

#[inline]
pub fn scroll_x() -> i32 {
    unsafe { SCROLL[0] }
}
#[inline]
pub fn scroll_y() -> i32 {
    unsafe { SCROLL[1] }
}

// ---------------------------------------------------------------------------------------------------------------------
// Hooks of the frame (frame.rs).

/// `Load`: the session's start: nothing held, no mouse event, the cursor at the window's centre.
pub unsafe fn load() {
    zero(R_E, core::mem::size_of::<E>());
    let s = st();
    s.itype = g().interface_type;
    s.new_itype = -1;
    s.cursor_x = 320;
    s.cursor_y = 240;
    SCROLL = [0, 0];
}

/// The match is set up (the load's frame): the camera, shake, saved places, drag and scroll flags, the key queue and the
/// visit marks are reset. The mouse state (current event, button queue, held keys) belongs to the run, not to the match.
pub unsafe fn match_start() {
    let s = st();
    s.tx = 0;
    s.ty = 0;
    s.follow_set = 0;
    s.follow = 0;
    s.pinned = 0;
    s.pin = [0; 3];
    s.shot_on = 0;
    s.run = 0;
    s.strength = 0;
    s.counter = 0;
    s.sum_x = 0;
    s.sum_y = 0;
    s.saved = [0; 8];
    s.drag = 0;
    s.drag_next = 0;
    s.ms = 0;
    s.kn = 0;
    s.marks = [0; 256];
    s.box_active = 0;
    s.last_valid = 0;
    s.mw = 0;
    s.mh = 0;
    SCROLL = [0, 0];
}

// ---------------------------------------------------------------------------------------------------------------------
// The geometry: 4.E.1, 4.E.2, 4.E.9.

unsafe fn map_cells() -> (i32, i32) {
    let s = st();
    let v = g().view;
    if v != 0 {
        s.mw = r32(v + V_MAP_WIDTH) as i32;
        s.mh = r32(v + V_MAP_HEIGHT) as i32;
    }
    (s.mw, s.mh)
}

/// `MapW`, `MapH`: the camera's world in pixels.
pub unsafe fn map_size() -> (i32, i32) {
    let (mw, mh) = map_cells();
    let v = g().view;
    if v != 0 {
        let (pw, ph) = (r32(v + V_PLAY_WIDTH) as i32, r32(v + V_PLAY_HEIGHT) as i32);
        if pw > 0 && ph > 0 {
            return (pw, ph);
        }
    }
    (16 * mw - 32, 16 * mh - 128)
}

/// The map's size in cells, for a part that knows it before the first view (the minimap's first snapshot).
pub unsafe fn set_map_cells(mw: i32, mh: i32) {
    let s = st();
    if s.mw == 0 {
        s.mw = mw;
        s.mh = mh;
    }
}

/// `Clamp(x, y)` (4.E.2).
pub unsafe fn clamp(x: i32, y: i32) -> (i32, i32) {
    let (w, h) = map_size();
    let (lx, ly) = (w - 512, h - 416);
    let x = if x < 0 {
        0
    } else if x > lx {
        lx
    } else {
        x
    };
    let y = if y < 0 {
        0
    } else if y > ly {
        ly
    } else {
        y
    };
    (x, y)
}

/// The minimap's picture: `(posX, posY, rw, rh)` of 4.E.9, from the map's size.
pub unsafe fn minimap_rect() -> (i32, i32, i32, i32) {
    let (px, py, rw, rh, _, _) = crate::radar::geometry();
    if rw > 0 {
        return (px, py, rw, rh);
    }
    let (w, h) = map_size();
    if w <= 0 || h <= 0 {
        return (0, 0, 0, 0);
    }
    if w >= h {
        let rh = h * 126 / w;
        (0, (126 - rh) / 2, 126, rh)
    } else {
        let rw = w * 126 / h;
        ((126 - rw) / 2, 0, rw, 126)
    }
}

unsafe fn over_minimap(x: i32, y: i32) -> bool {
    let (px, py, rw, rh) = minimap_rect();
    x >= px && x <= px + rw - 1 && y >= py && y <= py + rh - 1
}

fn in_view(x: i32, y: i32) -> bool {
    x >= 128 && x < 640 && y >= 32 && y < 448
}

/// `Place(x, y)` (4.E.7): `scroll = Clamp(x, y)`, `target = scroll`.
pub unsafe fn place(x: i32, y: i32) {
    crate::b::fog_touch();
    let (x, y) = clamp(x, y);
    SCROLL = [x, y];
    let s = st();
    s.tx = x;
    s.ty = y;
}

/// `Focus(P)` (4.E.7), `P` in 16.16.
pub unsafe fn focus(px: i32, py: i32, pz: i32) {
    crate::b::fog_touch();
    let (x, y) = clamp(s16(px >> 16) - HX, s16(pz.wrapping_sub(py >> 1) >> 16) - HY);
    let s = st();
    s.tx = x;
    s.ty = y;
}

/// `FocusPoint(xw, zw)` (4.E.7).
pub unsafe fn focus_point(xw: i32, zw: i32) {
    crate::b::fog_touch();
    let (x, y) = clamp(xw - HX, zw - HY);
    let s = st();
    s.tx = x;
    s.ty = y;
}

pub unsafe fn follow(id: u32) {
    let s = st();
    s.follow_set = 1;
    s.follow = id as i32;
}

pub unsafe fn stop_follow() {
    let s = st();
    s.follow_set = 0;
    s.pinned = 0;
    s.shot_on = 0;
}

pub unsafe fn followed_unit() -> Option<u32> {
    let s = st();
    if s.follow_set != 0 {
        Some(s.follow as u32)
    } else {
        None
    }
}

#[allow(dead_code)] // for the interface part (#1288), which this crate does not hold
pub unsafe fn interface_type() -> i32 {
    st().itype
}

/// The position of the frame's mouse event (4.E.6), the pointer of 4.E.8.
#[allow(dead_code)] // for the interface part (#1288), which this crate does not hold
pub unsafe fn mouse_pos() -> (i32, i32) {
    let s = st();
    (s.ptr_x, s.ptr_y)
}

/// The cursor's position: the last mouse input listed, or what the mouse-scroll put.
#[allow(dead_code)] // for the interface part (#1288), which this crate does not hold
pub unsafe fn cursor_pos() -> (i32, i32) {
    let s = st();
    (s.cursor_x, s.cursor_y)
}

/// True while a selection box is dragged (#1288's); this part keeps its own approximation: a left press read in the view
/// that has not been released.
#[allow(dead_code)] // for the interface part (#1288), which this crate does not hold
pub unsafe fn box_in_progress() -> bool {
    st().box_active != 0
}

pub unsafe fn shake_off() -> bool {
    st().shake_off != 0
}

pub unsafe fn set_shake(on: bool) {
    st().shake_off = !on as i32;
}

// ---------------------------------------------------------------------------------------------------------------------
// The first view: the start camera (4.E.3).

/// The start position `n` of a schema of the mission file, in pixels.
pub(crate) unsafe fn start_pos(n: i32) -> Option<(i32, i32)> {
    let t = crate::defs::ota()?;
    let schema = crate::defs::d().schema;
    if schema == 0 {
        return None;
    }
    let sp = t.sec(schema, b"specials");
    if sp == 0 {
        return None;
    }
    let mut bare = 0;
    let mut c = t.first(sp);
    while c != 0 {
        if t.is_sec(c) {
            if let Some(w) = t.get(c, b"specialwhat") {
                if starts_ci(w, b"startpos") {
                    let rest = &w[8..];
                    let num = if !rest.is_empty() && rest[0].wrapping_sub(b'0') <= 9 {
                        atoi(rest) - 1
                    } else {
                        bare += 1;
                        bare - 1
                    };
                    if num == n {
                        return Some((t.int(c, b"xpos"), t.int(c, b"zpos")));
                    }
                }
            }
        }
        c = t.next(c);
    }
    None
}

/// The row of the unit of owner `p` with the lowest id (view rows are in ascending id).
unsafe fn first_unit_of(v: usize, p: u32) -> Option<usize> {
    let n = r32(v + V_UNIT_COUNT) as usize;
    let mut best: Option<usize> = None;
    for i in 0..n {
        let u = v + V_UNITS + i * U_SIZE;
        if r8(u + U_OWNER) == p {
            match best {
                Some(b) if r16(b + U_ID) <= r16(u + U_ID) => {}
                _ => best = Some(u),
            }
        }
    }
    best
}

unsafe fn unit_pos_whole(u: usize) -> (i32, i32) {
    (whole(ri32(u + U_X)), whole(ri32(u + U_Z)))
}

/// The first frame with a view: the start camera.
pub unsafe fn first_view() {
    let gg = g();
    let v = gg.view;
    map_cells();
    if gg.from_save != 0 {
        place(gg.camera_x, gg.camera_z);
        return;
    }
    let viewer = r8(v + V_VIEWER);
    let gt = r8(v + V_GAME_TYPE);
    let pos: Option<(i32, i32)> = match gt {
        2 => first_unit_of(v, viewer).map(|u| unit_pos_whole(u)),
        1 => start_pos(0),
        3 => {
            let pl = v + V_PLAYERS;
            if r32(pl + viewer as usize * P_SIZE + P_UNITS_CREATED) == 0 {
                st().tx = HX;
                st().ty = HY;
                SCROLL = [HX, HY];
                return;
            }
            let mut s = -1i32;
            for i in 0..10usize {
                let p = pl + i * P_SIZE;
                if r8(p + P_ACTIVE) == 1 && r8(p + P_TYPE) == 1 && r32(p + P_UNITS_CREATED) != 0 {
                    s = i as i32;
                }
            }
            if s < 0 {
                None
            } else {
                match first_unit_of(v, s as u32) {
                    Some(u) => Some(unit_pos_whole(u)),
                    None => start_pos(s),
                }
            }
        }
        _ => None,
    };
    match pos {
        Some((px, pz)) => place(px - HX, pz - HY),
        None => place(0, 0),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The shake (4.E.5) and the events.

unsafe fn shake_request(ax: i32, ay: i32, av: i32) {
    let s = st();
    if s.shake_off != 0 {
        return;
    }
    if s.run == 0 {
        s.sum_x = 0;
        s.sum_y = 0;
    }
    s.strength = s.strength.wrapping_add(av) / 2;
    s.counter = s.strength;
    s.sum_x = s.sum_x.wrapping_add(ax);
    s.sum_y = s.sum_y.wrapping_add(ay);
    if s.strength > 0 {
        s.run = 1;
    }
}

/// The commander of the viewer's side (the key `commander` of `[SIDE<n>]` of `sidedata.tdf`) names the unit to focus on.
unsafe fn commander_focus(arg0: i32) {
    let v = g().view;
    if v == 0 {
        return;
    }
    let viewer = r8(v + V_VIEWER);
    let side = r8(v + V_PLAYERS + viewer as usize * P_SIZE + P_SIDE);
    let mark = tmp_mark();
    let mut found: Option<usize> = None;
    if let Some(t) = crate::tdf::load_tmp(b"gamedata\\sidedata.tdf") {
        let mut nb = Sb::new();
        nb.s(b"SIDE").i(side as i32);
        let sec = t.sec(0, nb.bytes());
        if sec != 0 {
            if let Some(cn) = t.get(sec, b"commander") {
                let n = r32(v + V_UNIT_COUNT) as usize;
                for i in 0..n {
                    let u = v + V_UNITS + i * U_SIZE;
                    if r8(u + U_OWNER) != viewer || r8(u + U_RELATION) & 8 == 0 {
                        continue;
                    }
                    if let Some(d) = crate::defs::unit(r16(u + U_UNIT_DEF_INDEX)) {
                        if eq_ci(d.name(), cn) {
                            found = Some(u);
                            break;
                        }
                    }
                }
            }
        }
    }
    tmp_release(mark);
    if let Some(u) = found {
        stop_follow();
        focus(ri32(u + U_X), ri32(u + U_Y), ri32(u + U_Z));
        if arg0 != 0 {
            marks_clear();
            crate::select_only(r16(u + U_ID));
        }
    }
}

/// A sim event: the shake requests and the commander focus (the radar kinds are the minimap's).
pub unsafe fn event(ev: usize, _tick: i32) {
    match ev_kind(ev) {
        EV_SHAKE => shake_request(ev_arg(ev, 0), ev_arg(ev, 1), ev_arg(ev, 2)),
        EV_FOCUS_COMMANDER => commander_focus(ev_arg(ev, 0)),
        _ => {}
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The camera's step (4.E.4).

/// The row of the unit with this id in the current view, or 0.
unsafe fn find_row(id: u32) -> usize {
    let v = g().view;
    if v == 0 {
        return 0;
    }
    let (mut lo, mut hi) = (0usize, r32(v + V_UNIT_COUNT) as usize);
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

fn approach(sc: i32, t: i32) -> i32 {
    let d = sc - t;
    if d > 320 {
        sc - 320
    } else if d < -320 {
        sc + 320
    } else {
        sc - d / 2
    }
}

/// The last row of `projectiles` (in the table's order) with this weapon `ID`, owner and spawn tick: its position.
unsafe fn find_shot(weapon: i32, owner: i32, spawn: i32) -> Option<(i32, i32, i32)> {
    let v = g().view;
    let n = r32(v + V_PROJECTILE_COUNT) as usize;
    let mut found = None;
    for i in 0..n {
        let p = v + V_PROJECTILES + i * PJ_SIZE;
        if r16(p + PJ_WEAPON_INDEX) as i32 == weapon && r8(p + PJ_ATTACKER_OWNER) as i32 == owner && ri32(p + PJ_SPAWN_TICK) == spawn {
            found = Some((ri32(p + PJ_X), ri32(p + PJ_Y), ri32(p + PJ_Z)));
        }
    }
    found
}

/// The weapon's `holdtime` in ticks (a TDF key in seconds, read as a decimal, times 30, truncated toward zero), 0 when absent.
unsafe fn shot_hold(weapon: i32) -> i32 {
    match crate::defs::weapon(weapon) {
        Some((t, node)) => match t.get(node, b"holdtime") {
            Some(v) => (atof(v) * 30.0) as i32,
            None => 0,
        },
        None => 0,
    }
}

/// The new shot of a followed structure begun at `tick`: the last row whose `attackerOwner` is the unit's owner, whose `spawnTick`
/// is the tick and whose `weaponIndex` is the `ID` of a weapon the unit's definition names; the camera follows it from now on.
unsafe fn new_shot_of(u: usize, tick: i32) -> Option<(i32, i32, i32)> {
    let v = g().view;
    let ud = crate::defs::unit(r16(u + U_UNIT_DEF_INDEX))?;
    let owner = r8(u + U_OWNER) as i32;
    let mut ids = [-1i32; 3];
    for (k, key) in [&b"weapon1"[..], b"weapon2", b"weapon3"].iter().enumerate() {
        if let Some(name) = ud.key(key) {
            if let Some((t, node)) = crate::defs::weapon_by_name(trim(name)) {
                ids[k] = t.int(node, b"id");
            }
        }
    }
    let n = r32(v + V_PROJECTILE_COUNT) as usize;
    let mut found: Option<usize> = None;
    for i in 0..n {
        let p = v + V_PROJECTILES + i * PJ_SIZE;
        let w = r16(p + PJ_WEAPON_INDEX) as i32;
        if r8(p + PJ_ATTACKER_OWNER) as i32 == owner && ri32(p + PJ_SPAWN_TICK) == tick && ids.contains(&w) {
            found = Some(p);
        }
    }
    let p = found?;
    let s = st();
    s.shot_on = 1;
    s.shot_weapon = r16(p + PJ_WEAPON_INDEX) as i32;
    s.shot_owner = owner;
    s.shot_spawn = tick;
    let pos = (ri32(p + PJ_X), ri32(p + PJ_Y), ri32(p + PJ_Z));
    s.shot_last = [pos.0, pos.1, pos.2];
    Some(pos)
}

/// The camera's step of one tick: follow, approach, shake (two draws), clamp; then the `Scroll` record.
pub unsafe fn camera_step(tick: i32) {
    let s = st();
    // 1. the follow position
    let mut p: Option<(i32, i32, i32)> = None;
    if s.pinned != 0 {
        p = Some((s.pin[0], s.pin[1], s.pin[2]));
        s.pinned -= 1;
    } else {
        // the followed structure's shot (E-U3), before the followed unit
        if s.shot_on != 0 {
            match find_shot(s.shot_weapon, s.shot_owner, s.shot_spawn) {
                Some(pos) => {
                    s.shot_last = [pos.0, pos.1, pos.2];
                    p = Some(pos);
                }
                None => {
                    // it detonated or was removed: the camera holds at its last position for the weapon's `holdtime`
                    s.shot_on = 0;
                    let hold = shot_hold(s.shot_weapon);
                    if hold > 0 {
                        s.pin = s.shot_last;
                        s.pinned = hold - 1;
                        p = Some((s.pin[0], s.pin[1], s.pin[2]));
                    }
                }
            }
        }
        if p.is_none() && s.follow_set != 0 {
            let u = find_row(s.follow as u32);
            if u != 0 && r32(u + U_FLAGS) & VIEW_UNIT_ALIVE != 0 {
                p = Some((ri32(u + U_X), ri32(u + U_Y), ri32(u + U_Z)));
                if r8(u + U_IMMOBILE) != 0 {
                    if let Some(pos) = new_shot_of(u, tick) {
                        p = Some(pos);
                    }
                }
            } else {
                s.follow_set = 0;
                s.pinned = 0;
                s.shot_on = 0;
            }
        }
    }
    // 2. the target
    if let Some((px, py, pz)) = p {
        focus(px, py, pz);
    }
    // 3. approach
    let (mut x, mut y) = (SCROLL[0], SCROLL[1]);
    if x != s.tx || y != s.ty {
        crate::b::fog_touch();
    }
    if x != s.tx {
        x = approach(x, s.tx);
    }
    if y != s.ty {
        y = approach(y, s.ty);
    }
    // 4. the shake
    if s.run != 0 {
        if s.counter > 0 {
            let dx = s.sum_x.wrapping_mul(s.counter) / s.strength;
            let dy = s.sum_y.wrapping_mul(s.counter) / s.strength;
            let r1 = crate::draw() as i64;
            let r2 = crate::draw() as i64;
            x = x.wrapping_add(((r1 * dx as i64) / 32768) as i32 - dx / 2);
            y = y.wrapping_add(((r2 * dy as i64) / 32768) as i32 - dy / 2);
            s.counter -= 1;
        } else {
            s.run = 0;
        }
    }
    // 5. clamp
    let (x, y) = clamp(x, y);
    SCROLL = [x, y];
    // the record
    if s.last_valid == 0 || s.last_x != x || s.last_z != y {
        s.last_valid = 1;
        s.last_x = x;
        s.last_z = y;
        crate::interface::Scroll(tick, x, y);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Input: the taking in (4.E.6).

fn is_letter(a: i32) -> bool {
    (0x41..=0x5a).contains(&a)
}

unsafe fn push_key(code: i32, is_char: bool, ctrl: bool) {
    let s = st();
    if (s.kn as usize) < NK {
        s.keys[s.kn as usize] = code as u32 | ((is_char as u32) << 16) | ((ctrl as u32) << 17);
        s.kn += 1;
    }
}

unsafe fn take_key_input(down: bool, a: i32) {
    let s = st();
    let bit = match a {
        17 => H_CTRL,
        16 => H_SHIFT,
        18 => H_ALT,
        _ => 0,
    };
    if bit != 0 {
        if down {
            s.held |= bit;
        } else {
            s.held &= !bit;
        }
    }
    if !down {
        return;
    }
    let ctrl = s.held & H_CTRL != 0;
    let alt = s.held & H_ALT != 0;
    let named = (0x70..=0x7b).contains(&a) || (33..=40).contains(&a) || a == 45 || a == 46 || a == 19;
    if named {
        push_key(a, false, ctrl);
    } else if (ctrl || alt)
        && ((0x30..=0x39).contains(&a) || is_letter(a) || (0xba..=0xc0).contains(&a) || (0xdb..=0xde).contains(&a))
    {
        if alt && !ctrl && is_letter(a) {
            push_key(a + 32, true, false);
        } else {
            push_key(a, false, ctrl);
        }
    }
}

unsafe fn take_in(kind: u32, a: i32, b: i32) {
    let s = st();
    match kind {
        1 | 2 => take_key_input(kind == 1, a),
        3 => {
            // an open text line takes the keys (4.E.6, "The chat dialog")
            if crate::a::chat_is_open() {
                return;
            }
            let ctrl = s.held & H_CTRL != 0;
            push_key(a, true, ctrl);
        }
        4 => {
            s.cur_kind = M_MOVE;
            s.cur_x = a;
            s.cur_y = b;
            s.cur_held = s.held & (H_L | H_R | H_CTRL | H_SHIFT);
        }
        5..=8 => {
            let (k, bit, down) = match kind {
                5 => (M_LDOWN, H_L, true),
                6 => (M_LUP, H_L, false),
                7 => (M_RDOWN, H_R, true),
                _ => (M_RUP, H_R, false),
            };
            if down {
                s.held |= bit;
            } else {
                s.held &= !bit;
            }
            if (s.qn as usize) < NQ {
                s.q[s.qn as usize] = [k, a, b, s.held & (H_L | H_R | H_CTRL | H_SHIFT)];
                s.qn += 1;
            }
        }
        9 => s.new_itype = a,
        _ => {}
    }
}

unsafe fn put_cursor(x: i32, y: i32) {
    let s = st();
    s.cursor_x = x;
    s.cursor_y = y;
}

/// The centre on the mouse (4.E.6).
unsafe fn centre(mx: i32, my: i32) {
    let (px, py, rw, rh) = minimap_rect();
    if rw > 0 && rh > 0 {
        let (w, h) = map_size();
        place(w.wrapping_mul(mx - px) / rw - HX, h.wrapping_mul(my - py) / rh - HY);
    }
    stop_follow();
}

/// The camera's rules for the frame's mouse event.
unsafe fn mouse_rules(kind: i32, mx: i32, my: i32, held: i32) {
    let s = st();
    if crate::a::dialog_open() {
        return;
    }
    s.drag_next = 0;
    // the order mode is the interface's state (#1288, spec 3), which this module does not keep: the mode is the plain one
    let order_mode_1 = true;
    if s.drag != 0 {
        if (s.itype == 0 && kind == M_RUP) || (s.itype == 1 && kind == M_LUP) {
            s.drag = 0;
        } else {
            centre(mx, my);
        }
    } else if s.ms != 0 {
        place((((mx - 320) / 4) + s.ms_sx) * 16, (((my - 240) / 4) + s.ms_sy) * 16);
        s.ms_sx = SCROLL[0] / 16;
        s.ms_sy = SCROLL[1] / 16;
        put_cursor(320, 240);
        if held & H_R == 0 {
            s.ms = 0;
            put_cursor(s.ms_start_x, s.ms_start_y);
        }
    } else if kind == M_RDOWN {
        if order_mode_1 && s.itype == 0 {
            if over_minimap(mx, my) && !in_view(mx, my) && s.box_active == 0 {
                s.drag_next = 1;
            } else if in_view(mx, my) && held & H_CTRL != 0 {
                stop_follow();
                s.ms = 1;
                s.ms_sx = SCROLL[0] / 16;
                s.ms_sy = SCROLL[1] / 16;
                s.ms_start_x = mx;
                s.ms_start_y = my;
                put_cursor(320, 240);
            }
        }
    } else if kind == M_LDOWN && order_mode_1 && s.box_active == 0 && s.itype == 1 && over_minimap(mx, my) {
        s.drag_next = 1;
    }
    if s.drag_next != 0 {
        s.drag = 1;
    }
}

/// 4.E.8: the ground under the pointer.
unsafe fn compute_cursor(mx: i32, my: i32) {
    let s = st();
    let v = g().view;
    if v == 0 || g().tables == 0 {
        return;
    }
    let (mw, mh) = (s.mw, s.mh);
    if mw <= 0 || mh <= 0 {
        return;
    }
    let (w, h) = map_size();
    let (px, ps);
    if over_minimap(mx, my) && s.box_active == 0 {
        let (rx, ry, rw, rh) = minimap_rect();
        px = w.wrapping_mul(mx - rx) / rw;
        ps = h.wrapping_mul(my - ry) / rh;
    } else {
        px = SCROLL[0] + mx.max(128).min(639) - 128;
        ps = SCROLL[1] + my.max(32).min(447) - 32;
    }
    let x = px.max(0).min(16 * mw - 1);
    let y = ps.max(0).min(16 * mh - 1);
    let sea = ri32(v + V_SEA_LEVEL);
    let hz = |z: i32| crate::defs::ground(x, z).max(sea);
    let t = y & !15;
    let mut z = t;
    let mut s1 = 0;
    let mut stop = false;
    let mut i = 0x80;
    while i >= 0 {
        z = t + i;
        s1 = z - (hz(z) >> 1);
        if s1 <= y {
            stop = true;
            break;
        }
        i -= 16;
    }
    let mut height = hz(z);
    let mut zz = z;
    if stop {
        let z2 = z + 16;
        let s2 = z2 - (hz(z2) >> 1);
        if (s1 < s2 && y >= s1) || y <= s2 {
            let mut z16 = z << 16;
            if s2 != s1 {
                z16 = z16.wrapping_add((y - s1).wrapping_mul(1048576) / (s2 - s1));
            }
            zz = whole(z16);
            height = crate::defs::ground(x, zz).max(sea);
        }
    }
    s.cw = [x, zz, height];
}

/// The world point under the pointer: `(cx, cz, ch)` of 4.E.8, made once a frame.
pub unsafe fn cursor_world() -> (i32, i32, i32) {
    let s = st();
    (s.cw[0], s.cw[1], s.cw[2])
}

/// The frame's input (4.E.6): which frame handles an event, the taking in, the frame's mouse event and the camera's rules.
pub unsafe fn frame_start() {
    let gg = g();
    let s = st();
    map_cells();
    // the inputs this frame handles: those the frame before listed, then its own when it handles them itself
    let n = s.pend_n as usize;
    s.pend_n = 0;
    s.new_itype = -1;
    for i in 0..n {
        let e = s.pend[i];
        take_in(e[0] as u32, e[1], e[2]);
    }
    let count = input_count();
    let own = gg.steps == 0 || s.prev_stopped != 0;
    for i in 0..count {
        let e = input_at(i);
        let (k, a, b) = (r32(e), ri32(e + 4), ri32(e + 8));
        if own {
            take_in(k, a, b);
        } else if (s.pend_n as usize) < NPEND {
            s.pend[s.pend_n as usize] = [k as i32, a, b];
            s.pend_n += 1;
        }
    }
    s.prev_stopped = (gg.view != 0 && gg.steps == 0) as i32;
    // the frame's mouse event
    let (kind, mx, my, held);
    if s.qn > 0 {
        let e = s.q[0];
        for i in 1..s.qn as usize {
            s.q[i - 1] = s.q[i];
        }
        s.qn -= 1;
        kind = e[0];
        mx = e[1];
        my = e[2];
        held = e[3];
    } else {
        kind = s.cur_kind;
        mx = s.cur_x;
        my = s.cur_y;
        held = s.cur_held;
    }
    s.ptr_x = mx;
    s.ptr_y = my;
    if gg.tables != 0 {
        compute_cursor(mx, my);
        mouse_rules(kind, mx, my, held);
        if kind == M_LDOWN && in_view(mx, my) {
            s.box_active = 1;
        } else if kind == M_LUP {
            s.box_active = 0;
        }
    }
    if s.new_itype >= 0 {
        s.itype = s.new_itype;
        s.new_itype = -1;
    }
    // the cursor: each mouse input listed puts it at its position
    for i in 0..count {
        let e = input_at(i);
        if (4..=8).contains(&r32(e)) {
            put_cursor(ri32(e + 4), ri32(e + 8));
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The keys (4.E.6).

/// The visit marks: one for each unit number.
pub unsafe fn mark(id: u32) -> bool {
    id < 8192 && st().marks[(id >> 5) as usize] & (1 << (id & 31)) != 0
}

unsafe fn mark_set(id: u32) {
    if id < 8192 {
        st().marks[(id >> 5) as usize] |= 1 << (id & 31);
    }
}

pub unsafe fn marks_clear() {
    st().marks = [0; 256];
}

/// Sets the mark of every unit of the controller in the visible list of the latest frame (4.A.2.1).
pub unsafe fn marks_set_visible() {
    let v = g().view;
    if v == 0 {
        return;
    }
    let c = r8(v + V_CONTROLLER);
    let n = r32(v + V_UNIT_COUNT) as usize;
    for i in 0..n {
        let u = v + V_UNITS + i * U_SIZE;
        if r8(u + U_OWNER) == c && crate::a::was_visible(r16(u + U_ID)) {
            mark_set(r16(u + U_ID));
        }
    }
}

/// The key queue is emptied: the unit panel has loaded a page (4.E.6, "The key queue" **[S]**).
pub unsafe fn keys_clear() {
    st().kn = 0;
}

unsafe fn key_n(c: u32) {
    let v = g().view;
    let n = r32(v + V_UNIT_COUNT) as usize;
    let mut pick = 0usize;
    let mut any = false;
    for pass in 0..2 {
        for i in 0..n {
            let u = v + V_UNITS + i * U_SIZE;
            if r8(u + U_OWNER) != c {
                continue;
            }
            any = true;
            if pass == 1 || !mark(r16(u + U_ID)) {
                pick = u;
                break;
            }
        }
        if pick != 0 || !any {
            break;
        }
        marks_clear();
    }
    if pick == 0 {
        return;
    }
    focus(ri32(pick + U_X), ri32(pick + U_Y), ri32(pick + U_Z));
    marks_set_visible();
    mark_set(r16(pick + U_ID));
}

unsafe fn key_t(c: u32, up: bool) {
    let v = g().view;
    let p = v + V_PLAYERS + c as usize * P_SIZE;
    let f = r16(p + P_FIRST_UNIT) as i32;
    let l = f + r32(p + P_UNIT_SLOTS) as i32 - 1;
    let mut sidx = f;
    if let Some(id) = followed_unit() {
        if (id as i32) >= f && (id as i32) <= l {
            sidx = id as i32;
        }
    }
    let mut r: Option<i32> = None;
    if !up {
        let mut i = sidx + 1;
        while i <= l && r.is_none() {
            if crate::sel_has(i as u32) {
                r = Some(i);
            }
            i += 1;
        }
        let mut i = f;
        while i <= sidx && r.is_none() {
            if crate::sel_has(i as u32) {
                r = Some(i);
            }
            i += 1;
        }
    } else {
        let mut i = sidx - 1;
        while i >= f && r.is_none() {
            if crate::sel_has(i as u32) {
                r = Some(i);
            }
            i -= 1;
        }
        let mut i = l;
        while i >= sidx && r.is_none() {
            if crate::sel_has(i as u32) {
                r = Some(i);
            }
            i -= 1;
        }
    }
    match r {
        Some(i) => follow(i as u32),
        None => st().follow_set = 0,
    }
}

/// True when the word `commander` is among the first 99 characters of the `Category` value.
unsafe fn is_commander_type(idx: u32) -> bool {
    let d = match crate::defs::unit(idx) {
        Some(d) => d,
        None => return false,
    };
    let cat = match d.key(b"category") {
        Some(c) => c,
        None => return false,
    };
    let cat = &cat[..cat.len().min(99)];
    let mut i = 0;
    while i < cat.len() {
        while i < cat.len() && cat[i] <= b' ' {
            i += 1;
        }
        let a = i;
        while i < cat.len() && cat[i] > b' ' {
            i += 1;
        }
        if i > a && eq_ci(&cat[a..i], b"commander") {
            return true;
        }
    }
    false
}

pub unsafe fn is_commander_def(def: u32) -> bool {
    is_commander_type(def)
}

unsafe fn key_ctrl_c(c: u32) {
    let v = g().view;
    let n = r32(v + V_UNIT_COUNT) as usize;
    let mut i = n;
    while i > 0 {
        i -= 1;
        let u = v + V_UNITS + i * U_SIZE;
        if r8(u + U_OWNER) == c && is_commander_type(r16(u + U_UNIT_DEF_INDEX)) {
            follow(r16(u + U_ID));
            return;
        }
    }
}

/// The key the frame takes (after its last tick step), one a frame.
pub unsafe fn frame_keys() {
    let gg = g();
    let s = st();
    if gg.tables != 0 && gg.view != 0 && s.kn > 0 && !crate::a::dialog_open() {
        let k = s.keys[0];
        for i in 1..s.kn as usize {
            s.keys[i - 1] = s.keys[i];
        }
        s.kn -= 1;
        let code = (k & 0xffff) as i32;
        let is_char = k & 0x10000 != 0;
        let ctrl = k & 0x20000 != 0;
        if !crate::a::key(is_char, code as u32, ctrl) {
            let c = r8(gg.view + V_CONTROLLER);
            if is_char {
                match code as u8 {
                    b'n' => key_n(c),
                    b't' => key_t(c, false),
                    b'T' => key_t(c, true),
                    _ => {}
                }
            } else if (0x74..=0x77).contains(&code) {
                let slot = (code - 0x74) as usize * 2;
                if ctrl {
                    s.saved[slot] = SCROLL[0];
                    s.saved[slot + 1] = SCROLL[1];
                } else {
                    stop_follow();
                    place(s.saved[slot], s.saved[slot + 1]);
                }
            } else if code == 67 && ctrl {
                key_ctrl_c(c);
            }
            if !is_char && ctrl && (65..=90).contains(&code) {
                crate::ctrl_select(code as u32, s.held & H_SHIFT != 0);
            }
        }
    }
    // a run that started in the menus: the current mouse event takes the cursor's position (E-U19)
    if gg.at_menus != 0 {
        s.cur_x = s.cursor_x;
        s.cur_y = s.cursor_y;
    }
}
