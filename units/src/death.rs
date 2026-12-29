//! The death of a unit (`specs/units.md`, "Definitions": Kill, Death, Wreck and the rank pass).
use crate::block::{
    clear_flags, damage_kind, definition, follow, game, is_alive, is_built, is_simulated, model_height, owner, player, plays,
    reference, sea_level, table, type_flags, unit_flags, FATAL, NO_PLAYER,
};
use crate::hooks::{self, number_delay};
use crate::import::{
    delete_script, find_slot_by_dpid, free_object_state, game_type, get_game_type, ground_height, map_cell, query_killed, send_unit_killed,
    slot_dpid, Effect, SimEvent, UnitEffect, Wreck,
};
use crate::place::detach;
use crate::references::release_all;
use crate::types;
use btm_abi::{BlockRef, Cell, Player, PlayerId, Record, Unit};

/// What a death does beside taking the unit away.
struct Toll {
    /// The kind of the damage that killed the unit.
    cause: i32,
    /// Above 0 for a unit that explodes.
    severity: i32,
    /// How often the corpse has been wrecked again, or 0 for no corpse.
    wreck_level: i32,
    is_commander: bool,
}

pub fn kill(unit: Unit, cause: i32) {
    /// Bit 0 of `Player.flags`.
    const HAS_COMMANDER: u16 = 1;
    if !is_alive(unit) {
        return;
    }
    let is_commander = is_commander(unit);
    if is_commander {
        owner(unit).flags().update(|flags| flags & !HAS_COMMANDER);
    }
    let health = unit.health().get() as i32;
    let (severity, wreck_level) = match cause {
        damage_kind::FEATURE => (0, 1),
        damage_kind::OWNER_CHANGE | damage_kind::RECLAIM | damage_kind::BUILD_DECAY => (0, 0),
        _ if health > 0 => (0, 0),
        _ => {
            let overkill = (health.wrapping_mul(-100) as u32).checked_div(definition(unit).max_health().get()).unwrap_or(0) as i32;
            let severity = overkill.wrapping_add(unit.previous_health_percent().get() as i32) / 2;
            query_killed(follow(unit.script().get()), severity.clamp(1, 100))
        }
    };
    let wreck_level = if is_built(unit) { wreck_level } else { 0 };
    let killer = slot_dpid(unit.last_attacker_player().get() as i32);
    if is_simulated(unit) {
        send_unit_killed(unit, severity, wreck_level, cause);
    }
    die(unit, Toll { cause, severity, wreck_level, is_commander }, killer);
    if is_commander && game().commander_death().get() != 0 && is_simulated(unit) {
        SimEvent::PopToGameLayout.record();
        Effect::KillUnitsOf { player: unit.player_index().get() }.publish();
    }
}

fn is_commander(unit: Unit) -> bool {
    let side = follow(owner(unit).info().get()).and_then(|info| game().side(info.side().get()));
    side.is_some_and(|side| types::compare(types::letters(side.commander()), types::letters(definition(unit).unit_name())).is_eq())
}

/// Has the unit die. `killer` is the id of the player that hit it last.
fn die(unit: Unit, toll: Toll, killer: i32) {
    let cause = toll.cause;
    hooks::destroyed(unit, cause);
    let player = owner(unit);
    let (attacker, was_carried) = (follow(unit.attacker().get()), hooks::is_carried(unit));
    if player.index().get() == game().viewed_player().get() {
        let unit_type = definition(unit);
        let (sight_distance, eye_height) = (unit_type.range().get() as i32, model_height(unit_type));
        Effect::AddEyeball { pos: unit.pos().get(), sight_distance, eye_height }.publish();
    }
    let killer = find_slot_by_dpid(killer) as u8;
    unit.last_attacker_player().set(killer);
    leave_match(unit, attacker, cause);
    credit(unit, player, attacker, killer, &toll);
    if let Some(reclaimer) = attacker.filter(|_| cause == damage_kind::RECLAIM) {
        let metal = ((1.0 - unit.build_left().get() as f64) * definition(unit).metal_cost().get() as f64) as f32;
        Effect::MetalIncome { unit: reclaimer, metal }.publish();
    }
    if toll.severity > 0 && is_built(unit) {
        hooks::detonate(unit, cause == damage_kind::SELF_DESTRUCT, was_carried);
    }
    if toll.wreck_level > 0 {
        leave_wreck(unit, toll.wreck_level, cause != damage_kind::FEATURE);
    }
    release_all(unit);
    take_away(unit);
    lose_unit(unit, player);
}

