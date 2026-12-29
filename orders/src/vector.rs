//! Positions and the steps between them, in the terms of `specs/orders.md`, section 4.
use crate::block::{Cell2, Vec3};
use crate::math;

pub const ZERO: Vec3 = [0; 3];

pub fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0].wrapping_add(b[0]), a[1].wrapping_add(b[1]), a[2].wrapping_add(b[2])]
}

pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0].wrapping_sub(b[0]), a[1].wrapping_sub(b[1]), a[2].wrapping_sub(b[2])]
}

/// The step of a length along a heading.
pub fn step(heading: i32, length: i32) -> Vec3 {
    [math::scaled_sine(heading, length).wrapping_neg(), 0, math::scaled_cosine(heading, length).wrapping_neg()]
}

/// The whole world units of a coordinate.
pub fn whole(value: i32) -> i32 {
    value >> 16
}

/// The coordinate of a whole number of world units.
pub fn units(whole: i32) -> i32 {
    whole.wrapping_shl(16)
}

/// The heading from one place to another.
pub fn heading(from: Vec3, to: Vec3) -> i32 {
    math::angle(from[0].wrapping_sub(to[0]), from[2].wrapping_sub(to[2])) as i16 as i32
}

/// The distance over the ground.
pub fn distance(a: Vec3, b: Vec3) -> i32 {
    math::ftol(math::length(a[0].wrapping_sub(b[0]), a[2].wrapping_sub(b[2])))
}

/// The square of the distance over the ground, in whole world units.
pub fn distance_squared(a: Vec3, b: Vec3) -> i32 {
    high_square(a[0].wrapping_sub(b[0])).wrapping_add(high_square(a[2].wrapping_sub(b[2])))
}

fn high_square(x: i32) -> i32 {
    ((x as i64 * x as i64) >> 32) as i32
}

/// The first cell of a footprint around a place.
pub fn cell_of(pos: Vec3, footprint: Cell2) -> Cell2 {
    const HALF_CELL: i32 = 0x80000;
    let first = |at: i32, size: i16| (at.wrapping_sub((size as i32).wrapping_mul(HALF_CELL)).wrapping_add(HALF_CELL) >> 20) as i16;
    [first(pos[0], footprint[0]), first(pos[2], footprint[1])]
}

/// The place at the middle of a footprint, with the height of `pos`.
pub fn centre_of(cell: Cell2, footprint: Cell2, pos: Vec3) -> Vec3 {
    let middle = |first: i16, size: i16| (size as i32).wrapping_add(2 * first as i32).wrapping_shl(19);
    [middle(cell[0], footprint[0]), pos[1], middle(cell[1], footprint[1])]
}

/// A place moved to the middle of the footprint around it.
pub fn snap(pos: Vec3, footprint: Cell2) -> Vec3 {
    centre_of(cell_of(pos, footprint), footprint, pos)
}

/// The corner of a cell, at height 0.
pub fn corner_of(cell: Cell2) -> Vec3 {
    [(cell[0] as i32).wrapping_shl(20), 0, (cell[1] as i32).wrapping_shl(20)]
}
