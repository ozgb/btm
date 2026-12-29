//! The events of the inbox (`specs/units.md`, "Apply").
use crate::activation::change;
use crate::block::{
    activation_flags, clear_flags, damage_kind, definition, dirty_flags, follow, game, is_alive, is_in_memory, is_used, known, pool,
    reference, set_flags, unit_flags, with_bits, Vec3, FATAL, NO_PLAYER,
};
use crate::construction::{decay, finish, repair};
use crate::create::{capture, create, holds_number, NewUnit};
use crate::death::kill;
use crate::ground::update_water_state;
use crate::hooks;
use crate::load;
use crate::import::{order_flags, send_ownership_transfer, speak, Effect, Speech};
use crate::place::{attach, place, set_layer};
use crate::references::{is_listed, notify, unlink};
use crate::types;
use btm_abi::{record, BlockRef, PathOrderAttach, PlayerId, Record, Unit};

/// The numbers of the events.
mod kind {
    pub const SET_STATE_BITS: i32 = 352;
    pub const SET_FLAGS: i32 = 353;
    pub const SET_NET_DIRTY: i32 = 354;
    pub const SET_WORK_TIME: i32 = 355;
    pub const SET_POSITION: i32 = 356;
    pub const ATTACH_TO_PIECE: i32 = 357;
    pub const FINISH_CONSTRUCTION: i32 = 358;
    pub const BUILD_DECAY: i32 = 359;
    pub const REPAIR: i32 = 360;
    pub const UNLINK: i32 = 361;
    pub const SET_STANCE: i32 = 362;
    pub const SET_ANGLES: i32 = 363;
    pub const SET_BUILD_STATE: i32 = 364;
    pub const TURN: i32 = 365;
    pub const MOVE: i32 = 366;
    pub const CHANGE_CELL: i32 = 367;
    pub const SET_MOVED: i32 = 384;
    pub const SFX_OCCUPY: i32 = 385;
    pub const SCRIPT_VALUE: i32 = 386;
    pub const NOTIFY_REFS: i32 = 387;
    pub const ATTACKED_SPEECH: i32 = 388;
    pub const MARK_DAMAGED: i32 = 389;
    pub const DAMAGE_RECORD: i32 = 390;
    pub const SET_HEALTH: i32 = 391;
    pub const KILL: i32 = 392;
    pub const SEND: i32 = 393;
    pub const CAPTURE: i32 = 394;
    pub const CREATE: i32 = 395;
    pub const KILL_ALL: i32 = 396;
    pub const RELOAD_TYPE: i32 = 397;
    pub const FORGET_ATTACKER: i32 = 398;
}

record! {
    /// What every event starts with, and all of some.
    pub struct Header: 8 {
        kind: i32 = 0,
        unit: BlockRef<Unit> = 4,
    }

    struct SetStateBits: 16 {
        mask: u32 = 8,
        is_set: i32 = 12,
    }

    /// Of `SET_FLAGS` and `SET_NET_DIRTY`.
    struct ChangeFlags: 16 {
        clear: u32 = 8,
        set: u32 = 12,
    }

    struct SetWorkTime: 12 {
        until: u32 = 8,
    }

    struct SetPosition: 24 {
        pos: Vec3 = 8,
        layer: u32 = 20,
    }

    struct AttachToPiece: 20 {
        target: BlockRef<Unit> = 8,
        piece: i32 = 12,
        mode: i32 = 16,
    }

    struct FinishConstruction: 12 {
        builder: BlockRef<Unit> = 8,
    }

    struct BuildDecay: 12 {
        work: i32 = 8,
    }

    struct Repair: 16 {
        builder: BlockRef<Unit> = 8,
        amount: f32 = 12,
    }

    struct Unlink: 12 {
        link: BlockRef<PathOrderAttach> = 8,
    }

    struct SetStance: 24 {
        fields: u32 = 8,
        move_order: u32 = 12,
        fire_order: u32 = 16,
        group: u32 = 20,
    }

    struct SetAngles: 24 {
        fields: u32 = 8,
        /// The bank, the heading and the pitch.
        angles: [i32; 3] = 12,
    }

    struct SetBuildState: 16 {
        build_left: f32 = 8,
        health: i32 = 12,
    }

