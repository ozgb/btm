//! Steering: turning, accelerating, braking and climbing (`specs/movement.md`, section 4, `UpdateMotion`).
use crate::block::{game, is_aircraft, is_off_map, sea_level, Mode, Vec3};
use crate::effect;
use crate::goal::Goal;
use crate::math::{angle_of_vector, ftol, hypot, rotate_point, scaled_cosine, scaled_sine, sqrt};
use crate::target::{distance, heading_between};
use btm_abi::{PackedGoal, Unit, UnitDef, UnitMotion};

/// Of `UnitDef.flags1`: units that water does not slow down.
const FULL_SPEED_IN_WATER: u32 = 0x81000;

/// A step of 16 fractional bits as a number.
const FRACTION: f32 = 1.0 / 65536.0;
const FRACTION_64: f64 = 1.0 / 65536.0;

/// (a * b) >> 16 in 64 bits.
fn scale(a: i32, b: i32) -> i32 {
    ((a as i64 * b as i64) >> 16) as i32
}

/// (a << 16) / b in 64 bits; 0 for a zero divisor.
fn ratio(a: i32, b: i32) -> i32 {
    if b == 0 {
        0
    } else {
        (((a as i64) << 16) / b as i64) as i32
    }
}

/// The high half of the square of `a`.
fn square_high(a: i32) -> i32 {
    ((a as i64 * a as i64) >> 32) as i32
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0].wrapping_sub(b[0]), a[1].wrapping_sub(b[1]), a[2].wrapping_sub(b[2])]
}

/// A step of length `length` along a heading.
pub fn step(heading: i16, length: i32) -> Vec3 {
    let heading = heading as i32;
    [scaled_sine(heading, length).wrapping_neg(), 0, scaled_cosine(heading, length).wrapping_neg()]
}

pub fn steer(goal: Goal, unit: Unit, motion: UnitMotion, def: UnitDef) {
    match (is_aircraft(def), goal) {
        (true, Goal::Lite(goal)) => fly(goal.into(), unit, motion, def),
        (true, Goal::Packed(goal)) => fly(goal, unit, motion, def),
        (false, Goal::Search(_) | Goal::Patrol(_)) => drive(goal, unit, motion, def),
        _ => {}
    }
}

fn turn_by(motion: UnitMotion, unit: Unit, delta: i16, def: UnitDef) {
    let limit = def.turn_rate().get() as i32;
    let turn = (delta as i32).clamp(-limit, limit) as i16;
    motion.turn().set(turn);
    if delta != 0 {
        effect::turn(unit, turn);
    }
}

/// How much of its full speed a unit keeps on a slope, in percent.
fn slope_percent(pitch: i16) -> i32 {
    match pitch >> 11 {
        ..=-5 => 25,
        -4 => 55,
        -3 => 70,
        -2 => 85,
        -1 | 0 => 100,
        1 => 75,
        2 => 50,
        3 => 25,
        4 => 20,
        5.. => 15,
    }
}

/// Changes the speed, and makes the velocity that speed along the heading.
fn push(motion: UnitMotion, unit: Unit, def: UnitDef, change: i32) {
    let speed = motion.speed().get().wrapping_add(change).max(0);
    let percent = slope_percent(unit.pitch().get()) << 16;
    let mut cap = ((scale(percent, def.max_velocity().get()) as i64) << 16) / 0x640000;
    let height = unit.pos().item(1).get() >> 16;
    if height < sea_level() && def.flags1().get() & FULL_SPEED_IN_WATER == 0 {
        cap = (cap as i32 as i64 * 0x8000) >> 16;
    }
    let speed = speed.min(cap as i32);
    motion.speed().set(speed);
    motion.velocity().set(step(unit.heading().get(), speed));
}

fn drive(goal: Goal, unit: Unit, motion: UnitMotion, def: UnitDef) {
    /// How near to a waypoint a unit steers to it, and not to the line to it.
    const NEAR: i32 = 5242880;
    let brake = def.brake_rate().get();
    if !goal.has_route() {
        motion.turn().set(0);
        push(motion, unit, def, brake.wrapping_neg());
        return;
    }
    let [start, mut next, after] = goal.waypoints();
    let pos = unit.pos().get();
    let left = ftol(distance(next, pos));
    if left > NEAR {
        let line = sub(next, start);
        let length = ftol(distance(next, start));
        if length >= 0x10000 {
            let back = left.wrapping_sub(NEAR).min(length);
            for axis in [0, 2] {
                next[axis] = next[axis].wrapping_sub(scale(ratio(line[axis], length), back));
            }
        }
    }
    let distance_high = |point: Vec3| {
        let [dx, _, dz] = sub(point, pos);
        square_high(dx).wrapping_add(square_high(dz))
    };
    let delta = heading_between(pos, next).wrapping_sub(unit.heading().get());
    let turn_rate = def.turn_rate().get();
    turn_by(motion, unit, delta, def);
    let speed = motion.speed().get();
    // How far the unit goes while it turns, and while it stops.
    let turning = if turn_rate == 0 { 0 } else { ((delta as i64).abs() * speed as i64 / turn_rate as i64) as i32 };
    let stopping = ratio(scale(speed, speed), brake.wrapping_mul(2));
    let has_room = distance_high(next) > square_high(turning).wrapping_mul(4) && distance_high(after) > square_high(stopping);
    let change = if has_room { def.acceleration().get() } else { brake.wrapping_neg() };
    push(motion, unit, def, change);
}

