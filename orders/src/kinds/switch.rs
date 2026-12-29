//! The orders that a unit carries out where it is: what it switches on and off, its stances, and its own end.
use crate::block::{def_can, flag, is_aircraft, mode, on, slot, trait2, unit_has};
use crate::effect::{self, state, Damage, ALL_WEAPONS};
use crate::event::{count_down, Text, Voice};
use crate::goal;
use crate::import::random_int;
use crate::list::Making;
use crate::otable::Kind;
use crate::run::{Outcome, Run};

pub fn activate(run: &Run) -> Outcome {
    set_active(run, true)
}

pub fn deactivate(run: &Run) -> Outcome {
    set_active(run, false)
}

fn set_active(run: &Run, on: bool) -> Outcome {
    if def_can(run.def, trait2::ON_OFFABLE) {
        effect::set_state(run.unit, state::ACTIVE, on);
    }
    Outcome::End
}

pub fn cloak_on(run: &Run) -> Outcome {
    if def_can(run.def, trait2::CAN_CLOAK) {
        effect::set_flags(run.unit, 0, flag::CLOAKED);
    }
    Outcome::End
}

pub fn cloak_off(run: &Run) -> Outcome {
    if def_can(run.def, trait2::CAN_CLOAK) {
        effect::set_flags(run.unit, flag::CLOAKED, 0);
    }
    Outcome::End
}

pub fn make_selectable(run: &Run) -> Outcome {
    effect::set_flags(run.unit, flag::BIT_15, flag::SELECTABLE);
    Outcome::End
}

/// `Order.ticks` is for how long.
pub fn paralyze(run: &Run) -> Outcome {
    const LONGEST: i32 = 1800;
    let duration = run.ticks();
    if duration == 0 {
        effect::set_state(run.unit, state::PARALYZED, false);
        return Outcome::End;
    }
    effect::claim(run.unit, ALL_WEAPONS);
    effect::clear_targets(run.unit);
    goal::release(run);
    effect::set_state(run.unit, state::PARALYZED, true);
    run.wake_in(duration.min(LONGEST));
    run.set_ticks(0);
    Outcome::Next
}

/// `Order.ticks` is the stance.
pub fn standing_fire_order(run: &Run) -> Outcome {
    let stance = run.ticks();
    effect::set_fire_order(run.unit, stance as u32);
    if matches!(stance, 0 | 1) {
        for weapon in 0..ALL_WEAPONS {
            if run.unit.weapon(weapon).flags().get() & slot::FREE != 0 {
                effect::clear_target(run.unit, weapon);
            }
        }
    }
    Outcome::End
}

/// `Order.ticks` is the stance.
pub fn standing_move_order(run: &Run) -> Outcome {
    effect::set_move_order(run.unit, run.ticks() as u32);
    Outcome::End
}

pub fn stop(run: &Run) -> Outcome {
    run.announce(Text::None);
    effect::clear_targets(run.unit);
    if mode(run.unit) == flag::IN_AIR && is_aircraft(run.def) {
        run.go_first(Making::new(Kind::VtolLandIfCan).at(run.unit.pos().get()));
    }
    Outcome::End
}

/// `Order.ticks` is not 0 for an end at once. `Order.radius` has the seconds left, with the mark that they were set.
pub fn self_destruct(run: &Run) -> Outcome {
    const COUNTING: u32 = 0xf000_0000;
    const DAMAGE: i32 = 30000;
    // `selfdestructcountdown` of the unit files.
    let countdown = run.def.flags2().get() >> 20 & 7;
    if run.radius() as u32 & COUNTING == 0 {
        run.set_radius((countdown | COUNTING) as i32);
    }
    let left = (run.radius() as u32 & !COUNTING) as i32;
    if run.ticks() != 0 || countdown == 0 {
        effect::damage(run.unit, run.unit, DAMAGE, Damage::SelfDestruct);
        return Outcome::End;
    }
    if run.is_on(on::DELETED) {
        if !unit_has(run.unit, flag::DYING) {
            run.speak(Voice::CancelDestruct, Text::None);
        }
        return Outcome::End;
    }
    if left > 0 {
        count_down(run.unit, left);
        run.set_radius(((left - 1) as u32 | COUNTING) as i32);
        run.wake_in(30);
    } else {
        count_down(run.unit, 0);
        let more = random_int(15);
        run.set_ticks(1);
        run.wake_in(more);
    }
    run.also_on(on::DELETED);
    Outcome::Next
}
