//! `BuildTimer`: the factories, and the buildings that make metal of energy.
use super::{squad_of, wait};
use crate::block::{def, flag, follow, has, is_live};
use crate::import::{build_queued, random};
use crate::vector::units;
use crate::{build, effect, squad};
use btm_abi::{Player, PlayerAi, SquadTimer, Unit};

pub fn run(player: Player, ai: PlayerAi, timer: SquadTimer) {
    wait(timer, 30);
    let squad = squad_of(timer);
    for place in 0..squad::size(squad) {
        if let Some(unit) = follow(units(squad).values().nth(place).get()) {
            run_unit(player, ai, unit);
        }
    }
}

fn run_unit(player: Player, ai: PlayerAi, unit: Unit) {
    let flags = unit.flags().get();
    if !has(flags, flag::IMMOBILE) || !is_live(flags) {
        return;
    }
    let def = def(unit);
    if def.makes_metal().get() != 0 {
        switch(player, unit);
    } else if def.build_count().get() != 0 && unit.list().get().is_null() {
        if let Some(unit_type) = build::choice(player, ai, unit) {
            effect::queue_build(unit, unit_type);
            build_queued(unit.player_index().get());
        }
    }
}

/// Has a unit make metal while there is much more energy than metal.
fn switch(player: Player, unit: Unit) {
    if player.metal().get() * 2.0 >= player.energy().get() {
        effect::switch(unit, false);
    } else if player.energy_income().get() - player.energy_usage().get() > 0.0 && random(5) != 0 {
        effect::switch(unit, true);
    }
}
