//! The plain build's side of hooks.rs: the engine's own answers, inlined, so the call sites are the same lines in both builds.

#[inline(always)]
pub unsafe fn decided(_l: u32, _g: i32) -> bool {
    false
}
#[inline(always)]
pub fn decides() -> bool {
    false
}
#[inline(always)]
pub unsafe fn ended(_won: bool) {}
#[inline(always)]
pub unsafe fn apply(_kind: u32, _event: u32, _size: u32) -> i32 {
    0
}
