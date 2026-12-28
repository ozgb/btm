//! The plain build's side of hooks.rs: the engine's own answers, inlined, so the call sites are the same lines in both builds.

#[inline(always)]
pub fn build_rating(_pl: u32, _unit: u32, _ty: i32, engine: i32) -> i32 {
    engine
}
#[inline(always)]
pub fn takes_turn(_pl: u32) -> bool {
    true
}
#[inline(always)]
pub fn plays(_pl: u32) -> bool {
    true
}
#[inline(always)]
pub fn builder_limit(_pl: u32, _builders: i32) -> i32 {
    5
}
#[inline(always)]
pub fn stockpile(_pl: u32, _u: u32) {}