    struct Turn: 12 {
        delta: i32 = 8,
    }

    struct Move: 20 {
        pos: Vec3 = 8,
    }

    struct ChangeCell: 32 {
        pos: Vec3 = 8,
        cell: [i32; 2] = 20,
        layer: u32 = 28,
    }

    struct SetMoved: 12 {
        moved: u32 = 8,
    }

    struct ScriptValue: 16 {
        which: i32 = 8,
        value: u32 = 12,
    }

    struct NotifyRefs: 12 {
        status: u32 = 8,
    }

    struct DamageRecord: 16 {
        kind: i32 = 8,
        attacker: BlockRef<Unit> = 12,
    }

    struct SetHealth: 16 {
        health: i32 = 8,
        dying: i32 = 12,
    }

    struct Kill: 12 {
        self_destruct: i32 = 8,
    }

    struct Send: 12 {
        player: i32 = 8,
    }

    pub struct Capture: 48 {
        player: i32 = 8,
        /// Whether the event has the state of the unit, which comes from another machine then.
        present: i32 = 12,
        hit_points: i32 = 16,
        build_percent: i32 = 20,
        /// The bank, the heading and the pitch.
        angles: [i32; 3] = 24,
        stockpiles: [i32; 3] = 36,
    }

    struct Create: 28 {
        player: u32 = 8,
        unit_type: u32 = 12,
        pos: Vec3 = 16,
    }

    struct ReloadType: 12 {
        unit_type: u32 = 8,
    }
}

/// The event with the payload of its kind, when its size has room for one.
fn payload<R: Record>(event: Header, size: u32) -> Option<R> {
    // SAFETY: `apply` found the event in the memory, up to its size or to more than any kind has.
    (size >= R::SIZE).then(|| unsafe { R::at(event.addr()) })
}

/// The unit that an event names, `Some(None)` for null, or `None` when the pool has no unit there.
fn named_unit(unit: BlockRef<Unit>) -> Option<Option<Unit>> {
    if unit.is_null() {
        return Some(None);
    }
    let game = game();
    let first = game.units().get().offset();
    let is_in_pool = (first..=game.units_end().get().offset()).contains(&unit.offset()) && (unit.offset() - first).is_multiple_of(Unit::SIZE);
    is_in_pool.then(|| Some(known(unit)))
}

/// Does what the event says. `None` for an event that is malformed, or that nothing could come of.
pub fn apply(event: Header, size: u32) -> Option<()> {
    /// The size of the largest event, and more.
    const LARGEST: u32 = 64;
    if size < Header::SIZE || !is_in_memory(event.addr(), size.min(LARGEST)) {
        return None;
    }
    let kind = event.kind().get();
    if kind == kind::UNLINK {
        return apply_unlink(payload(event, size)?);
    }
    let unit = named_unit(event.unit().get())?;
    match kind {
        kind::CREATE => apply_create(payload(event, size)?),
        kind::KILL_ALL => {
            kill_all();
            Some(())
        }
        kind::RELOAD_TYPE => apply_reload(payload(event, size)?),
        _ => apply_to(unit?, event, size),
    }
}

