//! `ScoutTimer`: the squad of the units that build and move, the commander among them.
use super::{squad_of, wait};
use crate::block::{def, follow, game, has, ticks, trait2, Vec3};
use crate::effect::{Command, Queue};
use crate::import::{random, Mode};
use crate::math::{direction, length, minus, plus, resized, units};
use crate::{build, hooks, place, squad};
use btm_abi::{Player, PlayerAi, SquadManager, SquadTimer, Unit};

/// Bits of `Order.flags_42`.
mod mark {
    pub const BIT_3: u32 = 8;
    /// The order gives way to another.
    pub const BIT_14: u32 = 0x4000;
}

/// 640 world units.
const FAR: i32 = 0x280_0000;
/// 320 world units.
const NEAR: i32 = 0x140_0000;
/// 16 world units.
const THERE: i32 = 0x10_0000;

/// Whether the unit has a first order with these marks, or `None` when it has no order.
fn first_order_has(unit: Unit, marks: u32) -> Option<bool> {
    follow(unit.list().get()).map(|order| has(order.flags_42().get(), marks))
}

fn is_commander(unit: Unit) -> bool {
    has(def(unit).flags2().get(), trait2::CAPTURE)
}

pub fn run(player: Player, ai: PlayerAi, manager: SquadManager, timer: SquadTimer) {
    wait(timer, 90);
    let squad = squad_of(timer);
    let mut base = ai.centre().get();
    let count = squad::size(squad);
    // The commander builds below this many units that build: one answer for both passes.
    let limit = hooks::builder_limit(player, ai.builders().get());
    for place in 0..count {
        let unit = squad::unit(squad, place);
        if def(unit).build_count().get() == 0 {
            continue;
        }
        let commands = is_commander(unit);
        if commands && !(ai.builders().get() < limit && ticks() >= manager.next_action().get()) {
            continue;
        }
        if first_order_has(unit, mark::BIT_3) != Some(true) {
            build(player, ai, unit, commands.then_some(&mut base));
        }
    }
    for place in 0..count {
        let unit = squad::unit(squad, place);
        let commands = is_commander(unit);
        if first_order_has(unit, mark::BIT_14) == Some(false) || (commands && ai.builders().get() < limit) {
            continue;
        }
        if commands {
            base[1] = unit.pos().item(1).get();
            circle(unit, base);
        } else {
            approach(unit, base);
        }
    }
}

/// Has a unit build what it chooses. The commander comes with its base, near which it builds and whose height becomes that of the place it
/// tried (quirk Q2).
fn build(player: Player, ai: PlayerAi, unit: Unit, base: Option<&mut Vec3>) {
    let Some(unit_type) = build::choice(player, ai, unit) else { return };
    let pos = place::find(ai, unit.pos().get(), unit_type);
    if let Some(base) = base {
        base[1] = 0;
        let game = game();
        let bound = units(game.map_width().get().wrapping_add(game.map_height().get()) / 3);
        if pos.is_some_and(|pos| length(minus(pos, *base)) > bound) {
            return;
        }
    }
    if let Some(pos) = pos {
        Command { params: [unit_type as i32, 1], ..Command::at(Mode::Build, Queue::Replace, pos) }.give(unit);
    }
}

/// Sends a commander across the base, and then has it patrol there.
fn circle(unit: Unit, base: Vec3) {
    let way = minus(base, unit.pos().get());
    let step = if length(way) > FAR { direction(random(0x10000), FAR) } else { way };
    Command::at(Mode::Move, Queue::Replace, plus(base, step)).give(unit);
    Command::at(Mode::Patrol, Queue::Behind, base).give(unit);
}

/// Has a unit patrol to the base, or past it when it is near.
fn approach(unit: Unit, base: Vec3) {
    let pos = unit.pos().get();
    let way = minus(base, pos);
    let length = length(way);
    let target = if length >= NEAR {
        base
    } else if length < THERE {
        plus(pos, direction(random(0x10000), NEAR))
    } else {
        plus(pos, resized(way, length, NEAR))
    };
    Command::at(Mode::Patrol, Queue::Replace, target).give(unit);
}
