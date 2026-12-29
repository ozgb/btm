//! The piece animation step (`specs/scripts.md`, section 4, `RunScripts`).
use crate::block::{follow, records};
use crate::data::ScriptData;
use crate::model::{set_rotation, set_translation};
use btm_abi::{Field, ModelPiece, ModelState, PieceMotion, UnitScript};

/// Moves the pieces of a script by `elapsed` ticks.
pub fn animate(script: UnitScript, elapsed: i32) {
    if elapsed == 0 || script.changed().get() == 0 {
        return;
    }
    script.changed().set(0);
    let (Some(data), Some(state)) = (ScriptData::new(script.data().get()), follow(script.state().get())) else {
        return;
    };
    let motions = records(script.pieces().get());
    for index in 0..data.piece_count().get() {
        let motion = motions.nth(index as u32);
        if motion.active().get() == 0 {
            continue;
        }
        motion.active().set(0);
        let piece = state.piece(index);
        for axis in 0..3 {
            Axis { state, piece, motion, axis }.step(elapsed);
        }
        if motion.active().get() != 0 {
            script.changed().set(1);
        }
    }
}

/// An axis of a piece.
struct Axis {
    state: ModelState,
    piece: ModelPiece,
    motion: PieceMotion,
    axis: usize,
}

impl Axis {
    #[inline(always)]
    fn step(&self, elapsed: i32) {
        self.shift(elapsed);
        self.accelerate();
        self.turn(elapsed);
    }

    /// The value for this axis in a field of the motion.
    #[inline(always)]
    fn of(&self, field: Field<[i32; 3]>) -> Field<i32> {
        field.item(self.axis)
    }

    #[inline(always)]
    fn shift(&self, elapsed: i32) {
        let speed = self.of(self.motion.move_speed());
        let step = speed.get();
        if step == 0 {
            return;
        }
        let to = self.of(self.motion.move_to()).get();
        let place = self.piece.translation().item(self.axis).get().wrapping_add(elapsed.wrapping_mul(step));
        let reached = reaches(step, place, to);
        if reached {
            speed.set(0);
        } else {
            self.motion.active().set(1);
        }
        set_translation(self.state, self.piece, self.axis as u32, if reached { to } else { place });
    }

    #[inline(always)]
    fn accelerate(&self) {
        let acceleration = self.of(self.motion.acceleration());
        let gain = acceleration.get();
        if gain == 0 {
            return;
        }
        let turn_speed = self.of(self.motion.turn_speed());
        let speed = turn_speed.get().wrapping_add(gain);
        let spin = self.of(self.motion.spin()).get();
        let reached = reaches(gain, speed, spin);
        if reached {
            acceleration.set(0);
        }
        turn_speed.set(if reached { spin } else { speed });
    }

    #[inline(always)]
    fn turn(&self, elapsed: i32) {
        const SPINS: i32 = -1;
        const CIRCLE: i32 = 0x10000;
        let speed = self.of(self.motion.turn_speed());
        let turn_speed = speed.get();
        if turn_speed == 0 {
            return;
        }
        let angle = self.piece.rotation().item(self.axis).get() as i16 as i32;
        let step = elapsed.wrapping_mul(turn_speed);
        let to = self.of(self.motion.turn_to()).get();
        let reached = to != SPINS
            && if turn_speed > 0 {
                to.wrapping_sub(angle).wrapping_add(CIRCLE) % CIRCLE <= step
            } else {
                angle.wrapping_sub(to).wrapping_add(CIRCLE) % CIRCLE <= step.wrapping_neg()
            };
        if reached {
            speed.set(0);
        } else {
            self.motion.active().set(1);
        }
        let angle = if reached { to } else { angle.wrapping_add(step) };
        set_rotation(self.state, self.piece, self.axis as u32, angle as u16);
    }
}

/// Whether `value`, which changes in the direction of `step`, has come to `end` or past it.
#[inline(always)]
fn reaches(step: i32, value: i32, end: i32) -> bool {
    if step > 0 {
        value >= end
    } else {
        value <= end
    }
}
