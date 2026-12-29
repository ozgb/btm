//! The unit index: for each player, the units of others that it sees and those it knows of by radar.
use crate::block::{array, distance, follow, game, is_allied, is_on, is_ready, offset_of, reference, sim, table, unit_flags, Pool};
use crate::import::{sim_alloc, sim_free};
use crate::{full_sensors, visible};
use btm_abi::{Array, BlockArray, BlockRef, BlockVector, PlayerId, Record, Unit, UnitIndex, UnitIndexEntry};

/// Ticks from one refresh of an entry to the next.
const REFRESH_INTERVAL: u32 = 30;
/// Of `UnitDef.flags1`: such a unit, finished and on, lets its player's units find targets by radar.
const TARGETS_BY_RADAR: u32 = 0x400;

type UnitRef = BlockRef<Unit>;
const REF_SIZE: u32 = size_of::<UnitRef>() as u32;

pub fn entry(player: i32) -> Option<UnitIndexEntry> {
    let index = follow(sim().unit_index().get())?;
    Some(index.entry(PlayerId::new(player)?))
}

pub fn create(player: PlayerId) {
    let unit_index = sim().unit_index();
    if unit_index.get().is_null() {
        unit_index.set(BlockRef::new(offset_of(sim_alloc(UnitIndex::SIZE as i32))));
    }
    let Some(entry) = entry(player.get()) else { return };
    clear(entry);
    entry.last_tick().set(0);
    entry.live().set(1);
}

fn clear(entry: UnitIndexEntry) {
    for list in [entry.visible(), entry.known()] {
        list.last().set(list.first().get());
    }
    entry.has_special().set(0);
}

pub fn free(entry: UnitIndexEntry) {
    for list in [entry.visible(), entry.known()] {
        if let Some(storage) = storage(list) {
            // SAFETY: the list has no storage from here on.
            unsafe { sim_free(storage.nth(0).addr()) };
        }
        list.first().set(0);
        list.last().set(0);
        list.end().set(0);
    }
    entry.live().set(0);
}

fn storage(list: BlockVector) -> Option<Array<UnitRef>> {
    let first = BlockArray::new(list.first().get());
    (!first.is_null()).then(|| array(first))
}

fn length(list: BlockVector) -> u32 {
    (list.last().get().wrapping_sub(list.first().get()) as i32 / REF_SIZE as i32).max(0) as u32
}

/// The units in a list.
#[inline(always)]
fn units(list: BlockVector) -> impl Iterator<Item = Unit> {
    let refs = array(BlockArray::<UnitRef>::new(list.first().get()));
    // A list has no null, and a test for one would cost a pass of a loop for each unit.
    (0..length(list)).map(move |index| table(refs.nth(index).get()).nth(0))
}

fn push(list: BlockVector, unit: Unit) {
    let unit = reference(unit);
    let last = list.last().get();
    if last != list.end().get() {
        array(BlockArray::new(last)).nth(0).set(unit);
        list.last().set(last + REF_SIZE);
        return;
    }
    let length = length(list);
    let capacity = length + length.max(1);
    let address = sim_alloc((REF_SIZE * capacity) as i32);
    let first = offset_of(address);
    let grown = array(BlockArray::new(first));
    if let Some(old) = storage(list) {
        for index in 0..length {
            grown.nth(index).set(old.nth(index).get());
        }
    }
    grown.nth(length).set(unit);
    if let Some(old) = storage(list) {
        // SAFETY: the list has its new storage from here on.
        unsafe { sim_free(old.nth(0).addr()) };
    }
    list.first().set(first);
    list.last().set(first + REF_SIZE * (length + 1));
    list.end().set(first + REF_SIZE * capacity);
}

pub fn refresh(player: i32) {
    let Some(entry) = entry(player) else { return };
    let Some(owner) = PlayerId::new(player).map(|player| game().player(player)) else { return };
    let ticks = game().ticks().get();
    if entry.live().get() == 0 || ticks < entry.last_tick().get().wrapping_add(REFRESH_INTERVAL) {
        return;
    }
    clear(entry);
    let owner_index = owner.index().get();
    for unit in Pool::now().units() {
        if !is_ready(unit) {
            continue;
        }
        let Some(unit_player) = follow(unit.player().get()) else { continue };
        let index = unit_player.index().get();
        if !is_allied(owner, index) {
            if visible::sees_unit(owner, unit) && unit.flags().get() & unit_flags::NOT_INDEXED == 0 {
                push(entry.visible(), unit);
            }
            if full_sensors::flags_for(owner, unit) & unit_flags::ON_RADAR != 0 {
                push(entry.known(), unit);
            }
        } else if index == owner_index && unit.build_left().get() == 0.0 && is_on(unit) {
            let targets_by_radar = follow(unit.def().get()).is_some_and(|def| def.flags1().get() & TARGETS_BY_RADAR != 0);
            if targets_by_radar {
                entry.has_special().set(1);
            }
        }
    }
    entry.last_tick().set(ticks);
}

/// The buffer of a query, which counts the units past its capacity too.
struct Found {
    out: Array<UnitRef>,
    capacity: i32,
    count: i32,
}

impl Found {
    #[inline(always)]
    fn add(&mut self, unit: Unit) {
        if self.count < self.capacity {
            self.out.nth(self.count as u32).set(reference(unit));
        }
        self.count += 1;
    }
}

pub fn visible_enemies(player: i32, center: [i32; 2], radius: i32, out: Array<UnitRef>, capacity: i32) -> i32 {
    let Some(entry) = entry(player) else { return 0 };
    let square = radius.wrapping_mul(radius);
    let mut found = Found { out, capacity, count: 0 };
    let mut scan = |list: BlockVector| {
        for unit in units(list) {
            if distance(center, unit) <= square && is_ready(unit) {
                found.add(unit);
            }
        }
        found.count
    };
    let count = scan(entry.visible());
    if count == 0 && entry.has_special().get() != 0 {
        return scan(entry.known());
    }
    count
}

pub fn seen_units(player: i32, center: [i32; 2], radius: i32, out: Array<UnitRef>, capacity: i32) -> i32 {
    let Some(entry) = entry(player) else { return 0 };
    let square = radius.wrapping_mul(radius);
    let mut found = Found { out, capacity, count: 0 };
    for unit in units(entry.visible()) {
        if distance(center, unit) <= square {
            found.add(unit);
        }
    }
    found.count
}

pub fn has_ready_unit(player: i32, center: [i32; 2], range: i32) -> bool {
    let Some(entry) = entry(player) else { return false };
    let square = range.wrapping_mul(range);
    units(entry.visible()).any(|unit| distance(center, unit) <= square && is_ready(unit))
}
