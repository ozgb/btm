//! How a unit stands on the ground or on the water.
use crate::block::{
    block_base, clear_flags, definition, game, has, is_living, known, layer, model_height, sea_level, table, ticks, type_flags, unit_flags, whole,
    whole_height,
};
use crate::import::{ground_height, start_now_with};
use crate::math::{angle_of_vector, scaled_cosine, Turn};
use btm_abi::{Face, Table, Unit, Vertex, VertexIndex};

/// The bob of a corner of a unit that hovers, which is less when the unit moves and stops when it has stood for a while.
fn bob(unit: Unit, corner: usize) -> i32 {
    const STILL: u32 = 60;
    let ticks = ticks();
    let angle = ((ticks & 31) + 8 * corner as u32).wrapping_mul(2048).wrapping_add(unit.hover_bob_phase().get() as u32) & 0xffff;
    let half_speed = definition(unit).max_velocity().get() / 2;
    if half_speed == 0 {
        return 0;
    }
    let motion = known(unit.motion().get());
    let speed = motion.speed().get().min(half_speed);
    let part = ((speed as i64 * 65536) / half_speed as i64) as i32;
    let height = 2i32.wrapping_sub(((part as i64 * 2) >> 16) as i32);
    let still = ticks.wrapping_sub(motion.last_move_tick().get()).min(STILL);
    let height = height.wrapping_sub(((height as u32).wrapping_mul(still) / STILL) as i32);
    scaled_cosine(angle, height)
}

/// Puts the unit on the ground under the four corners of its model's base, and tilts it.
fn align(unit: Unit) {
    let game = game();
    // SAFETY: the table has the model of each unit type, and the load has checked the faces and the vertices of a model.
    let (vertices, corners) = unsafe {
        let models = game.models().get().get(block_base());
        let Some(model) = models.nth(unit.def_index().get() as u32).get().get() else { return };
        let first = model.first_face().get();
        if first < 0 || first >= model.face_count().get() {
            return;
        }
        let face = Table::<Face>::at(model.faces().get().addr()).nth(first as u32);
        if face.vertex_count().get() < 4 {
            return;
        }
        (Table::<Vertex>::at(model.vertices().get().addr()), Table::<VertexIndex>::at(face.indices().get()))
    };
    let (width, height) = (game.width().get() as u32, game.height().get() as u32);
    let cells = table(game.cells().get());
    let hovers = definition(unit).flags1().get() & type_flags::CAN_HOVER != 0 && is_living(unit);
    let [unit_x, _, unit_z] = unit.pos().get();
    let sea = sea_level();
    let turn = Turn::new(unit.heading().get() as u32);
    let (mut heights, mut xs, mut zs) = ([0i32; 4], [0i32; 4], [0i32; 4]);
    for corner in 0..4 {
        let vertex = vertices.nth(corners.nth(corner as u32).index().get() as u32);
        let (x, z) = (vertex.x().get(), vertex.z().get());
        (xs[corner], zs[corner]) = (x, z);
        let (turned_x, turned_z) = turn.apply(x, z);
        let x = whole(turned_x.wrapping_add(unit_x));
        let z = whole(unit_z.wrapping_sub(turned_z));
        let (column, row) = ((x >> 4) as u32, (z >> 4) as u32);
        if column >= width.wrapping_sub(1) || row >= height.wrapping_sub(1) {
            return;
        }
        let height_at = |x: u32, z: u32| cells.nth(z.wrapping_mul(width).wrapping_add(x)).height().get() as i32;
        let between = |a: i32, b: i32, part: i32| a + (b - a) * (part & 15) / 16;
        let above = between(height_at(column, row), height_at(column + 1, row), x);
        let below = between(height_at(column, row + 1), height_at(column + 1, row + 1), x);
        let ground = between(above, below, z);
        heights[corner] = if hovers { ground.max(sea).wrapping_add(bob(unit, corner)) } else { ground };
    }
    let front = heights[0].wrapping_add(heights[1]) / 2;
    let back = heights[2].wrapping_add(heights[3]) / 2;
    whole_height(unit).set((front.wrapping_add(back) / 2) as i16);
    let depth = whole(zs[0].wrapping_sub(zs[3]).wrapping_abs());
    let breadth = whole(xs[0].wrapping_sub(xs[1]).wrapping_abs());
    unit.pitch().set(angle_of_vector(back.wrapping_sub(front), depth as i16 as i32) as i16);
    unit.bank().set(angle_of_vector(heights[0].wrapping_sub(heights[1]), breadth as i16 as i32) as i16);
}

/// Sets the height of a unit that moved, or that hovers.
pub fn set_height(unit: Unit) {
    let unit_type = definition(unit);
    let flags = unit_type.flags1().get();
    let hovers = flags & type_flags::CAN_HOVER != 0;
    if !has(unit, unit_flags::MOVED) && !hovers {
        return;
    }
    clear_flags(unit, unit_flags::MOVED);
    if unit.motion().get().is_null() || layer(unit) != unit_flags::ON_GROUND {
        return;
    }
    let afloat = || sea_level() - unit_type.draft().get() as i32;
    let height = if flags & type_flags::UPRIGHT != 0 {
        let ground = ground_height(unit.pos());
        if hovers { ground.max(afloat()) } else { ground }
    } else if flags & type_flags::FLOATER != 0 {
        afloat()
    } else {
        return align(unit);
    };
    unit.pos().item(1).set(height << 16);
}

/// Tells the unit's script when it stands otherwise to the water than it did.
pub fn update_water_state(unit: Unit) {
    const OFF_THE_MAP: u32 = 0;
    const AT_THE_SHORE: u32 = 1;
    const AFLOAT: u32 = 2;
    const UNDER_WATER: u32 = 3;
    const ABOVE_WATER: u32 = 4;
    let unit_type = definition(unit);
    let height = whole_height(unit).get() as i32;
    let sea = sea_level();
    let old = unit.sfx_occupy().get();
    let new = if !matches!(layer(unit), unit_flags::ON_GROUND | unit_flags::IN_AIR) {
        OFF_THE_MAP
    } else if height > sea {
        ABOVE_WATER
    } else if model_height(unit_type) + height < sea {
        UNDER_WATER
    } else if unit_type.draft().get() as i32 + height == sea {
        AFLOAT
    } else if height - sea > -5 {
        AT_THE_SHORE
    } else {
        old
    };
    if new != old {
        start_now_with(unit, c"setSFXoccupy", new as i32);
        unit.sfx_occupy().set(new);
    }
}
