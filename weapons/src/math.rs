//! The spec's maths (`kit:runtime/vectors/README.md`, "Rules") on the numbers of the block. `kmath.rs` has the rules for which
//! the steps of a double are too coarse.
use crate::block::{game, minus, whole, Vec3};
use crate::kmath::{self, atan2, sqrt};
use crate::sine::SIN;

pub use crate::kmath::distance;

/// The length of a vector.
pub fn length([x, y, z]: [i32; 3]) -> f64 {
    let (x, y, z) = (x as f64, y as f64, z as f64);
    root_of_squares(x, y, z)
}

/// The length of a vector whose squares are summed in this order.
pub fn root_of_squares(x: f64, y: f64, z: f64) -> f64 {
    sqrt(x * x + y * y + z * z)
}

/// The angle of the vector (x, z), 32768 to a half turn.
pub fn heading(x: i32, z: i32) -> i32 {
    if x == 0 && z == 0 {
        return 0;
    }
    let angle = atan2((x as f64).abs(), z as f64) * 10430.37835047;
    // rounded to nearest; ties do not occur
    let angle = if angle >= 0.0 { (angle + 0.5) as i64 } else { -((-angle + 0.5) as i64) } as i32;
    if x < 0 { angle.wrapping_neg() } else { angle }
}

pub fn sine(angle: i32, scale: i32) -> i32 {
    scaled_entry(angle.wrapping_add(32), scale)
}

pub fn cosine(angle: i32, scale: i32) -> i32 {
    scaled_entry(angle.wrapping_add(0x4020), scale)
}

#[inline(always)]
fn scaled_entry(angle: i32, scale: i32) -> i32 {
    let entry = SIN[(angle >> 7 & 511) as usize] as i64;
    ((entry * scale as i64 + 4096) >> 13) as i32
}

/// The vector of this length along a heading, or against it: a projectile flies against its heading.
pub fn against(heading: i32, length: i32) -> (i32, i32) {
    (sine(heading, length).wrapping_neg(), cosine(heading, length).wrapping_neg())
}

/// A double truncated toward zero to 64 bits, of which the low 32. 0 for NaN, an infinity and 2^63 or more.
pub fn truncate(x: f64) -> i32 {
    const LIMIT: f64 = (1u64 << 63) as f64;
    if x.abs() < LIMIT { x as i64 as i32 } else { 0 }
}

/// The whole part of a vector's length.
pub fn whole_length(vector: Vec3) -> i32 {
    whole(truncate(length(vector)))
}

pub fn ground_length(gap: Vec3) -> i32 {
    truncate(distance(gap[0], gap[2]))
}

/// The pitch of a gap.
pub fn elevation(gap: Vec3) -> i32 {
    elevation_at(gap[1], ground_length(gap))
}

/// The pitch of a gap of this height, and this length on the ground.
pub fn elevation_at(height: i32, length: i32) -> i32 {
    heading(whole(height).wrapping_neg(), whole(length))
}

/// `truncate(base * scale)` of an int and a single, the product taken exactly.
pub fn scaled(base: i32, scale: f32) -> i32 {
    let bits = scale.to_bits();
    let exponent = (bits >> 23 & 0xff) as i32;
    let fraction = (bits & 0x7f_ffff) as u64;
    let (mantissa, exponent) = if exponent == 0 { (fraction, -149) } else { (fraction | 0x80_0000, exponent - 150) };
    let is_negative = (base < 0) != (bits >> 31 != 0);
    let product = base.unsigned_abs() as u64 * mantissa;
    let size = if product == 0 || exponent <= -64 {
        0
    } else if exponent < 0 {
        product >> -exponent
    } else if exponent < product.leading_zeros() as i32 {
        product << exponent
    } else {
        return 0;
    };
    if size >= 1 << 63 {
        return 0;
    }
    let size = size as i32;
    if is_negative { size.wrapping_neg() } else { size }
}

/// An unsigned quotient, 0 for one by 0.
pub fn quotient(a: u32, b: u32) -> u32 {
    a.checked_div(b).unwrap_or(0)
}

fn square_high(difference: i32) -> i32 {
    ((difference as i64 * difference as i64) >> 32) as i32
}

/// The summed high halves of the squares of the differences between two positions: their distance in whole units, squared.
pub fn square_distance(a: Vec3, b: Vec3) -> i32 {
    let [x, y, z] = minus(a, b);
    square_high(x).wrapping_add(square_high(y)).wrapping_add(square_high(z))
}

/// The same on the ground.
pub fn square_ground_distance(a: Vec3, b: Vec3) -> i32 {
    let [x, _, z] = minus(a, b);
    square_high(x).wrapping_add(square_high(z))
}

/// The pitch at which a shell of this speed crosses a gap, above the weapon's own `pitch`, or `None` when it can't.
pub fn launch_angle(gap: Vec3, speed: i32, pitch: f32) -> Option<i32> {
    kmath::launch_angle(game().gravity().get(), gap[0], gap[1], gap[2], speed, pitch as f64)
}

/// A unit's veteran level.
pub fn veteran_level(kills: u16) -> i32 {
    (kills as i32 / 5).min(5)
}
