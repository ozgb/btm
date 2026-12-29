//! `SquadScoutTimer`: a squad that patrols around the base, or along the edges of the map.
use super::{squad_of, wait};
use crate::block::{game, Vec3};
use crate::effect::{Command, Queue};
use crate::import::{random, Mode};
use crate::math::{units, whole};
use crate::squad;
use btm_abi::{Player, PlayerAi, SquadTimer};

pub fn run(player: Player, ai: PlayerAi, timer: SquadTimer) {
    const LARGE: u32 = 5;
    let time = random(900) as u32;
    wait(timer, time.wrapping_add(30));
    let squad = squad_of(timer);
    let base = ai.centre().get();
    let (width, height) = (game().base_x().get(), game().base_y().get());
    if squad::size(squad) >= LARGE {
        squad::command(player, squad, &Command::at(Mode::Patrol, Queue::Replace, edge(width, height)));
        return;
    }
    if whole(base[0]) == 0 && whole(base[2]) == 0 {
        // Without an enemy the squad gets no order (quirk Q1).
        if let Some(enemy) = squad::middle(squad).and_then(|pos| squad::nearest_enemy(player, pos)) {
            squad::command(player, squad, &Command::at(Mode::Patrol, Queue::Behind, enemy.pos().get()));
        }
        return;
    }
    for leg in 0..random(2) + 2 {
        let around = |coordinate: i32, range: i32| coordinate.wrapping_add(units(random(range) - range / 2));
        let x = around(base[0], width / 8);
        let pos = [x, base[1], around(base[2], height / 8)];
        let (mode, queue) = if leg == 0 { (Mode::Move, Queue::Replace) } else { (Mode::Patrol, Queue::Behind) };
        squad::command(player, squad, &Command::at(mode, queue, pos));
    }
}

/// A place on an edge of the map.
fn edge(width: i32, height: i32) -> Vec3 {
    let side = |size: i32| if random(2) == 0 { units(size.wrapping_sub(1)) } else { 0 };
    if random(2) != 0 {
        let x = units(random(width));
        [x, 0, side(height)]
    } else {
        let x = side(width);
        [x, 0, units(random(height))]
    }
}
