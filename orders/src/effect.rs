//! The effects a run publishes (`specs/orders.md`, section 4, "Publishes").
use crate::block::{reference, reference_or_null, Vec3};
use crate::import::{self, Resources};
use btm_abi::{BlockRef, Order, OrderFx, PathOrderAttach, Unit};
use core::ffi::CStr;

/// What a payload starts with.
#[repr(i32)]
#[derive(Clone, Copy)]
enum Kind {
    EconomyRequest = 2,
    EconomyIncome = 4,
    FeaturesRemove = 33,
    FeaturesReclaim = 35,
    TargetUnit = 96,
    TargetPos = 97,
    TargetClear = 98,
    GiveUnit = 192,
    Damage = 256,
    Release = 259,
    Claim = 260,
    AddStockpile = 269,
    Command = 295,
    SetStateBits = 304,
    SetPosition = 305,
    AttachToPiece = 306,
    FinishConstruction = 307,
    BuildDecay = 308,
    Repair = 309,
    Unlink = 310,
    StartScript = 311,
    Busy = 312,
    SetFlags = 313,
    ClearNetDirty = 314,
    SetStance = 315,
    SetAngles = 316,
    SetBuildState = 317,
    SetTarget = 326,
    DestroyTarget = 327,
    FlightMode = 328,
    Altitude = 329,
    ApproachRadius = 330,
    Heading = 331,
}

#[repr(C)]
struct Effect<Fields> {
    kind: Kind,
    fields: Fields,
}

/// Every field of a payload is of 32 bits, or a text of a multiple of them, so that it has no padding.
fn emit<Fields>(kind: Kind, fields: Fields) {
    let effect = Effect { kind, fields };
    // SAFETY: the engine reads the payload within the call.
    unsafe { import::emit((&raw const effect).cast(), size_of::<Effect<Fields>>() as i32) }
}

/// The fields of the many payloads that start with a unit.
#[repr(C)]
struct Of<Fields> {
    unit: BlockRef<Unit>,
    fields: Fields,
}

fn emit_of<Fields>(kind: Kind, unit: Unit, fields: Fields) {
    emit(kind, Of { unit: reference(unit), fields });
}

pub fn clear_net_dirty(unit: Unit, mask: u32) {
    emit_of(Kind::ClearNetDirty, unit, mask);
}

pub const ALL_WEAPONS: u32 = 3;

pub fn clear_target(unit: Unit, weapon: u32) {
    emit_of(Kind::TargetClear, unit, weapon);
}

pub fn clear_targets(unit: Unit) {
    for weapon in 0..ALL_WEAPONS {
        clear_target(unit, weapon);
    }
}

pub fn target_unit(unit: Unit, weapon: u32, target: Option<Unit>) {
    #[repr(C)]
    struct TargetUnit {
        weapon: u32,
        target: BlockRef<Unit>,
    }
    emit_of(Kind::TargetUnit, unit, TargetUnit { weapon, target: reference_or_null(target) });
}

pub fn target_pos(unit: Unit, weapon: u32, pos: Vec3) {
    #[repr(C)]
    struct TargetPos {
        weapon: u32,
        pos: Vec3,
    }
    emit_of(Kind::TargetPos, unit, TargetPos { weapon, pos });
}

/// Keeps a weapon, or [`ALL_WEAPONS`], for the orders to aim.
pub fn claim(unit: Unit, weapon: u32) {
    emit_of(Kind::Claim, unit, weapon);
}

pub fn release(unit: Unit) {
    emit_of(Kind::Release, unit, ALL_WEAPONS);
}

/// The kinds of damage that orders do.
#[repr(i32)]
pub enum Damage {
    SelfDestruct = 3,
    Reclaim = 5,
    /// To an unfinished unit whose builder gives it up.
    Cancel = 9,
}

pub fn damage(unit: Unit, source: Unit, amount: i32, kind: Damage) {
    #[repr(C)]
    struct Fields {
        source: BlockRef<Unit>,
        amount: i32,
        kind: Damage,
        direction: i32,
    }
    emit_of(Kind::Damage, unit, Fields { source: reference(source), amount, kind, direction: 0 });
}

pub fn add_stockpile(unit: Unit, weapon: u32) {
    emit_of(Kind::AddStockpile, unit, weapon);
}

/// Bits of `Unit.activateFlags`.
pub mod state {
    pub const ACTIVE: u32 = 1;
    pub const BUILDING: u32 = 8;
    pub const PARALYZED: u32 = 0x10;
}