/// Takes the dying unit out of the other modules' tables, and off its carrier. Its own cargo dies with it.
fn leave_match(unit: Unit, attacker: Option<Unit>, cause: i32) {
    /// Bit 1 of `Game.mapFlags`.
    const LINE_OF_SIGHT: u16 = 2;
    UnitEffect::Died.publish(unit);
    Effect::StopOrders(unit).publish();
    SimEvent::RemoveUnitSpeech(unit).record();
    Effect::SetSquad { unit, squad: -1 }.publish();
    UnitEffect::RemoveProjectiles.publish(unit);
    if !unit.carrier().get().is_null() {
        detach(unit);
    }
    /// More than any carrier holds. A cargo that nothing takes off its carrier would come again and again.
    const MOST_CARGO: u32 = 1000;
    for _ in 0..MOST_CARGO {
        let Some(cargo) = follow(unit.cargo().get()) else { break };
        let kind = if cause == damage_kind::SELF_DESTRUCT { cause } else { damage_kind::CARRIER_DEATH };
        Effect::Damage { source: attacker, unit: cargo, amount: FATAL, kind }.publish();
        detach(cargo);
        hooks::mark_let_go(cargo);
    }
    UnitEffect::ClearFromMap.publish(unit);
    if game().map_flags().get() & LINE_OF_SIGHT != 0 {
        UnitEffect::RemoveSight.publish(unit);
    }
}

/// Counts the death for the player that lost the unit and for the one that killed it.
fn credit(unit: Unit, victim: Player, attacker: Option<Unit>, killer: u8, toll: &Toll) {
    let is_kill_of_other = is_built(unit) && unit.player_index().get() != killer;
    let has_killer = killer != NO_PLAYER;
    let local = game().local_player().get();
    let is_self_destruct = toll.cause == damage_kind::SELF_DESTRUCT;
    let is_counted = match toll.cause {
        damage_kind::WEAPON | damage_kind::CARRIER_DEATH => true,
        damage_kind::RECLAIM => has_killer && unit.player_index().get() != killer,
        damage_kind::SELF_DESTRUCT => {
            let shown = player(local).share_vision().get();
            shown.get(victim.index().get() as usize).is_none_or(|&is_shown| is_shown == 0)
        }
        _ => false,
    };
    if !is_counted {
        return;
    }
    let one_more = |count: u16| count.wrapping_add(1);
    let killing_player = has_killer.then(|| player(killer));
    victim.losses().update(one_more);
    if toll.is_commander {
        if let Some(killing_player) = killing_player.filter(|_| !is_self_destruct) {
            killing_player.commander_kills().update(one_more);
        }
        victim.commander_losses().update(one_more);
    }
    if is_kill_of_other && !is_self_destruct {
        if let Some(killing_player) = killing_player {
            killing_player.kills().update(one_more);
        }
        if let Some(attacker) = attacker {
            attacker.kill_count().update(one_more);
        }
    }
    if killer == local && !is_self_destruct {
        SimEvent::CdActivity { player: killer }.record();
    }
    if let Some(killing_player) = killing_player {
        move_up(killing_player);
        SimEvent::ScoreFlash { killer, victim: victim.index().get() }.record();
    }
}

/// The kills that the ranks go by.
fn ranked_kills(player: Player) -> i32 {
    /// The rule in which a player whose commander dies goes on.
    const COMMANDER_CONTINUES: i32 = 2;
    let kills = if game().commander_death().get() == COMMANDER_CONTINUES { player.commander_kills() } else { player.kills() };
    kills.get() as i16 as i32
}

