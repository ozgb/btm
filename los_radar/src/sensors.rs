//! The radar, sonar, jammers and cloaks of the units, as the viewed player's picture has them.
use crate::block::{distance, follow, game, is_alive, is_allied, is_cloaked, is_on, is_ready, player_at, sea_level, sharing, table};
use crate::block::{unit_flags, viewed_player, Pool};
use crate::import::units_in_range;
use crate::{full_sensors, index, share, visible};
use btm_abi::{Player, Record, Unit};

/// Of `PlayerInfo.flags_9b`: the player only watches the match, and is shown every unit.
const WATCHES: u8 = 0x40;
/// Of `UnitDef.flags1`: no radar or sonar shows the unit.
const STEALTH: u32 = 0x100;
/// Of `UnitDef.flags2`.
const CLOAKS: u32 = 0x2000;
const CLOAK_DELAY: u32 = 90;

pub fn update() {
    if game().player_count().get() < 2 {
        return;
    }
    let viewer_index = viewed_player();
    let viewer = player_at(viewer_index);
    let pool = Pool::now();
    show_own_units(pool, viewer, viewer_index);
    detect(pool, viewer, viewer_index);
    for player in share::sharers_with(viewer_index) {
        detect(pool, player, viewer_index);
    }
    jam(pool, viewer.index().get());
    pool.units().for_each(end_cloak);
    for unit in pool.units() {
        let flags = unit.flags().get();
        let is_candidate = is_alive(unit) && flags & unit_flags::ON_RADAR == 0 && !is_cloaked(unit);
        if is_candidate && visible::sees(viewer, unit.pos().get()) {
            unit.flags().set(flags | unit_flags::ON_RADAR);
        }
    }
    full_sensors::show_every_unit(viewer_index, pool);
}

/// Shows the viewed player its units and those whose radar it is given, and takes the others off its radar and sonar.
fn show_own_units(pool: Pool, viewer: Player, viewer_index: u8) {
    let watches = viewer.active().get() != 0 && follow(viewer.info().get()).is_some_and(|info| info.flags_9b().get() & WATCHES != 0);
    let shares_radar = |player: Player| {
        is_allied(player, viewer.index().get())
            && follow(player.info().get()).is_some_and(|info| info.flags_97_wide().get() & sharing::RADAR != 0)
    };
    for unit in pool.units() {
        if !is_alive(unit) {
            continue;
        }
        let is_shown = watches
            || unit.player_index().get() == viewer_index
            || follow(unit.player().get()).is_some_and(|player| shares_radar(player) || share::shares_sight(player, viewer_index));
        unit.flags().update(|flags| {
            let flags = flags & !unit_flags::DECLOAKED;
            if is_shown {
                flags | unit_flags::DETECTED
            } else {
                flags & !(unit_flags::DETECTED | unit_flags::JAMMED)
            }
        });
    }
}

/// Shows the viewed player what the radar and sonar of a player's units reach.
fn detect(pool: Pool, player: Player, viewer_index: u8) {
    let (first, last) = (player.units_begin().get(), player.units_end().get());
    if first.is_null() || last.is_null() {
        return;
    }
    let units = table(first);
    let count = if last.offset() < first.offset() { 0 } else { (last.offset() - first.offset()) / Unit::SIZE + 1 };
    for number in 0..count {
        let unit = units.nth(number);
        if is_ready(unit) && is_on(unit) {
            detect_around(pool, unit, viewer_index);
        }
    }
}

fn detect_around(pool: Pool, unit: Unit, viewer_index: u8) {
    let Some(def) = follow(unit.def().get()) else { return };
    let (radar, sonar) = (def.radar_distance().get() as i32, def.sonar_distance().get() as i32);
    if radar == 0 && sonar == 0 {
        return;
    }
    let sea = sea_level().wrapping_mul(65536);
    let [x, y, z] = unit.pos().get();
    let radar_reach = radar.wrapping_add(2 * (y >> 16));
    let radar_square = radar_reach.wrapping_mul(radar_reach);
    let sonar_square = sonar.wrapping_mul(sonar);
    units_in_range(unit.pos(), radar.max(sonar).wrapping_mul(65536), |slot| {
        let other = pool.unit(slot);
        if other.def_index().get() == 0 || other.player_index().get() == viewer_index {
            return;
        }
        let Some(def) = follow(other.def().get()) else { return };
        if def.flags1().get() & STEALTH != 0 {
            return;
        }
        let distance = distance([x, z], other);
        let y = other.pos().get()[1];
        let mut found = 0;
        if y <= sea && distance < sonar_square {
            found |= unit_flags::ON_SONAR;
        }
        if def.model_max_y().get().wrapping_add(y) >= sea && distance < radar_square {
            found |= unit_flags::ON_RADAR;
        }
        other.flags().update(|flags| flags | found);
    });
}

/// Hides the units near the jammers of the other players from the viewed player, whose index is `viewer`.
fn jam(pool: Pool, viewer: u8) {
    for unit in pool.units() {
        if !is_alive(unit) || unit.player_index().get() == viewer || !is_on(unit) || share::spares(unit, viewer) {
            continue;
        }
        let Some(def) = follow(unit.def().get()) else { continue };
        let jam_around = |distance: i16, hidden: u32| {
            if distance != 0 {
                units_in_range(unit.pos(), (distance as i32).wrapping_mul(65536), |slot| {
                    pool.unit(slot).flags().update(|flags| flags & !hidden | unit_flags::JAMMED);
                });
            }
        };
        jam_around(def.radar_jam_distance().get(), unit_flags::ON_RADAR);
        jam_around(def.sonar_jam_distance().get(), unit_flags::ON_SONAR);
    }
}

/// Keeps a unit from cloaking for a while when an enemy it sees is near.
fn end_cloak(unit: Unit) {
    if !is_alive(unit) {
        return;
    }
    let Some(player) = follow(unit.player().get()) else { return };
    let Some(def) = follow(unit.def().get()) else { return };
    let plays = player.active().get() != 0 && matches!(player.controller().get(), 1 | 2);
    if !plays || def.flags2().get() & CLOAKS == 0 {
        return;
    }
    let [x, _, z] = unit.pos().get();
    if index::has_ready_unit(unit.player_index().get() as i32, [x, z], def.min_cloak_distance().get() as i32) {
        unit.work_time().set(game().ticks().get().wrapping_add(CLOAK_DELAY));
        unit.flags().update(|flags| flags | unit_flags::DECLOAKED);
    }
}