/// Leans an aircraft by its acceleration.
pub fn tilt(unit: Unit, motion: UnitMotion, def: UnitDef, acceleration: Vec3) {
    let old = motion.p2().get();
    let smoothed = |axis: usize| scale(old[axis], 0xf333).wrapping_add(acceleration[axis]);
    let p2 = [smoothed(0), smoothed(1), smoothed(2)];
    motion.p2().set(p2);
    let (x, _) = rotate_point(unit.heading().get() as i32, p2[0], p2[2]);
    let gravity = (((game().gravity().get() as i64) << 16) / 0xccd) as i32;
    // The pitch is by the same x as the bank (Q5).
    let angle = |by: i32| angle_of_vector(scale(by, x.wrapping_neg()), gravity) as i16;
    effect::tilt(unit, angle(def.bank_scale().get()), angle(def.pitch_scale().get()));
}

pub fn stop(motion: UnitMotion) {
    motion.velocity().set([0; 3]);
    motion.speed().set(0);
}

fn fly(goal: PackedGoal, unit: Unit, motion: UnitMotion, def: UnitDef) {
    if Mode::of(motion) != Mode::FLYING {
        stop(motion);
        motion.turn().set(0);
        return;
    }
    let old = motion.velocity().get();
    let mut velocity = with_drag(old, unit, def);
    let ahead = sub(unit.pos().get(), goal.pos().get());
    let drift = sub(velocity, goal.vel().get());
    if !is_off_map(unit) {
        velocity[1] = climb(ahead[1], motion.speed().get());
    }
    motion.velocity().set(velocity);
    turn_by(motion, unit, goal.heading().get().wrapping_sub(unit.heading().get()), def);
    let [x, z] = correction(ahead, drift, def);
    velocity[0] = velocity[0].wrapping_add(x);
    velocity[2] = velocity[2].wrapping_add(z);
    let [x, y, z] = velocity.map(|axis| axis as f64);
    motion.speed().set(ftol(sqrt((x * x + y * y) + z * z)));
    motion.velocity().set(velocity);
    tilt(unit, motion, def, sub(velocity, old));
}

/// A velocity slowed by the drag, and by more above the full speed.
fn with_drag(velocity: Vec3, unit: Unit, def: UnitDef) -> Vec3 {
    let kept = 0x10000i32.wrapping_sub(ratio(def.acceleration().get(), def.max_velocity().get()));
    let [mut x, y, mut z] = [scale(velocity[0], kept), scale(velocity[1], kept), scale(velocity[2], kept)];
    let speed = hypot(x as f64, z as f64) as f32 * FRACTION;
    let cap = def.brake_rate().get() as f32 * FRACTION;
    if speed > cap {
        let part = ftol((cap as f64 / speed as f64) * 65536.0);
        let [step_x, _, step_z] = step(unit.heading().get(), ftol((speed as f64 - cap as f64) * 65536.0));
        x = scale(x, part).wrapping_add(step_x);
        z = scale(z, part).wrapping_add(step_z);
    }
    [x, y, z]
}

/// The vertical speed of an aircraft `above` its goal, by its speed of the last tick.
fn climb(above: i32, speed: i32) -> i32 {
    let limit = if speed < 0x40000 { 0x10000 } else { speed >> 2 };
    above.clamp(-limit, limit).wrapping_neg()
}

/// What steers the velocity to the goal in x and z, at most the acceleration.
fn correction(ahead: Vec3, drift: Vec3, def: UnitDef) -> [i32; 2] {
    let acceleration = (def.acceleration().get() as f32 * FRACTION) as f64;
    let mut distance = hypot(ahead[0] as f64, ahead[2] as f64) * FRACTION_64;
    if distance < 8.0 {
        distance = 8.0;
    }
    let pull = -sqrt((2.0 * acceleration) / distance);
    let along = |axis: usize| (ahead[axis] as f64 * pull) * FRACTION_64 - drift[axis] as f64 * FRACTION_64;
    let (x, z) = (along(0), along(2));
    let size = hypot(x, z);
    let (mut step_x, mut step_z) = (x as f32 as f64, z as f32 as f64);
    if size > acceleration {
        step_x *= acceleration / size;
        // Only the z is rounded (Q8).
        step_z = (step_z * (acceleration / size)) as f32 as f64;
    }
    [ftol(step_x * 65536.0), ftol(step_z * 65536.0)]
}
