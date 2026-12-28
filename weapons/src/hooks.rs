//! The hooks weapons raises (specs/hooks.md, section 4.9; specs/weapons.md, "The hooks").
use crate::*;

#[link(wasm_import_module = "hooks")]
extern "C" {
    #[link_name = "Raise"]
    fn hooks_raise(hook: i32, args: u32, count: i32, answers: u32) -> i32;
}

#[no_mangle]
pub static mut g_hookWords: u32 = 0;

const U_DEFIDX: u32 = 166;
const U_LIST: u32 = 92;
const O_KIND: u32 = 4;
const O_TARGET: u32 = 22;
const O_TICKS: u32 = 54;
const O_FLAGS42: u32 = 66;
const O_NEXT: u32 = 74;
const ATTACK_CHASE: i32 = 6;
/// The mark orders sets in `Order.flags_42` on an attack order the unit gave itself.
const OWN_ATTACK: u32 = 0x200_0000;
const CAN_TARGET: u32 = 1;
const CAN_FIRE: u32 = 6;
const CAN_REACH_OUT_OF_WATER: u32 = 7;
const PROJECTILE_LEAVES_WATER: u32 = 8;
const VETERANCY_LEVEL: u32 = 9;
const UNIT_DAMAGED: u32 = 15;
const DAMAGE_AMOUNT: u32 = 16;
const WEAPON_FIRED: u32 = 17;
const PROJECTILE_HIT: u32 = 25;
const PROJECTILE_CREATED: u32 = 30;
const SET_PROJECTILE: i32 = 65537;
const END_PROJECTILE: i32 = 65538;
/// The parts of a projectile that `WEAPONS_SET_PROJECTILE` sets: the bits of `what`.
const PLACE: u32 = 1;
const VELOCITY: u32 = 2;
const TARGET: u32 = 4;
const TARGET_PLACE: u32 = 8;
const TICKS_LEFT: u32 = 16;
const OWNER: u32 = 32;
/// The most ticks a projectile can be given.
const MOST_TICKS: i32 = 1 << 20;
/// The number given last, then the number of each entry of the projectile table.
static mut NUMBERS: [i32; 301] = [0; 301];
/// The causes of `ProjectileHit`.
pub const UNIT: i32 = 0;
pub const GROUND: i32 = 1;
pub const FEATURE: i32 = 2;
pub const SEA: i32 = 3;
pub const TIME: i32 = 4;
pub const TURN: i32 = 5;
pub const SHOT: i32 = 6;

/// The test of specs/hooks.md, section 4.1: the hook-active word, then the subject's bit of the interest bitset.
fn wanted(hook: u32, subject: i32, range: u32) -> bool {
    // The mod region lies past MEM_LIMIT, where the crate's checked readers give 0.
    let word = |a: u32| unsafe { read_unaligned(a as *const u32) };
    let words = unsafe { read_volatile(&raw const g_hookWords) };
    if word(words + 4 * hook) == 0 {
        return false;
    }
    if subject < 0 || subject as u32 >= range {
        return true;
    }
    let bits = word(words + 4 * (word(words) + hook));
    let byte = unsafe { read_unaligned((bits + subject as u32 / 8) as *const u8) };
    byte >> (subject as u32 % 8) & 1 != 0
}

/// Raises a hook of one item and gives its answer word as `Raise` wrote it back.
fn ask<const N: usize>(hook: u32, args: [i32; N], engine: i32) -> i32 {
    let mut answer = [engine];
    unsafe {
        hooks_raise(hook as i32, args.as_ptr() as u32, 1, answer.as_mut_ptr() as u32);
        read_volatile(&answer[0])
    }
}

/// A unit's number, -1 for none.
fn number(u: u32) -> i32 {
    if u == 0 { -1 } else { (u.wrapping_sub(units_base()) as i32) / U_SIZE as i32 }
}

