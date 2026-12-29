//! What a unit builds next.
use crate::block::{address, def, has, trait1, unit_type, values_at};
use crate::hooks;
use crate::import::{game_type, random};
use crate::math::ftol;
use crate::vector::{build_weights, counts, limits, scales};
use btm_abi::{Player, PlayerAi, Unit, UnitDef};

/// The build rating of a unit type.
fn rating(player: Player, ai: PlayerAi, number: u32) -> i32 {
    const CAMPAIGN: i32 = 1;
    let (energy, metal) = (player.energy().get(), player.metal().get());
    if energy < 50.0 || metal < 25.0 {
        return 0;
    }
    if game_type() == CAMPAIGN && has(unit_type(number).flags1().get(), trait1::DOWNLOADABLE) {
        return 0;
    }
    let limit = limits(ai).values().nth(number).get();
    if limit != -1 && counts(ai).values().nth(number).get() as i32 >= limit {
        return 0;
    }
    let (metal, energy) = needs(player, energy, metal);
    let rest = (100 - metal - energy).max(0);
    let [for_itself, as_metal, as_energy] = build_weights(ai).values().nth(number).get().map(i32::from);
    let scale = scales(ai).values().nth(number).get() as i32;
    let sum = rest.wrapping_mul(for_itself).wrapping_add(metal.wrapping_mul(as_metal)).wrapping_add(energy.wrapping_mul(as_energy));
    sum.wrapping_mul(scale) / 10000
}

/// How much the player needs metal, and energy, of 100 together.
fn needs(player: Player, energy: f32, metal: f32) -> (i32, i32) {
    let energy_room = ftol(player.energy_capacity().get() as f64).min(1000);
    let metal_room = ftol(player.metal_capacity().get() as f64).min(500);
    let missing = |room: i32, has: f32, part: f32| {
        let missing = (room as f32 - has) * part;
        if missing > 0.0 { ftol(missing as f64) } else { 0 }
    };
    let mut energy = missing(energy_room, energy, 0.125);
    let mut metal = missing(metal_room, metal, 0.25);
    let (energy_income, metal_income) = (player.energy_income().get(), player.metal_income().get());
    if metal_income - player.metal_usage().get() < 1.0 {
        metal += 20;
    }
    if energy_income - player.energy_usage().get() < 1.0 {
        energy += 20;
    }
    if energy_income < 50.0 {
        energy += 100;
    } else if energy_income < 200.0 {
        energy += 10;
    }
    if metal_income < 3.0 {
        metal += 100;
    } else if metal_income < 5.0 {
        metal += 20;
    }
    let metal = metal.clamp(0, 100);
    (metal, (energy - metal).clamp(0, 100))
}

/// The build choice: the unit type that the unit builds next, if any.
pub fn choice(player: Player, ai: PlayerAi, unit: Unit) -> Option<u16> {
    let def = def(unit);
    let ids = values_at::<u16>(address(def.build_ids().get()));
    let mut chosen = 0;
    let mut total = 0i32;
    for entry in 0..def.build_count().get().max(0) as u32 {
        let number = ids.nth(entry).get();
        let rating = hooks::build_rating(player, unit, number, rating(player, ai, number as u32));
        if rating > 0 {
            total = total.wrapping_add(rating);
            if random(total) < rating {
                chosen = number;
            }
        }
    }
    (chosen != 0 && is_same_side(unit_type(chosen as u32), def)).then_some(chosen)
}

fn is_same_side(a: UnitDef, b: UnitDef) -> bool {
    let (a, b) = (a.side(), b.side());
    for place in 0..30 {
        let (a, b) = (a.item(place).get(), b.item(place).get());
        if a != b {
            return false;
        }
        if a == 0 {
            break;
        }
    }
    true
}
