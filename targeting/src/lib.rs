//! The targeting module (`specs/targeting.md`): the slots of its manifest entry.
#![no_std]

mod aim;
mod block;
mod hooks;
mod import;
mod search;
mod sqrt;

use block::{clear, clear_and_publish, pool_unit, unit_by_number, whole, Target};
use btm_abi::{address_or_null, record, BlockRef, Field, Unit, Word};
use import::Vec3;

#[no_mangle]
pub static g_simGlobals: Word = Word::new(0);
/// The bytes `tdf\0`.
#[no_mangle]
pub static g_extTdf: Word = Word::new(u32::from_le_bytes(*b"tdf\0"));

// The linker imports the table only for a module that has a function pointer.
#[used]
static TABLE_IMPORT: extern "C" fn(Unit) -> i32 = ChooseWeapon;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

record! {
    /// An event of the inbox. The fields from 12 on are there when the event's size has them.
    pub struct Event: 24 {
        kind: i32 = 0,
        unit: BlockRef<Unit> = 4,
        weapon: i32 = 8,
        target: BlockRef<Unit> = 12,
        pos: Vec3 = 12,
        x_or_unit: i32 = 12,
        z_or_sentinel: i32 = 16,
    }
}

#[derive(Clone, Copy)]
enum EventKind {
    SetUnit,
    SetPos,
    Clear,
    Reset,
    Load,
}

impl EventKind {
    /// The kind of an event whose payload is long enough for it.
    fn of(event: Event, size: u32) -> Option<Self> {
        const HEADER: u32 = 12;
        if size < HEADER {
            return None;
        }
        let (kind, needed) = match event.kind().get() {
            96 => (EventKind::SetUnit, 16),
            97 => (EventKind::SetPos, 24),
            98 => (EventKind::Clear, HEADER),
            99 => (EventKind::Reset, HEADER),
            100 => (EventKind::Load, 20),
            _ => return None,
        };
        (size >= needed).then_some(kind)
    }
}

#[no_mangle]
pub extern "C" fn Apply(event: Event, size: u32) -> i32 {
    apply(event, size).is_some() as i32
}

/// Applies an event, or returns `None` for one that changes nothing.
fn apply(event: Event, size: u32) -> Option<()> {
    let kind = EventKind::of(event, size)?;
    let unit = pool_unit(event.unit().get())?;
    let weapon = u32::try_from(event.weapon().get()).ok().filter(|weapon| *weapon <= 2)?;
    let slot = unit.weapon(weapon);
    match kind {
        EventKind::SetUnit => {
            let target = pool_unit(event.target().get())?;
            Target::Unit(target.id().get()).store(slot);
            mark_dirty(unit);
        }
        EventKind::SetPos => {
            let [x, _, z] = event.pos().get();
            Target::Ground { x: whole(x), z: whole(z) }.store(slot);
            mark_dirty(unit);
        }
        EventKind::Clear => {
            Target::of(slot)?;
            clear_and_publish(unit, weapon);
        }
        EventKind::Reset => {
            Target::of(slot)?;
            clear(slot);
        }
        // As saved, whatever it means: not through `Target`, which has no word for some pairs.
        EventKind::Load => {
            slot.target_x().set(event.x_or_unit().get() as i16);
            slot.target_z().set(event.z_or_sentinel().get() as i16);
        }
    }
    Some(())
}

fn mark_dirty(unit: Unit) {
    let flags: Field<u16> = unit.net_dirty_flags();
    flags.set(flags.get() & 0x83ff);
}

#[no_mangle]
pub extern "C" fn GetWeaponTargetUnit(unit: Unit, weapon: u32) -> u32 {
    let target = match Target::of(unit.weapon(weapon)) {
        Some(Target::Unit(number)) => unit_by_number(number),
        _ => None,
    };
    address_or_null(target)
}

#[no_mangle]
pub extern "C" fn GetWeaponTargetPos(unit: Unit, out: u32, weapon: u32) -> i32 {
    let pos = aim::target_pos(unit, weapon);
    if let Some(pos) = pos {
        // SAFETY: the caller's buffer for the position.
        unsafe { Field::<Vec3>::at(out) }.set(pos);
    }
    pos.is_some() as i32
}

#[no_mangle]
pub extern "C" fn FindWeaponTarget(unit: Unit, weapon: u32, use_range: i32) -> u32 {
    address_or_null(search::search(unit, weapon & 0xff, use_range != 0))
}

#[no_mangle]
pub extern "C" fn FindBestTargetIfFireAtWill(unit: Unit) -> u32 {
    const FIRE_AT_WILL: u32 = 2;
    let fire_order = unit.flags().get() >> 20 & 3;
    address_or_null(if fire_order == FIRE_AT_WILL { search::search(unit, 0, false) } else { None })
}

#[no_mangle]
pub extern "C" fn ChooseWeapon(unit: Unit) -> i32 {
    (0..3).find(|&weapon| aim::has_weapon(unit.weapon(weapon))).unwrap_or(0) as i32
}

#[no_mangle]
pub extern "C" fn SavedTargetPair(unit: Unit, weapon: u32) -> i32 {
    let slot = unit.weapon(weapon);
    slot.target_x().get() as u16 as i32 | (slot.target_z().get() as i32) << 16
}