/// Whether slot `w`, ready to fire, keeps its target (`CanTarget`, unless a player's order gave it) and may act (`CanFire`).
pub fn may_act(u: u32, w: u32, wd: u32, slot: u32, pos: &V3) -> bool {
    if r16u(slot + SL_RELOAD) != 0 {
        return true;
    }
    let id = weapon_index(wd);
    let released = r8(slot + SL_FLAGS) & 0x10 != 0;
    let chase = wanted(CAN_TARGET, id, 256);
    let fire = wanted(CAN_FIRE, id, 256);
    if !chase && !fire {
        return true;
    }
    let target = unsafe { tg_target_unit(u, w as i32) };
    let t = number(target);
    let free = released && !ordered(u, w, target);
    if chase && t >= 0 && (free || own_attack(u, target)) && ask(CAN_TARGET, [number(u), w as i32, id, t], 1) == 0 {
        w8(slot + SL_FLAGS, r8(slot + SL_FLAGS) & !1);
        // the target an order gave stays until orders ends that order, later in the unit's update
        if free {
            emit_words([E_CLEAR, boff(u), w as i32]);
        }
        return false;
    }
    if fire && ask(CAN_FIRE, [number(u), w as i32, id, t], 1) == 0 {
        w8(slot + SL_FLAGS, r8(slot + SL_FLAGS) & !1);
        // an attack order waits for this to follow its target
        if reach_pos(u, u + U_POS, pos.as_ptr() as u32, w) == 0 {
            emit_words([E_OUT_OF_REACH, boff(u)]);
        }
        return false;
    }
    true
}

/// Raises an Event hook.
fn tell<const N: usize>(hook: u32, args: [i32; N]) {
    unsafe { hooks_raise(hook as i32, args.as_ptr() as u32, 1, 0) };
}

/// The damage `u` takes, after its armour. As with the armour's level, an amount of 30000 or more isn't asked about.
pub fn damage_amount(u: u32, att: u32, amount: i32, engine: i32, kind: i32) -> i32 {
    let ty = r16u(u + U_DEFIDX);
    let f = ru32(u + U_FLAGS);
    if amount >= 30000 || f & UF_ALIVE == 0 || f & UF_KILL_PENDING != 0 || !wanted(DAMAGE_AMOUNT, ty, 65536) {
        return engine;
    }
    let got = ask(DAMAGE_AMOUNT, [number(u), ty, number(att), kind], engine);
    if got == engine { engine } else { got.clamp(0, 29999) }
}

pub fn damaged(u: u32, att: u32, amount: i32, kind: i32) {
    let ty = r16u(u + U_DEFIDX);
    if wanted(UNIT_DAMAGED, ty, 65536) {
        tell(UNIT_DAMAGED, [number(u), ty, amount, number(att), kind]);
    }
}

pub fn fired(u: u32, w: u32, wd: u32, target: u32) {
    let id = weapon_index(wd);
    if wanted(WEAPON_FIRED, id, 256) {
        tell(WEAPON_FIRED, [number(u), w as i32, id, number(target)]);
    }
}

/// Whether the unit's current order aims slot `w` at the target: Attack_Chase leaves slot 1 released even when it is the one it aims.
fn ordered(u: u32, w: u32, target: u32) -> bool {
    let o = lin(r32(u + U_LIST));
    o != 0 && r8(o + O_KIND) == ATTACK_CHASE && ru32(o + O_TICKS) == w && lin(r32(o + O_TARGET)) == target
}

/// Whether the unit gave itself the order that names `target`, the first in its list that does: a landing may be in front of it.
fn own_attack(u: u32, target: u32) -> bool {
    let mut o = lin(r32(u + U_LIST));
    while o != 0 && lin(r32(o + O_TARGET)) != target {
        o = lin(r32(o + O_NEXT));
    }
    o != 0 && ru32(o + O_FLAGS42) & OWN_ATTACK != 0
}

/// Whether a water weapon reaches a target above the water, which the engine refuses.
pub fn reaches_out_of_water(u: u32, w: u32, wd: u32, target: u32) -> bool {
    let id = weapon_index(wd);
    wanted(CAN_REACH_OUT_OF_WATER, id, 256) && ask(CAN_REACH_OUT_OF_WATER, [number(u), w as i32, id, number(target)], 2) != 0
}

/// Whether a water weapon's projectile keeps its propulsion above the water, where the engine lets it fall.
pub fn leaves_water(p: u32, wd: u32) -> bool {
    let id = weapon_index(wd);
    wanted(PROJECTILE_LEAVES_WATER, id, 256) && ask(PROJECTILE_LEAVES_WATER, [number(lin(r32(p + P_ATTACKER))), id, number(lin(r32(p + P_TARGET_UNIT)))], 2) != 0
}

