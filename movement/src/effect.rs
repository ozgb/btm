//! The effects the module publishes (`specs/movement.md`, section 4, "Effects").
use crate::block::{reference, Mode, Vec3};
use crate::import::{self, Angles};
use btm_abi::{BlockRef, Order, Unit};

#[repr(i32)]
enum Kind {
    LosUpdateUnit = 128,
    MapAddUnit = 160,
    MapRemoveUnit = 161,
    OrderFlags = 336,
    Turn = 337,
    Tilt = 338,
    Angles = 339,
    Move = 340,
    Moved = 341,
    ChangeCell = 342,
    MoveRate = 343,
    SetPosition = 344,
    SetStateBits = 345,
    SfxOccupy = 346,
    StartScript = 347,
}

#[repr(C)]
struct Effect<Fields> {
    kind: Kind,
    unit: BlockRef<Unit>,
    fields: Fields,
}

fn emit<Fields>(kind: Kind, unit: BlockRef<Unit>, fields: Fields) {
    let effect = Effect { kind, unit, fields };
    // SAFETY: the engine reads the payload within the call. It has no padding: the fields below are all of 32 bits.
    unsafe { import::emit((&raw const effect).cast(), size_of::<Effect<Fields>>() as i32) }
}

/// What a target tells its order.
#[repr(i32)]
pub enum Progress {
    Reached = 0x20,
    NoRoute = 0x40,
    Replaced = 0x80,
    StartedDirect = 0x100,
    StartedSearch = 0x200,
}

pub fn order_flags(unit: BlockRef<Unit>, order: BlockRef<Order>, progress: Progress) {
    #[repr(C)]
    struct OrderFlags {
        order: BlockRef<Order>,
        flags: Progress,
    }
    emit(Kind::OrderFlags, unit, OrderFlags { order, flags: progress });
}

pub fn turn(unit: Unit, delta: i16) {
    emit(Kind::Turn, reference(unit), delta as i32);
}

pub fn tilt(unit: Unit, bank: i16, pitch: i16) {
    #[repr(C)]
    struct Tilt {
        bank: i32,
        pitch: i32,
    }
    emit(Kind::Tilt, reference(unit), Tilt { bank: bank as i32, pitch: pitch as i32 });
}

pub fn angles(unit: Unit, Angles { bank, heading, pitch }: Angles) {
    #[repr(C)]
    struct WideAngles {
        bank: i32,
        heading: i32,
        pitch: i32,
    }
    emit(Kind::Angles, reference(unit), WideAngles { bank: bank as i32, heading: heading as i32, pitch: pitch as i32 });
}

pub fn move_to(unit: Unit, pos: Vec3) {
    emit(Kind::Move, reference(unit), pos);
}

pub fn moved(unit: Unit, moved: bool) {
    emit(Kind::Moved, reference(unit), moved as i32);
}

pub fn set_position(unit: Unit, pos: Vec3, mode: Mode) {
    #[repr(C)]
    struct SetPosition {
        pos: Vec3,
        mode: i32,
    }
    emit(Kind::SetPosition, reference(unit), SetPosition { pos, mode: mode.get() as i32 });
}

/// Takes a unit off the map, moves it, and puts it on the map in its new cell.
pub fn change_cell(unit: Unit, pos: Vec3, cell: [i16; 2], mode: Mode) {
    #[repr(C)]
    struct ChangeCell {
        pos: Vec3,
        cell: [i32; 2],
        mode: i32,
    }
    let subject = reference(unit);
    emit(Kind::MapRemoveUnit, subject, ());
    emit(Kind::ChangeCell, subject, ChangeCell { pos, cell: cell.map(i32::from), mode: mode.get() as i32 });
    emit(Kind::MapAddUnit, subject, ());
    moved(unit, true);
    emit(Kind::LosUpdateUnit, subject, ());
}

pub fn move_rate(unit: Unit, rate: i32) {
    emit(Kind::MoveRate, reference(unit), rate);
}

pub fn set_state_bits(unit: Unit, mask: i32, set: i32) {
    #[repr(C)]
    struct StateBits {
        mask: i32,
        set: i32,
    }
    emit(Kind::SetStateBits, reference(unit), StateBits { mask, set });
}

pub fn sfx_occupy(unit: Unit) {
    emit(Kind::SfxOccupy, reference(unit), ());
}

pub enum Script {
    StartMoving,
    StopMoving,
    /// `MoveRate1` to `MoveRate3`, by the rate.
    MoveRate(i32),
}

pub fn start_script(unit: Unit, script: Script) {
    let script = match script {
        Script::StartMoving => 0,
        Script::StopMoving => 1,
        Script::MoveRate(rate) => rate + 1,
    };
    emit(Kind::StartScript, reference(unit), script);
}
