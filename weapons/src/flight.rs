//! A tick of each projectile: how it moves, and what it meets.
use crate::block::{
    cell_after, covered_offsets, feature_on, follow, game, known, minus, move_by, plus, sea_level, ticks, unit_at, unit_flags, unit_has,
    weapon_flags, weapon_has, whole, Vec3,
};
use crate::detonate::{detonate, radius_squared};
use crate::explosion::{add_explosion, Flash};
use crate::hooks::{self, Cause};
use crate::import::{cell_under, ground_height, MissionParams, SimEvent};
use crate::math::{elevation, heading, square_distance, whole_length};
use crate::projectile::{
    compact, count, end, entry, fire_burst, fires_burst, fly, has_full_length, is_dead, phase, set_direction, set_full_length,
    start_second_phase,
};
use btm_abi::{BlockRef, Cell, Feature, Projectile, Unit, WeaponDef};

pub fn update() {
    let tick = ticks();
    // the shots of a burst are added past the count, and fly from the next tick on
    for index in 0..count() {
        let shot = entry(index);
        let weapon = known(shot.weapon().get());
        if fires_burst(shot) {
            fire_burst(shot, weapon, tick);
            continue;
        }
        let flags = weapon.flags().get();
        let old_height = height(shot);
        if advance(shot, weapon, flags, tick) {
            collide(shot);
        }
        if !is_dead(shot) {
            show_trail(shot, weapon, flags, tick);
            show_splash(shot, weapon, old_height);
        }
    }
    compact();
}

/// The whole height of a projectile.
fn height(shot: Projectile) -> i32 {
    whole(shot.pos().item(1).get())
}

fn fall(shot: Projectile) {
    shot.direction().item(1).update(|y| y.wrapping_sub(game().gravity().get()));
}

/// Moves a projectile the way its weapon's do. Whether it can meet something there.
fn advance(shot: Projectile, weapon: WeaponDef, flags: u32, tick: i32) -> bool {
    let has = |flag: u32| flags & flag != 0;
    if has(weapon_flags::PROPELLER) {
        shot.propeller_spin().update(|spin| spin.wrapping_add(0x400));
    }
    let has_time = shot.time().get() > tick;
    if has(weapon_flags::SELF_PROPELLED) {
        if has_time {
            propel(shot, weapon, flags);
        } else if has(weapon_flags::BURN_BLOW) {
            hooks::end(shot, Cause::Time);
            return false;
        } else {
            burn_out(shot, weapon, flags, tick);
        }
        fly(shot);
    } else if has(weapon_flags::LINE_OF_SIGHT) {
        if !has_time {
            end(shot);
            return false;
        }
        fly(shot);
        if has(weapon_flags::BEAM) {
            if has_full_length(shot) {
                move_by(shot.start(), shot.direction().get());
            }
            if tick > shot.spawn_tick().get().wrapping_add(weapon.duration().get() as i32) {
                set_full_length(shot);
            }
        }
    } else if has(weapon_flags::BALLISTIC) {
        if has_time || weapon.lifetime().get() == 0 {
            fly_in_wind(shot);
        } else if has(weapon_flags::BURN_BLOW) {
            hooks::end(shot, Cause::Time);
            return false;
        } else {
            SimEvent::WhiteSmoke(shot.pos().get()).record();
            end(shot);
            return false;
        }
    } else if has(weapon_flags::DROPPED) {
        fly_in_wind(shot);
    } else if has(weapon_flags::METEOR) {
        fly(shot);
        let [x, _, z] = shot.direction().get();
        shot.bank().update(|bank| bank.wrapping_add((whole(x) << 8) as i16));
        shot.pitch().update(|pitch| pitch.wrapping_add((whole(z) << 8) as i16));
    } else {
        return false;
    }
    true
}

