//! What a goal steers to: the five kinds of target, and what each answers (`specs/movement.md`, section 4, "Targets").
use crate::block::{cruise_height, follow, game, is_off_map, Class, Vec3};
use crate::effect::{self, Progress};
use crate::goal::Area;
use crate::import;
use crate::math::{angle_of_vector, hypot, rotate_point, scaled_cosine, scaled_sine};
use btm_abi::{AirManeuverOrder, ApproachRadius, OrderFx, PathOrder, PointMarker, Record, RingApproach, Unit};

#[derive(Clone, Copy)]
pub enum Target {
    Move(PathOrder),
    Air(AirManeuverOrder),
    Disc(ApproachRadius),
    Ring(RingApproach),
    Marker(PointMarker),
}

/// Of `PathOrder.flags`.
pub mod path {
    pub const FOLLOWS: u16 = 1;
    pub const KEEPS_OFFSET: u16 = 2;
    pub const MATCHES_HEADING: u16 = 4;
    pub const ALTITUDE_SET: u16 = 8;
    pub const RADIUS_SET: u16 = 0x10;
    pub const FIXED: u16 = 0x20;
    pub const HEADING_SET: u16 = 0x40;
    pub const STOPPED_FOLLOWING: u16 = 0x80;
}

/// Of `AirManeuverOrder.flags`.
const AIR_HEADING_SET: u16 = 1;

/// The highest a move target can be.
pub const MAX_HEIGHT: i32 = 0x1ff0000;

/// Where a target is. A target on the ground has no height.
pub struct Place {
    pub x: i32,
    pub y: Option<i32>,
    pub z: i32,
}

impl From<Vec3> for Place {
    fn from([x, y, z]: Vec3) -> Self {
        Place { x, y: Some(y), z }
    }
}

impl Target {
    /// The target of a record, or `None` for one that is freed, which has no class word.
    pub fn of(target: OrderFx) -> Option<Self> {
        let class = target.class().get();
        let is = |kind: Class| class == kind.word();
        let addr = target.addr();
        // SAFETY: a class word says which record it starts.
        unsafe {
            if is(Class::PathOrder) {
                Some(Target::Move(PathOrder::at(addr)))
            } else if is(Class::AirManeuverOrder) {
                Some(Target::Air(AirManeuverOrder::at(addr)))
            } else if is(Class::ApproachRadius) {
                Some(Target::Disc(ApproachRadius::at(addr)))
            } else if is(Class::RingApproach) {
                Some(Target::Ring(RingApproach::at(addr)))
            } else if is(Class::PointMarker) {
                Some(Target::Marker(PointMarker::at(addr)))
            } else {
                None
            }
        }
    }

    pub fn base(self) -> OrderFx {
        match self {
            Target::Move(target) => target.into(),
            Target::Air(target) => target.into(),
            Target::Disc(target) => target.into(),
            Target::Ring(target) => target.into(),
            Target::Marker(target) => target.into(),
        }
    }

    /// The number `TargetType` gives.
    pub fn kind(self) -> i32 {
        match self {
            Target::Move(_) => 2,
            Target::Air(_) => 3,
            Target::Disc(_) => 4,
            Target::Ring(_) => 5,
            Target::Marker(_) => 6,
        }
    }

    pub fn size(self) -> u32 {
        match self {
            Target::Move(_) => PathOrder::SIZE,
            Target::Air(_) => AirManeuverOrder::SIZE,
            Target::Disc(_) => ApproachRadius::SIZE,
            Target::Ring(_) => RingApproach::SIZE,
            Target::Marker(_) => PointMarker::SIZE,
        }
    }

    /// Where the target is now. A move target keeps the answer, and an air maneuver moves on.
    pub fn place(self) -> Option<Place> {
        match self {
            Target::Move(target) => move_place(target).map(Place::from),
            Target::Air(target) => Some(advance(target).into()),
            Target::Disc(target) => {
                let [x, z] = centre(target.pos().get(), source_unit(self)?.footprint().get());
                Some(Place { x, y: None, z })
            }
            Target::Ring(target) => {
                let unit = source_unit(self)?;
                let [x, z] = centre(target.pos().get(), unit.footprint().get());
                let [unit_x, _, unit_z] = unit.pos().get();
                let heading = heading_to([unit_x, unit_z], [x, z]) as i32;
                let radius = (target.inner().get().wrapping_add(target.outer().get()) / 2).wrapping_shl(16);
                let x = x.wrapping_add(scaled_sine(heading, radius));
                let z = z.wrapping_add(scaled_cosine(heading, radius));
                Some(Place { x, y: None, z })
            }
            Target::Marker(target) => {
                let footprint = source_unit(self)?.footprint().get();
                let middle = (target.x1().get().wrapping_add(target.x2().get()) / 2) as i16;
                // The last row, not the middle one (Q4).
                let [x, z] = centre([middle, target.y2().get() as i16], footprint);
                Some(Place { x, y: None, z })
            }
        }
    }

