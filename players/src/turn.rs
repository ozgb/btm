//! A player's turn in the players phase, and the pass over all ten.
use crate::block::{after, follow, game, g_blockBase, region, sim_globals, ALIVE};
use crate::ending::{self, RESPAWN};
use crate::import::{self, deliver, GameType, Module};
use crate::{hooks, seat};
use btm_abi::{Player, PlayerId};
use core::mem::MaybeUninit;

/// The ticks between a player's updates.
const PERIOD: u32 = 30;

/// What the body of a turn comes to, as its slot returns it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Body {
    NotDue = 0,
    Done = 1,
    /// The player's economy is to be settled.
    Settle = 2,
}

/// The body of a player's turn. In the load's pass every machine still has its own local player, so its mods aren't asked.
pub fn body(id: PlayerId, in_load: bool) -> Body {
    let clock = region().update_clocks().item(id.index());
    if clock.get() > game().ticks().get() {
        return Body::NotDue;
    }
    clock.set(clock.get().wrapping_add(PERIOD));
    if id.get() == game().local_player().get() as i32 {
        ending::check(id, !in_load);
    }
    let player = game().player(id);
    if seat::still_in(player) && seat::runs_here(player) && !ending::has_ended() && !ending::is_counting() {
        Body::Settle
    } else {
        Body::Done
    }
}

/// The tail of the turn of the player `index`, which may be a number past the ten.
pub fn tail(index: u8) {
    if index != game().viewed_player().get() || GameType::now() != GameType::Multiplayer {
        return;
    }
    let count = sim_globals().economy_packet_tick();
    count.set(count.get().wrapping_add(1));
    if count.get().is_multiple_of(4) {
        if let Some(player) = follow(game().player_ref(index, g_blockBase.get())) {
            import::broadcast_player_economy(player);
        }
    }
}

pub fn finish() {
    if sim_globals().rank_compaction().get() != 0 {
        seat::compact_ranks();
    }
    if GameType::now() == GameType::Multiplayer
        && game().commander_death().get() != RESPAWN
        && !hooks::decides_matches()
        && !seat::combat_player_is_in()
    {
        ending::advance(false);
    }
}

fn is_viewed(id: PlayerId) -> bool {
    id.get() == game().viewed_player().get() as i32
}

pub fn pass(in_load: bool) {
    import::pathfinding_step();
    let mut points = [MaybeUninit::uninit(); 64];
    while import::pass_on_path_event(&mut points) {}
    for id in PlayerId::all() {
        deliver(Module::Players);
        if seat::plays(game().player(id)) {
            turn(id, in_load);
        }
    }
    deliver(Module::Players);
    finish();
}

fn turn(id: PlayerId, in_load: bool) {
    deliver(Module::Ai);
    import::update_squads(id.get());
    deliver(Module::LosRadar);
    import::refresh_unit_index(id.get());
    deliver(Module::Units);
    import::refresh_factory_index(id.get());
    deliver(Module::Ai);
    import::update_player_ai(id.get());
    update_line_of_sight(game().player(id));
    if is_viewed(id) {
        deliver(Module::LosRadar);
        import::record_radar_units();
    }
    deliver(Module::Players);
    let body = body(id, in_load);
    if body == Body::NotDue {
        return;
    }
    if body == Body::Settle {
        deliver(Module::Economy);
        import::update_player_economy(id.get());
    }
    if is_viewed(id) {
        deliver(Module::LosRadar);
        import::update_sensor_radar_and_cloak();
        deliver(Module::LosRadar);
        import::record_radar_mapped();
    }
    deliver(Module::Players);
    tail(id.get() as u8);
}

fn update_line_of_sight(player: Player) {
    let mut next = Some(player.units_begin().get());
    while let Some(reference) = next {
        // The end is read again for each unit: a delivery can move it.
        let Some(unit) = follow(reference).filter(|_| reference.offset() <= player.units_end().get().offset()) else { return };
        if unit.flags().get() & ALIVE != 0 {
            deliver(Module::LosRadar);
            import::update_unit_line_of_sight(unit);
        }
        next = after(reference);
    }
}
