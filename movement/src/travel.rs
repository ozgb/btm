//! Moving a unit by its velocity, and the scripts that show it (`specs/movement.md`, section 4, "Moving" and "Move rate").
use crate::block::{follow, game, is_blocked, sea_level, Mode, BLOCKED};
use crate::effect::{self, Script};
use crate::import;
use crate::steer::{step, stop};
use crate::target::{cell_of, centre};
use crate::traffic;
use btm_abi::{Player, Unit, UnitDef, UnitMotion};

/// Of `UnitDef.flags1`: a unit that is carried no lower than the water line.
const STAYS_AFLOAT: u32 = 1 << 19;

/// The most a blocked unit strays from the centre of its cell.
const STRAY: i32 = 0x7ffff;

pub fn travel(unit: Unit, motion: UnitMotion, def: UnitDef) {
    match follow(unit.carrier().get()) {
        Some(carrier) => ride(unit, motion, def, carrier),
        None => go(unit, motion, def),
    }
}

/// Puts a unit where its carrier holds it.
fn ride(unit: Unit, motion: UnitMotion, def: UnitDef, carrier: Unit) {
    let mode = Mode::of(motion);
    let piece = unit.transport_piece().get() as i32;
    let mut pos = import::piece_position(carrier, piece);
    if def.flags1().get() & STAYS_AFLOAT != 0 {
        let floor = sea_level().wrapping_sub(def.draft().get() as i32) as i16;
        pos[1] = pos[1].max((floor as i32) << 16);
    }
    effect::set_position(unit, pos, mode);
    effect::angles(unit, import::piece_angles(carrier, piece));
    match follow(carrier.motion().get()) {
        Some(carrier) => {
            motion.velocity().set(carrier.velocity().get());
            motion.speed().set(carrier.speed().get());
        }
        None => stop(motion),
    }
    effect::moved(unit, false);
}

/// Whether the units of a player ask the map before they change cell.
fn checks_map(player: Player) -> bool {
    player.active().get() != 0 && matches!(player.controller().get(), 1 | 2)
}

fn go(unit: Unit, motion: UnitMotion, def: UnitDef) {
    let mode = Mode::of(motion);
    let same_mode = mode == Mode::of_unit(unit);
    let old = unit.pos().get();
    let velocity = motion.velocity().get();
    let mut pos = [old[0].wrapping_add(velocity[0]), old[1].wrapping_add(velocity[1]), old[2].wrapping_add(velocity[2])];
    if pos == old && same_mode {
        return;
    }
    motion.last_move_tick().set(game().ticks().get());
    let footprint = unit.footprint().get();
    let cell = cell_of(pos[0], pos[2], footprint);
    let old_cell = unit.cell().get();
    if cell == old_cell && same_mode {
        return effect::move_to(unit, pos);
    }
    let gets_past = traffic::is_on(def);
    let mut slid = None;
    if follow(unit.player().get()).is_some_and(checks_map) {
        let mut fits = import::can_place(def, unit.id().get() as i32, &cell, mode.get() as i32) != 0;
        if !fits && gets_past {
            fits = traffic::passes(unit, motion, def, cell);
            if !fits {
                slid = traffic::slide(unit, def, cell);
                fits = slid.is_some();
            }
        }
        motion.flags().update(|flags| if fits { flags & !BLOCKED } else { flags | BLOCKED });
    }
    let [x, z] = centre(old_cell, footprint);
    // Not `clamp`: the bounds wrap at 32 bits and may cross, which `clamp` makes a panic.
    let keep_in = |along: i32, middle: i32| along.max(middle.wrapping_sub(STRAY)).min(middle.wrapping_add(STRAY));
    if !is_blocked(motion) {
        if gets_past {
            traffic::moved_on(motion);
        }
        if let Some(slid) = slid {
            if slid[0] == old_cell[0] {
                pos[0] = keep_in(pos[0], x);
            } else {
                pos[2] = keep_in(pos[2], z);
            }
        }
        return effect::change_cell(unit, pos, slid.unwrap_or(cell), mode);
    }
    if gets_past {
        traffic::hold_up(unit, motion, cell);
    }
    pos[0] = keep_in(pos[0], x);
    pos[2] = keep_in(pos[2], z);
    let half = def.max_velocity().get() / 2;
    if motion.speed().get() > half {
        motion.speed().set(half);
        motion.velocity().set(step(unit.heading().get(), half));
    }
    effect::move_to(unit, pos);
}

/// Starts the scripts of a unit whose move rate changes.
pub fn update_rate(unit: Unit, motion: UnitMotion, def: UnitDef) {
    let speed = motion.speed().get();
    let still = is_blocked(motion) || !unit.carrier().get().is_null() || (speed == 0 && motion.turn().get() == 0);
    let rate = if still {
        0
    } else if speed <= def.move_rate_1().get() {
        1
    } else if speed > def.move_rate_2().get() {
        3
    } else {
        2
    };
    let old = (unit.flags().get() >> 2 & 3) as i32;
    if rate == old {
        return;
    }
    if rate == 0 {
        effect::start_script(unit, Script::StopMoving);
    } else {
        if old == 0 {
            effect::start_script(unit, Script::StartMoving);
        }
        effect::start_script(unit, Script::MoveRate(rate));
    }
    effect::move_rate(unit, rate);
}
