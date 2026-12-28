//! The hooks orders raises (specs/hooks.md, section 4.9; specs/orders.md, "The hooks"). The plain build has the engine's own
//! answers, so the call sites are the same in both builds.
use crate::mem::*;

#[cfg(feature = "mods")]
mod raise {
    use super::*;
    use core::ptr::read_volatile;

    #[link(wasm_import_module = "hooks")]
    extern "C" {
        #[link_name = "Raise"]
        fn hooks_raise(hook: i32, args: u32, count: i32, answers: u32) -> i32;
    }

    // Exported for the manifest; nothing reads it.
    #[no_mangle]
    pub static mut g_modRegion: u32 = 0;
    #[no_mangle]
    pub static mut g_hookWords: u32 = 0;

    const G_WEAPONS: u32 = 11507;
    const WEAPON_SIZE: u32 = 277;

    /// Whether any handler has the hook: its hook-active word.
    pub fn active(hook: u32) -> bool {
        r32(unsafe { read_volatile(&raw const g_hookWords) } + 4 * hook) != 0
    }

    /// The test of specs/hooks.md, section 4.1: the hook-active word, then the subject's bit of the interest bitset.
    fn wanted(hook: u32, subject: i32, range: u32) -> bool {
        if !active(hook) {
            return false;
        }
        let words = unsafe { read_volatile(&raw const g_hookWords) };
        if subject < 0 || subject as u32 >= range {
            return true;
        }
        let bits = r32(words + 4 * (r32(words) + hook));
        r8(bits + subject as u32 / 8) >> (subject as u32 % 8) & 1 != 0
    }

    /// Raises a hook of one item and gives its answer word as `Raise` wrote it back.
    fn ask<const N: usize>(hook: u32, args: [i32; N], engine: i32) -> i32 {
        let mut answer = [engine];
        unsafe {
            hooks_raise(hook as i32, args.as_ptr() as u32, 1, answer.as_mut_ptr() as u32);
            read_volatile(&answer[0])
        }
    }

    fn number(u: u32) -> i32 {
        (off(u).wrapping_sub(r32(game() + G_UNITS)) as i32) / UNIT_SIZE as i32
    }

    fn weapon_id(u: u32, w: u32) -> i32 {
        (lin(u_weapon_def(u, w)).wrapping_sub(game() + G_WEAPONS) / WEAPON_SIZE) as i32
    }

    pub fn reaches_out_of_water(u: u32, w: u32, target: u32) -> bool {
        if u_weapon_flags(u, w) & 0x2 == 0 {
            return false;
        }
        let id = weapon_id(u, w);
        wanted(7, id, 256) && ask(7, [number(u), w as i32, id, number(target)], 2) != 0
    }

    pub fn can_target(u: u32, w: u32, target: u32) -> bool {
        if u_weapon_flags(u, w) & 0x2 == 0 {
            return true;
        }
        let id = weapon_id(u, w);
        !wanted(1, id, 256) || ask(1, [number(u), w as i32, id, number(target)], 1) != 0
    }

    pub fn holds_weapons(u: u32, kind: u32) -> bool {
        let ty = r16(u + U_DEF_INDEX) as i32;
        !wanted(18, ty, 65536) || ask(18, [number(u), kind as i32, ty], 1) != 0
    }

    pub fn can_build(u: u32, o: u32, ty: u32) -> bool {
        let at = |a: u32| ri32(o + a) >> 16;
        !wanted(24, ty as i32, 65536) || ask(24, [r8(u + U_PLAYER_INDEX) as i32, number(u), ty as i32, at(O_POS_X), at(O_POS_Z)], 1) != 0
    }

    pub fn patrol_work(u: u32, work: i32) -> bool {
        let ty = r16(u + U_DEF_INDEX) as i32;
        // the movement stance, which no function gives a script
        let stance = (r32(u + U_FLAGS) >> 18 & 3) as i32;
        !wanted(34, ty, 65536) || ask(34, [number(u), work, ty, stance], 1) != 0
    }

    pub fn guard_worked(o: u32) {
        if active(35) {
            crate::ord::set42(o, crate::ord::flags42(o) | WORKED);
        }
    }

