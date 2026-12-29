//! What a computer player keeps of each unit type: how many it has, and what one more is worth.
use crate::block::{
    ai_of, def, follow, game, has, is_allied, is_built, is_live, record_of, reference, trait1, trait2, unit_type, units_between,
};
use crate::import::{energy_use, random};
use crate::math::ftol;
use crate::vector::{build_weights, counts, limits, limits_fixed, ratings, scales, scales_fixed, weights};
use btm_abi::{Player, PlayerAi, PlayerId, UnitDef, UnitTypeSet};

fn type_count() -> u32 {
    game().unit_def_count().get().max(0) as u32
}

/// The `PlayerAi` of each player that is active and a computer.
pub fn computers() -> impl Iterator<Item = PlayerAi> {
    PlayerId::all().filter(|player| game().player(*player).is_computer()).filter_map(ai_of)
}

/// The unit types of a set. The number 0 is none.
fn types_in(set: UnitTypeSet) -> impl Iterator<Item = u32> {
    const IN_A_SET: u32 = 512;
    (1..type_count().min(IN_A_SET)).filter(move |unit_type| set.contains(*unit_type as u16))
}

/// The scaling of a WEIGHT event. With `fix`, the types' scales stay as they then are.
pub fn scale_weights(ai: PlayerAi, types: UnitTypeSet, scale: f32, fix: bool) {
    let (scales, fixed) = (scales(ai).values(), scales_fixed(ai).values());
    for unit_type in types_in(types) {
        if fixed.nth(unit_type).get() == 0 {
            scales.nth(unit_type).update(|old| ftol(old as f64 * scale as f64).clamp(0, 100) as u8);
            if fix {
                fixed.nth(unit_type).set(1);
            }
        }
    }
}

/// The limit setting of a LIMIT event. With `fix`, the types' limits stay as they then are.
pub fn set_limits(ai: PlayerAi, types: UnitTypeSet, limit: i32, fix: bool) {
    let (limits, fixed) = (limits(ai).values(), limits_fixed(ai).values());
    for unit_type in types_in(types) {
        if fixed.nth(unit_type).get() == 0 {
            limits.nth(unit_type).set(limit);
            if fix {
                fixed.nth(unit_type).set(1);
            }
        }
    }
}

pub fn reset_all() {
    computers().for_each(reset);
}

/// The unit-table reset.
pub fn reset(ai: PlayerAi) {
    let (weights, counts) = (weights(ai).values(), counts(ai).values());
    let (scales, scales_fixed) = (scales(ai).values(), scales_fixed(ai).values());
    let (limits, limits_fixed) = (limits(ai).values(), limits_fixed(ai).values());
    for number in 0..type_count() {
        let def = unit_type(number);
        let structure = if def.mobile().get() == 0 { 40 } else { 0 };
        let builder = if def.build_ids().get() != 0 { 20 } else { 0 };
        weights.nth(number).set(structure + builder);
        counts.nth(number).set(0);
        scales.nth(number).set(100);
        scales_fixed.nth(number).set(0);
        limits.nth(number).set(-1);
        limits_fixed.nth(number).set(0);
    }
}

fn weapon_rating(def: UnitDef) -> i32 {
    let mut rating = if has(def.flags2().get(), trait2::CAN_ATTACK) { 11 } else { 1 };
    for slot in 0..3 {
        if let Some(weapon) = follow(def.weapons().item(slot).get()).filter(|weapon| weapon.index().get() != 0) {
            rating += weapon.damage().get() as i32 / 40 + weapon.range().get() / 100 + 5;
        }
    }
    rating.clamp(-100, 100)
}

/// What the ratings of a type read of its definition.
struct Traits {
    def: UnitDef,
    energy_use: f64,
    metal_cost: f32,
    energy_cost: f32,
    extracts_metal: bool,
    makes_metal: bool,
}

impl Traits {
    fn of(number: u32) -> Self {
        let def = unit_type(number);
        // The engine asks four times, and a recording shows it.
        let energy_use = energy_use_of(number);
        for _ in 0..3 {
            energy_use_of(number);
        }
        Traits {
            def,
            energy_use,
            metal_cost: def.metal_cost().get(),
            energy_cost: def.energy_cost().get(),
            extracts_metal: def.extracts_metal().get() != 0.0,
            makes_metal: def.makes_metal().get() != 0,
        }
    }

    /// The type's rating.
    fn rating(&self) -> i32 {
        let mut rating = if self.extracts_metal { 11 } else { 1 };
        if self.makes_metal {
            rating += 10;
        }
        if self.energy_use < 0.0 {
            rating += 10;
        }
        rating = ftol(rating as f64 - (self.metal_cost as f64) * (-0.01f32 as f64));
        rating = ftol(rating as f64 - (self.energy_cost as f64) * (-0.002f32 as f64));
        rating += weapon_rating(self.def) as i8 as i32;
        rating.clamp(-100, 100)
    }

    fn metal_rating(&self) -> i32 {
        let mut rating = (self.metal_cost as f64) * -0.02f64;
        if self.makes_metal {
            rating += 25.0;
        }
        rating = (rating as f32) as f64;
        if self.extracts_metal {
            rating += 100.0;
        }
        ftol(rating.clamp(0.0, 100.0))
    }

