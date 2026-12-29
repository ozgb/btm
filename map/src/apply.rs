//! `Apply`: the events of the inbox.
use crate::block::{add_flags, follow, game, pool_unit, sim, stamp, unit_flags, Map, Rect};
use crate::buckets::{self, Grid};
use crate::claim::{self, held, Layer, YARD_OPEN};
use crate::import::{Cause, CellHeights, Effect};
use crate::pass_map::{refresh_defined, refresh_left};
use btm_abi::{record, BlockRef, Unit};

record! {
    /// An event of the inbox. The fields from 8 on are those of its kind.
    pub struct Event: 32 {
        kind: u32 = 0,
        unit: BlockRef<Unit> = 4,
        open: i32 = 8,
        stamp: u32 = 8,
        sea_level: u8 = 8,
        edge_x: i32 = 8,
        edge_z: i32 = 12,
        /// The low halves of the two words of `MapPassMaps.cell`.
        cell_x: i16 = 8,
        cell_y: i16 = 12,
        size: [i32; 2] = 16,
    }
}

#[derive(Clone, Copy)]
enum EventKind {
    AddUnit,
    RemoveUnit,
    ClearUnit,
    ReclaimFootprint,
    SetYard,
    BucketUnlink,
    BucketPrepend,
    PassMaps,
    LoadPathLockStamp,
    SetSeaLevel,
    SetEdge,
}

impl EventKind {
    /// The kind of an event whose payload is long enough for it.
    fn of(event: Event, size: u32) -> Option<Self> {
        const HEADER: u32 = 8;
        if size < HEADER {
            return None;
        }
        let (kind, needed) = match event.kind().get() {
            160 => (EventKind::AddUnit, HEADER),
            161 => (EventKind::RemoveUnit, HEADER),
            162 => (EventKind::ClearUnit, HEADER),
            163 => (EventKind::ReclaimFootprint, HEADER),
            164 => (EventKind::SetYard, 12),
            165 => (EventKind::BucketUnlink, HEADER),
            166 => (EventKind::BucketPrepend, HEADER),
            168 => (EventKind::PassMaps, 24),
            169 => (EventKind::LoadPathLockStamp, 12),
            170 => (EventKind::SetSeaLevel, 12),
            171 => (EventKind::SetEdge, 16),
            _ => return None,
        };
        (size >= needed).then_some(kind)
    }
}

/// Applies an event, or returns `None` for one that changes nothing.
pub fn apply(event: Event, size: u32) -> Option<()> {
    let kind = EventKind::of(event, size)?;
    let unit = || pool_unit(event.unit().get());
    match kind {
        EventKind::AddUnit => add(unit()?),
        EventKind::RemoveUnit => remove(unit()?),
        EventKind::ClearUnit => clear(unit()?),
        EventKind::ReclaimFootprint => reclaim(unit()?),
        EventKind::SetYard => set_yard(unit()?, event.open().get())?,
        EventKind::BucketUnlink => {
            let unit = unit()?;
            let bucket = follow(unit.bucket().get()).filter(|bucket| buckets::contains(*bucket, unit))?;
            buckets::unlink(bucket, unit);
            unit.cargo_next().set(BlockRef::new(0));
        }
        EventKind::BucketPrepend => {
            let unit = unit()?;
            let bucket = follow(unit.bucket().get()).filter(|bucket| !buckets::contains(*bucket, unit))?;
            buckets::prepend(bucket, unit);
        }
        EventKind::PassMaps => {
            let [width, height] = event.size().get();
            if width < 0 || height < 0 {
                return None;
            }
            let rect = Rect::new([event.cell_x().get(), event.cell_y().get()], [width as i16, height as i16]);
            refresh_defined(&Map::now(), rect, Cause::Terrain);
        }
        EventKind::LoadPathLockStamp => stamp(unit()?)?.set(event.stamp().get()),
        EventKind::SetSeaLevel => game().sea_level().set(event.sea_level().get()),
        EventKind::SetEdge => {
            let game = game();
            game.map_width().set(game.base_x().get().wrapping_sub(event.edge_x().get()));
            game.map_height().set(game.base_y().get().wrapping_sub(event.edge_z().get()));
        }
    }
    Some(())
}

