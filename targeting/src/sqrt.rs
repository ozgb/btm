/// The square root of an integer-valued `s`, rounded to the nearest double and then truncated. In integers, as `core` has no `sqrt` and
/// the ABI allows no import for one.
pub fn trunc_sqrt(s: f64) -> u64 {
    let n = s as u64;
    // integer square root
    let mut q = 0u64;
    let mut bit = 1u64 << 62;
    let mut rem = n;
    while bit > rem {
        bit >>= 2;
    }
    while bit != 0 {
        if rem >= q + bit {
            rem -= q + bit;
            q = (q >> 1) + bit;
        } else {
            q >>= 1;
        }
        bit >>= 2;
    }
    if q * q == n {
        return q;
    }
    // sqrt(n) is in (q, q+1): does it round up to q+1 as a double?
    let k = q + 1;
    let e = 63 - k.leading_zeros();
    let j = if k & (k - 1) == 0 { 53 - e as i32 } else { 52 - e as i32 };
    let d = (k * k - n) as u128;
    if j >= 0 && (d << j) < k as u128 {
        k
    } else {
        q
    }
}
