//! The effects the module publishes (`specs/scripts.md`, section 2, "Effects").
use crate::block::reference;
use crate::import::{publish, Header};
use btm_abi::{BlockRef, Unit};

#[repr(C)]
struct SetYard {
    header: Header,
    open: i32,
}

#[repr(C)]
struct AimDone {
    header: Header,
    callback: u32,
    result: i32,
}

#[repr(C)]
struct ExplodePiece {
    header: Header,
    piece: i32,
    flags: i32,
}

#[repr(C)]
struct AttachToPiece {
    header: Header,
    target: BlockRef<Unit>,
    piece: i32,
    mode: i32,
}

#[repr(C)]
struct ScriptValue {
    header: Header,
    number: i32,
    value: i32,
}

fn header(kind: i32, unit: Unit) -> Header {
    Header { kind, unit: reference(unit) }
}

pub fn set_yard(unit: Unit, open: i32) {
    publish(&SetYard { header: header(164, unit), open });
}

/// `callback` is an offset in the block. 0 is none, and nothing is published.
pub fn aim_done(callback: u32, result: i32) {
    if callback != 0 {
        publish(&AimDone { header: Header { kind: 263, unit: BlockRef::new(0) }, callback, result });
    }
}

pub fn explode_piece(unit: Unit, piece: i32, flags: i32) {
    publish(&ExplodePiece { header: header(264, unit), piece, flags });
}

pub fn attach_to_piece(unit: Unit, target: Unit, piece: i32, mode: i32) {
    publish(&AttachToPiece { header: header(357, unit), target: reference(target), piece, mode });
}

pub fn detach(unit: Unit) {
    publish(&AttachToPiece { header: header(357, unit), target: BlockRef::new(0), piece: -1, mode: 1 });
}

pub fn script_value(unit: Unit, number: i32, value: i32) {
    publish(&ScriptValue { header: header(386, unit), number, value });
}
