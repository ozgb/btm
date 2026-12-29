//! The assignment pass: has the player's units act on their own, and puts those without a squad in one.
use crate::block::{def, flag, has, trait1, trait2, units_of};
use crate::timer::{BUILD, COMMANDER, ESCORT, PLAIN, SCOUT, SEA_ESCORT};
use crate::{effect, hooks, squad};
use btm_abi::{Player, UnitDef};

pub fn run(player: Player) {
    const MANEUVER: i32 = 1;
    const ROAM: i32 = 2;
    for unit in units_of(player) {
        let flags = unit.flags().get();
        if !has(flags, flag::SELECTABLE) {
            continue;
        }
        let def = def(unit);
        let flags1 = def.flags1().get();
        effect::set_states(unit, if has(def.flags2().get(), trait2::CAPTURE) { MANEUVER } else { ROAM });
        hooks::stockpile(player, unit);
        if unit.group().get() == 0 {
            if let Some(squad) = squad_for(def, flags, flags1) {
                squad::change(unit, squad as i32);
            }
        }
    }
}

/// The squad for a unit of these flags.
fn squad_for(def: UnitDef, flags: u32, flags1: u32) -> Option<u32> {
    let armed = has(flags, flag::ARMED);
    Some(if has(flags, flag::IMMOBILE) {
        if armed { PLAIN } else { BUILD }
    } else if has(flags1, trait1::CAN_BUILD) {
        COMMANDER
    } else if has(flags1, trait1::FLYING) {
        SCOUT
    } else if def.min_water_depth().get() > 0 {
        SEA_ESCORT
    } else if armed {
        ESCORT
    } else {
        return None;
    })
}