/// The engine of a projectile that has fuel: its speed, and its turn toward what it seeks.
fn propel(shot: Projectile, weapon: WeaponDef, flags: u32) {
    let has = |flag: u32| flags & flag != 0;
    if has(weapon_flags::WATER) && height(shot) >= sea_level() && !hooks::leaves_water(shot, weapon) {
        fall(shot);
        shot.pitch().set(0);
        return;
    }
    let (mut speed, full_speed) = (shot.speed().get(), weapon.speed().get());
    if speed < full_speed {
        speed = speed.wrapping_add(weapon.acceleration().get()).min(full_speed);
    }
    shot.speed().set(speed);
    let seeks = if has(weapon_flags::TWO_PHASE) { phase(shot) > 0 } else { has(weapon_flags::GUIDANCE) };
    if seeks && !turn_toward(shot, weapon, aim_point(shot, weapon)) && hooks::goes_off(shot, Cause::Turn) {
        detonate(shot, None);
    } else {
        set_direction(shot, speed);
    }
}

/// A projectile without fuel falls. One of two phases gets fuel for its second.
fn burn_out(shot: Projectile, weapon: WeaponDef, flags: u32, tick: i32) {
    fall(shot);
    if flags & weapon_flags::TWO_PHASE == 0 || phase(shot) != 0 {
        return;
    }
    shot.time().set(tick.wrapping_add(weapon.flight_time().get() as i32));
    start_second_phase(shot);
    if flags & weapon_flags::TRACKS == 0 {
        shot.intercepted().set(BlockRef::new(0));
        shot.target_unit().set(BlockRef::new(0));
    }
}

fn fly_in_wind(shot: Projectile) {
    let position = plus(shot.pos().get(), shot.direction().get());
    shot.pos().set(plus(position, game().wind().get()));
    fall(shot);
}

fn show_trail(shot: Projectile, weapon: WeaponDef, flags: u32, tick: i32) {
    if flags & weapon_flags::SMOKE_TRAIL != 0 && shot.time().get() > tick && shot.next_smoke_tick().get() < tick {
        SimEvent::WhiteSmoke(shot.pos().get()).record();
        shot.next_smoke_tick().update(|next| next.wrapping_add(weapon.smoke_rate().get() as i32));
    }
}

/// Shows that the projectile has fallen in the water.
fn show_splash(shot: Projectile, weapon: WeaponDef, old_height: i32) {
    if old_height <= sea_level() || height(shot) > sea_level() {
        return;
    }
    let is_water = cell_under(shot.pos()).is_some_and(|cell| (cell.high().get() as i32) < sea_level());
    if is_water && !MissionParams::now().ignores_sea() {
        add_explosion(&shot.pos().get(), weapon.splash().get(), Flash::Small, false);
    }
}

/// Where a projectile flies to now.
fn aim_point(shot: Projectile, weapon: WeaponDef) -> Vec3 {
    let target = shot.target().get();
    if weapon_has(weapon, weapon_flags::CRUISE) {
        let point = cruise_point(shot, target);
        shot.start().set(point);
        return point;
    }
    if let Some(other) = follow(shot.intercepted().get()) {
        return other.pos().get();
    }
    match follow(shot.target_unit().get()) {
        Some(unit) if unit_has(unit, unit_flags::ALIVE) => unit.pos().get(),
        _ => target,
    }
}

/// Far from its target a cruise missile flies high.
fn cruise_point(shot: Projectile, [x, y, z]: Vec3) -> Vec3 {
    const FAR: i32 = 1024;
    const CRUISE_HEIGHT: i32 = 700;
    let height = if whole_length(minus(shot.pos().get(), [x, y, z])) > FAR {
        CRUISE_HEIGHT
    } else {
        ground_height(shot.target()).max(sea_level())
    };
    [x, height << 16, z]
}