    pub fn guard_move(u: u32, g: u32, o: u32) -> bool {
        let ty = r16(u + U_DEF_INDEX) as i32;
        !wanted(35, ty, 65536) || ask(35, [number(u), number(g), ty, (crate::ord::flags42(o) & WORKED != 0) as i32], 1) != 0
    }

    /// The most units on one site that are asked about.
    const MOST_ON_SITE: usize = 64;

    /// `AllowSiteClearing`, for each idle unit of the builder's player on the site, and the move order off it for each yes.
    pub fn clear_site(u: u32, ty: u32, cell: [i16; 2], size: [i32; 2], tries: i32) {
        // under the rule of the set's options record (word 14) the units go without a hook; a handler may still hold one back
        let rule = r32(unsafe { read_volatile(&raw const g_modRegion) } + 64 + 4 * 14) != 0;
        let asked = wanted(36, ty as i32, 65536);
        if !rule && !asked {
            return;
        }
        let g = game();
        let (w, h) = (ri32(g + G_WIDTH), ri32(g + G_HEIGHT));
        let cells = lin(r32(g + G_CELLS));
        let player = r8(u + U_PLAYER_INDEX);
        let at = [cell[0] as i32, cell[1] as i32];
        let mut seen = [0u32; MOST_ON_SITE];
        let mut n = 0;
        for z in at[1].max(0)..(at[1] + size[1]).min(h) {
            for x in at[0].max(0)..(at[0] + size[0]).min(w) {
                let id = r16(cells + CELL_SIZE * (z * w + x) as u32);
                if id != 0 && n < MOST_ON_SITE && !seen[..n].contains(&id) {
                    seen[n] = id;
                    n += 1;
                }
            }
        }
        for &id in &seen[..n] {
            let v = lin(r32(g + G_UNITS)) + UNIT_SIZE * id;
            if v == u || r16(v + U_DEF_INDEX) == 0 || r8(v + U_PLAYER_INDEX) != player {
                continue;
            }
            let first = first_order(v);
            // one that has something to do moves, or stays, by its own order
            if !crate::ord::has_motion(v) || !build_left_zero(v) || (first != 0 && crate::ord::flags42(first) & IDLE == 0) {
                continue;
            }
            // the middle of the site's place, at the builder's order
            let middle = |i: usize| (at[i] * 16 + size[i] * 8) << 16 >> 16;
            let args = [player as i32, number(u), ty as i32, middle(0), middle(1), number(v), tries];
            // without the rule: no, unless a mod says yes
            let engine = if rule { 1 } else { 2 };
            if (if asked { ask(36, args, engine) } else { engine }) != 1 {
                continue;
            }
            if let Some(p) = beside(v, at, size, [w, h], tries) {
                let k = crate::gettype::get_order_type(2, v, 0, p.as_ptr() as u32);
                if k != 0 {
                    crate::ord::add_order(v, k, 0, 0, Some(p), 0, 0);
                }
            }
        }
    }

    /// A place straight along x or z where unit `v` stands a cell clear of the site: the nearest one on the map, and with each try that
    /// has failed the next one, as the nearer one may be out of its reach. `None` when none is on the map.
    fn beside(v: u32, at: [i32; 2], size: [i32; 2], map: [i32; 2], tries: i32) -> Option<[i32; 3]> {
        let pos = crate::ord::upos(v);
        let mut places = [(0i32, 0usize, 0i32); 4];
        let mut n = 0;
        for axis in 0..2 {
            let half = ri16(v + U_FOOTPRINT + 2 * axis as u32) * 8 + 16;
            let now = pos[2 * axis] >> 16;
            for to in [at[axis] * 16 - half, (at[axis] + size[axis]) * 16 + half] {
                if to >= 0 && to < map[axis] * 16 {
                    // after those as near, so that the first of equals stays first
                    let far = (to - now).abs();
                    let mut i = n;
                    while i > 0 && places[i - 1].0 > far {
                        places[i] = places[i - 1];
                        i -= 1;
                    }
                    places[i] = (far, axis, to);
                    n += 1;
                }
            }
        }
        (n > 0).then(|| {
            let (_, axis, to) = places[tries as usize % n];
            let mut p = pos;
            p[2 * axis] = to << 16;
            p
        })
    }

