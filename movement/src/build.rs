//! The targets that orders asks for (`specs/movement.md`, section 4, "Building a target").
use crate::block::{follow, is_aircraft, reference, Class, Vec3};
use crate::import::{allocate, attach};
use crate::target::{cell_of, cells_sq, path};
use btm_abi::{record, AirManeuverOrder, ApproachRadius, BlockRef, Order, OrderFx, PathOrder, PointMarker, Record, RingApproach, Unit};

pub type OrderRef = BlockRef<Order>;
pub type TargetRef = BlockRef<OrderFx>;

record! {
    /// A position in the caller's memory.
    pub struct Position: 12 {
        pos: Vec3 = 0,
    }

    /// A `Point16` in the caller's memory.
    pub struct Point: 4 {
        x: i16 = 0,
        y: i16 = 2,
    }
}

fn new_target<T: Record + Into<OrderFx>>(class: Class, order: OrderRef) -> T {
    let target: T = allocate();
    let base: OrderFx = target.into();
    base.class().set(class.word());
    base.source().set(order);
    target
}

fn finish(target: impl Into<OrderFx>) -> TargetRef {
    reference(target.into())
}

fn unit_of(order: OrderRef) -> BlockRef<Unit> {
    follow(order).map_or(BlockRef::new(0), |order| order.unit().get())
}

fn new_move_target(order: OrderRef, followed: Option<Unit>, flags: u16) -> PathOrder {
    let target: PathOrder = new_target(Class::PathOrder, order);
    attach(target, followed);
    target.flags().set(flags);
    target.piece().set(-1);
    target.unit().set(unit_of(order));
    target
}

fn copy_unit_pos(target: PathOrder) {
    if let Some(unit) = follow(target.unit().get()) {
        target.pos().set(unit.pos().get());
    }
}

#[no_mangle]
pub extern "C" fn NewPathOrderAt(order: OrderRef, pos: Position) -> TargetRef {
    let target = new_move_target(order, None, path::FIXED);
    target.pos().set(pos.pos().get());
    finish(target)
}

#[no_mangle]
pub extern "C" fn NewPathOrderToUnit(order: OrderRef, unit: Unit) -> TargetRef {
    const DEFAULT_OFFSET: i32 = 100;
    let target = new_move_target(order, Some(unit), path::FOLLOWS);
    copy_unit_pos(target);
    let owner = follow(target.attach().owner().get()).and_then(|owner| follow(owner.def().get()));
    if owner.is_some_and(is_aircraft) {
        target.flags().set(path::FOLLOWS | path::KEEPS_OFFSET | path::MATCHES_HEADING);
        let weapon = follow(target.unit().get()).and_then(|unit| follow(unit.weapon(0).weapon().get()));
        let range = weapon.map_or(0, |weapon| weapon.range().get());
        target.follow_offset().set(if range == 0 { DEFAULT_OFFSET } else { range }.wrapping_shl(16));
    }
    finish(target)
}

#[no_mangle]
pub extern "C" fn NewPathOrderToUnitAt(order: OrderRef, unit: Unit, pos: Position) -> TargetRef {
    let flags = path::FOLLOWS | path::KEEPS_OFFSET | path::FIXED | path::STOPPED_FOLLOWING;
    let target = new_move_target(order, Some(unit), flags);
    target.pos().set(pos.pos().get());
    finish(target)
}

#[no_mangle]
pub extern "C" fn NewPathOrderToUnitAtAngle(order: OrderRef, unit: Unit, angle: i32) -> TargetRef {
    let target = new_move_target(order, Some(unit), path::FOLLOWS | path::MATCHES_HEADING);
    // The angle is stored as the piece (Q3).
    target.piece().set(angle as i16);
    copy_unit_pos(target);
    finish(target)
}

#[no_mangle]
pub extern "C" fn NewAirManeuverOrder(order: OrderRef, from: Position, to: Position) -> TargetRef {
    let target: AirManeuverOrder = new_target(Class::AirManeuverOrder, order);
    target.unit().set(unit_of(order));
    target.target().set(from.pos().get());
    target.other().set(to.pos().get());
    finish(target)
}

fn footprint_of(order: OrderRef) -> [i16; 2] {
    follow(unit_of(order)).map_or([0; 2], |unit| unit.footprint().get())
}

#[no_mangle]
pub extern "C" fn NewApproachRadius(order: OrderRef, x: i32, y: i32, radius: i32) -> TargetRef {
    let target: ApproachRadius = new_target(Class::ApproachRadius, order);
    target.pos().set(cell_of(x, y, footprint_of(order)));
    target.radius().set(radius);
    target.radius_sq().set(cells_sq(radius));
    finish(target)
}

/// The two radii are stored each as the other (Q2).
#[no_mangle]
pub extern "C" fn NewRingApproach(order: OrderRef, x: i32, y: i32, inner: i32, outer: i32) -> TargetRef {
    let target: RingApproach = new_target(Class::RingApproach, order);
    target.pos().set(cell_of(x, y, footprint_of(order)));
    target.inner().set(outer);
    target.outer().set(inner);
    target.inner_sq().set(cells_sq(outer));
    target.outer_sq().set(cells_sq(inner));
    finish(target)
}

#[no_mangle]
pub extern "C" fn NewPointMarker(order: OrderRef, pos: Point, size: Point) -> TargetRef {
    let target: PointMarker = new_target(Class::PointMarker, order);
    let [columns, rows] = footprint_of(order).map(i32::from);
    let (x, y) = (pos.x().get() as i32, pos.y().get() as i32);
    target.x1().set(x.wrapping_sub(columns));
    target.y1().set(y.wrapping_sub(rows));
    target.x2().set((size.x().get() as i32).wrapping_add(x));
    target.y2().set((size.y().get() as i32).wrapping_add(y));
    finish(target)
}
