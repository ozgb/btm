//! The lists of units around a unit or a place.
use crate::block::{
    def, holds_ally, is_aircraft, is_built, is_repaired, mode, owner, reference, same, unit_by_number, flag, Vec3,
};
use crate::import::{self, units_in_range, UnitList, Units, IDS};
use crate::scratch::{self, LONG, SHORT};
use btm_abi::{Field, Unit};

/// All units in a radius around a unit, itself too, up to as many as a list holds.
fn units_around(unit: Unit, radius: i32) -> Units {
    let list = scratch::long_list();
    let numbers = scratch::numbers();
    let mut count = 0;
    let mut skip = 0;
    loop {
        // SAFETY: the numbers have the room.
        let found = unsafe { units_in_range(unit.pos().into(), radius, skip, numbers) };
        for index in 0..found.clamp(0, IDS as i32) as u32 {
            if count < LONG as u32 {
                list.nth(count).set(reference(unit_by_number(numbers.nth(index).get())));
                count += 1;
            }
        }
        if found != IDS as i32 {
            break;
        }
        skip += found;
    }
    // SAFETY: that many units were just put there.
    unsafe { Units::new(list, count as usize) }
}

/// Whether `other` is one that `unit` may repair or help to build.
fn is_repairable(unit: Unit, other: Unit) -> bool {
    const RECLAIMED: u8 = 5;
    let own = owner(unit).index().get();
    !same(other, unit)
        && holds_ally(unit, other)
        && mode(other) == flag::ON_GROUND
        && !(is_repaired(other) && is_built(other))
        && !(other.last_attacker_player().get() == own && other.last_damage_kind().get() == RECLAIMED)
}

pub fn repairable_units(unit: Unit, radius: i32) -> Units {
    let mut units = units_around(unit, radius);
    units.retain(|other| is_repairable(unit, other));
    units
}

/// The units on the ground whose players hold the unit's an ally.
pub fn ground_allies(unit: Unit, radius: i32) -> Units {
    let mut units = units_around(unit, radius);
    units.retain(|other| holds_ally(other, unit) && !is_aircraft(def(other)) && !same(other, unit));
    units
}

/// The units that `ask` writes to a list with room for so many and answers how many there are: again with more room when the
/// first list is too short.
fn listed(ask: impl Fn(UnitList, usize) -> i32) -> Units {
    let mut list = scratch::short_list();
    let mut room = SHORT;
    let mut count = ask(list, room);
    if count > SHORT as i32 {
        list = scratch::long_list();
        room = LONG.min(count as usize);
        count = ask(list, room);
    }
    // SAFETY: the import wrote as many as there are and as the room has.
    unsafe { Units::new(list, room.min(count.max(0) as usize)) }
}

pub fn visible_enemies(unit: Unit, pos: Field<Vec3>, radius: i32) -> Units {
    // SAFETY: `listed` gives lists with the room.
    listed(|list, room| unsafe { import::visible_enemies(unit, pos, radius, list, room) })
}

/// Whether the unit's player sees an enemy around the unit.
pub fn sees_enemy(unit: Unit, radius: i32) -> bool {
    // SAFETY: the list has the room.
    unsafe { import::visible_enemies(unit, unit.pos(), radius, scratch::short_list(), SHORT) != 0 }
}

pub fn air_bases(unit: Unit) -> Units {
    // SAFETY: as in `visible_enemies`.
    listed(|list, room| unsafe { import::air_bases(unit, list, room) })
}