/// Turns a projectile toward a point as far as its weapon lets it. False for one that explodes sooner than turn that far.
fn turn_toward(shot: Projectile, weapon: WeaponDef, point: Vec3) -> bool {
    /// About 148 degrees.
    const TOO_FAR: i32 = 27000;
    let gap = minus(shot.pos().get(), point);
    let (wanted_heading, wanted_pitch) = (heading(gap[0], gap[2]), elevation(gap));
    let rate = weapon.turn_rate().get() as i32;
    let burns = weapon_has(weapon, weapon_flags::BURN_BLOW);
    let turned = |old: i32, wanted: i32| {
        let difference = wanted.wrapping_sub(old) as i16 as i32;
        if difference.abs() > TOO_FAR && burns {
            None
        } else if difference.abs() < rate {
            Some(wanted)
        } else if difference > 0 {
            Some(old + rate)
        } else {
            Some(old - rate)
        }
    };
    let Some(heading) = turned(shot.heading().get() as i32, wanted_heading) else { return false };
    let Some(pitch) = turned(shot.pitch().get() as i32, wanted_pitch) else { return false };
    shot.heading().set(heading as u16);
    shot.pitch().set(pitch as i16);
    true
}

/// What a projectile does where it has come to.
fn collide(shot: Projectile) {
    // read again, as a detonation on the way here can have moved the entries
    let weapon = known(shot.weapon().get());
    let Some(cell) = cell_under(shot.pos()) else {
        end(shot);
        return;
    };
    if let Some(other) = follow(shot.intercepted().get()) {
        let is_near = square_distance(shot.pos().get(), other.pos().get()) < radius_squared(weapon);
        if is_near && hooks::goes_off(shot, Cause::Shot) {
            detonate(shot, None);
        }
    }
    let (high, low) = (cell.high().get() as i32, cell.low().get() as i32);
    shot.ground_height().set(((high + low) / 2) as i16);
    if meets_unit(shot, cell.unit().get(), |height, _, top| height < top)
        || meets_unit(shot, cell.unit2().get(), |height, bottom, top| (bottom..=top).contains(&height))
        || weapon_has(weapon, weapon_flags::UNITS_ONLY)
    {
        return;
    }
    let height = height(shot);
    if feature_covering(cell).is_some_and(|feature| meets_feature(shot, feature, low, height)) && hooks::goes_off(shot, Cause::Feature) {
        detonate(shot, None);
    } else if low > height {
        if weapon_has(weapon, weapon_flags::GROUND_BOUNCE) {
            shot.direction().item(1).update(|y| (y >> 2).wrapping_neg());
        } else {
            hooks::end(shot, Cause::Ground);
        }
    } else if !weapon_has(weapon, weapon_flags::WATER)
        && height < sea_level()
        && !MissionParams::now().ignores_sea()
        && hooks::goes_off(shot, Cause::Sea)
    {
        detonate(shot, None);
    }
}

/// Detonates a projectile on a cell's unit of another player, when it is at the unit's height: `is_at` is given its height and the
/// bottom and the top of the unit.
fn meets_unit(shot: Projectile, number: u16, is_at: impl Fn(i32, i32, i32) -> bool) -> bool {
    if number == 0 {
        return false;
    }
    let unit: Unit = unit_at(number as u32);
    let def = known(unit.def().get());
    let base = unit.pos().item(1).get();
    let (bottom, top) = (def.model_min().item(1).get().wrapping_add(base), def.model_max().item(1).get().wrapping_add(base));
    let meets = unit.player_index().get() != shot.owner().get()
        && is_at(shot.pos().item(1).get(), bottom, top)
        && hooks::goes_off(shot, Cause::Unit(unit));
    if meets {
        detonate(shot, Some(unit));
    }
    meets
}

/// The type of the feature that has the cell in its footprint.
fn feature_covering(cell: Cell) -> Option<Feature> {
    match covered_offsets(cell) {
        Some((columns, rows)) => feature_on(cell_after(cell, -(rows * game().width().get() + columns))),
        None => feature_on(cell),
    }
}

/// Whether the projectile is in a feature that it wasn't in already.
fn meets_feature(shot: Projectile, feature: Feature, low: i32, height: i32) -> bool {
    if feature.height().get() as i32 + low <= height {
        return false;
    }
    let [x, _, z] = shot.pos().get();
    let cell = [(whole(x) / 16) as i16, (whole(z) / 16) as i16];
    let is_new = shot.cell().get() != cell;
    shot.cell().set(cell);
    is_new
}