/// Whether the projectile `p` goes off, for the cause `why`, on unit `hit` when it met one (`ProjectileHit`).
pub fn goes_off(p: u32, hit: u32, why: i32) -> bool {
    let id = weapon_index(lin(r32(p + P_TYPE)));
    if !wanted(PROJECTILE_HIT, id, 256) {
        return true;
    }
    let at = |k: u32| r32(p + P_POS + 4 * k) >> 16;
    let shot = unsafe { read_volatile(number_at(p)) };
    ask(PROJECTILE_HIT, [number(lin(r32(p + P_ATTACKER))), id, number(hit), why, at(0), at(1), at(2), r8(p + P_OWNER), shot], 1) != 0
}

/// Where the number of the table's entry `p` is.
fn number_at(p: u32) -> *mut i32 {
    (&raw const NUMBERS as u32 + 4 + 4 * ((p - proj_base()) / P_SIZE)) as *mut i32
}

/// Empties the projectile table, for a match that is being loaded: its first projectile has the number 1, whatever this module played before.
pub fn no_projectiles() {
    w32(game(G_PROJ_COUNT), 0);
    unsafe { write_volatile(&raw mut NUMBERS as *mut i32, 0) };
}

/// Gives the entry `p`, just allocated, the next number.
pub fn numbered(p: u32) -> u32 {
    unsafe {
        let last = &raw mut NUMBERS as *mut i32;
        let next = read_volatile(last).wrapping_add(1).max(1);
        write_volatile(last, next);
        write_volatile(number_at(p), next);
    }
    p
}

/// Moves the entry `from` down to `to`, with its number.
pub fn move_down(to: u32, from: u32) {
    copy(to, from, P_SIZE);
    unsafe { write_volatile(number_at(to), read_volatile(number_at(from))) };
}

/// Tells of the projectile `p`, which has all that it starts with (`ProjectileCreated`). An entry that only fires a burst isn't one.
pub fn created(p: u32) -> bool {
    let id = weapon_index(lin(r32(p + P_TYPE)));
    if r16(p + P_ACTIVE) == 0 && wanted(PROJECTILE_CREATED, id, 256) {
        let at = |k: u32| r32(p + P_POS + 4 * k) >> 16;
        let shot = unsafe { read_volatile(number_at(p)) };
        tell(PROJECTILE_CREATED, [number(lin(r32(p + P_ATTACKER))), id, number(lin(r32(p + P_TARGET_UNIT))), shot, at(0), at(1), at(2), r8(p + P_OWNER)]);
    }
    true
}

/// The projectile with this number, 0 for none that is in flight.
fn projectile(shot: i32) -> u32 {
    (0..r32(game(G_PROJ_COUNT)).min(300))
        .map(proj_at)
        .find(|p| unsafe { read_volatile(number_at(*p)) } == shot && !is_dead(*p) && r16(*p + P_ACTIVE) == 0)
        .unwrap_or(0)
}

/// The unit with this number, 0 for one that isn't alive.
fn living(n: i32) -> u32 {
    if n < 0 || n >= r16u(game(G_POOL_COUNT)) {
        return 0;
    }
    let u = units_base() + n as u32 * U_SIZE;
    if ru32(u + U_FLAGS) & UF_ALIVE != 0 { u } else { 0 }
}

/// The changes that only this build takes: `WEAPONS_SET_PROJECTILE` and `WEAPONS_END_PROJECTILE`.
pub fn apply(kind: i32, event: u32, size: u32) -> i32 {
    match kind {
        SET_PROJECTILE if size >= 64 => set(event) as i32,
        END_PROJECTILE if size >= 16 => finish(projectile(r32(event + 8)), r32(event + 12)) as i32,
        _ => 0,
    }
}