    pub fn contains(self, x: i32, y: i32) -> bool {
        let distance_sq = |pos: [i16; 2]| {
            let dx = x.wrapping_sub(pos[0] as i32);
            let dy = y.wrapping_sub(pos[1] as i32);
            dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
        };
        match self {
            Target::Disc(target) => distance_sq(target.pos().get()) <= cells_sq(target.radius().get()),
            Target::Ring(target) => {
                let distance = distance_sq(target.pos().get());
                distance >= cells_sq(target.inner().get()) && distance <= cells_sq(target.outer().get())
            }
            Target::Marker(target) => {
                let (x1, x2, y1, y2) = (target.x1().get(), target.x2().get(), target.y1().get(), target.y2().get());
                ((x == x1 || x == x2) && y1 <= y && y <= y2) || ((y == y1 || y == y2) && x1 <= x && x <= x2)
            }
            Target::Move(_) | Target::Air(_) => false,
        }
    }

    pub fn is_reached(self, unit: Unit) -> bool {
        match self {
            Target::Move(target) => is_move_reached(target, unit),
            Target::Air(target) => is_air_reached(target, unit),
            Target::Disc(_) | Target::Ring(_) | Target::Marker(_) => {
                let [x, y] = unit.cell().get();
                self.contains(x as i32, y as i32)
            }
        }
    }

    /// Whether the target stays after it is reached: it follows a unit.
    pub fn stays(self) -> bool {
        match self {
            Target::Move(target) => target.flags().get() & path::FOLLOWS != 0 && !target.attach().owner().get().is_null(),
            _ => false,
        }
    }

    pub fn wanted_heading(self) -> Option<i16> {
        match self {
            Target::Move(target) => {
                let flags = target.flags().get();
                let own = (flags & path::HEADING_SET != 0).then(|| target.heading().get());
                if flags & (path::MATCHES_HEADING | path::STOPPED_FOLLOWING) == 0 {
                    return own;
                }
                let Some(owner) = follow(target.attach().owner().get()) else { return own };
                if flags & path::KEEPS_OFFSET != 0 {
                    Some(heading_between(follow(target.unit().get())?.pos().get(), owner.pos().get()))
                } else {
                    own.or_else(|| Some(owner.heading().get()))
                }
            }
            Target::Air(target) => Some(heading_between(follow(target.unit().get())?.pos().get(), target.target().get())),
            _ => None,
        }
    }

    pub fn area(self) -> Area {
        match self {
            Target::Disc(target) => Area::circle(target.pos().get(), target.radius().get()),
            Target::Ring(target) => Area::ring(target.pos().get(), target.inner().get(), target.outer().get()),
            Target::Marker(target) => Area::outline(target.x1().get(), target.x2().get(), target.y1().get(), target.y2().get()),
            Target::Move(_) | Target::Air(_) => Area::default(),
        }
    }

    pub fn destroy(self) {
        if let Target::Move(target) = self {
            import::unit_ref_unlink(target.attach());
        }
        let target = self.base();
        // A goal may still refer to the record, and must not find a target there.
        // SAFETY: the record is `size` bytes of the block.
        unsafe { core::ptr::write_bytes(target.addr() as usize as *mut u8, 0, self.size() as usize) };
        import::free(target);
    }
}

/// Tells the order of a target how far it is.
pub fn report(target: OrderFx, progress: Progress) {
    let source = target.source().get();
    if let Some(order) = follow(source) {
        effect::order_flags(order.unit().get(), source, progress);
    }
}

fn source_unit(target: Target) -> Option<Unit> {
    follow(follow(target.base().source().get())?.unit().get())
}

/// The square of a distance in cells.
pub fn cells_sq(distance: i32) -> i32 {
    let cells = distance / 16;
    cells.wrapping_mul(cells)
}

/// The x and z of the centre of a footprint whose left top cell is `cell`.
pub fn centre(cell: [i16; 2], footprint: [i16; 2]) -> [i32; 2] {
    let along = |axis: usize| (cell[axis] as i32).wrapping_mul(2).wrapping_add(footprint[axis] as i32).wrapping_shl(19);
    [along(0), along(1)]
}

/// The left top cell of a footprint whose centre is at `x` and `z`.
pub fn cell_of(x: i32, z: i32, footprint: [i16; 2]) -> [i16; 2] {
    let along = |pos: i32, size: i16| (pos.wrapping_sub((size as i32).wrapping_mul(0x80000)).wrapping_add(0x80000) >> 20) as i16;
    [along(x, footprint[0]), along(z, footprint[1])]
}

/// The heading from the x and z `from` towards `to`.
pub fn heading_to(from: [i32; 2], to: [i32; 2]) -> i16 {
    angle_of_vector(from[0].wrapping_sub(to[0]), from[1].wrapping_sub(to[1])) as i16
}

