//! The effects and the targeting intents that the module publishes (`specs/ai.md`, section 2).
use crate::block::{reference, reference_or_null, Vec3};
use crate::import::{emit, order_type, Mode, NO_ORDER};
use btm_abi::{BlockRef, Unit};

#[repr(i32)]
enum Kind {
    TargetingSetUnit = 96,
    TargetingSetPos = 97,
    TargetingClear = 98,
    AddOrder = 240,
    QueueBuild = 241,
    Stop = 243,
    Activate = 245,
    SetStates = 246,
}

/// An effect of 32-bit words: its kind, its unit, and the payload.
#[repr(C)]
struct Effect<Payload> {
    kind: Kind,
    unit: BlockRef<Unit>,
    payload: Payload,
}

fn publish<Payload>(kind: Kind, unit: Unit, payload: Payload) {
    let effect = Effect { kind, unit: reference(unit), payload };
    // SAFETY: the engine reads the effect within the call.
    unsafe { emit((&raw const effect).cast(), size_of::<Effect<Payload>>() as i32) }
}

pub fn target_unit(unit: Unit, weapon: u32, target: Unit) {
    publish(Kind::TargetingSetUnit, unit, [weapon, reference(target).offset()]);
}

pub fn target_place(unit: Unit, weapon: u32, pos: Vec3) {
    #[repr(C)]
    struct SetPos {
        weapon: u32,
        pos: Vec3,
    }
    publish(Kind::TargetingSetPos, unit, SetPos { weapon, pos });
}

pub fn clear_target(unit: Unit, weapon: u32) {
    publish(Kind::TargetingClear, unit, weapon);
}

/// Queues one unit of a type at a factory.
pub fn queue_build(unit: Unit, unit_type: u16) {
    const COUNT: i32 = 1;
    publish(Kind::QueueBuild, unit, [unit_type as i32, COUNT]);
}

/// Ends the unit's orders, but for those marked to stay.
pub fn stop(unit: Unit) {
    const NOT_ALL: i32 = 0;
    publish(Kind::Stop, unit, NOT_ALL);
}

pub fn switch(unit: Unit, on: bool) {
    const ACTIVE: i32 = 1;
    publish(Kind::Activate, unit, [ACTIVE, on as i32]);
}

/// Sets how the unit moves on its own, and has it fire at will.
pub fn set_states(unit: Unit, movement: i32) {
    const FIRE_AT_WILL: i32 = 2;
    publish(Kind::SetStates, unit, [movement, FIRE_AT_WILL]);
}

/// Where an order goes among those that the unit has.
#[repr(i32)]
#[derive(Clone, Copy)]
pub enum Queue {
    /// In the place of those not marked to stay.
    Replace = 0,
    Behind = 1,
}

/// An order to come: what to do, and at what.
#[derive(Clone, Copy)]
pub struct Command {
    pub mode: Mode,
    pub queue: Queue,
    pub target: Option<Unit>,
    pub pos: Option<Vec3>,
    pub params: [i32; 2],
}

impl Command {
    pub fn at(mode: Mode, queue: Queue, pos: Vec3) -> Self {
        Command { mode, queue, target: None, pos: Some(pos), params: [0; 2] }
    }

    /// Gives the unit the order, of whatever kind the engine says.
    pub fn give(&self, unit: Unit) {
        add_order(unit, order_type(self.mode, unit, self.target, self.pos.as_ref()), self);
    }

    /// Gives the unit the order if there is a kind for it.
    pub fn give_if_any(&self, unit: Unit) {
        let kind = order_type(self.mode, unit, self.target, self.pos.as_ref());
        if kind != NO_ORDER {
            add_order(unit, kind, self);
        }
    }
}

#[repr(C)]
struct AddOrder {
    kind: i32,
    queue: Queue,
    target: BlockRef<Unit>,
    has_pos: i32,
    pos: Vec3,
    params: [i32; 2],
}

fn add_order(unit: Unit, kind: i32, command: &Command) {
    let &Command { queue, target, pos, params, .. } = command;
    let order = AddOrder {
        kind,
        queue,
        target: reference_or_null(target),
        has_pos: pos.is_some() as i32,
        pos: pos.unwrap_or_default(),
        params,
    };
    publish(Kind::AddOrder, unit, order);
}

/// Orders rounds for a weapon that has a stock of them.
#[cfg(feature = "mods")]
pub fn order_rounds(unit: Unit, weapon: u32, count: i32) {
    let params = [weapon as i32, count];
    let order = AddOrder { kind: BUILD_WEAPON as i32, queue: Queue::Behind, target: BlockRef::new(0), has_pos: 0, pos: [0; 3], params };
    publish(Kind::AddOrder, unit, order);
}

/// The kind of an order that makes rounds for a weapon.
#[cfg(feature = "mods")]
pub const BUILD_WEAPON: u8 = 13;
