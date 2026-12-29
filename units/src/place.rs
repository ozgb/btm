//! Where a unit is: its place on the map, or the unit that carries it.
use crate::block::{
    clear_flags, follow, has, has_type, is_alive, is_simulated, layer, reference, reference_or_null, remove_from_list, set_flags, type_flags, unit_flags,
    with_bits, Vec3,
};
use crate::import::{send_attach, Effect, SimEvent, UnitEffect};
use btm_abi::{BlockRef, Record, Unit};

/// The left top cell of a footprint whose middle is at `pos`.
pub fn cell_of(pos: Vec3, footprint: [i16; 2]) -> [i16; 2] {
    const HALF_CELL: i32 = 0x80000;
    let cell = |middle: i32, cells: i16| {
        (middle.wrapping_sub((cells as i32).wrapping_mul(HALF_CELL)).wrapping_add(HALF_CELL) >> 20) as i16
    };
    [cell(pos[0], footprint[0]), cell(pos[2], footprint[1])]
}

pub fn set_layer(unit: Unit, layer: u32) {
    unit.flags().update(|flags| with_bits(flags, unit_flags::LAYER, layer));
}

/// Puts the unit at a position. Its cells on the map only change with its cell or its layer.
pub fn place(unit: Unit, pos: Vec3, new_layer: u32) {
    let cell = cell_of(pos, unit.footprint().get());
    if cell == unit.cell().get() && new_layer == layer(unit) {
        unit.pos().set(pos);
    } else {
        UnitEffect::RemoveFromMap.publish(unit);
        unit.pos().set(pos);
        unit.cell().set(cell);
        set_layer(unit, new_layer);
        UnitEffect::AddToMap.publish(unit);
        UnitEffect::UpdateSight.publish(unit);
    }
    set_flags(unit, unit_flags::MOVED);
}

/// The piece of a unit that is carried at none.
pub const NO_PIECE: i8 = -1;

/// Has a unit carried at a piece of another one, or lets it go.
pub fn attach(unit: Unit, carrier: Option<Unit>, piece: i8, mode: i8) {
    if !is_alive(unit) || has(unit, unit_flags::IMMOBILE) || !unit.cargo().get().is_null() {
        return;
    }
    let can_carry = |carrier: Unit| is_alive(carrier) && carrier.addr() != unit.addr() && carrier.carrier().get().is_null();
    if carrier.is_some_and(|carrier| !can_carry(carrier)) {
        return;
    }
    send_attach(unit, carrier, piece, mode);
    match follow(unit.carrier().get()) {
        Some(old) => remove_from_list(old.cargo(), unit, Unit::cargo_next),
        None => UnitEffect::UnlinkBucket.publish(unit),
    }
    unit.transport_piece().set(piece);
    unit.carrier().set(reference_or_null(carrier));
    if let Some(carrier) = carrier {
        unit.cargo_next().set(carrier.cargo().get());
        carrier.cargo().set(reference(unit));
    } else {
        unit.cargo_next().set(BlockRef::new(0));
    }
    if carrier.is_some() && piece == NO_PIECE {
        set_flags(unit, unit_flags::CARRIED_AT_NO_PIECE);
    } else {
        clear_flags(unit, unit_flags::CARRIED_AT_NO_PIECE);
    }
    if carrier.is_none() {
        UnitEffect::PrependBucket.publish(unit);
    }
    Effect::SetMotionMode { unit, mode: mode as u8 }.publish();
    if is_simulated(unit) && carrier.is_some_and(|carrier| !has_type(carrier, type_flags::AIR_BASE)) {
        UnitEffect::BeCarried.publish(unit);
    }
    SimEvent::DeselectIfIneligible(unit).record();
}

pub fn detach(unit: Unit) {
    attach(unit, None, NO_PIECE, 1);
}
