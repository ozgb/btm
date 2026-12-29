//! The effect command of a script's EMIT_SFX (`specs/scripts.md`, section 4), and the sim events it records.
use crate::block::{array, follow, game, Vec3};
use crate::import::{is_unit_visible, record_event};
use crate::math::TrigCache;
use crate::model::{piece_of, update};
use btm_abi::{PlayerId, Unit};

const THRUST_PARTICLES: u32 = 6;
const WAKE_PARTICLES: u32 = 7;
const BUBBLES: u32 = 8;
const WHITE_SMOKE: u32 = 28;
const BLACK_SMOKE: u32 = 29;

#[repr(C)]
struct Thrust {
    from: Vec3,
    to: Vec3,
    period: i32,
    lifetime: i32,
    list: i32,
}

/// The arguments of a wake, and of bubbles.
#[repr(C)]
struct Trail {
    from: Vec3,
    to: Vec3,
    period: i32,
    list: i32,
}

#[repr(C)]
struct Smoke {
    at: Vec3,
    list: i32,
}

/// Records what the effect `effect` of a piece shows, when the player who watches sees the unit.
pub fn emit(unit: Unit, piece: i32, effect: i32, trig: &mut TrigCache) {
    // Between people the logic runs with nobody viewed, and the host then answers that the unit is visible: the pose below must be the
    // same on every machine.
    let viewer = PlayerId::new(game().viewed_player().get() as i32).map_or(game().no_player(), |viewer| game().player(viewer));
    if is_unit_visible(viewer, unit) == 0 {
        return;
    }
    update(unit, trig);
    let Some(piece) = follow(unit.state().get()).and_then(|state| piece_of(state, piece)) else {
        return;
    };
    let [x, y, z] = unit.pos().get();
    let place = |from_unit: Vec3| [x.wrapping_add(from_unit[0]), y.wrapping_add(from_unit[1]), z.wrapping_sub(from_unit[2])];
    let vertex = |index: u32| place(array(piece.points().get()).nth(index).get());
    let offset = || place(piece.offset().get());
    match effect {
        0 | 1 => {
            record_event(THRUST_PARTICLES, &Thrust { from: vertex(0), to: vertex(1), period: 1, lifetime: 6 + effect, list: 7 });
        }
        2..=5 => {
            let (from, to) = if effect < 4 { (0, 1) } else { (1, 0) };
            let period = if effect % 2 == 0 { 16 } else { 8 };
            record_event(WAKE_PARTICLES, &Trail { from: vertex(from), to: vertex(to), period, list: 2 });
        }
        0x101 | 0x102 => {
            let kind = if effect == 0x101 { WHITE_SMOKE } else { BLACK_SMOKE };
            record_event(kind, &Smoke { at: offset(), list: 9 });
        }
        0x103 => {
            let from = offset();
            let surface = (game().sea_level().get() as i32) << 16;
            record_event(BUBBLES, &Trail { from, to: [from[0], surface, from[2]], period: 8, list: 7 });
        }
        _ => {}
    }
}