pub fn set_state(unit: Unit, bits: u32, on: bool) {
    #[repr(C)]
    struct StateBits {
        mask: u32,
        set: i32,
    }
    emit_of(Kind::SetStateBits, unit, StateBits { mask: bits, set: on as i32 });
}

pub fn set_position(unit: Unit, pos: Vec3) {
    #[repr(C)]
    struct SetPosition {
        pos: Vec3,
        mode: i32,
    }
    emit_of(Kind::SetPosition, unit, SetPosition { pos, mode: 1 });
}

/// Puts a unit on a piece of its carrier, or with no carrier takes it off, in the mode `mode` of `specs/units.md`.
pub fn attach_to_piece(unit: Unit, carrier: Option<Unit>, piece: i32, mode: i32) {
    #[repr(C)]
    struct AttachToPiece {
        carrier: BlockRef<Unit>,
        piece: i32,
        mode: i32,
    }
    emit_of(Kind::AttachToPiece, unit, AttachToPiece { carrier: reference_or_null(carrier), piece, mode });
}

pub fn finish_construction(unit: Option<Unit>, builder: Unit) {
    #[repr(C)]
    struct Finish {
        unit: BlockRef<Unit>,
        builder: BlockRef<Unit>,
    }
    emit(Kind::FinishConstruction, Finish { unit: reference_or_null(unit), builder: reference(builder) });
}

pub fn build_decay(unit: Unit, ticks: i32) {
    emit_of(Kind::BuildDecay, unit, ticks);
}

pub fn repair(unit: Unit, builder: Unit, amount: f32) {
    #[repr(C)]
    struct Repair {
        builder: BlockRef<Unit>,
        amount: f32,
    }
    emit_of(Kind::Repair, unit, Repair { builder: reference(builder), amount });
}

pub fn busy(unit: Unit, until: u32) {
    emit_of(Kind::Busy, unit, until);
}

pub fn set_flags(unit: Unit, clear: u32, set: u32) {
    #[repr(C)]
    struct SetFlags {
        clear: u32,
        set: u32,
    }
    emit_of(Kind::SetFlags, unit, SetFlags { clear, set });
}

#[repr(C)]
struct SetStance {
    fields: u32,
    move_order: u32,
    fire_order: u32,
    group: u32,
}

pub fn set_move_order(unit: Unit, move_order: u32) {
    emit_of(Kind::SetStance, unit, SetStance { fields: 1, move_order, fire_order: 0, group: 0 });
}

pub fn set_fire_order(unit: Unit, fire_order: u32) {
    emit_of(Kind::SetStance, unit, SetStance { fields: 2, move_order: 0, fire_order, group: 0 });
}

pub fn set_stance(unit: Unit, (move_order, fire_order): (u32, u32)) {
    emit_of(Kind::SetStance, unit, SetStance { fields: 3, move_order, fire_order, group: 0 });
}

pub fn set_group(unit: Unit, group: u32) {
    emit_of(Kind::SetStance, unit, SetStance { fields: 4, move_order: 0, fire_order: 0, group });
}

/// Turns a unit as a feature stands: its three angles.
pub fn set_angles(unit: Unit, rotation: [i16; 3]) {
    #[repr(C)]
    struct SetAngles {
        bank: i32,
        /// Unsigned, unlike the others.
        heading: u32,
        pitch: i32,
    }
    let [bank, heading, pitch] = rotation;
    emit_of(Kind::SetAngles, unit, SetAngles { bank: bank as i32, heading: heading as u16 as u32, pitch: pitch as i32 });
}

pub fn set_build_state(unit: Unit, build_left: f32, health: i32) {
    #[repr(C)]
    struct BuildState {
        build_left: f32,
        health: i32,
    }
    emit_of(Kind::SetBuildState, unit, BuildState { build_left, health });
}

#[repr(C)]
struct Amounts {
    player: u32,
    unit: BlockRef<Unit>,
    resources: Resources,
    energy: f32,
    metal: f32,
}

pub fn request(unit: Unit, energy: f32, metal: f32) {
    let player = unit.player_index().get() as u32;
    emit(Kind::EconomyRequest, Amounts { player, unit: reference(unit), resources: Resources::EnergyAndMetal, energy, metal });
}

pub fn metal_income(unit: Unit, metal: f32) {
    let player = unit.player_index().get() as u32;
    emit(Kind::EconomyIncome, Amounts { player, unit: reference(unit), resources: Resources::Metal, energy: 0.0, metal });
}

