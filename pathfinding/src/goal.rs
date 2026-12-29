//! The area that a search aims at.
use crate::region::{Point, Pos};
use btm_abi::Pod;
use core::ops::ControlFlow;

/// A `PathGoalArea`, as requests hold it.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Goal {
    kind: i32,
    centre: Point,
    radius: [i32; 2],
    rect: Rect,
}

// SAFETY: integers with no padding between them.
unsafe impl Pod for Goal {}

#[derive(Clone, Copy)]
#[repr(C)]
struct Rect {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
}

enum Area {
    Circle { centre: Pos, radius: i32 },
    Ring { centre: Pos, inner: i32, outer: i32 },
    /// The outline of a rectangle.
    Rect(Rect),
    Nowhere,
}

impl Goal {
    #[inline]
    fn area(self) -> Area {
        let centre = self.centre.into();
        let [inner, outer] = self.radius;
        match self.kind {
            1 => Area::Circle { centre, radius: inner },
            2 => Area::Ring { centre, inner, outer },
            3 => Area::Rect(self.rect),
            _ => Area::Nowhere,
        }
    }

    pub fn contains(self, cell: Pos) -> bool {
        let square = |radius: i32| (radius / 16).wrapping_mul(radius / 16);
        match self.area() {
            Area::Circle { centre, radius } => cell.square_distance(centre) <= square(radius),
            Area::Ring { centre, inner, outer } => (square(inner)..=square(outer)).contains(&cell.square_distance(centre)),
            Area::Rect(Rect { left, right, top, bottom }) => {
                let Pos { x, y } = cell;
                ((x == left || x == right) && top <= y && y <= bottom) || ((y == top || y == bottom) && left <= x && x <= right)
            }
            Area::Nowhere => false,
        }
    }

    /// How far a cell is from the area, in sixteenths of a cell or so.
    pub fn distance(self, cell: Pos) -> i32 {
        match self.area() {
            Area::Circle { centre, radius } => {
                let far = octagonal(cell, centre);
                if far < radius {
                    0
                } else {
                    far.wrapping_sub(radius)
                }
            }
            Area::Ring { centre, inner, outer } => {
                let far = octagonal(cell, centre);
                if far > outer {
                    far.wrapping_sub(outer)
                } else if far < inner {
                    inner.wrapping_sub(far)
                } else {
                    0
                }
            }
            Area::Rect(rect) => rect.distance(cell),
            Area::Nowhere => 0,
        }
    }

    /// Calls `visit` on the goal's cells in their order, until it breaks.
    pub fn each_cell(self, mut visit: impl FnMut(Pos) -> ControlFlow<()>) -> ControlFlow<()> {
        match self.area() {
            Area::Circle { centre, .. } => visit(centre),
            Area::Ring { centre, inner, outer } => visit(Pos { y: centre.y.wrapping_add(outer.wrapping_add(inner) / 32), ..centre }),
            Area::Rect(Rect { left, right, top, bottom }) => {
                for x in left..=right {
                    visit(Pos { x, y: top })?;
                    visit(Pos { x, y: bottom })?;
                }
                for y in top.wrapping_add(1)..bottom {
                    visit(Pos { x: left, y })?;
                    visit(Pos { x: right, y })?;
                }
                ControlFlow::Continue(())
            }
            Area::Nowhere => ControlFlow::Continue(()),
        }
    }
}

impl Rect {
    fn distance(self, Pos { x, y }: Pos) -> i32 {
        let Rect { left, right, top, bottom } = self;
        match (outside(x, left, right), outside(y, top, bottom)) {
            (0, 0) => {
                let to_side = x.wrapping_sub(left).min(right.wrapping_sub(x));
                to_side.min(y.wrapping_sub(top)).min(bottom.wrapping_sub(y)).wrapping_mul(16)
            }
            (0, far) | (far, 0) => far.wrapping_mul(16),
            (dx, dy) => dx.max(dy).wrapping_mul(16).wrapping_add(dx.min(dy).wrapping_mul(6)),
        }
    }
}

/// How far `v` is outside `low..=high`.
fn outside(v: i32, low: i32, high: i32) -> i32 {
    if v < low {
        low.wrapping_sub(v)
    } else if v > high {
        v.wrapping_sub(high)
    } else {
        0
    }
}

fn octagonal(a: Pos, b: Pos) -> i32 {
    let dx = a.x.wrapping_sub(b.x).wrapping_abs();
    let dy = a.y.wrapping_sub(b.y).wrapping_abs();
    dx.max(dy).wrapping_mul(18).wrapping_add(dx.min(dy).wrapping_mul(7))
}