    /// The words of one `AllowCommand` raise in the scratch space: the fixed words and two for each unit, then the answer words. The
    /// kinds of the range's units, by their place in it, are at its end, which the orders given later leave alone.
    const RANGE: usize = 512;
    const FIXED: usize = 8;
    const ANSWERS: usize = FIXED + 2 * RANGE;
    const KINDS: usize = crate::ord::BIG_LEN - RANGE;
    const _: () = assert!(ANSWERS + RANGE <= KINDS);
    /// Beside a kind: the command takes such an order out of the unit's list.
    const TAKES_OUT: i32 = 0x100;
    const CANCEL: i32 = 4;

    fn word(i: usize) -> *mut i32 {
        unsafe { crate::ord::scratch_big().cast::<i32>().add(i) }
    }

    pub fn command(cmd: u32, n: i32, target: u32, item: impl Fn(i32, u32) -> (u32, bool)) -> bool {
        let given = if r32(cmd) == 298 { 2 } else { 1 };
        let hears = [given, CANCEL].map(|c| wanted(23, c, 32));
        if hears == [false; 2] {
            return false;
        }
        let first = lin(r32(cmd + 4));
        for i in 0..n {
            let (k, takes_out) = item(i, first + UNIT_SIZE * i as u32);
            unsafe { word(KINDS + i as usize).write(k as i32 | if takes_out { TAKES_OUT } else { 0 }) };
        }
        if hears[0] {
            ask_units(cmd, n, target, given);
        }
        if hears[1] {
            ask_units(cmd, n, target, CANCEL);
        }
        true
    }

    /// One raise for the units that get an order of the command `what`, or for `CANCEL` those that lose one. A refused unit's kind becomes 0.
    fn ask_units(cmd: u32, n: i32, target: u32, what: i32) {
        let first = lin(r32(cmd + 4));
        let put = |i: usize, v: i32| unsafe { word(i).write(v) };
        // a slot whose unit is gone gets its order as ever, and is no item
        let unit_of = |i: i32| {
            let (u, k) = (first + UNIT_SIZE * i as u32, unsafe { read_volatile(word(KINDS + i as usize)) });
            (k & 0xff != 0 && (k & TAKES_OUT != 0) == (what == CANCEL) && r16(u + U_DEF_INDEX) != 0).then_some((u, k as u32 & 0xff))
        };
        let (mut count, mut player) = (0, 0);
        for i in 0..n {
            if let Some((u, k)) = unit_of(i) {
                player = r8(u + U_PLAYER_INDEX) as i32;
                put(FIXED + 2 * count, number(u));
                put(FIXED + 2 * count + 1, crate::gettype::canon(k) as i32);
                put(ANSWERS + count, 1);
                count += 1;
            }
        }
        if count == 0 {
            return;
        }
        let (has_pos, param) = (r32(cmd + 24) != 0, ri32(cmd + 40));
        let at = |a: u32| if has_pos { ri32(cmd + a) >> 16 } else { -1 };
        let (about, amount) = match what {
            1 => (r32(cmd + 8) as i32 & 0xff, param),
            2 => (param & 0xffff, 1),
            _ => (-1, 0),
        };
        let target = if target == 0 { -1 } else { number(target) };
        for (i, v) in [player, what, at(28), at(36), target, about, amount, (r32(cmd + 16) != 0) as i32].into_iter().enumerate() {
            put(i, v);
        }
        unsafe { hooks_raise(23, word(0) as u32, count as i32, word(ANSWERS) as u32) };
        let (mut asked, mut marked) = (0, false);
        for i in 0..n {
            if let Some((u, _)) = unit_of(i) {
                if unsafe { read_volatile(word(ANSWERS + asked)) } == 0 {
                    put(KINDS + i as usize, 0);
                    // the order panel may show the order as given, and one mark has it read every selected unit
                    if !marked {
                        crate::api::dirty_mark(u);
                    }
                    marked = true;
                }
                asked += 1;
            }
        }
    }