pub fn heading_between(from: Vec3, to: Vec3) -> i16 {
    heading_to([from[0], from[2]], [to[0], to[2]])
}

/// The distance in x and z.
pub fn distance(a: Vec3, b: Vec3) -> f64 {
    hypot(a[0].wrapping_sub(b[0]) as f64, a[2].wrapping_sub(b[2]) as f64)
}

fn move_place(target: PathOrder) -> Option<Vec3> {
    let flags = target.flags().get();
    let pos = target.pos();
    if flags & path::FOLLOWS != 0 && flags & path::STOPPED_FOLLOWING == 0 {
        let owner = follow(target.attach().owner().get()).filter(|&owner| !is_off_map(owner))?;
        let [mut x, y, mut z] = import::piece_position(owner, target.piece().get() as i32);
        if flags & path::KEEPS_OFFSET != 0 {
            let mut heading = owner.heading().get();
            if flags & path::HEADING_SET != 0 {
                heading = heading.wrapping_add(target.heading().get());
            }
            let offset = target.follow_offset().get();
            x = x.wrapping_add(scaled_sine(heading as i32, offset));
            z = z.wrapping_add(scaled_cosine(heading as i32, offset));
        }
        let y = y.wrapping_add((target.altitude().get() as i32).wrapping_shl(16));
        pos.set([x, y.min(MAX_HEIGHT), z]);
    } else {
        let height = pos.item(1);
        if flags & path::ALTITUDE_SET == 0 {
            height.set(cruise_height(follow(target.unit().get())?));
        }
        height.update(|y| y.min(MAX_HEIGHT));
    }
    Some(pos.get())
}

/// Moves an air maneuver one step on, and returns where it was.
fn advance(target: AirManeuverOrder) -> Vec3 {
    let place = target.target().get();
    let [step_x, _, step_z] = target.other().get();
    target.target().set([place[0].wrapping_add(step_x), place[1], place[2].wrapping_add(step_z)]);
    let heading = angle_of_vector(step_x.wrapping_neg(), step_z.wrapping_neg()) as u16;
    let wanted = target.heading().get();
    if target.flags().get() & AIR_HEADING_SET != 0 && heading != wanted {
        let def = follow(target.unit().get()).and_then(|unit| follow(unit.def().get()));
        let limit = def.map_or(0, |def| def.turn_rate().get() as i32 >> 3);
        let delta = (wanted.wrapping_sub(heading) as i16 as i32).clamp(-limit, limit);
        let (x, z) = rotate_point(delta.wrapping_neg(), step_x, step_z);
        target.other().set([x, 0, z]);
    }
    place
}

fn is_move_reached(target: PathOrder, unit: Unit) -> bool {
    let Some(place) = move_place(target) else { return false };
    let flags = target.flags().get();
    let pos = unit.pos().get();
    let distance = distance(pos, place) as f32 * (1.0 / 65536.0);
    if flags & path::RADIUS_SET != 0 {
        return target.approach_radius().get() as f64 > distance as f64;
    }
    if distance as f64 > 0.5 {
        return false;
    }
    let owner = follow(target.attach().owner().get());
    if flags & path::FOLLOWS != 0 && owner.is_none() {
        return false;
    }
    if flags & path::MATCHES_HEADING != 0 && owner.is_none_or(|owner| unit.heading().get() != owner.heading().get()) {
        return false;
    }
    flags & path::ALTITUDE_SET == 0 || pos[1].wrapping_sub(place[1]).wrapping_abs() <= 0x10000
}

fn is_air_reached(target: AirManeuverOrder, unit: Unit) -> bool {
    let distance = distance(unit.pos().get(), target.target().get()) as f32 / 65536.0;
    if distance < 48.0 {
        return true;
    }
    if target.flags().get() & AIR_HEADING_SET == 0 {
        return false;
    }
    let [step_x, _, step_z] = target.other().get();
    // Not kept to 16 bits: a negative angle is no heading.
    angle_of_vector(step_x.wrapping_neg(), step_z.wrapping_neg()) == target.heading().get() as i32
}

/// The target that `SET_ALTITUDE` gives a height.
pub fn set_altitude(target: PathOrder, altitude: i32) {
    let flags = target.flags().get() | path::ALTITUDE_SET;
    target.flags().set(flags);
    target.altitude().set(altitude as i16);
    if flags & path::FIXED == 0 {
        return;
    }
    let sea = game().sea_level().get() as i32;
    let mut ground = import::ground_height(target.pos());
    if ground > sea {
        // Asked for twice (Q1).
        ground = import::ground_height(target.pos());
    } else {
        ground = sea;
    }
    target.pos().item(1).set(ground.wrapping_add(altitude).wrapping_shl(16).min(MAX_HEIGHT));
}
