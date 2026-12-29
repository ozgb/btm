//! The setting up of the players when a match loads.
use crate::block::{game, reference, region, g_blockBase};
use crate::import;
use crate::seat::{is_active, Controller};
use btm_abi::{BlockArray, Player, PlayerId};

pub fn set_up(id: PlayerId) {
    let player = game().player(id);
    if player.controller().get() == 0 {
        return;
    }
    let ticks = game().ticks().get();
    region().update_clocks().item(id.index()).set(ticks);
    region().win_clocks().item(id.index()).set(ticks);
    player.display_timer().set(ticks);
    if player.econ().get().is_null() {
        if let Some(econ) = import::alloc() {
            player.econ().set(reference(econ));
        }
    }
    import::emit_economy_reset(id);
    make_explored_map(player);
    clear_economy(player);
    player.flags().set(player.flags().get() & !1);
    for count in [player.kills(), player.losses(), player.commander_kills(), player.commander_losses()] {
        count.set(0);
    }
    player.unused_100().set(0xffff);
    player.unused_102().set(0xffff);
    import::create_squads(player);
    if !is_active(player) || Controller::of(player) != Some(Controller::Remote) {
        let index = player.index().get() as i32;
        import::create_squad_manager(player);
        import::create_player_ai(index);
        import::create_unit_index(index);
        import::create_factory_index(index);
    }
}

fn make_explored_map(player: Player) {
    let (width, height) = (game().width().get() / 2, game().height().get() / 2);
    let size = height.wrapping_mul(width).wrapping_add(7) & !7;
    player.explored_width().set(width);
    player.explored_height().set(height);
    player.explored_size().set(size);
    let explored = if size != 0 { import::sim_alloc(size).wrapping_sub(g_blockBase.get()) } else { 0 };
    player.explored().set(BlockArray::new(explored));
}

fn clear_economy(player: Player) {
    player.energy().set(0.0);
    player.energy_income().set(0.0);
    player.energy_usage().set(0.0);
    player.energy_capacity().set(0.0);
    player.metal().set(0.0);
    player.metal_income().set(0.0);
    player.metal_usage().set(0.0);
    player.metal_capacity().set(0.0);
    player.total_energy_produced().set(0.0);
    player.total_metal_produced().set(0.0);
    player.total_energy_consumed().set(0.0);
    player.total_metal_consumed().set(0.0);
    player.energy_wasted().set(0.0);
    player.metal_wasted().set(0.0);
    player.share_energy().set(0.0);
    player.share_metal().set(0.0);
}
