//! What a match between people has come to for each player, as the mods say it, and the events of a player who leaves and of the
//! match's end (`specs/hooks.md`, section 4.9). In a match with a local player the players module raises the first and the last.
use super::hooks;
use crate::play::host::Host;
use crate::play::machine::host;
use crate::play::viewer::{as_player, NOBODY};
use crate::wasm::{AsContextMut, Error};

const MATCH_RESULT: u32 = 27;
const PLAYER_LEFT: u32 = 28;
const MATCH_ENDED: u32 = 29;

/// The mods' answers for the players some handler hears `MatchResult` for. `engine` has the engine's own answer for each that plays.
pub fn ask<C: AsContextMut<Data = Host>>(c: &mut C, engine: &[Option<i32>; 10]) -> Result<[Option<i32>; 10], Error> {
    let mut said = [None; 10];
    if !(0..10).any(|p| engine[p].is_some() && hooks::wanted(host(c), MATCH_RESULT, p as i32)) {
        return Ok(said);
    }
    as_player(c, NOBODY, |c| {
        for p in 0..10 {
            if let Some(e) = engine[p].filter(|_| hooks::wanted(host(c), MATCH_RESULT, p as i32)) {
                said[p] = Some(hooks::value(c, MATCH_RESULT, &[p as i32], e)?);
            }
        }
        hooks::deliver(c)
    })?;
    Ok(said)
}

/// Tells that the match has ended, with the result of each player that plays.
pub fn ended<C: AsContextMut<Data = Host>>(c: &mut C, results: &[Option<i32>; 10]) -> Result<(), Error> {
    for (p, r) in results.iter().enumerate() {
        if let Some(r) = r {
            tell(c, MATCH_ENDED, p as i32, &[p as i32, *r])?;
        }
    }
    Ok(())
}

/// Tells that player `p` leaves, before its units are destroyed: what the handlers send is applied first. Once a match for each player.
pub fn left<C: AsContextMut<Data = Host>>(c: &mut C, p: u8) -> Result<(), Error> {
    if !hooks::leaves(host(c), p) {
        return Ok(());
    }
    tell(c, PLAYER_LEFT, p as i32, &[p as i32])
}

fn tell<C: AsContextMut<Data = Host>>(c: &mut C, hook: u32, player: i32, words: &[i32]) -> Result<(), Error> {
    if !hooks::wanted(host(c), hook, player) {
        return Ok(());
    }
    as_player(c, NOBODY, |c| {
        hooks::tell(c, hook, words)?;
        hooks::deliver(c)
    })
}