    pub fn command_kind(i: i32) -> u32 {
        unsafe { read_volatile(word(KINDS + i as usize)) as u32 & 0xff }
    }

    pub fn level(u: u32, use_: i32, engine: i32) -> i32 {
        let ty = r16(u + U_DEF_INDEX) as i32;
        if !wanted(9, ty, 65536) {
            return engine;
        }
        ask(9, [number(u), use_, ty], engine).clamp(0, 1000)
    }
}

/// Whether unit `u` may start a unit of type `ty` for its order `o`, at the order's position (`AllowBuild`).
#[inline(always)]
pub fn can_build(_u: u32, _o: u32, _ty: u32) -> bool {
    #[cfg(feature = "mods")]
    return raise::can_build(_u, _o, _ty);
    #[cfg(not(feature = "mods"))]
    true
}

/// Raises `AllowCommand` for the group command at `cmd`, whose range has `n` units: `item(i, u)` is the order kind of the COMMAND that unit
/// *i* of the range, at `u`, is to get, 0 for none, and whether that takes such an order out; `target` is the unit they are about, 0 for
/// none. False when no handler hears it; otherwise `command_kind(i)` is the kind that is left to the unit.
#[inline(always)]
pub fn command_asked(_cmd: u32, _n: i32, _target: u32, _item: impl Fn(i32, u32) -> (u32, bool)) -> bool {
    #[cfg(feature = "mods")]
    return raise::command(_cmd, _n, _target, _item);
    #[cfg(not(feature = "mods"))]
    false
}

#[inline(always)]
pub fn command_kind(_i: i32) -> u32 {
    #[cfg(feature = "mods")]
    return raise::command_kind(_i);
    #[cfg(not(feature = "mods"))]
    0
}

/// Whether slot `w` may take `target`, which the engine chose (`CanTarget`).
#[inline(always)]
pub fn can_target(_u: u32, _w: u32, _target: u32) -> bool {
    #[cfg(feature = "mods")]
    return raise::can_target(_u, _w, _target);
    #[cfg(not(feature = "mods"))]
    true
}

/// Whether the unit may give itself an attack order against `target`: `CanTarget` of the first slot with a weapon, which
/// targeting's ChooseWeapon gives the order.
#[inline(always)]
pub fn can_attack(_u: u32, _target: u32) -> bool {
    #[cfg(feature = "mods")]
    return match (0..3).find(|w| u_weapon_flags(_u, *w) & 0x2 != 0) {
        Some(w) => raise::can_target(_u, w, _target),
        None => true,
    };
    #[cfg(not(feature = "mods"))]
    true
}

/// The bit of `Order.flags_42` that marks an attack order the unit gave itself; the engine uses it for nothing.
#[cfg(feature = "mods")]
const OWN_ATTACK: u32 = 0x200_0000;
/// The bit that marks a guard order that has given its unit work; the engine uses it for nothing.
#[cfg(feature = "mods")]
const WORKED: u32 = 0x400_0000;
/// `ORDER_FLAG_IDLE`.
#[cfg(feature = "mods")]
const IDLE: u32 = 0x2_0000;

/// Whether the patrolling unit `u` may look for work of a kind: 1 to repair, 2 to help to build, 3 to reclaim (`AllowPatrolWork`).
#[inline(always)]
pub fn patrol_work(_u: u32, _work: i32) -> bool {
    #[cfg(feature = "mods")]
    return raise::patrol_work(_u, _work);
    #[cfg(not(feature = "mods"))]
    true
}

/// Marks the guard order `o`, which gives its unit work.
#[inline(always)]
pub fn guard_worked(_o: u32) {
    #[cfg(feature = "mods")]
    raise::guard_worked(_o);
}

/// Whether unit `u` may take up its place beside `g`, which its order `o` guards (`AllowGuardMove`).
#[inline(always)]
pub fn guard_move(_u: u32, _g: u32, _o: u32) -> bool {
    #[cfg(feature = "mods")]
    return raise::guard_move(_u, _g, _o);
    #[cfg(not(feature = "mods"))]
    true
}

