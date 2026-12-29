//! What a unit's weapons reach.
use crate::block::{def_flags, follow, known, minus, refers_to, sea_level, unit_flags, weapon_flags, whole, Vec3};
use crate::hooks;
use crate::math::{launch_angle, square_ground_distance};
use crate::projectile::entries;
use btm_abi::{Projectile, Unit, WeaponDef};

pub fn range(unit: Unit, weapon: u32) -> i32 {
    follow(unit.weapon(weapon).weapon().get()).map_or(0, |weapon| weapon.range().get())
}

/// The flags and the range of a slot's weapon. A slot without one reaches its unit's own place.
fn flags_and_range(weapon: Option<WeaponDef>) -> (u32, i32) {
    weapon.map_or((0, 0), |weapon| (weapon.flags().get(), weapon.range().get()))
}

fn is_in_range(from: Vec3, to: Vec3, range: i32) -> bool {
    square_ground_distance(from, to) <= range.wrapping_mul(range)
}

/// Whether a shell can fly from one position to the other.
fn has_arc(weapon: Option<WeaponDef>, from: Vec3, to: Vec3) -> bool {
    weapon.is_none_or(|weapon| launch_angle(minus(from, to), weapon.speed().get(), weapon.pitch().get()).is_some())
}

/// Whether the top of a unit, when it is at this height, is above the water.
fn is_above_water(unit: Unit, height: i32) -> bool {
    whole(height) + known(unit.def().get()).model_max_y_high().get() as i32 > sea_level()
}

pub fn reaches_unit(shooter: Unit, target: Unit, slot: u32) -> bool {
    let weapon = follow(shooter.weapon(slot).weapon().get());
    let (flags, range) = flags_and_range(weapon);
    let (from, to) = (shooter.pos().get(), target.pos().get());
    if flags & weapon_flags::WATER != 0 {
        let def = known(target.def().get());
        let (height, def_flags) = (whole(to[1]), def.flags1().get());
        let half = def.model_max_y_high().get() as i32 >> 1;
        let is_out = def_flags & def_flags::REACHED_FROM_WATER == 0 && height > sea_level()
            || def_flags & def_flags::HALF_IN_WATER != 0 && half + height > sea_level();
        // both tests are the water's, so one yes answers both
        return (!is_out || weapon.is_some_and(|weapon| hooks::reaches_out_of_water(shooter, slot, weapon, target))) && is_in_range(from, to, range);
    }
    is_above_water(shooter, from[1])
        && is_above_water(target, to[1])
        && (flags & weapon_flags::TO_AIR == 0 || target.flags().get() & unit_flags::LAYER == unit_flags::IN_AIR)
        && (flags & weapon_flags::BALLISTIC == 0 || has_arc(weapon, from, to))
        && is_in_range(from, to, range)
}

pub fn reaches_position(unit: Unit, from: Vec3, to: Vec3, slot: u32) -> bool {
    let weapon = follow(unit.weapon(slot).weapon().get());
    let (flags, range) = flags_and_range(weapon);
    is_in_range(from, to, range)
        && (flags & weapon_flags::WATER != 0
            || is_above_water(unit, from[1]) && (flags & weapon_flags::BALLISTIC == 0 || has_arc(weapon, from, to)))
}

/// The first projectile that the interceptor in the unit's slot can go for: another player's that is aimed near the unit, and that no
/// other interceptor goes for.
pub fn targetable_projectile(unit: Unit, slot: u32) -> Option<Projectile> {
    let slot = unit.weapon(slot);
    if slot.stockpile().get() == 0 {
        return None;
    }
    let radius = follow(slot.weapon().get()).map_or(0, |weapon| weapon.coverage().get()) << 16;
    let owner = unit.player_index().get();
    let [x, _, z] = unit.pos().get();
    let is_near = |a: i32, b: i32| a.wrapping_sub(b).wrapping_add(radius) as u32 <= (radius as u32).wrapping_mul(2);
    entries().find(|&shot| {
        shot.owner().get() != owner
            && known(shot.weapon().get()).flags().get() & weapon_flags::TARGETABLE != 0
            && is_near(x, shot.target().item(0).get())
            && is_near(z, shot.target().item(2).get())
            && !entries().any(|other| refers_to(other.intercepted().get(), shot))
    })
}
