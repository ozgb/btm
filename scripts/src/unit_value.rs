//! The values of a unit that a script reads by number (`specs/scripts.md`, section 4, "Unit values").
use crate::block::{follow, game};
use crate::import::ground_height;
use crate::math::{angle_of_vector, ftol, hypot, percent_left, TrigCache};
use crate::model::piece_position;
use btm_abi::Unit;

const ALIVE: u32 = 0x1000_0000;

mod number {
    pub const ACTIVATE_BIT_0: i32 = 1;
    pub const FLAG_BITS_18: i32 = 2;
    pub const FLAG_BITS_20: i32 = 3;
    pub const HEALTH_PERCENT: i32 = 4;
    pub const COB_BIT_0: i32 = 5;
    pub const COB_BIT_1: i32 = 6;
    pub const PIECE_XZ: i32 = 7;
    pub const PIECE_Y: i32 = 8;
    pub const UNIT_XZ: i32 = 9;
    pub const UNIT_Y: i32 = 10;
    pub const UNIT_MODEL_TOP: i32 = 11;
    pub const ANGLE_TO_XZ: i32 = 12;
    pub const LENGTH_OF_XZ: i32 = 13;
    pub const ANGLE: i32 = 14;
    pub const LENGTH: i32 = 15;
    pub const GROUND_HEIGHT: i32 = 16;
    pub const PERCENT_LEFT: i32 = 17;
    pub const COB_BIT_2: i32 = 18;
    pub const COB_BIT_3: i32 = 19;
    pub const ACTIVATE_BIT_1: i32 = 20;
}

/// The unit of a number, alive. A script's number counts by its low 16 bits, and 0 is no unit.
pub fn living(number: i32) -> Option<Unit> {
    let number = number as u32 & 0xffff;
    let unit = if number == 0 { None } else { follow(game().units().get().nth(number)) };
    unit.filter(|unit| unit.flags().get() & ALIVE != 0)
}

/// An x and a z packed in a word, by their whole parts.
fn pack(x: i32, z: i32) -> i32 {
    (x & !0xffff).wrapping_add(z >> 16)
}

/// The x and the z of a packed word. A negative z has borrowed from the x.
fn unpack(packed: i32) -> (i32, i32) {
    let z = packed << 16;
    let x = packed & !0xffff;
    (if z < 0 { x.wrapping_add(0x10000) } else { x }, z)
}

/// Unit value `number`. A feature's script has no unit, and a value of its own unit is then 0.
pub fn read(unit: Option<Unit>, number: i32, args: [i32; 4], trig: &mut TrigCache) -> i32 {
    let [a, b, ..] = args;
    match number {
        number::ACTIVATE_BIT_0..=number::PIECE_Y | number::PERCENT_LEFT..=number::ACTIVATE_BIT_1 => {
            unit.map_or(0, |unit| own(unit, number, a, trig))
        }
        number::UNIT_XZ => living(a).map_or(0, |unit| {
            let [x, _, z] = unit.pos().get();
            pack(x, z)
        }),
        number::UNIT_Y => living(a).map_or(0, |unit| unit.pos().get()[1]),
        number::UNIT_MODEL_TOP => living(a).and_then(|unit| follow(unit.def().get())).map_or(0, |def| def.model_max_y().get()),
        number::ANGLE_TO_XZ => {
            let (x, z) = unpack(a);
            let heading = unit.map_or(0, |unit| unit.heading().get() as i32);
            angle_of_vector(x, z).wrapping_sub(heading) & 0xffff
        }
        number::LENGTH_OF_XZ => {
            let (x, z) = unpack(a);
            ftol(hypot(x as f64, z as f64))
        }
        number::ANGLE => angle_of_vector(a, b) & 0xffff,
        number::LENGTH => ftol(hypot(a as f64, b as f64)),
        number::GROUND_HEIGHT => {
            let (x, z) = unpack(a);
            ground_height(&[x, 0, z]) << 16
        }
        #[cfg(feature = "mods")]
        _ => crate::values::value(unit, number, a, b).unwrap_or_else(|| crate::hooks::cob_get_value(unit, number, args)),
        #[cfg(not(feature = "mods"))]
        _ => 0,
    }
}

fn own(unit: Unit, number: i32, a: i32, trig: &mut TrigCache) -> i32 {
    let activate = |bit: u32| (unit.activate_flags().get() >> bit & 1) as i32;
    let cob = |bit: u32| (unit.cob_state_flags().get() >> bit & 1) as i32;
    let order = |shift: u32| (unit.flags().get() >> shift & 3) as i32;
    match number {
        number::ACTIVATE_BIT_0 => activate(0),
        number::FLAG_BITS_18 => order(18),
        number::FLAG_BITS_20 => order(20),
        number::HEALTH_PERCENT => {
            let health = (unit.health().get() as i32).wrapping_mul(100) as u32;
            follow(unit.def().get()).and_then(|def| health.checked_div(def.max_health().get())).unwrap_or(0) as i32
        }
        number::COB_BIT_0 => cob(0),
        number::COB_BIT_1 => cob(1),
        number::PIECE_XZ => {
            let [x, _, z] = piece_position(unit, a, trig);
            pack(x, z)
        }
        number::PIECE_Y => piece_position(unit, a, trig)[1],
        number::PERCENT_LEFT => percent_left(unit.build_left().get()),
        number::COB_BIT_2 => cob(2),
        number::COB_BIT_3 => cob(3),
        number::ACTIVATE_BIT_1 => activate(1),
        _ => 0,
    }
}
