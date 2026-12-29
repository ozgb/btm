//! What a player sees: positions, units and the sounds at a place.
use crate::block::{array, follow, game, has_map_flag, is_cloaked, map_flags, mask_bit, reference, screen_row, sea_level, unit_flags};
use crate::block::{viewed_player, Vec3};
use crate::cells::Map;
use crate::full_sensors;
use btm_abi::{Player, PlayerId, Unit};

/// The place in a player's explored map, and in the visibility mask, of a position on it.
#[inline(always)]
fn entry(player: Player, pos: Vec3) -> Option<u32> {
    let (x, y) = ((pos[0] >> 16) >> 5, screen_row(pos) >> 5);
    let (width, height) = (player.explored_width().get() as u32, player.explored_height().get() as u32);
    ((x as u32) < width && (y as u32) < height).then(|| width.wrapping_mul(y as u32).wrapping_add(x as u32))
}

#[inline(always)]
fn is_explored(player: Player, entry: u32) -> bool {
    let explored = player.explored().get();
    !explored.is_null() && array(explored).nth(entry).get() != 0
}

#[inline(always)]
fn is_marked(index: u8, entry: u32) -> bool {
    array(game().visibility_mask().get()).nth(entry).get() & mask_bit(index) != 0
}

/// Whether a position on the player's map has been seen by the viewed player, whoever `player` is (Q8).
#[inline(always)]
pub fn has_seen(player: Player, pos: Vec3) -> bool {
    entry(player, pos).is_some_and(|entry| is_marked(viewed_player(), entry))
}

#[inline(always)]
pub fn sees(player: Player, pos: Vec3) -> bool {
    if has_map_flag(map_flags::LINE_OF_SIGHT) {
        entry(player, pos).is_some_and(|entry| is_explored(player, entry))
    } else {
        has_seen(player, pos)
    }
}

/// Whether the player sees one of four corners of the unit's box.
pub fn sees_unit(player: Player, unit: Unit) -> bool {
    if unit.player().get().offset() == reference(player).offset() {
        return true;
    }
    if is_cloaked(unit) {
        return false;
    }
    let Some(def) = follow(unit.def().get()) else { return false };
    let [x, y, z] = unit.pos().get();
    let x = def.model_min_x().get().wrapping_add(x);
    let y = def.model_max_y().get().wrapping_add(y);
    let z = def.model_min_z().get().wrapping_add(z);
    if y < sea_level().wrapping_mul(65536) && full_sensors::flags_for(player, unit) & unit_flags::ON_SONAR == 0 {
        return false;
    }
    let [width, height, depth] = def.model_size().get();
    let (right, bottom, front) = (x.wrapping_add(width), y.wrapping_sub(height), z.wrapping_add(depth));
    sees(player, [x, y, z]) || sees(player, [right, y, z]) || sees(player, [right, bottom, front]) || sees(player, [x, bottom, front])
}

/// The players who hear a sound at a position, by bit.
pub fn hearers(pos: Vec3) -> i32 {
    // The division rounds toward zero, so a sound just off the left or top edge is on the map (Q10).
    if Map::now().get(pos[0] / 0x10_0000, pos[2] / 0x10_0000).is_none() {
        return 0;
    }
    let counts = has_map_flag(map_flags::LINE_OF_SIGHT);
    let mut hearers = 0;
    for id in PlayerId::all() {
        let player = game().player(id);
        let hears = |entry| if counts { is_explored(player, entry) } else { is_marked(id.index() as u8, entry) };
        if entry(player, pos).is_some_and(hears) {
            hearers |= 1 << id.get();
        }
    }
    hearers
}