/// Moves a player that has a new kill up before those with fewer.
fn move_up(player: Player) {
    /// The bit of `PlayerInfo.flags_9b` of a player that only watches.
    const WATCHES: u8 = 1 << 6;
    if !plays(player) || get_game_type() != game_type::MULTIPLAYER && get_game_type() != game_type::SKIRMISH {
        return;
    }
    let old_rank = player.rank().get();
    if old_rank == 0 {
        return;
    }
    let kills = ranked_kills(player);
    let mut rank = old_rank;
    for other in PlayerId::all().map(|number| game().player(number)) {
        let watches = || follow(other.info().get()).is_some_and(|info| info.flags_9b().get() & WATCHES != 0);
        if other.controller().get() != 0 && !watches() && ranked_kills(other) < kills {
            rank = rank.min(other.rank().get());
        }
    }
    if rank == old_rank {
        return;
    }
    for other in PlayerId::all().map(|number| game().player(number)) {
        if (rank..old_rank).contains(&other.rank().get()) {
            other.rank().update(|rank| rank + 1);
        }
    }
    player.rank().set(rank);
    if rank == 0 {
        SimEvent::PlayerTookLead { player: player.index().get(), kills }.record();
    }
}

/// Puts the unit's corpse on the ground, or what the corpse leaves when it is wrecked again.
fn leave_wreck(unit: Unit, level: i32, smokes: bool) {
    /// The first of the numbers that are no feature's.
    const NO_FEATURE: u16 = 0xfffb;
    const PLACE_FLAGS: u32 = 3;
    const SINKS: u32 = 4;
    let game = game();
    let mut feature = definition(unit).corpse().get();
    for _ in 1..level {
        if feature >= NO_FEATURE {
            break;
        }
        feature = table(game.features().get()).nth(feature as u32).dead().get();
    }
    if feature >= NO_FEATURE {
        return;
    }
    let Some(cell) = map_cell(unit.cell().get()) else { return };
    let ground = ground_height(unit.pos());
    let index = reference(cell).offset().wrapping_sub(game.cells().get().offset()) / Cell::SIZE;
    let width = game.width().get() as u32;
    let mut wreck = Wreck {
        kind: Wreck::KIND,
        cell_x: index.checked_rem(width).unwrap_or(0),
        cell_z: index.checked_div(width).unwrap_or(0),
        feature: feature as u32,
        flags: PLACE_FLAGS,
        player: unit.player_index().get() as i32,
        pos: unit.pos().get(),
        bank: unit.bank().get() as i32,
        heading: unit.heading().get() as u16 as i32,
        pitch: unit.pitch().get() as i32,
    };
    let is_under_water = ground <= sea_level();
    if is_under_water && definition(unit).flags1().get() & type_flags::IS_FEATURE == 0 {
        wreck.flags |= SINKS;
    }
    let is_on_ground = is_under_water && wreck.place();
    if !is_under_water {
        wreck.publish();
    }
    if smokes && !is_on_ground {
        SimEvent::WreckSmoke(unit.pos().get()).record();
    }
}

/// Frees what the unit had, and its record.
fn take_away(unit: Unit) {
    if let Some(script) = follow(unit.script().get()) {
        delete_script(script);
        unit.script().set(BlockRef::new(0));
    }
    if let Some(state) = follow(unit.state().get()) {
        free_object_state(state);
        unit.state().set(BlockRef::new(0));
    }
    if !unit.motion().get().is_null() {
        UnitEffect::DestroyMotion.publish(unit);
    }
    unit.def_index().set(0);
    unit.def().set(game().unit_defs().get());
    let delay = number_delay();
    if delay != 0 {
        unit.work_time().set(game().ticks().get().wrapping_add(delay));
    }
    clear_flags(unit, unit_flags::ALIVE | unit_flags::SELECTED | unit_flags::SELECTABLE);
}

/// Counts the unit off, and tells of a player that lost its last one.
fn lose_unit(unit: Unit, player: Player) {
    player.unit_count().update(|count| count.wrapping_sub(1));
    if player.unit_count().get() != 0 {
        return;
    }
    if get_game_type() == game_type::MULTIPLAYER {
        SimEvent::PlayerLeft { id: player.id().get() }.record();
    }
    if get_game_type() == game_type::SKIRMISH {
        SimEvent::ForcesDestroyed { player: player.index().get() }.record();
    }
    hooks::defeated(player, unit.player_index().get());
}
