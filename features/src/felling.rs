//! How a feature ends by a hit or a reclaim, and what takes its place.
use crate::block::{
    block_base, cell_at, content, feature_type, follow, game, has, has_spot, offsets, origin_of_covered, set_has_spot, type_flags, type_on, Content,
};
use crate::fire;
use crate::hooks::{self, Cause};
use crate::import::{self, map_cell};
use crate::placing::{place, remove, Pose, NO_OWNER};
use crate::pool::{self, spot_flags, SpotId};
use btm_abi::{BlockRef, LoadRef, PlayerId, PlayerInfo, Record, Unit};

/// The places in `Feature.sequences`, each before its shadow's.
const DYING: usize = 4;
const RECLAIMED: usize = 6;

/// Puts the type that the feature at (x, z) turns into in its place.
pub fn replace(x: i32, z: i32, reclaimed: bool) {
    let Some(cell) = map_cell(x, z) else { return };
    let Some(number) = type_on(cell) else { return };
    let feature = feature_type(number);
    let spot = has_spot(cell).then(|| SpotId::new(cell.spot().get()).spot());
    let reclaimed = reclaimed || spot.is_some_and(|spot| spot.flags().get() & spot_flags::RECLAIMED != 0);
    let next = if reclaimed { feature.reclamate().get() } else { feature.dead().get() };
    remove(cell, false);
    let pose = spot.map_or(Pose::default(), |spot| Pose { pos: Some(spot.pos().get()), rotation: Some(spot.rotation().get()) });
    place(cell, next, pose, NO_OWNER);
}

/// Starts the animation in which the feature at (x, z) ends, or replaces a feature that has none.
fn fell(mut x: i32, mut z: i32, cause: Cause) {
    let Some(mut cell) = map_cell(x, z) else { return };
    if let Content::Covered = content(cell) {
        let (columns, rows) = offsets(cell);
        x = x.wrapping_sub(columns);
        z = z.wrapping_sub(rows);
        let Some(origin) = map_cell(x, z) else { return };
        cell = origin;
    }
    let Some(number) = type_on(cell) else { return };
    let feature = feature_type(number);
    let reclaimed = matches!(cause, Cause::Reclaim(_));
    let first = if reclaimed { RECLAIMED } else { DYING };
    let sequence = if has(feature, type_flags::SPRITE) { feature.sequences().item(first).get() } else { LoadRef::NULL };
    if sequence.is_null() {
        hooks::destroyed(cell, x, z, cause);
        replace(x, z, reclaimed);
        return;
    }
    if has_spot(cell) || pool::is_full() {
        return;
    }
    hooks::destroyed(cell, x, z, cause);
    let Some((id, spot)) = pool::take() else { return };
    let shadow = feature.sequences().item(first + 1).get();
    import::start(spot.anim(), sequence, spot.shadow(), shadow);
    spot.feature().set(number);
    spot.cell().set([x as i16, z as i16]);
    let mut flags = spot.flags().get() & !(spot_flags::BURNING | spot_flags::RECLAIMED | spot_flags::HAS_SHADOW | spot_flags::BIT_4);
    if reclaimed {
        flags |= spot_flags::RECLAIMED | spot_flags::BIT_4;
    }
    if !shadow.is_null() {
        flags |= spot_flags::HAS_SHADOW;
    }
    spot.flags().set(flags);
    cell.spot().set(id.get());
    set_has_spot(cell, true);
}

/// Whether this machine applies the hits of a multiplayer match.
fn is_host() -> bool {
    /// Bit 0 of `PlayerInfo.flags_97`.
    const HOST: u8 = 1;
    let info = PlayerId::new(game().viewed_player().get() as i32).and_then(|player| follow::<PlayerInfo>(game().player(player).info().get()));
    info.is_some_and(|info| info.flags_97().get() & HOST != 0)
}

/// Hits the feature at (x, z), which is on the map. Whether the hit killed it.
pub fn hit(x: i32, z: i32, weapon_id: u8) -> bool {
    /// The bit of `Game.uiOptionFlags` that lets features be damaged.
    const DAMAGE_FEATURES: u16 = 1 << 3;
    if game().ui_option_flags().get() & DAMAGE_FEATURES == 0 {
        return false;
    }
    let cell = cell_at(x, z);
    let Some(number) = type_on(cell) else { return false };
    let feature = feature_type(number);
    if has(feature, type_flags::INDESTRUCTIBLE) {
        return false;
    }
    let multiplayer = import::is_multiplayer();
    let weapon = game().weapon(weapon_id);
    if multiplayer && !is_host() {
        import::send_feature_hit(weapon, x, z);
        return false;
    }
    let spot = has_spot(cell).then(|| SpotId::new(cell.spot().get()).spot());
    if spot.is_none() && has(feature, type_flags::FLAMMABLE) && weapon.fire_starter().get() != 0 {
        fire::light(x, z);
        return false;
    }
    let damage = weapon.damage().get();
    let endured = feature.damage().get();
    if let Some(spot) = spot {
        if has(feature, type_flags::SPRITE) || spot.cell().get().map(i32::from) != [x, z] {
            return false;
        }
        let sum = spot.damage().get().wrapping_add(damage);
        spot.damage().set(sum);
        if sum < endured {
            return false;
        }
    } else {
        let sum = damage as u32 + cell.spot().get() as u32;
        if sum < endured as u32 {
            cell.spot().set(sum as u16);
            return false;
        }
    }
    fell(x, z, Cause::Hit(weapon_id));
    if multiplayer {
        import::send_feature_killed(x, z);
    }
    true
}

/// Has `unit` reclaim the feature at a position. False when there is none to reclaim.
pub fn reclaim(unit: Unit, pos_x: i32, pos_z: i32) -> bool {
    const CELL: i32 = 1 << 20;
    let (x, z) = (pos_x / CELL, pos_z / CELL);
    let under = map_cell(x, z);
    let Some(cell) = map_cell(x, z) else { return false };
    let number = match content(cell) {
        Content::Origin(number) => Some(number).filter(|&number| (number as i32) < game().feature_count().get()),
        Content::Covered => type_on(origin_of_covered(cell)),
        Content::Marker => None,
    };
    let Some(number) = number else { return false };
    let feature = feature_type(number);
    if under.is_some_and(has_spot) && has(feature, type_flags::SPRITE) {
        return false;
    }
    import::emit_income(unit.player_index().get(), BlockRef::to(unit, block_base()), feature.energy().get(), feature.metal().get());
    fell(x, z, Cause::Reclaim(unit));
    if import::is_multiplayer() {
        import::send_feature_reclaimed(unit, x, z);
    }
    true
}

/// The unit that a reference of an event names, or `None` when that is not a unit of the pool.
pub fn pool_unit(unit: BlockRef<Unit>) -> Option<Unit> {
    let first = game().units().get().offset();
    let last = game().units_end().get().offset();
    let in_pool = (first..=last).contains(&unit.offset()) && (unit.offset() - first).is_multiple_of(Unit::SIZE);
    follow(unit).filter(|_| in_pool)
}
