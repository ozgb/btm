//! The squads: which units each has, where it is, and the orders it gets.
use crate::block::{activity, flag, follow, game, has, is_allied, record_of, reference, units_of, Vec3};
use crate::effect::Command;
use crate::math::{units as to_units, whole};
use crate::vector::units;
use btm_abi::{Player, PlayerId, Record, Squad, Table, Unit};

pub const COUNT: u32 = 10;
/// The number of the squad of a unit in none.
pub const NO_SQUAD: i32 = -1;

/// The player's ten squads.
pub fn all_of(player: Player) -> Option<Table<Squad>> {
    // SAFETY: the squads are in a row.
    follow(player.squads().get()).map(|first| unsafe { Table::at(first.addr()) })
}

/// The squad move: takes a unit out of its squad, and puts it in another or in none.
pub fn change(unit: Unit, squad: i32) {
    if let Some(squads) = all_of(record_of(unit.player().get())) {
        let old = unit.group().get();
        if old < COUNT {
            units(squads.nth(old)).remove(reference(unit));
        }
        if squad != NO_SQUAD {
            units(squads.nth(squad as u32)).push(reference(unit));
        }
    }
    unit.group().set(squad as u32);
}

/// The unit at a place in the squad's vector.
#[inline(always)]
pub fn unit(squad: Squad, place: u32) -> Unit {
    record_of(units(squad).values().nth(place).get())
}

#[inline(always)]
pub fn size(squad: Squad) -> u32 {
    units(squad).count()
}

/// The units that the squad has now, each looked up when its turn comes.
#[inline(always)]
pub fn members(squad: Squad) -> impl Iterator<Item = Unit> {
    (0..size(squad)).map(move |place| unit(squad, place))
}

/// The average position of a squad's units, or `None` for an empty squad.
pub fn middle(squad: Squad) -> Option<Vec3> {
    let count = size(squad) as i32;
    if count == 0 {
        return None;
    }
    let mut sums = [0i32; 3];
    for unit in members(squad) {
        let [x, y, z] = unit.pos().get();
        sums = [sums[0].wrapping_add(whole(x)), sums[1].wrapping_add(whole(y)), sums[2].wrapping_add(whole(z))];
    }
    Some([to_units(sums[0] / count), to_units(sums[1] / count), to_units(sums[2] / count)])
}

/// The nearest enemy unit to a position.
pub fn nearest_enemy(player: Player, pos: Vec3) -> Option<Unit> {
    const NOBODY: u8 = PlayerId::COUNT;
    let mut nearest: Option<(i64, Unit)> = None;
    for id in PlayerId::all() {
        let other = game().player(id);
        let is_player = other.active().get() != 0 && matches!(other.controller().get(), 1..=3) && other.index().get() != NOBODY;
        if !is_player || is_allied(player, id.get() as u8) {
            continue;
        }
        for unit in units_of(other).filter(|unit| is_aim(*unit)) {
            let [x, _, z] = unit.pos().get();
            let square = |a: i32, b: i32| {
                let gap = a.wrapping_sub(b) as i64;
                (gap * gap) >> 32
            };
            let distance = square(pos[0], x) + square(pos[2], z);
            if nearest.is_none_or(|(least, _)| distance < least) {
                nearest = Some((distance, unit));
            }
        }
    }
    nearest.map(|(_, unit)| unit)
}

fn is_aim(unit: Unit) -> bool {
    let flags = unit.flags().get();
    has(flags, flag::ALIVE)
        && flags & flag::MODE != flag::MODE_2
        && !has(flags, flag::BIT_15)
        && unit.activate_flags().get() & activity::BIT_2 == 0
}

/// Gives an order to each unit of the player that says it is in the squad.
pub fn command(player: Player, squad: Squad, command: &Command) {
    let id = squad.id().get();
    for unit in units_of(player) {
        if unit.def_index().get() != 0 && unit.group().get() as i32 == id {
            command.give(unit);
        }
    }
}