/// Sends the idle units on a site that builder `u` finds blocked off it, when a mod says so (`AllowSiteClearing`).
#[inline(always)]
pub fn clear_site(_u: u32, _ty: u32, _cell: [i16; 2], _size: [i32; 2], _tries: i32) {
    #[cfg(feature = "mods")]
    raise::clear_site(_u, _ty, _cell, _size, _tries);
}

/// Gives order `o` the mark of order `from`.
#[inline(always)]
pub fn carry_mark(_o: u32, _from: u32) {
    #[cfg(feature = "mods")]
    crate::ord::set42(_o, crate::ord::flags42(_o) | crate::ord::flags42(_from) & OWN_ATTACK);
}

/// Marks the attack order `o` against `v` that the run of order `from` (0 for none) made. Against the target `from` itself names it
/// takes `from`'s mark: VTOL_SeekAttack goes on with the target of the attack order before it, which may be a player's.
/// Without a handler of `CanTarget` no order is marked, so the match stays the one without the mod.
#[inline(always)]
pub fn mark_attack(_o: u32, _from: u32, _v: u32) {
    #[cfg(feature = "mods")]
    if _from != 0 && tgt(_from) == _v {
        carry_mark(_o, _from);
    } else if raise::active(1) {
        crate::ord::set42(_o, crate::ord::flags42(_o) | OWN_ATTACK);
    }
}

/// Whether the target of order `o`, when it has the mark, is refused now.
#[inline(always)]
pub fn own_refused(_u: u32, _o: u32) -> bool {
    #[cfg(feature = "mods")]
    return _o != 0 && crate::ord::flags42(_o) & OWN_ATTACK != 0 && tgt(_o) != 0 && !can_attack(_u, tgt(_o));
    #[cfg(not(feature = "mods"))]
    false
}

/// Ends the unit's first order while that is an attack order it gave itself, or the evasion of one, and its target is refused now.
/// VTOL_SeekAttack stays: it goes on to search for another target.
#[inline(always)]
pub fn end_refused(_u: u32) {
    #[cfg(feature = "mods")]
    loop {
        let o = first_order(_u);
        if !own_refused(_u, o) || r8(o + O_KIND) == crate::gettype::kid(crate::kinds_a::K_VTOL_SEEKATTACK) {
            return;
        }
        crate::ord::delete_order(_u, o);
    }
}

/// Whether slot `w`'s water weapon may be ordered at a target above the water (`CanReachOutOfWater`), which the engine refuses a
/// hovering unit.
#[inline(always)]
pub fn reaches_out_of_water(_u: u32, _w: u32, _target: u32) -> bool {
    #[cfg(feature = "mods")]
    return raise::reaches_out_of_water(_u, _w, _target);
    #[cfg(not(feature = "mods"))]
    false
}

/// The claim of an order that works on a unit: all three slots, or with `WeaponSlotsForOrder` refused none, which releases those
/// an earlier order held.
#[inline(always)]
pub fn claim_for_work(r: &crate::ord::Run) {
    #[cfg(feature = "mods")]
    if !raise::holds_weapons(r.u, crate::gettype::canon(r8(r.o + O_KIND))) {
        crate::api::release_w(r.u, 3);
        return;
    }
    crate::api::claim(r.u, 3);
}

/// The veteran level a unit being captured resists with.
#[inline(always)]
pub fn capture_level(v: u32) -> i32 {
    let engine = r16(v + U_KILL_COUNT) as i32 / 5;
    #[cfg(feature = "mods")]
    return raise::level(v, 5, engine);
    #[cfg(not(feature = "mods"))]
    engine
}

/// The experience factor of the reclaim pulse: one more than the unit's veteran level.
#[inline(always)]
pub fn reclaim_factor(u: u32) -> i32 {
    let kc = r16(u + U_KILL_COUNT) as i32;
    #[cfg(feature = "mods")]
    return raise::level(u, 6, kc / 5) + 1;
    #[cfg(not(feature = "mods"))]
    {
        (kc + 5) / 5
    }
}
