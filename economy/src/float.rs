//! The comparisons and conversions of `specs/economy.md`, section 5.
use core::cmp::Ordering;

/// `a` ≤ `b`, or either is a NaN.
pub fn at_most<T: PartialOrd>(a: T, b: T) -> bool {
    a.partial_cmp(&b) != Some(Ordering::Greater)
}

/// `a` < `b`, or either is a NaN.
pub fn below<T: PartialOrd>(a: T, b: T) -> bool {
    !matches!(a.partial_cmp(&b), Some(Ordering::Greater | Ordering::Equal))
}

/// The kit's `ftol`: toward zero and modulo 2^32, and 0 for what an `i64` doesn't hold.
pub fn ftol(x: f32) -> i32 {
    const I64_LIMIT: f32 = 9223372036854775808.0;
    if x.abs() < I64_LIMIT {
        x as i64 as i32
    } else {
        0
    }
}
