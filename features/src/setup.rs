//! What a match starts with: the empty pool, the mission's features and the metal under the features.
use crate::block::{block_base, cell, feature_type, footprint, game, has, position, type_flags, type_on};
use crate::import::{self, map_cell, MissionFeature};
use crate::load;
use crate::placing::{place, Pose, NO_OWNER};
use crate::pool::SpotId;
use btm_abi::{BlockRef, FeatureUnit, Record, Spot, Table, Text};

pub fn init_pool() {
    let spots = import::sim_alloc(c"FEATURE ANIM DATA", SpotId::COUNT * Spot::SIZE as i32);
    let unit = import::sim_alloc(c"Feature Unit", FeatureUnit::SIZE as i32);
    // SAFETY: the import returned allocations of these sizes.
    let (table, unit) = unsafe { (Table::<Spot>::at(spots), FeatureUnit::at(unit)) };
    let pool = game().spot_pool();
    pool.spots().set(BlockRef::new(spots.wrapping_sub(block_base())));
    pool.feature_unit().set(BlockRef::to(unit, block_base()));
    pool.heads().set([-1, -1, 0]);
    for number in 0..SpotId::COUNT {
        let spot = table.nth(number as u32);
        spot.prev().set(if number == SpotId::COUNT - 1 { -1 } else { number as i16 + 1 });
        spot.next().set(number as i16 - 1);
    }
    game().scan_index().set(0);
    game().feature_count().set(0);
    game().features().set(BlockRef::new(0));
    unit.def().set(game().unit_defs().get());
    unit.def_index().set(0);
    unit.flags().set(0x2000_0200);
    unit.flags_114().set(1);
}

pub fn place_mission_features() {
    let mut index = 0;
    while index < import::count_mission_features() {
        let mut listed = MissionFeature::default();
        import::get_mission_feature(index, &mut listed);
        index += 1;
        if listed.name == 0 {
            continue;
        }
        // SAFETY: the mission gives the address of a text.
        let name = load::bytes_of(unsafe { Text::at(listed.name) });
        if name.is_empty() {
            continue;
        }
        let number = load::find_or_load(name);
        let feature = feature_type(number);
        let (columns, rows) = if has(feature, type_flags::SPRITE) { (0, 0) } else { footprint(feature) };
        if let Some(origin) = map_cell(listed.x - columns / 2, listed.y - rows / 2) {
            place(origin, number, Pose::default(), NO_OWNER);
        }
    }
}

/// The low 8 bits of an amount without its fraction.
fn metal_byte(metal: f32) -> u8 {
    const LIMIT: f32 = 2_147_483_648.0;
    if (-LIMIT..LIMIT).contains(&metal) {
        metal as i32 as u8
    } else {
        0
    }
}

pub fn stamp_metal() {
    let count = game().feature_count().get();
    for cell in (0..game().width().get().wrapping_mul(game().height().get())).map(cell) {
        let Some(number) = type_on(cell).filter(|&number| (number as i32) < count) else { continue };
        let feature = feature_type(number);
        let metal = feature.metal().get();
        if metal == 0.0 || !has(feature, type_flags::INDESTRUCTIBLE) {
            continue;
        }
        let (x, z) = position(cell);
        let (columns, rows) = footprint(feature);
        for z in z..z + rows {
            for x in x..x + columns {
                if let Some(under) = map_cell(x, z) {
                    under.metal().set(metal_byte(metal));
                }
            }
        }
    }
}
