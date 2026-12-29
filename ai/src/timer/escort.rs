//! `EscortTimer`: a squad that goes where another one is.
use super::{squad_of, timer_of, wait};
use crate::effect::{Command, Queue};
use crate::import::Mode;
use crate::squad;
use btm_abi::{EscortTimer, Player, SquadManager, SquadTimer};

pub fn run(player: Player, manager: SquadManager, timer: SquadTimer, escort: EscortTimer) {
    wait(timer, 150);
    let squad = squad_of(timer);
    let Some(other) = timer_of(manager, escort.other().get()) else { return };
    if squad::size(squad) == 0 {
        return;
    }
    if let Some(pos) = squad::middle(squad_of(other)) {
        squad::command(player, squad, &Command::at(Mode::Move, Queue::Replace, pos));
    }
}
