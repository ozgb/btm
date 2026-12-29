//! The references that the orders keep to units (`specs/units.md`, "The references"). Each unit has a list of those to it.
use crate::block::{follow, is_used, list, reference, reference_or_null, refers_to, remove_from_list, LONGEST_LIST};
use crate::import::Effect;
use btm_abi::{BlockRef, Field, Order, PathOrderAttach, Record, Unit};

/// The word that `UnitRefInit` gives a reference: the entry `PathOrderAttach` of the class word table (ABI 7.1).
fn class_word() -> u32 {
    const CLASS_WORDS: u32 = 0x1010_0000;
    const PATH_ORDER_ATTACH: u32 = 22;
    // SAFETY: the load region starts with the table.
    unsafe { Field::at(CLASS_WORDS + 4 * PATH_ORDER_ATTACH) }.get()
}

pub fn set_up(link: PathOrderAttach, unit: Option<Unit>, value: Option<Order>) {
    link.class().set(class_word());
    link.value().set(reference_or_null(value));
    self::link(link, unit);
}

/// Points the reference, which is in no list, at a unit. A record that holds no unit is none.
pub fn link(link: PathOrderAttach, unit: Option<Unit>) {
    let Some(unit) = unit.filter(|&unit| is_used(unit)) else { return clear(link) };
    link.owner().set(reference(unit));
    link.next().set(unit.references().get());
    unit.references().set(reference(link));
}

/// Takes the reference out of the list of its unit.
#[inline(always)]
pub fn unlink(link: PathOrderAttach) {
    if let Some(unit) = follow(link.owner().get()) {
        remove_from_list(unit.references(), link, PathOrderAttach::next);
        clear(link);
    }
}

fn clear(link: PathOrderAttach) {
    link.owner().set(BlockRef::new(0));
    link.next().set(BlockRef::new(0));
}

fn references_to(unit: Unit) -> impl Iterator<Item = PathOrderAttach> {
    list(unit.references().get(), PathOrderAttach::next)
}

pub fn is_listed(link: PathOrderAttach, unit: Unit) -> bool {
    references_to(unit).any(|other| other.addr() == link.addr())
}

/// Tells the orders at the unit what became of it.
pub fn notify(unit: Unit, status: u32) {
    for link in references_to(unit) {
        notify_one(unit, link, status);
    }
}

fn notify_one(unit: Unit, link: PathOrderAttach, status: u32) {
    let order = link.value().get();
    if !order.is_null() {
        Effect::Status { unit, order, status }.publish();
    }
}

/// Tells the orders at a dying unit, and takes each reference to it away.
pub fn release_all(unit: Unit) {
    const TARGET_DIED: u32 = 8;
    for _ in 0..LONGEST_LIST {
        let Some(link) = follow(unit.references().get()) else { break };
        notify_one(unit, link, TARGET_DIED);
        if refers_to(link.owner().get(), unit) {
            unlink(link);
        } else if refers_to(unit.references().get(), link) {
            unit.references().set(link.next().get());
            clear(link);
        }
    }
}
