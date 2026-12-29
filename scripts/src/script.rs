//! The life of a unit's script (`specs/scripts.md`, section 4: `NewUnitScript`, `SetCob` and `DeleteScript`).
use crate::block::{array, offset_of, records, reference};
use crate::data::ScriptData;
use crate::import::{free, new_script, sim_realloc};
use btm_abi::{BlockArray, BlockRef, Field, PieceMotion, Record, Unit, UnitDef, UnitScript};

/// Gives a unit an empty script.
pub fn create(unit: Unit) {
    /// The class word of `CobScript`, by which the engine names the object, in the table that starts the load region.
    const CLASS_WORD: u32 = 0x1010_0000 + 4 * 5;
    let script = new_script();
    unit.script().set(reference(script));
    // SAFETY: the engine fills the table before it calls a slot.
    script.class_word().set(unsafe { Field::at(CLASS_WORD) }.get());
    script.scale().set(30);
    script.data().set(0);
    script.statics().set(BlockArray::new(0));
    script.pieces().set(BlockRef::new(0));
    script.active_count().set(0);
    for number in 0..UnitScript::CHANNELS {
        script.channel(number).state().set(0);
    }
}

/// Gives a script the data of its unit's type, and room for its pieces and statics.
pub fn set_data(script: UnitScript, unit_type: UnitDef) {
    let old = ScriptData::new(script.data().get());
    let address = unit_type.script_data().get();
    script.data().set(address);
    let Some(data) = ScriptData::new(address) else {
        return;
    };
    script.checksum().set(data.checksum().get());

    let size = (data.piece_count().get() as u32).wrapping_mul(PieceMotion::SIZE);
    // SAFETY: the script's pieces are null or allocated, and only the script refers to them.
    let pieces = unsafe { sim_realloc(records(script.pieces().get()).nth(0).addr(), size) };
    script.pieces().set(BlockRef::new(offset_of(pieces)));
    // SAFETY: the pieces have that size.
    unsafe { clear(pieces, 0, size) };

    let old_statics = script.statics().get();
    let kept = old.filter(|_| !old_statics.is_null()).map_or(0, statics_size);
    let size = statics_size(data);
    // SAFETY: as for the pieces.
    let statics = unsafe { sim_realloc(array(old_statics).nth(0).addr(), size) };
    script.statics().set(BlockArray::new(offset_of(statics)));
    // SAFETY: the statics have that size.
    unsafe { clear(statics, kept, size) };
}

fn statics_size(data: ScriptData) -> u32 {
    (data.static_count().get() as u32).wrapping_mul(4)
}

/// Zeroes what is allocated at `address`, from byte `from` up to `size`. Nothing is, at 0.
///
/// # Safety
/// `size` bytes are allocated at an address that isn't 0.
unsafe fn clear(address: u32, from: u32, size: u32) {
    if address != 0 && from < size {
        core::ptr::write_bytes((address + from) as usize as *mut u8, 0, (size - from) as usize);
    }
}

pub fn delete(script: UnitScript) {
    let (pieces, statics) = (script.pieces().get(), script.statics().get());
    // SAFETY: the services allocated all three, and the engine gives the script up.
    unsafe {
        if !pieces.is_null() {
            free(records(pieces).nth(0).addr());
        }
        if !statics.is_null() {
            free(array(statics).nth(0).addr());
        }
        free(script.addr());
    }
}
