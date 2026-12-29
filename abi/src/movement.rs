//! The goals and targets of the movement module (`specs/movement.md`, section 3). Word 0 of each is the class word of its class.
use crate::{record, BlockRef, Order, Record, Unit};

record! {
    /// What every goal starts with.
    pub struct PathGoal: 12 {
        class: u32 = 0,
        target: BlockRef<OrderFx> = 4,
        owner: BlockRef<Unit> = 8,
    }

    pub struct AiSearchGoal: 101 {
        /// The route, `count` places in whole world units.
        points: [[i16; 2]; 20] = 12,
        count: i32 = 92,
        repath_claim_tick: u32 = 96,
        flags: u8 = 100,
    }

    pub struct PatrolGoal: 28 {
        points: [[i16; 2]; 3] = 12,
        count: i32 = 24,
    }

    /// A `PackedPosGoal`, and what a `LiteGoal` starts with.
    pub struct PackedGoal: 39 {
        pos: [i32; 3] = 12,
        vel: [i32; 3] = 24,
        heading: i16 = 36,
    }

    pub struct LiteGoal: 40 {
        net_dirty_flags: u8 = 39,
    }

    /// What every target starts with.
    pub struct OrderFx: 8 {
        class: u32 = 0,
        /// The order the target was built for.
        source: BlockRef<Order> = 4,
    }

    pub struct PathOrder: 54 {
        flags: u16 = 8,
        approach_radius: i16 = 10,
        altitude: i16 = 12,
        heading: i16 = 14,
        piece: i16 = 16,
        unit: BlockRef<Unit> = 18,
        pos: [i32; 3] = 38,
        follow_offset: i32 = 50,
    }

    /// The reference of a `PathOrder` to the unit it follows, which the units module keeps in a list of that unit.
    pub struct PathOrderAttach: 16 {
        class: u32 = 0,
        owner: BlockRef<Unit> = 4,
        /// The next reference to the same unit.
        next: BlockRef<PathOrderAttach> = 8,
        value: BlockRef<Order> = 12,
    }

    pub struct AirManeuverOrder: 44 {
        flags: u16 = 8,
        target: [i32; 3] = 10,
        other: [i32; 3] = 22,
        heading: u16 = 36,
        /// The unit the order moves, the layout's `self`.
        unit: BlockRef<Unit> = 40,
    }

    pub struct ApproachRadius: 20 {
        pos: [i16; 2] = 8,
        radius: i32 = 12,
        radius_sq: i32 = 16,
    }

    pub struct RingApproach: 28 {
        pos: [i16; 2] = 8,
        inner: i32 = 12,
        outer: i32 = 16,
        inner_sq: i32 = 20,
        outer_sq: i32 = 24,
    }

    pub struct PointMarker: 24 {
        x1: i32 = 8,
        x2: i32 = 12,
        y1: i32 = 16,
        y2: i32 = 20,
    }
}

const PATH_ORDER_REF: u32 = 22;

impl PathOrder {
    #[inline]
    pub fn attach(self) -> PathOrderAttach {
        // SAFETY: the reference lies in the record.
        unsafe { PathOrderAttach::at(self.addr().wrapping_add(PATH_ORDER_REF)) }
    }
}

macro_rules! starts_with {
    ($base:ident: $($record:ident),*) => {$(
        impl From<$record> for $base {
            #[inline]
            fn from(record: $record) -> Self {
                const { assert!($base::SIZE <= $record::SIZE) };
                // SAFETY: the record starts with the base.
                unsafe { $base::at(record.addr()) }
            }
        }
    )*};
}

starts_with!(PathGoal: AiSearchGoal, PatrolGoal, PackedGoal, LiteGoal);
starts_with!(PackedGoal: LiteGoal);
starts_with!(OrderFx: PathOrder, AirManeuverOrder, ApproachRadius, RingApproach, PointMarker);
