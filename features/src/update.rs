//! What the features phase does to a type, to a cell and to a spot.
use crate::block::{cell, feature_type, game, has, has_spot, marker, type_flags, type_on};
use crate::felling::replace;
use crate::fire;
use crate::import::{self, map_cell};
use crate::placing::{place, Pose, NO_OWNER};
use crate::pool::{self, spot_flags, List, SpotId};
use btm_abi::{Feature, Spot};

/// The speed at which a model sinks, downwards.
pub const SINKING: i32 = -11468;

pub fn animate(feature: Feature) {
    if has(feature, type_flags::ANIMATING) {
        import::step(feature.anim());
        import::step(feature.shadow_anim());
    }
}

/// Visits the next cell of the map, whose feature may seed another one near it.
pub fn scan() {
    let (width, height) = (game().width().get(), game().height().get());
    let index = game().scan_index().get().wrapping_sub(1);
    if index < 0 {
        game().scan_index().set(width.wrapping_mul(height).wrapping_sub(1));
        return;
    }
    game().scan_index().set(index);
    let seeding = cell(index);
    let Some(number) = type_on(seeding) else { return };
    if has_spot(seeding) {
        return;
    }
    let feature = feature_type(number);
    if import::random_int(100) >= feature.seed_chance().get() as i32 {
        return;
    }
    let spread = feature.seed_spread().get() as i32;
    let (right, down) = (import::random_int(spread), import::random_int(spread));
    let x = index.checked_rem(width).unwrap_or(0).wrapping_add(right).wrapping_sub(spread / 2);
    // By the height, not the width: Q1 of the spec.
    let z = index.checked_div(height).unwrap_or(0).wrapping_add(down).wrapping_sub(spread / 2);
    let Some(target) = map_cell(x, z) else { return };
    if seeding.unit().get() == 0 && target.feature().get() == marker::NONE {
        place(target, number, Pose::default(), NO_OWNER);
    }
}

/// Updates a spot, and gives the one that was after it in its list.
pub fn update(id: SpotId) -> Option<SpotId> {
    let spot = id.spot();
    let after = pool::after(spot);
    let feature = feature_type(spot.feature().get());
    if !has(feature, type_flags::SPRITE) {
        update_model(id, spot);
    } else if spot.flags().get() & spot_flags::BURNING != 0 {
        update_fire(spot, feature);
    } else {
        step_cursors(spot);
        if spot.anim().sequence().get().is_null() {
            let [x, z] = spot.cell().get().map(i32::from);
            replace(x, z, false);
        }
    }
    after
}

/// Moves a falling model, and has one that lies still rest.
fn update_model(id: SpotId, spot: Spot) {
    let [vx, vy, vz] = spot.velocity().get();
    if vx | vy | vz == 0 {
        pool::move_to(id, List::Rest);
        return;
    }
    let [x, y, z] = spot.pos().get();
    let y = y.wrapping_add(vy);
    spot.pos().set([x.wrapping_add(vx), y, z.wrapping_add(vz)]);
    let ground = import::cell_mean_height(spot.pos()).wrapping_shl(16);
    if y <= ground {
        spot.pos().item(1).set(ground);
        spot.velocity().set([0; 3]);
    } else if y < (game().sea_level().get() as i32) << 16 {
        spot.velocity().set([0, SINKING, 0]);
    } else {
        spot.velocity().item(1).set(vy.wrapping_sub(game().gravity().get()));
    }
}

fn update_fire(spot: Spot, feature: Feature) {
    if game().ticks().get().is_multiple_of(3) {
        fire::smoke(spot, feature);
    }
    step_cursors(spot);
    if spot.anim().sequence().get().is_null() {
        fire::burn_out(spot);
        return;
    }
    let left = spot.timer().get();
    if left > 0 && spot.flags().get() & spot_flags::NO_SEND == 0 {
        spot.timer().set(left - 1);
        if left == 1 {
            let [x, z] = spot.cell().get().map(i32::from);
            fire::spread(feature, x, z);
        }
    }
}

fn step_cursors(spot: Spot) {
    import::step(spot.anim());
    if spot.flags().get() & spot_flags::HAS_SHADOW != 0 {
        import::step(spot.shadow());
    }
}
