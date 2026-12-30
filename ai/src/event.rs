//! The events in the module's inbox (`specs/ai.md`, `Apply`).
use crate::block::{ai_of, follow, game, has, sim, ticks, trait2};
use crate::import::random;
use crate::squad::{self, NO_SQUAD};
use crate::tables;
use crate::{effect, hooks};
use btm_abi::{record, BlockRef, Field, PlayerId, Record, Unit, UnitTypeSet};

record! {
    pub struct Header: 8 {
        kind: i32 = 0,
        unit: BlockRef<Unit> = 4,
    }

    struct SetSquad: 12 {
        squad: i32 = 8,
    }

    struct Plan: 12 {
        difficulties: u32 = 8,
    }

    struct Weight: 80 {
        scale: f32 = 8,
        fix: i32 = 12,
        types: [u8; 64] = 16,
    }

    struct Limit: 80 {
        limit: i32 = 8,
        fix: i32 = 12,
        types: [u8; 64] = 16,
    }
}

const REACT_TO_ATTACK: i32 = 224;
const REACT_TO_ATTACK_SIZE: i32 = 16;
const SET_SQUAD: i32 = 226;
const PLAN: i32 = 227;
const WEIGHT: i32 = 228;
const LIMIT: i32 = 229;
const RELOAD_PROFILES: i32 = 230;

/// The payload of an event, or `None` when the event is too small for it.
fn payload<R: Record>(event: Header, size: i32) -> Option<R> {
    // SAFETY: the event's bytes hold the record.
    (size >= R::SIZE as i32).then(|| unsafe { R::at(event.addr()) })
}

/// Applies an event of `size` bytes. `None` for one that changes nothing.
pub fn apply(event: Header, size: i32) -> Option<()> {
    let event = payload::<Header>(event, size)?;
    match event.kind().get() {
        REACT_TO_ATTACK if size >= REACT_TO_ATTACK_SIZE => react_to_attack(pool_unit(event.unit().get())?),
        SET_SQUAD => set_squad(event, payload(event, size)?)?,
        PLAN => plan(payload(event, size)?)?,
        WEIGHT => weight(payload(event, size)?)?,
        LIMIT => limit(payload(event, size)?)?,
        RELOAD_PROFILES => tables::reset_all(),
        _ => return None,
    }
    Some(())
}

/// The unit an event names, or `None` when that is not a unit of the pool.
fn pool_unit(unit: BlockRef<Unit>) -> Option<Unit> {
    let first = game().units().get().offset();
    let place = unit.offset().wrapping_sub(first);
    let in_pool = place.is_multiple_of(Unit::SIZE) && place <= game().units_end().get().offset().wrapping_sub(first);
    follow(unit).filter(|_| in_pool)
}

/// Has a computer player's commander that is hit stop, and build nothing for a while.
fn react_to_attack(unit: Unit) {
    let (Some(def), Some(player)) = (follow(unit.def().get()), follow(unit.player().get())) else { return };
    if !has(def.flags2().get(), trait2::CAPTURE) || !player.is_computer() {
        return;
    }
    if let Some(manager) = follow(player.ai().get()).filter(|_| hooks::plays(player)) {
        let wait = random(300) as u32;
        manager.next_action().set(wait.wrapping_add(ticks()).wrapping_add(30));
        effect::stop(unit);
    }
}

fn set_squad(event: Header, payload: SetSquad) -> Option<()> {
    let unit = pool_unit(event.unit().get())?;
    let squad = payload.squad().get();
    let player = follow(unit.player().get())?;
    if !(NO_SQUAD..squad::COUNT as i32).contains(&squad) || player.squads().get().is_null() {
        return None;
    }
    squad::change(unit, squad);
    Some(())
}

/// Whether the AI commands are on, by the difficulties that a plan is for.
fn plan(payload: Plan) -> Option<()> {
    const ALWAYS: u32 = 8;
    const ALL: u32 = 0xf;
    let difficulties = payload.difficulties().get();
    if difficulties & !ALL != 0 {
        return None;
    }
    let of_match = match game().difficulty().get() {
        difficulty @ 0..=2 => 1 << difficulty,
        _ => 0,
    };
    sim().ai_commands_enabled().set(has(difficulties, ALWAYS | of_match) as i32);
    Some(())
}

/// The commands' set of unit types, or `None` while the commands are off.
fn types_if_enabled(types: Field<[u8; 64]>) -> Option<UnitTypeSet> {
    // SAFETY: the field has the bytes of a set.
    (sim().ai_commands_enabled().get() != 0).then(|| unsafe { UnitTypeSet::at(types.addr()) })
}

fn weight(payload: Weight) -> Option<()> {
    let types = types_if_enabled(payload.types())?;
    scale_all(types, payload.scale().get(), payload.fix().get() != 0);
    Some(())
}

fn limit(payload: Limit) -> Option<()> {
    let types = types_if_enabled(payload.types())?;
    limit_all(types, payload.limit().get(), payload.fix().get() != 0);
    Some(())
}

/// The scaling of a WEIGHT event, or of a `weight` line, for each player that has an AI.
pub fn scale_all(types: UnitTypeSet, scale: f32, fix: bool) {
    for ai in PlayerId::all().filter(|player| !game().player(*player).ai().get().is_null()).filter_map(ai_of) {
        tables::scale_weights(ai, types, scale, fix);
    }
}

/// The limit setting of a LIMIT event, or of a `limit` line.
pub fn limit_all(types: UnitTypeSet, limit: i32, fix: bool) {
    for ai in tables::computers() {
        tables::set_limits(ai, types, limit, fix);
    }
}
