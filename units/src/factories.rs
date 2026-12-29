//! The factory index: the factories of each player that others can use (`specs/units.md`, "The factory index").
use crate::block::{
    activation_flags, definition, follow, game, is_built, is_in_memory, is_living, known, owner, pool, reference, sim_globals, table, ticks,
    type_flags, Vec3,
};
use crate::import::{allocate_table, free as free_table};
use btm_abi::{record, BlockRef, FactoryIndexEntry, Field, PlayerId, Record, Unit};

record! {
    struct Factory: 4 {
        unit: BlockRef<Unit> = 0,
    }
}

/// The player's entry, when there is an index.
pub fn entry(player: PlayerId) -> Option<FactoryIndexEntry> {
    follow(sim_globals().factory_index().get()).map(|index| index.entry(player))
}

pub fn create(player: PlayerId) {
    if sim_globals().factory_index().get().is_null() {
        let Some(index) = allocate_table(1) else { return };
        sim_globals().factory_index().set(reference(index));
    }
    let Some(entry) = entry(player) else { return };
    empty(entry);
    entry.last_tick().set(0);
    entry.live().set(1);
}

fn empty(entry: FactoryIndexEntry) {
    entry.factories().last().set(entry.factories().first().get());
}

pub fn free(entry: FactoryIndexEntry) {
    let factories = entry.factories();
    // SAFETY: the entry drops its table.
    unsafe { free_table(follow(BlockRef::<Factory>::new(factories.first().get()))) };
    entry.live().set(0);
    for word in [factories.first(), factories.last(), factories.end()] {
        word.set(0);
    }
    class_word(entry).set(0);
}

/// The first word of the entry's vector.
fn class_word(entry: FactoryIndexEntry) -> Field<u32> {
    // SAFETY: the word is in the vector.
    unsafe { Field::at(entry.factories().addr()) }
}

fn is_open_factory(unit: Unit) -> bool {
    const FACTORY: u32 = type_flags::BUILDER | type_flags::AIR_BASE;
    definition(unit).flags1().get() & FACTORY == FACTORY && unit.activate_flags().get() & activation_flags::ON != 0
}

/// Finds the player's factories again, when that was a second ago.
pub fn refresh(player: PlayerId) {
    const PERIOD: u32 = 30;
    let Some(entry) = entry(player) else { return };
    if entry.live().get() == 0 || ticks() < entry.last_tick().get().wrapping_add(PERIOD) {
        return;
    }
    empty(entry);
    let player = game().player(player);
    let number = player.index().get();
    let is_own_ally = player.allied().get().get(number as usize).is_some_and(|&is_ally| is_ally != 0);
    for unit in pool().skip(1) {
        if is_living(unit) && owner(unit).index().get() == number && is_own_ally && is_built(unit) && is_open_factory(unit) {
            add(entry, unit);
        }
    }
    entry.last_tick().set(ticks());
}

/// Adds a factory to the entry, in a table twice as large when the one it has is full.
fn add(entry: FactoryIndexEntry, unit: Unit) {
    let factories = entry.factories();
    if factories.last().get() == factories.end().get() {
        let old = BlockRef::<Factory>::new(factories.first().get());
        let count = (factories.last().get() - old.offset()) / Factory::SIZE;
        let room = (2 * count).max(1);
        let Some(new) = allocate_table::<Factory>(room) else { return };
        let (from, to) = (table(old), table(reference(new)));
        for index in 0..count {
            to.nth(index).unit().set(from.nth(index).unit().get());
        }
        // SAFETY: the entry gets the new table for it.
        unsafe { free_table(follow(old)) };
        let first = reference(new).offset();
        factories.first().set(first);
        factories.last().set(first + Factory::SIZE * count);
        factories.end().set(first + Factory::SIZE * room);
    }
    let last = BlockRef::<Factory>::new(factories.last().get());
    known(last).unit().set(reference(unit));
    factories.last().set(last.offset() + Factory::SIZE);
}

/// Writes the references to the factories within a radius to `out`, as many as it has room for, and counts them all.
pub fn find_in_radius(entry: FactoryIndexEntry, pos: Vec3, radius: i32, out: u32, capacity: i32) -> i32 {
    let radius_squared = radius.wrapping_mul(radius);
    let factories = entry.factories();
    let first = BlockRef::<Factory>::new(factories.first().get());
    if first.is_null() {
        return 0;
    }
    let mut count = 0;
    for index in 0..factories.last().get().saturating_sub(first.offset()).div_ceil(Factory::SIZE) {
        let factory = table(first).nth(index).unit().get();
        let Some(unit) = follow(factory).filter(|&unit| is_open_factory(unit)) else { continue };
        let distance_squared = |axis: usize| {
            let distance = pos[axis].wrapping_sub(unit.pos().item(axis).get()) as i64;
            ((distance * distance) >> 32) as i32
        };
        if distance_squared(0).wrapping_add(distance_squared(2)) > radius_squared {
            continue;
        }
        let place = out.wrapping_add(4 * count as u32);
        if count < capacity && is_in_memory(place, 4) {
            // SAFETY: the caller's array has room for `capacity` references.
            unsafe { Field::at(place) }.set(factory);
        }
        count += 1;
    }
    count
}