    fn energy_rating(&self, number: u32) -> i32 {
        let cost = self.energy_cost * -0.0025f32;
        let rating = (cost as f64) - 5.0 * self.energy_use;
        if rating > 0.0 && rating < 100.0 {
            // As in `of`: twice more.
            energy_use_of(number);
            energy_use_of(number);
        }
        ftol(rating.clamp(0.0, 100.0))
    }

    /// The weight of the type for itself, for a player that has `count` of it. `crowded` has the type's rating when the player has
    /// more than half the units it can.
    fn weight(&self, count: i16, crowded: Option<i8>) -> i32 {
        let (flags1, flags2) = (self.def.flags1().get(), self.def.flags2().get());
        let when = |holds: bool, value: i32| if holds { value } else { 0 };
        let mut weight = if has(flags2, trait2::CAN_ATTACK) { 21 } else { 1 };
        weight += when(has(flags1, trait1::CAN_BUILD) && count < 3, 30);
        weight += when(self.energy_use < 0.0, 50);
        weight += when(self.extracts_metal, 50);
        weight += when(self.makes_metal, 25);
        weight += when(has(flags1, trait1::FLYING), 40);
        weight += when(self.def.sonar_distance().get() != 0, 15);
        weight += when(self.def.radar_distance().get() != 0, 5);
        weight = ftol((weight as f32 + self.def.energy_make().get().clamp(0.0, 30.0)) as f64);
        weight = weight.wrapping_mul(match count {
            0 => 4,
            1 => 2,
            _ => 1,
        });
        if self.def.min_water_depth().get() >= 0 {
            weight = weight.wrapping_mul(3);
        }
        weight = weight.wrapping_add(crowded.map_or(0, |rating| rating as i32 / 2));
        if has(flags2, trait2::BIT_8) || has(flags1, trait1::BIT_24) || self.lacks_wind() {
            weight = 0;
        }
        weight.min(100)
    }

    fn lacks_wind(&self) -> bool {
        self.def.wind_generator().get() != 0.0 && game().wind_speed_max().get() < game().wind_speed_denominator().get() / 2
    }
}

fn energy_use_of(number: u32) -> f64 {
    energy_use(number as i32)
}

/// The base weights.
pub fn weigh(ai: PlayerAi, player: Player) {
    let count = type_count();
    if ratings(ai).count() == 0 {
        ratings(ai).allocate(count);
    }
    if build_weights(ai).count() == 0 {
        build_weights(ai).allocate(count);
    }
    let (ratings, build_weights, counts) = (ratings(ai).values(), build_weights(ai).values(), counts(ai).values());
    let is_crowded = player.unit_count().get() > game().units_per_player().get() / 2;
    for number in 1..count {
        let traits = Traits::of(number);
        let rating = traits.rating() as i8;
        ratings.nth(number).set(rating);
        let as_metal = traits.metal_rating() as i8;
        let as_energy = traits.energy_rating(number) as i8;
        let for_itself = traits.weight(counts.nth(number).get(), is_crowded.then_some(rating)) as i8;
        build_weights.nth(number).set([for_itself, as_metal, as_energy]);
    }
}

/// The unit-list refresh: counts the player's units, and finds their middle.
fn refresh(ai: PlayerAi) {
    let owner = record_of(ai.owner().get());
    let (counts, weights) = (counts(ai).values(), weights(ai).values());
    for number in 0..type_count() {
        counts.nth(number).set(0);
    }
    let mut builders = 0;
    let mut sums = [0f32; 3];
    let mut total = 0f32;
    for unit in units_between(game().units().get().nth(1), game().units_end().get()) {
        if !is_live(unit.flags().get()) || !is_allied(owner, unit.player_index().get()) {
            continue;
        }
        if unit.player().get().offset() != reference(owner).offset() || !is_built(unit) {
            continue;
        }
        let number = unit.def_index().get() as u32;
        counts.nth(number).update(|count| count.wrapping_add(1));
        if def(unit).build_ids().get() != 0 {
            builders += 1;
        }
        let weight = weights.nth(number).get() as f64;
        let [x, y, z] = unit.pos().get();
        let add = |sum: f32, at: i32| (sum as f64 + (at as f64) * weight * (1.0 / 65536.0)) as f32;
        total = (total as f64 + weight) as f32;
        sums = [add(sums[0], x), add(sums[1], y), add(sums[2], z)];
    }
    ai.builders().set(builders);
    let place = |sum: f32| ftol(if total != 0.0 { sum / total } else { sum } as f64 * 65536.0);
    ai.centre().set([place(sums[0]), place(sums[1]), place(sums[2])]);
}

pub fn update(ai: PlayerAi, player: Player) {
    let ticks = game().ticks().get();
    if ticks < ai.last_tick().get().wrapping_add(30) {
        return;
    }
    refresh(ai);
    ai.last_tick().set(ticks);
    if random(30) == 0 {
        weigh(ai, player);
    }
}
