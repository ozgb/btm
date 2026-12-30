//! The setting up of the players when a match loads.
use crate::block::{game, g_blockBase, reference, region};
use crate::import::{self, GameType};
use crate::seat::{self, is_active, Controller};
use btm_abi::{BlockArray, BlockRef, Field, Player, PlayerId, Record};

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
    if !player.explored().get().is_null() {
        import::sim_free(g_blockBase.get().wrapping_add(player.explored().get().offset()));
    }
    let address = if size != 0 { import::sim_alloc(size) } else { 0 };
    let explored = if address != 0 { address.wrapping_sub(g_blockBase.get()) } else { 0 };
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

/// Writes `text` and its NUL over the start of a name field, and no other byte of it.
fn write_text(field: Field<[u8; 30]>, text: &[u8]) {
    let mut bytes = field.get();
    bytes[..text.len()].copy_from_slice(text);
    bytes[text.len()] = 0;
    field.set(bytes);
}

/// `SetupPlayerSlot(player, type)`: fills a player slot. A slot above 10 is passed over.
pub fn setup_slot(slot: i32, kind: i32) {
    let slot = slot & 0xff;
    let player = match PlayerId::new(slot) {
        Some(id) => game().player(id),
        None if slot == PlayerId::COUNT as i32 => game().no_player(),
        None => return,
    };
    let s = slot as u8;
    let kind_byte = kind as u8;
    for row in [player.allied(), player.allied_by(), player.share_los(), player.share_vision(), player.share_mapping()] {
        row.set([0; 11]);
    }
    player.controller().set(kind_byte);
    let info = seat::info(player);
    if kind != 3 {
        if let Some(info) = info {
            info.kind().set(kind_byte);
        }
    }
    player.allied_by().item(s as usize).set(1);
    player.allied().item(s as usize).set(1);
    player.ai().set(BlockRef::new(0));
    player.index().set(s);
    player.rank().set(s);
    player.start_pos().set(s);
    player.active().set(1);
    player.alliance().set(5);
    player.id().set(s as u32);
    player.lobby_data_synced().set(0);
    player.reject_reason().set(0);
    if let Some(info) = info {
        info.flags_9b().update(|flags| flags & !0x20);
    }
    if matches!(GameType::now(), GameType::Campaign | GameType::Skirmish) {
        match kind {
            1 => write_text(player.name(), b"Player"),
            2 if info.is_some_and(|info| info.side().get() == 0) => write_text(player.name(), b"Arm"),
            2 => write_text(player.name(), b"Core"),
            _ => {}
        }
        let name = player.name().get();
        let length = name.iter().position(|&byte| byte == 0).unwrap_or(name.len() - 1) + 1;
        let mut full = player.full_name().get();
        full[..length].copy_from_slice(&name[..length]);
        player.full_name().set(full);
    }
}

/// The integer a float truncates to, as the low 32 bits of the 64-bit truncation: 0 for NaN, an infinity or 2^63 and above.
fn low_int(value: f32) -> i32 {
    const TWO_63: f32 = 9223372036854775808.0;
    let magnitude = f32::from_bits(value.to_bits() & 0x7fff_ffff);
    if magnitude < TWO_63 {
        (value as i64) as i32
    } else {
        0
    }
}

/// `InitPlayerResources()`: the starting metal and energy of each of the ten players.
pub fn init_resources() {
    for id in PlayerId::all() {
        let player = game().player(id);
        match GameType::now() {
            GameType::Campaign => {
                let mut params = import::MissionParams::default();
                import::get_mission_params(&mut params);
                let (energy, metal) = (params.start_energy(id), params.start_metal(id));
                player.flags().update(|flags| flags | 1);
                player.energy_storage_bonus().set(low_int(energy).max(200) as f32);
                player.metal_storage_bonus().set(low_int(metal).max(200) as f32);
                player.energy().set(energy);
                player.metal().set(metal);
            }
            GameType::Skirmish => {
                let table = game().options().get();
                if table != 0 {
                    let entry = table.wrapping_add(24 * id.index() as u32);
                    // SAFETY: the options table has an entry of six ints for each player.
                    let (metal, energy) = unsafe { (Field::<i32>::at(entry + 12).get(), Field::<i32>::at(entry + 16).get()) };
                    player.energy().set(energy as f32);
                    player.metal().set(metal as f32);
                }
            }
            GameType::Multiplayer => {
                let host = seat::host();
                let host = if host.addr() == game().no_player().addr() { player } else { host };
                if let Some(info) = seat::info(host) {
                    player.energy().set((info.energy().get() as i32 * 100) as f32);
                    player.metal().set((info.metal().get() as i32 * 100) as f32);
                }
            }
            GameType::Other => {}
        }
    }
}

/// `RebuildAIFeatureCells()`: the feature cells of each computer player that has an AI.
pub fn rebuild_feature_cells() {
    for id in PlayerId::all() {
        if !game().player(id).ai().get().is_null() {
            import::rebuild_feature_cells(id.get());
        }
    }
}
