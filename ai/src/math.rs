//! The arithmetic of `specs/ai.md`, section 5.
use crate::block::{Cell2, Vec3};
use crate::sine::SINE;

unsafe extern "C" {
    // The compiler's own, which becomes the instruction.
    safe fn sqrt(x: f64) -> f64;
}

/// A double truncated toward zero to 64 bits, of which the low 32. 0 for NaN, an infinity and 2^63 or more.
#[inline(always)]
pub fn ftol(x: f64) -> i32 {
    const LIMIT: f64 = (1u64 << 63) as f64;
    if x.abs() < LIMIT { x as i64 as i32 } else { 0 }
}

/// Fixed-point product.
fn product(a: i32, b: i32) -> i32 {
    ((a as i64 * b as i64) >> 16) as i32
}

/// Fixed-point quotient, 0 for one by 0.
fn quotient(a: i32, b: i32) -> i32 {
    if b == 0 { 0 } else { (((a as i64) << 16) / b as i64) as i32 }
}

#[inline(always)]
pub fn length([x, y, z]: Vec3) -> i32 {
    let (x, y, z) = (x as f64, y as f64, z as f64);
    ftol(sqrt(x * x + y * y + z * z))
}

fn scaled_entry(angle: i32, scale: i32) -> i32 {
    let entry = SINE[(angle >> 7 & 511) as usize] as i64;
    ((entry * scale as i64 + 4096) >> 13) as i32
}

/// The step of a length along an angle, 65536 to a turn.
pub fn direction(angle: i32, length: i32) -> Vec3 {
    let sine = scaled_entry(angle.wrapping_add(32), length);
    let cosine = scaled_entry(angle.wrapping_add(0x4020), length);
    [sine.wrapping_neg(), 0, cosine.wrapping_neg()]
}

/// A step of length `length` made `wanted` long.
pub fn resized([x, y, z]: Vec3, length: i32, wanted: i32) -> Vec3 {
    let scale = quotient(wanted, length);
    [product(x, scale), product(y, scale), product(z, scale)]
}

pub fn minus(a: Vec3, b: Vec3) -> Vec3 {
    [a[0].wrapping_sub(b[0]), a[1].wrapping_sub(b[1]), a[2].wrapping_sub(b[2])]
}

pub fn plus(a: Vec3, b: Vec3) -> Vec3 {
    [a[0].wrapping_add(b[0]), a[1].wrapping_add(b[1]), a[2].wrapping_add(b[2])]
}

/// The whole world units of a coordinate.
pub fn whole(coordinate: i32) -> i32 {
    coordinate >> 16
}

/// The coordinate of a whole number of world units.
pub fn units(whole: i32) -> i32 {
    whole.wrapping_shl(16)
}

pub fn square_sum(x: i32, y: i32) -> i32 {
    x.wrapping_mul(x).wrapping_add(y.wrapping_mul(y))
}

/// The first cell of a footprint around a place.
pub fn cell_of(pos: Vec3, footprint: Cell2) -> Cell2 {
    let first = |at: i32, size: i16| (at.wrapping_sub((size as i32).wrapping_shl(19)).wrapping_add(0x80000) >> 20) as i16;
    [first(pos[0], footprint[0]), first(pos[2], footprint[1])]
}

/// The place at the middle of a footprint, at height 0.
pub fn centre_of(cell: Cell2, footprint: Cell2) -> Vec3 {
    let middle = |first: i16, size: i16| (size as i32 + 2 * first as i32).wrapping_shl(19);
    [middle(cell[0], footprint[0]), 0, middle(cell[1], footprint[1])]
}
