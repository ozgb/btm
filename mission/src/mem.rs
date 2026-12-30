//! Raw access to the module's linear memory: the block, the caller's buffers and the allocations of `SimAlloc`.
//!
//! The records are packed, so every access is unaligned. An address is the one the host gave (a slot argument, an import result) or one
//! the module computed from `g_blockBase` and a field, and the host checks none of them: the callers keep inside the records and buffers
//! of the spec.

#[inline(always)]
pub fn rd8(a: u32) -> u8 {
    // SAFETY: the callers read inside a record or a buffer they hold.
    unsafe { (a as usize as *const u8).read() }
}

#[inline(always)]
pub fn rd16(a: u32) -> u16 {
    // SAFETY: as `rd8`.
    unsafe { (a as usize as *const u16).read_unaligned() }
}

#[inline(always)]
pub fn rd32(a: u32) -> u32 {
    // SAFETY: as `rd8`.
    unsafe { (a as usize as *const u32).read_unaligned() }
}

#[inline(always)]
pub fn wr8(a: u32, v: u8) {
    // SAFETY: the callers write inside a record or a buffer they hold.
    unsafe { (a as usize as *mut u8).write(v) }
}

#[inline(always)]
pub fn wr16(a: u32, v: u16) {
    // SAFETY: as `wr8`.
    unsafe { (a as usize as *mut u16).write_unaligned(v) }
}

#[inline(always)]
pub fn wr32(a: u32, v: u32) {
    // SAFETY: as `wr8`.
    unsafe { (a as usize as *mut u32).write_unaligned(v) }
}

/// Sets `n` bytes to `v`.
#[inline(always)]
pub fn fill(a: u32, n: u32, v: u8) {
    // SAFETY: as `wr8`.
    unsafe { core::ptr::write_bytes(a as usize as *mut u8, v, n as usize) }
}

/// Copies `n` bytes; the ranges may overlap.
#[inline(always)]
pub fn copy(dst: u32, src: u32, n: u32) {
    // SAFETY: as `wr8`.
    unsafe { core::ptr::copy(src as usize as *const u8, dst as usize as *mut u8, n as usize) }
}

/// The length of the NUL-ended text at `a`.
pub fn cstr_len(a: u32) -> u32 {
    let mut n = 0;
    while rd8(a.wrapping_add(n)) != 0 {
        n += 1;
    }
    n
}

/// The address of a static or stack byte string.
#[inline(always)]
pub fn addr_of(bytes: &[u8]) -> u32 {
    bytes.as_ptr() as usize as u32
}