/// Tells los_radar that the heights of a structure's cells, and of those around them, changed.
fn publish_heights(rect: Rect) {
    let cell = [rect.x - 1, rect.y - 1].map(|at| at as i16);
    let size = [rect.width + 2, rect.height + 2].map(|size| size as i16);
    CellHeights::new(cell, size).publish();
}

fn add(unit: Unit) {
    if let Some(stamp) = stamp(unit) {
        stamp.set(game().ticks().get());
    }
    let map = Map::now();
    let rect = Rect::of(unit);
    if rect.x < 0 || rect.y < 0 || !map.has_room_for(rect) {
        if let Some(off_map) = follow(game().overflow_bucket().get()) {
            buckets::file(unit, off_map);
        }
        return;
    }
    buckets::file(unit, Grid::now().at(unit.pos().get()));
    claim::take_all(&map, unit);
    if let Layer::Structure(_) = Layer::of(unit) {
        publish_heights(rect);
        refresh_defined(&map, rect, Cause::Units);
    }
}

fn remove(unit: Unit) {
    let map = Map::now();
    let rect = Rect::of(unit);
    if unit.bucket().get().offset() != game().overflow_bucket().get().offset() {
        claim::release_all(&map, unit);
        if let Layer::Structure(_) = Layer::of(unit) {
            publish_heights(rect);
        }
    }
    let flags = unit.flags().get();
    unit.flags().set(flags & !(unit_flags::CLAIM_PENDING | unit_flags::OVERLAPPED));
    if flags & unit_flags::OVERLAPPED != 0 {
        claim::reclaim(&map, rect);
    }
    refresh_left(&map, unit);
}

fn clear(unit: Unit) {
    remove(unit);
    if unit.carrier().get().is_null() {
        if let Some(bucket) = follow(unit.bucket().get()) {
            buckets::unlink(bucket, unit);
            unit.cargo_next().set(BlockRef::new(0));
        }
    }
    unit.bucket().set(BlockRef::new(0));
}

fn reclaim(unit: Unit) {
    let map = Map::now();
    let rect = Rect::of(unit);
    add_flags(unit, unit_flags::CLAIM_PENDING);
    claim::reclaim(&map, rect);
    refresh_defined(&map, rect, Cause::Units);
}

/// Opens or closes the yard of a structure, or returns `None` when a unit is in the way.
fn set_yard(unit: Unit, open: i32) -> Option<()> {
    let has_no_yardmap = || follow(unit.def().get()).is_none_or(|def| def.yardmap().get().is_null());
    if sim().skip_empty_yardmap().get() != 0 && has_no_yardmap() {
        return None;
    }
    let map = Map::now();
    let rect = Rect::of(unit);
    let right = (rect.x + rect.width) as i16 as i32;
    let bottom = (rect.y + rect.height) as i16 as i32;
    if rect.x < 1 || rect.y < 1 || right >= map.width || bottom >= map.height {
        return None;
    }
    let id = unit.id().get();
    let held = held(open != 0);
    let yardmap = claim::yardmap(unit)?;
    let is_clear = rect.all(|k, x, y| {
        yardmap.nth(k).get() & held == 0 || {
            let holder = map.cell(x, y).unit().get();
            holder == 0 || holder == id
        }
    });
    if !is_clear {
        return None;
    }
    let state = unit.cob_state_flags();
    // The low bit alone, where the test above takes any (Q12).
    let open_bit = if open & 1 != 0 { YARD_OPEN } else { 0 };
    state.set(state.get() & !YARD_OPEN | open_bit);
    add_flags(unit, unit_flags::CLAIM_PENDING);
    claim::claim(&map, unit);
    refresh_defined(&map, rect, Cause::Units);
    Some(())
}
