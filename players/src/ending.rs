//! The end of the match: who has won, the countdown, and the defeated local player.
use crate::block::{conditions, game, region};
use crate::conditions::{all_victories_met, any_defeat_met};
use crate::import::{self, GameType, SimEvent};
use crate::{hooks, respawn, seat};
use btm_abi::{MissionConditions, Player, PlayerId};

/// `Game.commanderDeath` when a commander comes back.
pub const RESPAWN: i32 = 2;

/// Bits of `Game.endGameFlags`.
const ENDED: u16 = 4;
const WON: u16 = 0x20;
const LOST: u16 = 0x40;

/// `Game.mapFlags` 1 and 2.
const MAP_FLAGS: u16 = 3;

/// The countdown when it starts.
const COUNTDOWN: i16 = 4;
const NOT_COUNTING: i16 = -1;

/// What a match has come to for a player.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    GoesOn = 0,
    Won = 1,
    Lost = 2,
}

pub fn has_ended() -> bool {
    game().end_flags().get() & ENDED != 0
}

pub fn is_counting() -> bool {
    region().countdown().get() >= 0
}

/// Ends the game with no winner.
pub fn leave() {
    let flags = game().end_flags();
    flags.set(flags.get() | ENDED);
}

pub fn end(victory: bool) {
    hooks::match_ends(if victory { Outcome::Won } else { Outcome::Lost });
    let flags = game().end_flags();
    flags.set(flags.get() | ENDED | if victory { WON } else { LOST });
    game().end_victory().set(victory as u8);
}

/// Starts the countdown, or takes one off it and ends the match below 0.
pub fn advance(victory: bool) {
    let countdown = region().countdown();
    let left = countdown.get();
    if left < 0 {
        countdown.set(COUNTDOWN);
        return;
    }
    countdown.set(left - 1);
    if left == 0 {
        end(victory);
    }
}

/// Looks whether the match is over for the local player.
pub fn check(local: PlayerId, asks_mods: bool) {
    let game_type = GameType::now();
    let player = game().player(local);
    let campaign = game_type == GameType::Campaign;
    let watches = !campaign && seat::is_active(player) && seat::watches(player);
    let engine = if campaign {
        if has_won(local) {
            Outcome::Won
        } else if has_lost(player) {
            Outcome::Lost
        } else {
            Outcome::GoesOn
        }
    } else if !watches && has_lost(player) {
        Outcome::Lost
    } else if has_won(local) {
        Outcome::Won
    } else {
        Outcome::GoesOn
    };
    let answer = if asks_mods { hooks::match_result(local, engine) } else { None };
    match answer.unwrap_or(engine) {
        Outcome::Won => advance(true),
        // The engine's own defeat may bring the commander back or go on to watching. One that only a mod sees ends the match.
        Outcome::Lost if campaign || watches || engine != Outcome::Lost => advance(false),
        Outcome::Lost => defeat(local),
        Outcome::GoesOn if answer.is_some() => region().countdown().set(NOT_COUNTING),
        Outcome::GoesOn => {}
    }
}

fn active_conditions() -> Option<MissionConditions> {
    conditions().filter(|conditions| conditions.active().get() != 0)
}

fn has_won(local: PlayerId) -> bool {
    let Some(conditions) = active_conditions() else { return false };
    match GameType::now() {
        GameType::Campaign => all_victories_met(conditions),
        GameType::Skirmish => {
            let allied = game().player(local).allied();
            PlayerId::all().all(|other| {
                other == local || allied.item(other.index()).get() != 0 || game().player(other).unit_count().get() == 0
            })
        }
        GameType::Multiplayer => is_allied_victory(local),
        GameType::Other => false,
    }
}

fn has_lost(local: Player) -> bool {
    let Some(conditions) = active_conditions() else { return false };
    match GameType::now() {
        GameType::Campaign => any_defeat_met(conditions),
        GameType::Skirmish | GameType::Multiplayer => local.unit_count().get() == 0,
        GameType::Other => false,
    }
}

/// Whether every player left is an ally of the local one, by its own word too, and of every other one left.
fn is_allied_victory(local: PlayerId) -> bool {
    game().commander_death().get() != RESPAWN && PlayerId::all().all(|other| other == local || lets_win(other, local))
}

fn lets_win(id: PlayerId, local: PlayerId) -> bool {
    let (player, local) = (game().player(id), game().player(local));
    if !seat::plays(player) || seat::watches(player) {
        return true;
    }
    if player.units_created().get() == 0 {
        return false;
    }
    player.unit_count().get() == 0
        || seat::wants_allied_victory(player)
            && seat::wants_allied_victory(local)
            && local.allied().item(id.index()).get() != 0
            && local.allied_by().item(id.index()).get() != 0
            && PlayerId::all().all(|other| player.allied().item(other.index()).get() != 0 || !seat::still_in(game().player(other)))
}

/// The local player's defeat, outside a campaign: the countdown, and then the commander comes back or the player watches.
fn defeat(local: PlayerId) {
    let countdown = region().countdown();
    let left = countdown.get();
    countdown.set(if left < 0 { COUNTDOWN } else { left - 1 });
    if left != 0 {
        return;
    }
    if game().commander_death().get() == RESPAWN {
        respawn::respawn(local);
    } else {
        watch_or_end(local);
    }
}

fn watch_or_end(id: PlayerId) {
    let game_type = GameType::now();
    let local = game().player(id);
    let was_rejected = local.reject_reason().get() != 0;
    let computer_is_in = seat::computer_is_in();
    let may_watch = || computer_is_in || seat::info(seat::host()).is_some_and(|info| info.flags_9b().get() & seat::WATCHING_ALLOWED != 0);
    if game_type != GameType::Multiplayer || was_rejected || !may_watch() {
        hooks::match_ends(Outcome::Lost);
        let flags = game().end_flags();
        flags.set(flags.get() | ENDED | if was_rejected { 0 } else { LOST });
        game().end_victory().set(0);
        return;
    }
    if let Some(info) = seat::info(local) {
        info.flags_9b().set(info.flags_9b().get() | seat::WATCHES);
    }
    let map_flags = game().map_flags();
    map_flags.set(map_flags.get() & !MAP_FLAGS);
    import::emit_recalculate();
    import::broadcast_player_info();
    if !computer_is_in {
        import::record(SimEvent::WatchPrompt(id));
    } else if seat::combat_player_is_in() {
        import::record(SimEvent::WatchModeNotice(id));
        game().end_victory().set(0);
    }
}