pub fn remove_feature(cell: [i32; 2]) {
    #[repr(C)]
    struct Remove {
        cell: [i32; 2],
        force: i32,
    }
    emit(Kind::FeaturesRemove, Remove { cell, force: 0 });
}

pub fn reclaim_feature(unit: Unit, pos: Vec3) {
    emit_of(Kind::FeaturesReclaim, unit, pos);
}

/// Gives a unit to the player numbered `player`.
pub fn give_unit(unit: Unit, player: u32) {
    #[repr(C)]
    struct GiveUnit {
        player: u32,
        rest: [i32; 9],
    }
    emit_of(Kind::GiveUnit, unit, GiveUnit { player, rest: [0; 9] });
}

pub fn set_target(unit: Unit, target: BlockRef<OrderFx>) {
    emit_of(Kind::SetTarget, unit, target);
}

pub fn destroy_target(unit: Unit, target: BlockRef<OrderFx>) {
    emit_of(Kind::DestroyTarget, unit, target);
}

pub fn flight_mode(unit: Unit, mode: u32) {
    emit_of(Kind::FlightMode, unit, mode);
}

#[repr(C)]
struct OfTarget {
    target: BlockRef<OrderFx>,
    value: i32,
}

pub fn altitude(unit: Unit, target: BlockRef<OrderFx>, value: i32) {
    emit_of(Kind::Altitude, unit, OfTarget { target, value });
}

pub fn approach_radius(unit: Unit, target: BlockRef<OrderFx>, value: i32) {
    emit_of(Kind::ApproachRadius, unit, OfTarget { target, value });
}

pub fn heading(unit: Unit, target: BlockRef<OrderFx>, value: i32) {
    emit_of(Kind::Heading, unit, OfTarget { target, value });
}

/// An order that a unit is to be given, which the host brings back as an event of `Apply`.
#[repr(C)]
pub struct Command {
    pub kind: u32,
    pub queue: u32,
    pub target: BlockRef<Unit>,
    pub has_pos: i32,
    pub pos: Vec3,
    pub ticks: i32,
    pub radius: i32,
}

pub fn command(unit: Unit, command: Command) {
    emit_of(Kind::Command, unit, command);
}

/// How a script is named and started, the `form` of the payload.
#[repr(i32)]
enum Form {
    Name = 0,
    NameWithArgs = 1,
    IndexWithArgs = 2,
}

#[repr(C)]
struct StartScript {
    form: Form,
    index: i32,
    name: [u8; 32],
    callback: i32,
    update: i32,
    count: u32,
    args: [u32; 4],
}

const NO_SCRIPT: StartScript = StartScript { form: Form::Name, index: 0, name: [0; 32], callback: 0, update: 0, count: 0, args: [0; 4] };

/// Starts the script at an index, with its argument when it has one.
pub fn start_script(unit: Unit, index: i32, argument: Option<u32>) {
    let args = [argument.unwrap_or(0), 0, 0, 0];
    emit_of(Kind::StartScript, unit, StartScript { form: Form::IndexWithArgs, index, count: argument.is_some() as u32, args, ..NO_SCRIPT });
}

/// A name of at most 31 bytes, as the payload has it.
fn script_name(name: &CStr) -> [u8; 32] {
    let mut padded = [0; 32];
    padded.iter_mut().zip(name.to_bytes()).for_each(|(to, from)| *to = *from);
    padded
}

/// Starts the script "EndTransport"; `update` runs it at once.
pub fn end_transport(unit: Unit, update: bool) {
    emit_of(Kind::StartScript, unit, StartScript { name: script_name(c"EndTransport"), update: update as i32, ..NO_SCRIPT });
}

/// Starts a transport's script with its first two arguments, at once.
pub fn transport_script(unit: Unit, name: &CStr, args: [u32; 2]) {
    let args = [args[0], args[1], 0, 0];
    emit_of(Kind::StartScript, unit, StartScript { form: Form::NameWithArgs, name: script_name(name), update: 1, count: 1, args, ..NO_SCRIPT });
}

/// Takes an order out of the list of its target's references.
pub fn unlink(order: Order) {
    #[repr(C)]
    struct Unlink {
        owner: BlockRef<Unit>,
        link: BlockRef<PathOrderAttach>,
    }
    emit(Kind::Unlink, Unlink { owner: order.target().get(), link: reference(order.link()) });
}
