//! C's `atoi` (MSVC 5's, which wraps on overflow) over a byte reader, so a host test can run it on the kit's vectors.

/// The int `atoi` gives for the `len` bytes `at(0)..at(len - 1)`.
pub fn atoi_at(len: u32, at: impl Fn(u32) -> u8) -> i32 {
    let get = |i: u32| if i < len { at(i) } else { 0 };
    let mut p = 0;
    while matches!(get(p), 9..=13 | 32) {
        p += 1;
    }
    let mut neg = false;
    if matches!(get(p), b'+' | b'-') {
        neg = get(p) == b'-';
        p += 1;
    }
    let mut m: u32 = 0;
    while get(p).is_ascii_digit() {
        m = m.wrapping_mul(10).wrapping_add((get(p) - b'0') as u32);
        p += 1;
    }
    let v = m as i32;
    if neg {
        v.wrapping_neg()
    } else {
        v
    }
}
