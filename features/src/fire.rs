//! Fires: how a feature is lit, burns, spreads its fire and burns out.
use crate::block::{feature_type, follow, footprint, game, has, has_spot, set_has_spot, type_flags, type_on, Vec3};
use crate::hooks::{self, Cause};
use crate::import::{self, map_cell, SimEvent};
use crate::placing::{centre, place, remove, Pose, NO_OWNER};
use crate::pool::{self, spot_flags};
use btm_abi::{Feature, Spot};

/// The places in `Feature.sequences`.
const BURNING: usize = 2;
const BURNING_SHADOW: usize = 3;

/// How far around it a fire spreads, in cells.
const REACH: i32 = 3;

/// Sets the feature at (x, z) on fire, unless it has a spot already or can't burn.
pub fn light(x: i32, z: i32) {
    let Some(cell) = map_cell(x, z) else { return };
    let Some(number) = type_on(cell) else { return };
    let feature = feature_type(number);
    let sequence = feature.sequences().item(BURNING).get();
    if sequence.is_null() || has_spot(cell) {
        return;
    }
    let Some((id, spot)) = pool::take() else { return };
    let shadow = feature.sequences().item(BURNING_SHADOW).get();
    import::start(spot.anim(), sequence, spot.shadow(), shadow);
    let half = feature.burn_time().get() >> 1;
    let time = (half as i32).wrapping_add(import::random_int(half as i32));
    let pos = [x.wrapping_shl(20), (cell.height().get() as i32) << 16, z.wrapping_shl(20)];
    let heard = import::sound_heard_mask(&pos);
    import::record(SimEvent::BurnSound { pos, heard });
    import::send_feature_burning(x, z);
    spot.feature().set(number);
    spot.cell().set([x as i16, z as i16]);
    spot.timer().set(time as u8);
    let mut flags = spot.flags().get() & !(spot_flags::HAS_SHADOW | spot_flags::NO_SEND) | spot_flags::BURNING;
    if !shadow.is_null() {
        flags |= spot_flags::HAS_SHADOW;
    }
    spot.flags().set(flags);
    cell.spot().set(id.get());
    set_has_spot(cell, true);
}

/// Puts the burnt type in the place of a feature whose fire has ended.
pub fn burn_out(spot: Spot) {
    let [x, z] = spot.cell().get().map(i32::from);
    let Some(cell) = map_cell(x, z) else { return };
    hooks::destroyed(cell, x, z, Cause::Fire);
    remove(cell, false);
    place(cell, feature_type(spot.feature().get()).burnt().get(), Pose::default(), NO_OWNER);
}

/// Lights the feature at (x, z), if it can burn, with the chance of its type.
fn try_to_light(x: i32, z: i32) {
    let Some(cell) = map_cell(x, z) else { return };
    let Some(number) = type_on(cell) else { return };
    if has_spot(cell) {
        return;
    }
    let feature = feature_type(number);
    if has(feature, type_flags::FLAMMABLE) && import::random_int(100) < feature.spread_chance().get() as i32 {
        light(x, z);
    }
}

/// Spreads the fire of a feature at (x, z) around it and downwind, and does its damage.
pub fn spread(feature: Feature, x: i32, z: i32) {
    for near_z in z - REACH..=z + REACH {
        for near_x in x - REACH..=x + REACH {
            if (near_x, near_z) != (x, z) {
                try_to_light(near_x, near_z);
            }
        }
    }
    let wind = (game().wind_x().get(), game().wind_z().get());
    let mut point = (x.wrapping_shl(16), z.wrapping_shl(16));
    let mut last = (x, z);
    for _ in 0..5 {
        point.0 = point.0.wrapping_add(wind.0.wrapping_mul(2));
        point.1 = point.1.wrapping_add(wind.1.wrapping_mul(2));
        let cell = (point.0 >> 16, point.1 >> 16);
        if cell != last {
            try_to_light(cell.0, cell.1);
            last = cell;
        }
    }
    if let Some(weapon) = follow(feature.burn_weapon().get()) {
        let pos = centre(footprint(feature), x, z);
        if let Some(weapon) = game().weapon_id(weapon) {
            import::emit_area_damage(weapon, pos);
        }
    }
}

/// A puff of smoke from somewhere on the picture that a burning spot shows.
pub fn smoke(spot: Spot, feature: Feature) {
    let [x, z] = spot.cell().get().map(i32::from);
    let [x, y, z]: Vec3 = centre(footprint(feature), x, z);
    let frame = import::current_frame(spot.anim());
    let (draw_x, draw_y) = (import::main_draw(), import::main_draw());
    let (width, height, x_offset, y_offset) =
        frame.map_or((0, 0, 0, 0), |frame| (frame.width().get(), frame.height().get(), frame.x_offset().get(), frame.y_offset().get()));
    let scaled = |draw: i32, range: u16| ((draw as u32).wrapping_mul(range as u32) >> 15) as i32;
    let right = scaled(draw_x, width >> 1) - x_offset as i32 + (width >> 2) as i32;
    let up = 2 * (y_offset as i32 - scaled(draw_y, height >> 1)) - 2 * (height >> 2) as i32;
    let pos = [x.wrapping_add(right.wrapping_shl(16)), y.wrapping_add(up.wrapping_shl(16)), z];
    import::record(SimEvent::Smoke(pos));
}
