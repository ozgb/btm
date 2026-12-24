//! The plain build's side of hooks.rs: the engine's own answers, inlined, so the call sites are the same lines in both builds.
use crate::*;

#[inline(always)]
pub fn may_act(_u: u32, _w: u32, _wd: u32, _slot: u32, _pos: &V3) -> bool {
    true
}
#[inline(always)]
pub fn damage_amount(_u: u32, _att: u32, _amount: i32, engine: i32, _kind: i32) -> i32 {
    engine
}
#[inline(always)]
pub fn damaged(_u: u32, _att: u32, _amount: i32, _kind: i32) {}
#[inline(always)]
pub fn fired(_u: u32, _w: u32, _wd: u32, _target: u32) {}
#[inline(always)]
pub fn reaches_out_of_water(_u: u32, _w: u32, _wd: u32, _target: u32) -> bool {
    false
}
#[inline(always)]
pub fn leaves_water(_p: u32, _wd: u32) -> bool {
    false
}
#[inline(always)]
pub fn death_weapon(def: u32, select: i32) -> u32 {
    lin(r32(def + if select != 0 { D_SELFD } else { D_EXPLODE }))
}
#[inline(always)]
pub fn damage_level(u: u32, _amount: i32) -> i32 {
    veteran(r16u(u + U_KILLS))
}
#[inline(always)]
pub fn armour_level(u: u32, _amount: i32) -> i32 {
    veteran(r16u(u + U_KILLS))
}
#[inline(always)]
pub fn reload_level(u: u32) -> i32 {
    veteran(r16u(u + U_KILLS))
}
#[inline(always)]
pub fn accuracy_level(u: u32) -> i32 {
    r16u(u + U_KILLS) / 12
}

pub const UNIT: i32 = 0;
pub const GROUND: i32 = 1;
pub const FEATURE: i32 = 2;
pub const SEA: i32 = 3;
pub const TIME: i32 = 4;
pub const TURN: i32 = 5;
pub const SHOT: i32 = 6;

#[inline(always)]
pub fn goes_off(_p: u32, _hit: u32, _why: i32) -> bool {
    true
}
/// Empties the projectile table, for a match that is being loaded.
#[inline(always)]
pub fn no_projectiles() {
    w32(game(G_PROJ_COUNT), 0);
}
/// The entry `p`, just allocated.
#[inline(always)]
pub fn numbered(p: u32) -> u32 {
    p
}
#[inline(always)]
pub fn move_down(to: u32, from: u32) {
    copy(to, from, P_SIZE);
}
#[inline(always)]
pub fn created(_p: u32) -> bool {
    true
}
#[inline(always)]
pub fn apply(_kind: i32, _event: u32, _size: u32) -> i32 {
    0
}
#[inline(always)]
pub fn end(p: u32, _why: i32) {
    detonate(p, 0);
}