/// Applies an event of a unit.
#[inline(always)]
fn apply_to(unit: Unit, event: Header, size: u32) -> Option<()> {
    match event.kind().get() {
        kind::SET_STATE_BITS => {
            let event: SetStateBits = payload(event, size)?;
            change(unit, event.mask().get() as u8, event.is_set().get() != 0);
        }
        kind::SET_FLAGS => {
            let event: ChangeFlags = payload(event, size)?;
            unit.flags().update(|flags| flags & !event.clear().get() | event.set().get());
        }
        kind::SET_NET_DIRTY => {
            let event: ChangeFlags = payload(event, size)?;
            unit.net_dirty_flags().update(|flags| flags & !(event.clear().get() as u16) | event.set().get() as u16);
        }
        kind::SET_WORK_TIME => {
            let event: SetWorkTime = payload(event, size)?;
            if !holds_number(unit) {
                unit.work_time().set(event.until().get());
            }
        }
        kind::SET_POSITION => {
            let event: SetPosition = payload(event, size)?;
            place(unit, event.pos().get(), event.layer().get());
        }
        kind::ATTACH_TO_PIECE => {
            let event: AttachToPiece = payload(event, size)?;
            attach(unit, named_unit(event.target().get())?, event.piece().get() as i8, event.mode().get() as i8);
        }
        kind::FINISH_CONSTRUCTION => {
            let event: FinishConstruction = payload(event, size)?;
            if let Some(builder) = named_unit(event.builder().get())? {
                let can_finish = is_alive(builder) && definition(builder).build_ids().get() != 0 && is_alive(unit);
                if can_finish && unit.state().get().is_null() {
                    return None;
                }
                finish(builder, unit);
            }
        }
        kind::BUILD_DECAY => {
            let event: BuildDecay = payload(event, size)?;
            decay(unit, event.work().get());
        }
        kind::REPAIR => {
            let event: Repair = payload(event, size)?;
            let builder = named_unit(event.builder().get())?;
            if builder.is_none() && (unit.health().get() as i32) < definition(unit).max_health().get() as i32 {
                return None;
            }
            repair(builder, unit, event.amount().get());
        }
        kind::SET_STANCE => {
            let event: SetStance = payload(event, size)?;
            let fields = event.fields().get();
            if fields & 1 != 0 {
                unit.flags().update(|flags| with_bits(flags, unit_flags::MOVE_ORDER, event.move_order().get()));
            }
            if fields & 2 != 0 {
                unit.flags().update(|flags| with_bits(flags, unit_flags::FIRE_ORDER, event.fire_order().get()));
            }
            if fields & 4 != 0 {
                unit.group().set(event.group().get());
            }
        }
        kind::SET_ANGLES => {
            let event: SetAngles = payload(event, size)?;
            for axis in 0..3 {
                if event.fields().get() & 1 << axis != 0 {
                    unit.angles().item(axis).set(event.angles().item(axis).get() as u16);
                }
            }
        }
        kind::SET_BUILD_STATE => {
            let event: SetBuildState = payload(event, size)?;
            unit.build_left().set(event.build_left().get());
            unit.health().set(event.health().get() as i16);
        }
        kind::TURN => {
            let event: Turn = payload(event, size)?;
            unit.heading().update(|heading| heading.wrapping_add(event.delta().get() as i16));
            set_flags(unit, unit_flags::MOVED);
        }
        kind::MOVE => {
            let event: Move = payload(event, size)?;
            unit.pos().set(event.pos().get());
            set_flags(unit, unit_flags::MOVED);
        }
        kind::CHANGE_CELL => {
            let event: ChangeCell = payload(event, size)?;
            unit.pos().set(event.pos().get());
            unit.cell().set(event.cell().get().map(|cell| cell as i16));
            set_layer(unit, event.layer().get());
        }
        kind::SET_MOVED => {
            let event: SetMoved = payload(event, size)?;
            unit.flags().update(|flags| with_bits(flags, unit_flags::MOVED, event.moved().get()));
        }
        kind::SFX_OCCUPY => update_water_state(unit),
        kind::SCRIPT_VALUE => set_script_value(unit, payload(event, size)?),
        kind::NOTIFY_REFS => {
            let event: NotifyRefs = payload(event, size)?;
            notify(unit, event.status().get());
        }
        kind::ATTACKED_SPEECH => {
            /// The order flag of a unit that its orders have fight.
            const FIGHTS: u32 = 0x80;
            let is_by_other = || unit.last_attacker_player().get() != unit.player_index().get();
            let is_by_weapon = || unit.last_damage_kind().get() as i32 == damage_kind::WEAPON;
            if order_flags(unit) & FIGHTS == 0 && (is_by_other() || is_by_weapon()) {
                speak(unit, Speech::Attacked);
            }
        }
        kind::MARK_DAMAGED => {
            const DAMAGED_TICKS: u8 = 240;
            unit.recently_damaged().set(DAMAGED_TICKS);
        }
        kind::DAMAGE_RECORD => {
            let event: DamageRecord = payload(event, size)?;
            let attacker = named_unit(event.attacker().get())?;
            unit.last_damage_kind().set(event.kind().get() as u8);
            if let Some(attacker) = attacker {
                unit.last_attacker_player().set(attacker.player_index().get());
                unit.attacker().set(reference(attacker));
            }
        }
        kind::SET_HEALTH => {
            let event: SetHealth = payload(event, size)?;
            unit.health().set(event.health().get() as i16);
            if event.dying().get() == 1 {
                set_flags(unit, unit_flags::KILL_PENDING);
            }
        }
        kind::KILL => {
            let event: Kill = payload(event, size)?;
            if event.self_destruct().get() == 0 {
                Effect::Damage { source: Some(unit), unit, amount: FATAL, kind: damage_kind::SELF_DESTRUCT }.publish();
            } else {
                hooks::detonate(unit, true, hooks::is_carried(unit));
                set_flags(unit, unit_flags::KILL_PENDING);
                kill(unit, damage_kind::SELF_DESTRUCT);
            }
        }
        kind::SEND => {
            const HOLDOFF_TICKS: i32 = 150;
            let event: Send = payload(event, size)?;
            let player = game().player(PlayerId::new(event.player().get())?);
            clear_flags(unit, unit_flags::SELECTED);
            unit.post_transfer_holdoff().set(HOLDOFF_TICKS);
            send_ownership_transfer(unit, player);
            Effect::Damage { source: None, unit, amount: FATAL, kind: damage_kind::OWNER_CHANGE }.publish();
        }
        kind::CAPTURE => capture(unit, payload(event, size)?)?,
        kind::FORGET_ATTACKER => {
            unit.last_attacker_player().set(NO_PLAYER);
            unit.attacker().set(BlockRef::new(0));
            set_flags(unit, unit_flags::KILL_PENDING);
        }
        _ => return None,
    }
    Some(())
}

