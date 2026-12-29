//! Placing a feature on the map and taking it off.
use crate::block::{
    beside, block_base, content, feature_type, footprint, game, has, has_spot, marker, offsets, origin_of_covered, position, set_has_spot, set_owner,
    type_flags, Content, Vec3,
};
use crate::import::{self, SimEvent};
use crate::pool::{self, List, SpotId};
use btm_abi::Cell;

/// The owner of a feature that is no player's.
pub const NO_OWNER: u8 = 10;

/// Where a model stands. Without a position it is the footprint's centre, and without a rotation none.
#[derive(Clone, Copy, Default)]
pub struct Pose {
    pub pos: Option<Vec3>,
    pub rotation: Option<[i16; 3]>,
}

/// The centre of a footprint whose first cell is at (x, z), on the ground.
pub fn centre((columns, rows): (i32, i32), x: i32, z: i32) -> Vec3 {
    let x = columns.wrapping_add(x.wrapping_mul(2)).wrapping_shl(19);
    let z = rows.wrapping_add(z.wrapping_mul(2)).wrapping_shl(19);
    let height = import::ground_height(&[x, 0, z]);
    [x, height.wrapping_shl(16), z]
}

fn clear(cell: Cell) {
    cell.feature().set(marker::NONE);
    set_has_spot(cell, false);
}

/// Takes the feature of a cell off the map. False when there is none, or when it is indestructible and `force` isn't given.
pub fn remove(cell: Cell, force: bool) -> bool {
    let (mut x, mut z) = position(cell);
    let mut origin = cell;
    if let Content::Covered = content(cell) {
        let (columns, rows) = offsets(cell);
        x = x.wrapping_sub(columns);
        z = z.wrapping_sub(rows);
        origin = origin_of_covered(cell);
    }
    let Content::Origin(number) = content(origin) else { return false };
    let feature = feature_type(number);
    if !force && has(feature, type_flags::INDESTRUCTIBLE) {
        return false;
    }
    let size = footprint(feature);
    if has_spot(origin) {
        let id = SpotId::new(origin.spot().get());
        if !has(feature, type_flags::SPRITE) {
            let state = id.spot().state();
            import::emit_free_state(state.get());
            state.set(0);
        }
        pool::move_to(id, List::Free);
    }
    clear(origin);
    let width = game().width().get();
    let (columns, rows) = size;
    for row in 0..rows {
        for column in 0..columns {
            let cell = beside(origin, column, row, width);
            if cell.feature().get() == marker::COVERED {
                clear(cell);
            }
        }
    }
    import::emit_pass_maps(x as i16, z as i16, size);
    true
}

/// Places a feature whose first cell is `origin`, and gives the spot of a model. What it finds in its place it removes.
pub fn place(origin: Cell, number: u16, pose: Pose, owner: u8) -> Option<SpotId> {
    match number {
        marker::NONE => return None,
        marker::BLANK => {
            origin.feature().set(marker::BLANK);
            return None;
        }
        _ => {}
    }
    let width = game().width().get();
    let (x, z) = position(origin);
    let (x, z) = (x as i16, z as i16);
    let feature = feature_type(number);
    let size = footprint(feature);
    let (columns, rows) = size;
    if x as i32 + columns > width || z as i32 + rows > game().height().get() {
        return None;
    }
    for row in 0..rows {
        for column in 0..columns {
            let cell = beside(origin, column, row, width);
            if cell.feature().get() != marker::NONE && !remove(cell, false) {
                return None;
            }
        }
    }
    let pos = || pose.pos.unwrap_or_else(|| centre(size, x as i32, z as i32));
    let mut placed = None;
    if !has(feature, type_flags::SPRITE) {
        if pool::is_full() {
            return None;
        }
        let pos = pos();
        let state = import::new_object_state(feature.object().get()).wrapping_sub(block_base());
        let (id, spot) = pool::take()?;
        spot.feature().set(number);
        spot.damage().set(0);
        spot.cell().set([x, z]);
        spot.pos().set(pos);
        spot.rotation().set(pose.rotation.unwrap_or_default());
        spot.state().set(state);
        import::emit_init_state(state, number);
        placed = Some(id);
    }
    origin.feature().set(number);
    origin.spot().set(placed.map_or(0, SpotId::get));
    set_has_spot(origin, placed.is_some());
    set_owner(origin, owner);
    for row in 0..rows {
        for column in 0..columns {
            if (column, row) == (0, 0) {
                continue;
            }
            let cell = beside(origin, column, row, width);
            cell.feature().set(marker::COVERED);
            cell.offset_x().set(column as u8);
            cell.offset_y().set(row as u8);
            set_has_spot(cell, false);
        }
    }
    if has(feature, type_flags::GEOTHERMAL) {
        import::record(SimEvent::Plume(pos()));
    }
    import::emit_pass_maps(x, z, size);
    placed
}
