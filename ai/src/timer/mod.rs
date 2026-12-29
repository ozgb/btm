//! The squads' timers, by the number of their squad.
mod assault;
mod build;
mod commander;
mod escort;
mod scout;
mod spatial;

use crate::block::{follow, record_of, ticks};
use btm_abi::{AssaultTimer, EscortTimer, Player, PlayerAi, Record, SpatialTimer, Squad, SquadManager, SquadTimer};

pub const BUILD: u32 = 1;
pub const ASSAULT: u32 = 2;
pub const ESCORT: u32 = 3;
pub const COMMANDER: u32 = 4;
pub const PLAIN: u32 = 5;
pub const SEA_ASSAULT: u32 = 6;
pub const SEA_ESCORT: u32 = 7;
pub const SCOUT: u32 = 8;
pub const SPATIAL: u32 = 9;

/// The timer of a squad, `None` for one that isn't there and for a number that no squad has.
fn timer_of(manager: SquadManager, squad: u32) -> Option<SquadTimer> {
    let timers = manager.timers();
    follow(timers.get().get(squad as usize).copied()?)
}

fn squad_of(timer: SquadTimer) -> Squad {
    record_of(timer.squad().get())
}

/// Sets how long it is until the timer runs again.
fn wait(timer: SquadTimer, time: u32) {
    timer.next().set(ticks().wrapping_add(time));
}

/// The fields that a timer has beside the common ones.
///
/// # Safety
/// The timer is of the class that has them.
pub unsafe fn fields<R: Record>(timer: SquadTimer) -> R {
    R::at(timer.addr())
}

/// Runs the timers that are due.
pub fn run_due(manager: SquadManager, player: Player, ai: Option<PlayerAi>) {
    for slot in 0..crate::squad::COUNT {
        if let Some(timer) = follow(manager.timers().item(slot as usize).get()) {
            if timer.next().get() <= ticks() {
                run(slot, timer, manager, player, ai);
            }
        }
    }
}

/// Runs one timer. Those that need the player's `PlayerAi` don't run without one.
fn run(slot: u32, timer: SquadTimer, manager: SquadManager, player: Player, ai: Option<PlayerAi>) {
    // SAFETY: `setup.rs` gives each slot a timer of the class that is asked for here.
    unsafe {
        match (slot, ai) {
            (ASSAULT | SEA_ASSAULT, _) => assault::run(player, manager, timer, fields::<AssaultTimer>(timer)),
            (ESCORT | SEA_ESCORT, _) => escort::run(player, manager, timer, fields::<EscortTimer>(timer)),
            (BUILD, Some(ai)) => build::run(player, ai, timer),
            (COMMANDER, Some(ai)) => commander::run(player, ai, manager, timer),
            (SCOUT, Some(ai)) => scout::run(player, ai, timer),
            (SPATIAL, Some(ai)) => spatial::run(player, ai, timer, fields::<SpatialTimer>(timer)),
            _ => {}
        }
    }
}