fn apply_unlink(event: Unlink) -> Option<()> {
    let link = follow(event.link().get()).filter(|link| is_in_memory(link.addr(), PathOrderAttach::SIZE))?;
    if let Some(unit) = named_unit(link.owner().get())? {
        if !is_listed(link, unit) {
            return None;
        }
        unlink(link);
    }
    Some(())
}

#[inline(always)]
fn apply_create(event: Create) -> Option<()> {
    let unit = create(NewUnit {
        player: event.player().get() as u8,
        unit_type: event.unit_type().get() as u16,
        pos: event.pos().get(),
        is_finished: true,
        layer: unit_flags::ON_GROUND,
        id: 0,
    })?;
    hooks::created(unit);
    Some(())
}

#[inline(always)]
fn apply_reload(event: ReloadType) -> Option<()> {
    let unit_type = event.unit_type().get() as u16;
    if unit_type as u32 >= types::count() {
        return None;
    }
    kill_of_type(unit_type);
    load::reload_type(unit_type as u32);
    Some(())
}

/// `KillAllUnits`.
pub fn kill_all() {
    if !game().units().get().is_null() {
        remove_units(is_used);
    }
}

/// `KillUnitsOfType`: the units of a type, of which 0 is none.
pub fn kill_of_type(unit_type: u16) {
    if unit_type != 0 && !game().units().get().is_null() {
        remove_units(|unit| unit.def_index().get() == unit_type);
    }
}

/// Kills each unit of the pool that `is_gone` picks when its turn comes.
fn remove_units(is_gone: impl Fn(Unit) -> bool) {
    for unit in pool() {
        if is_gone(unit) {
            kill(unit, damage_kind::REMOVAL);
        }
    }
}

/// Sets what a script sets by the number of a value.
#[inline(always)]
fn set_script_value(unit: Unit, event: ScriptValue) {
    const ACTIVATION: i32 = 1;
    const INBUILDSTANCE: i32 = 5;
    const BUSY: i32 = 6;
    const BUGGER_OFF: i32 = 19;
    const ARMORED: i32 = 20;
    let value = event.value().get();
    let set_bit = |bit: u32| unit.cob_state_flags().update(|flags| with_bits(flags as u32, bit, value) as u8);
    match event.which().get() {
        ACTIVATION => change(unit, activation_flags::ON, value != 0),
        INBUILDSTANCE => set_bit(1),
        BUSY => set_bit(2),
        BUGGER_OFF => set_bit(8),
        ARMORED => change(unit, activation_flags::ARMOURED, value != 0),
        _ => (),
    }
    unit.net_dirty_flags().update(|flags| flags | dirty_flags::SCRIPT_VALUE);
}
