//! The return of the local player's commander.
use crate::block::{follow, game, reference};
use crate::import::{self, Cell, MissionParams, Resource, SimEvent, Vec3};
use crate::seat;
use btm_abi::{PlayerId, UnitDef};

const TRIES: u32 = 9999;
const HAS_RESPAWNED: u16 = 1;
const LEAST_STORAGE: i32 = 200;

pub fn respawn(local: PlayerId) {
    let host = seat::info(seat::host());
    let player = game().player(local);
    let side = seat::info(player).map_or(0, |info| info.side().get());
    // K10: a side past the five has no commander, and nothing comes back.
    let Some(side) = game().side(side) else { return };
    let unit_type = import::unit_type_named(side.commander());
    // The type must be one of the engine's unit types, and `Game.defs` set.
    let defs = game().unit_defs().get();
    if defs.is_null() || i32::from(unit_type) >= game().unit_def_count().get() {
        return;
    }
    let Some(def) = follow(defs.nth(unit_type as u32)) else { return };
    let pos = find_place(def);
    let commander = import::create_commander(local, unit_type, &pos);

    player.flags().set(player.flags().get() | HAS_RESPAWNED);
    let energy = host.map_or(0, |host| host.energy().get()) as i32;
    let metal = host.map_or(0, |host| host.metal().get()) as i32;
    player.energy_storage_bonus().set((energy * 100).max(LEAST_STORAGE) as f32);
    player.metal_storage_bonus().set((metal * 100).max(LEAST_STORAGE) as f32);
    if let Some(commander) = commander {
        let owner = commander.player_index().get() as i32;
        let unit = Some(reference(commander));
        import::emit_income(owner, unit, Resource::Energy, energy as f32 * 100.0);
        import::emit_income(owner, unit, Resource::Metal, metal as f32 * 100.0);
        import::emit_recalculate();
        import::record(SimEvent::FocusCommander);
    }
}

/// A random place that takes the unit, or the last one tried.
fn find_place(def: UnitDef) -> Vec3 {
    let (base_x, base_z) = (game().base_x().get(), game().base_y().get());
    let (margin_x, margin_z) = (base_x / 10, base_z / 10);
    let mut pos = [0; 3];
    for _ in 0..TRIES {
        let x = import::random_int(base_x.wrapping_sub(margin_x.wrapping_mul(2)));
        let z = import::random_int(base_z.wrapping_sub(margin_z.wrapping_mul(2)));
        pos = [x.wrapping_add(margin_x).wrapping_mul(65536), 0, z.wrapping_add(margin_z).wrapping_mul(65536)];
        if has_room(def, &pos) && !import::has_feature(&pos) && is_out_of_lava(&pos) {
            break;
        }
    }
    pos
}

/// Asks for the footprint at the position and the eight around it, a whole map's size apart (Q5), whatever each answers.
fn has_room(def: UnitDef, pos: &Vec3) -> bool {
    let step_x = (game().width().get() as u32).wrapping_mul(65536);
    let step_z = (game().height().get() as u32).wrapping_mul(65536);
    let cell = |at: u32| (at >> 20) as u16;
    let mut fits = 0;
    let mut z = (pos[2] as u32).wrapping_sub(step_z);
    for _ in 0..3 {
        let mut x = (pos[0] as u32).wrapping_sub(step_x);
        for _ in 0..3 {
            fits += import::can_place(def, &Cell { x: cell(x), y: cell(z) }) as u32;
            x = x.wrapping_add(step_x);
        }
        z = z.wrapping_add(step_z);
    }
    fits == 9
}

fn is_out_of_lava(pos: &Vec3) -> bool {
    let mut mission = MissionParams::default();
    import::get_mission_params(&mut mission);
    mission.lava_world() == 0 || import::cell_mean_height(pos) > game().sea_level().get() as i32
}