fn set(event: u32) -> bool {
    let p = projectile(r32(event + 8));
    let what = ru32(event + 12);
    let (place, velocity) = (rd3(event + 16), rd3(event + 28));
    let (target, ticks_left, owner) = (r32(event + 40), r32(event + 56), r32(event + 60));
    let speed = len3(velocity[0], velocity[1], velocity[2]);
    let unit_or_none = |n: i32| n == -1 || living(n) != 0;
    if p == 0
        || what == 0
        || what > 63
        || what & VELOCITY != 0 && speed >= 2147483648.0
        || what & TARGET != 0 && !unit_or_none(target)
        || what & TICKS_LEFT != 0 && !(0..=MOST_TICKS).contains(&ticks_left)
        || what & OWNER != 0 && !unit_or_none(owner)
    {
        return false;
    }
    if what & PLACE != 0 {
        // a beam is drawn from its start, which comes along
        let (from, start) = (rd3(p + P_POS), rd3(p + P_START));
        wr3(p + P_START, &core::array::from_fn(|k| start[k].wrapping_add(place[k].wrapping_sub(from[k]))));
        wr3(p + P_POS, &place);
    }
    if what & VELOCITY != 0 {
        let [x, y, z] = velocity;
        wr3(p + P_DIR, &velocity);
        w32(p + P_SPEED, truncate(speed));
        w16(p + P_PITCH, heading(y, truncate(distance(x, z))));
        // straight up or down it keeps its heading
        if x != 0 || z != 0 {
            w16(p + P_HEADING, heading(x.wrapping_neg(), z.wrapping_neg()));
        }
    }
    if what & TARGET != 0 {
        w32(p + P_TARGET_UNIT, boff(living(target)));
        w32(p + P_INTERCEPT, 0);
    }
    if what & TARGET_PLACE != 0 {
        wr3(p + P_TARGET, &rd3(event + 44));
    }
    if what & TICKS_LEFT != 0 {
        w32(p + P_TIME, ticks().wrapping_add(ticks_left));
    }
    if what & OWNER != 0 {
        let u = living(owner);
        w32(p + P_ATTACKER, boff(u));
        w8(p + P_OWNER, if u != 0 { r8(u + U_PLAYER_INDEX) } else { 10 });
    }
    true
}

/// Ends the projectile `p`, with what it does when it goes off or without.
fn finish(p: u32, goes_off: i32) -> bool {
    if p == 0 || !(0..=1).contains(&goes_off) {
        return false;
    }
    if goes_off != 0 {
        detonate(p, 0);
    }
    if !is_dead(p) {
        untrack(p);
    }
    compact();
    true
}

/// Ends the projectile `p` at the ground or its time: it goes off, or is gone without that. One that outlives its detonation stays.
pub fn end(p: u32, why: i32) {
    if goes_off(p, 0, why) {
        detonate(p, 0);
    } else if wflags(lin(r32(p + P_TYPE))) & WF_NO_EXPLODE == 0 {
        untrack(p);
    }
}

/// The weapon a dying unit sets off (specs/weapons.md, DETONATE): from 2 on, `select` is a weapon's ID plus 2.
pub fn death_weapon(def: u32, select: i32) -> u32 {
    if (2..258).contains(&select) {
        return weapons_base() + (select - 2) as u32 * W_SIZE;
    }
    lin(r32(def + if select != 0 { D_SELFD } else { D_EXPLODE }))
}

/// The unit's veteran level for `use_`, within 0 to `max`.
fn level(u: u32, use_: i32, engine: i32, max: i32) -> i32 {
    let ty = r16u(u + U_DEFIDX);
    if !wanted(VETERANCY_LEVEL, ty, 65536) {
        return engine;
    }
    ask(VETERANCY_LEVEL, [number(u), use_, ty], engine).clamp(0, max)
}

/// The level is held to a damage that stays below 30000 when the game's option doubles it: a larger one skips the armour, and one
/// past 32767 wraps the health.
pub fn damage_level(u: u32, amount: i32) -> i32 {
    let engine = veteran(r16u(u + U_KILLS));
    let most = if amount > 0 { (14_999 * 100 / amount - 100) / 6 } else { 1000 };
    level(u, 0, engine, 1000).min(most.max(engine))
}
/// A damage of 30000 or more is a death the engine orders, which no level may weaken further.
pub fn armour_level(u: u32, amount: i32) -> i32 {
    let k = veteran(r16u(u + U_KILLS));
    if amount < 30000 { level(u, 1, k, 25) } else { k }
}
pub fn reload_level(u: u32) -> i32 {
    level(u, 2, veteran(r16u(u + U_KILLS)), 16)
}
pub fn accuracy_level(u: u32) -> i32 {
    level(u, 3, r16u(u + U_KILLS) / 12, 65535)
}
