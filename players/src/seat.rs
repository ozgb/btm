//! Who plays, and the words of `specs/players.md`, "Words used here", for it.
use crate::block::{follow, game};
use btm_abi::{Player, PlayerId, PlayerInfo};

/// Bit 0 of `flags_97`.
const HOST: u8 = 1;
/// Bit 6 of `flags_9b`, the info flag 0x40: the player only watches.
pub const WATCHES: u8 = 0x40;
/// Bit 7 of `flags_9b`: the host lets the defeated watch.
pub const WATCHING_ALLOWED: u8 = 0x80;
/// Bit 1 of `flags_9d`.
const ALLIED_VICTORY: u8 = 2;

/// The `index` of a record that no one holds.
const NO_INDEX: u8 = 10;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Controller {
    /// A person at this machine.
    Human,
    Computer,
    /// A player of another machine.
    Remote,
}

impl Controller {
    pub fn of(player: Player) -> Option<Self> {
        match player.controller().get() {
            1 => Some(Controller::Human),
            2 => Some(Controller::Computer),
            3 => Some(Controller::Remote),
            _ => None,
        }
    }
}

pub fn info(player: Player) -> Option<PlayerInfo> {
    follow(player.info().get())
}

pub fn is_active(player: Player) -> bool {
    player.active().get() != 0
}

pub fn plays(player: Player) -> bool {
    is_active(player) && Controller::of(player).is_some() && player.index().get() != NO_INDEX
}

/// Whether this machine runs the player.
pub fn runs_here(player: Player) -> bool {
    matches!(Controller::of(player), Some(Controller::Human | Controller::Computer))
}

pub fn still_in(player: Player) -> bool {
    plays(player) && (player.unit_count().get() != 0 || player.units_created().get() == 0)
}

pub fn watches(player: Player) -> bool {
    info(player).is_some_and(|info| info.flags_9b().get() & WATCHES != 0)
}

pub fn wants_allied_victory(player: Player) -> bool {
    info(player).is_some_and(|info| info.flags_9d().get() & ALLIED_VICTORY != 0)
}

pub fn computer_is_in() -> bool {
    everyone().any(|player| still_in(player) && Controller::of(player) == Some(Controller::Computer))
}

pub fn combat_player_is_in() -> bool {
    everyone().any(|player| {
        let fights = match Controller::of(player) {
            Some(Controller::Human) => true,
            Some(Controller::Remote) => info(player).is_some_and(|info| info.kind().get() == 1),
            _ => false,
        };
        fights && still_in(player) && !watches(player)
    })
}

/// The record of the host, or the one of no player.
pub fn host() -> Player {
    let is_host = |player: &Player| {
        player.controller().get() != 0 && info(*player).is_some_and(|info| info.flags_97().get() & HOST != 0)
    };
    everyone().find(is_host).unwrap_or(game().no_player())
}

fn everyone() -> impl Iterator<Item = Player> {
    PlayerId::all().map(|player| game().player(player))
}

fn counts_for_rank(player: Player) -> bool {
    still_in(player) && !watches(player)
}

/// Closes the gaps in the ranks, looking at each place once.
pub fn compact_ranks() {
    for place in 0..game().player_count().get() {
        let held = everyone().any(|player| counts_for_rank(player) && player.rank().get() as u16 == place);
        if held {
            continue;
        }
        for player in everyone() {
            let rank = player.rank().get();
            if rank as u16 > place && counts_for_rank(player) {
                player.rank().set(rank - 1);
            }
        }
    }
}
