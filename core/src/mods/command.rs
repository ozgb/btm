//! `AllowCommand` for the commands that the engine's own code gives to a module (`specs/hooks.md`, section 4.9): a factory's queue, a
//! cancelled order and what a player gives to another. For the orders to a group of units, orders raises it itself.
use super::hooks;
use crate::play::host::Host;
use crate::play::layout_gen as L;
use crate::play::machine::{call_i, host, publish};
use crate::play::routes::{field, kind as K, Module};
use crate::wasm::{AsContextMut, Error};

const HOOK: u32 = 23;
const QUEUE: i32 = 3;
const CANCEL: i32 = 4;
const GIVE_UNIT: i32 = 5;
const GIVE_RESOURCES: i32 = 6;
const SHARE_MAP: i32 = 7;
/// The numbers of the order kinds (`specs/orders.md`) that a change of a build count gives.
const BUILDING_BUILD: i32 = 12;
const BUILD_WEAPON: i32 = 13;
const MOBILE_BUILD: i32 = 25;

/// A command's words but the place, which none of these has.
pub(super) struct Words {
    player: i32,
    command: i32,
    target: i32,
    what: i32,
    amount: i32,
    unit: i32,
    order: i32,
}

/// Publishes the command `b`, a payload with block offsets, unless a mod refuses it. What the mods send is applied after it.
pub fn give<C: AsContextMut<Data = Host>>(c: &mut C, b: &[u8]) -> Result<(), Error> {
    let Some(w) = words(c, b)? else { return publish(c, Module::Engine, b) };
    if hooks::allowed(c, HOOK, &[w.player, w.command, -1, -1, w.target, w.what, w.amount, 0, w.unit, w.order])? {
        publish(c, Module::Engine, b)?;
    }
    hooks::deliver(c)
}

/// The words of a command that some handler hears; None for one that no hook is raised for here.
pub(super) fn words<C: AsContextMut<Data = Host>>(c: &mut C, b: &[u8]) -> Result<Option<Words>, Error> {
    let Some(kind) = b.first_chunk().map(|k| u32::from_le_bytes(*k)) else { return Ok(None) };
    let command = match kind {
        K::ORDERS_QUEUE_BUILD => QUEUE,
        K::ORDERS_CANCEL => CANCEL,
        K::PLAYERS_GIVE_UNIT => GIVE_UNIT,
        K::PLAYERS_TRANSFER => GIVE_RESOURCES,
        K::LOS_RADAR_SHARE_MAP => SHARE_MAP,
        _ => return Ok(None),
    };
    if !hooks::wanted(host(c), HOOK, command) {
        return Ok(None);
    }
    let get = |name: &str| field(kind, name).and_then(|(at, _)| b.get(at..at + 4)).map_or(0, |v| i32::from_le_bytes([v[0], v[1], v[2], v[3]]));
    let mut w = Words { player: 0, command, target: -1, what: -1, amount: 0, unit: -1, order: 0 };
    if matches!(command, QUEUE | CANCEL | GIVE_UNIT) {
        let h = host(c);
        let Some(n) = unit_number(h, get("unit") as u32) else { return Ok(None) };
        let u = h.blk(get("unit") as u32);
        let moves = h.mem.r32(u + L::Unit::motion) != 0;
        (w.unit, w.player) = (n as i32, h.mem.r8(u + L::Unit::playerIndex) as i32);
        match command {
            QUEUE => {
                let name: Vec<u8> = b.get(12..43).unwrap_or_default().iter().copied().take_while(|x| *x != 0).collect();
                w.amount = get("count");
                if [b"MAKENUKE", b"MAKEANTI"].iter().any(|t| name.windows(8).any(|x| x == *t)) {
                    w.order = BUILD_WEAPON;
                } else {
                    w.what = type_number(c, &name)?;
                    if w.what == 0 {
                        return Ok(None);
                    }
                    w.order = if moves { MOBILE_BUILD } else { BUILDING_BUILD };
                }
            }
            CANCEL => w.order = get("type") & 0xff,
            _ => w.target = get("player"),
        }
    } else {
        (w.player, w.target) = (get("from"), get("to"));
        if command == GIVE_RESOURCES {
            (w.what, w.amount) = (get("resource"), f32::from_bits(get("amount") as u32) as i32);
        }
    }
    Ok(Some(w))
}

/// The number of the unit at block offset `at`, when one is there.
fn unit_number(h: &Host, at: u32) -> Option<u32> {
    let d = at.checked_sub(h.g32(L::Game::units))?;
    let n = d / L::Unit::SIZE;
    (d % L::Unit::SIZE == 0 && n < h.g16(L::Game::poolCount) as u32 && h.mem.r16(h.blk(at) + L::Unit::unitDefIndex) != 0).then_some(n)
}

fn type_number<C: AsContextMut<Data = Host>>(c: &mut C, name: &[u8]) -> Result<i32, Error> {
    let h = host(c);
    let mark = h.scratch_top;
    let at = crate::play::cmds::scratch_str(h, name);
    let t = call_i(c, Module::Units, "FindUnitTypeId", &[at as i32]);
    host(c).scratch_top = mark;
    Ok(t? & 0xffff)
}
