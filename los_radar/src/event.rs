//! `Apply`: the events of the inbox.
use crate::block::{array, follow, game, has_map_flag, map_flags, sharing, sight_cache, Pool, Vec3};
use crate::cells::Map;
use crate::import::{broadcast_player_info, SimEvent};
use crate::sight::{redraw_view, Sight};
use crate::{eye, full_sensors, picture, share};
use btm_abi::{record, BlockRef, PlayerId, Record, Unit};

record! {
    /// An event of the inbox. The fields from 4 on are those of its kind.
    pub struct Event: 28 {
        kind: u32 = 0,
        unit: BlockRef<Unit> = 4,
        cache_cell: [i16; 2] = 8,
        cache_frame: u8 = 12,
        eye_pos: Vec3 = 4,
        sight_distance: i16 = 16,
        eye_height: u8 = 20,
        lifetime: u32 = 24,
        /// The low halves of the words of `LosRadarCellHeights`.
        cell_x: i16 = 4,
        cell_y: i16 = 8,
        columns: i16 = 12,
        rows: i16 = 16,
        reset: i32 = 4,
        player: i32 = 4,
        to_player: i32 = 8,
        clear: u32 = 4,
        set: u32 = 8,
        /// Of the changes that a mod makes.
        change_player: i32 = 8,
        change_on: u32 = 12,
    }
}

#[derive(Clone, Copy)]
enum EventKind {
    UpdateUnit,
    RemoveUnit,
    RevealUnit,
    AddEyeball,
    CellHeights,
    Recalculate,
    ShareMapping,
    ShareRadar,
    ShareMap,
    SightReset,
    SightLoad,
    SetMode,
}

impl EventKind {
    /// The kind of an event, and the size of its payload.
    fn of(event: Event) -> Option<(Self, i32)> {
        Some(match event.kind().get() {
            128 => (EventKind::UpdateUnit, 8),
            129 => (EventKind::RemoveUnit, 8),
            130 => (EventKind::RevealUnit, 8),
            131 => (EventKind::AddEyeball, 28),
            132 => (EventKind::CellHeights, 20),
            133 => (EventKind::Recalculate, 8),
            134 => (EventKind::ShareMapping, 8),
            135 => (EventKind::ShareRadar, 8),
            136 => (EventKind::ShareMap, 12),
            137 => (EventKind::SightReset, 8),
            138 => (EventKind::SightLoad, 16),
            139 => (EventKind::SetMode, 12),
            _ => return None,
        })
    }
}

/// Applies an event, or returns `None` for one that changes nothing.
pub fn apply(event: Event, size: i32) -> Option<()> {
    const HEADER: i32 = 4;
    if size < HEADER {
        return None;
    }
    let Some((kind, needed)) = EventKind::of(event) else { return full_sensors::apply(event, size) };
    if size < needed {
        return None;
    }
    match kind {
        EventKind::UpdateUnit => sight(event)?.update(),
        EventKind::RemoveUnit => sight(event)?.take_off(),
        EventKind::RevealUnit => sight(event)?.place(),
        EventKind::AddEyeball => {
            let lifetime = event.lifetime().get();
            eye::add(event.eye_pos().get(), event.sight_distance().get(), event.eye_height().get(), lifetime)?;
        }
        EventKind::CellHeights => fold_heights(event),
        EventKind::Recalculate => recalculate(event.reset().get() != 0),
        EventKind::ShareMapping => toggle_sharing(event, sharing::MAPPING, 2)?,
        EventKind::ShareRadar => toggle_sharing(event, sharing::RADAR, 4)?,
        EventKind::ShareMap => share_map(PlayerId::new(event.player().get())?, PlayerId::new(event.to_player().get())?),
        EventKind::SightReset => {
            let slot = pool_slot(event.unit().get())?;
            sight_cache(slot).whole().set([0; 5]);
            full_sensors::forget(slot);
        }
        EventKind::SightLoad => {
            let cache = sight_cache(pool_slot(event.unit().get())?);
            let [x, y] = event.cache_cell().get();
            cache.x().set(x);
            cache.y().set(y);
            cache.frame().set(event.cache_frame().get());
        }
        EventKind::SetMode => {
            const MODE: u32 = (map_flags::MAPPING | map_flags::LINE_OF_SIGHT | map_flags::TRUE_SIGHT) as u32;
            let (clear, set) = (event.clear().get(), event.set().get());
            if (clear | set) & !MODE != 0 {
                return None;
            }
            game().map_flags().update(|flags| flags & !(clear as u16) | set as u16);
        }
    }
    Some(())
}

/// The slot of the unit an event names, or `None` when that is not one of the pool.
fn pool_slot(unit: BlockRef<Unit>) -> Option<u32> {
    let place = unit.offset().wrapping_sub(game().units().get().offset());
    let slot = place / Unit::SIZE;
    (!unit.is_null() && place.is_multiple_of(Unit::SIZE) && slot < game().pool_count().get() as u32).then_some(slot)
}

fn sight(event: Event) -> Option<Sight> {
    let unit = event.unit().get();
    pool_slot(unit)?;
    Sight::of_unit(follow(unit)?)
}

fn fold_heights(event: Event) {
    let map = Map::now();
    let (x, y) = (event.cell_x().get() as i32, event.cell_y().get() as i32);
    // An end past the map is its last column or row, which is then left out (Q6).
    let end = |end: i32, size: i32| if end >= size { size - 1 } else { end };
    let right = end(x + event.columns().get() as i32, map.width);
    let bottom = end(y + event.rows().get() as i32, map.height);
    for y in y.max(0)..bottom {
        for x in x.max(0)..right {
            map.fold_heights(x, y);
        }
    }
}

/// Changes what a player of a network game shares, and tells the others.
fn toggle_sharing(event: Event, bit: u16, text: u32) -> Option<()> {
    const NETWORK_GAME: u8 = 1;
    let player = game().player(PlayerId::new(event.player().get())?);
    if game().net_game_flags().get() & NETWORK_GAME == 0 {
        return None;
    }
    let flags = follow(player.info().get())?.flags_97_wide();
    flags.update(|flags| flags ^ bit);
    SimEvent::Message { text, value: (flags.get() & bit) as u32 }.record();
    broadcast_player_info();
    Some(())
}

/// The number of entries of the visibility mask.
fn mask_size() -> u32 {
    (game().width().get().wrapping_mul(game().height().get()) / 4).max(0) as u32
}

fn share_map(from: PlayerId, to: PlayerId) {
    let mask = array(game().visibility_mask().get());
    for entry in 0..mask_size() {
        let seen = mask.nth(entry);
        if seen.get() >> from.index() & 1 != 0 {
            seen.update(|players| players | 1 << to.index());
        }
    }
}

/// Puts every sight on the map anew.
fn recalculate(reset: bool) {
    if reset {
        let mask = array(game().visibility_mask().get());
        let seen = if has_map_flag(map_flags::MAPPING) { 0 } else { 0xffff };
        for entry in 0..mask_size() {
            mask.nth(entry).set(seen);
        }
    }
    let fill = !has_map_flag(map_flags::LINE_OF_SIGHT) as u8;
    for id in PlayerId::all() {
        let player = game().player(id);
        let explored = player.explored().get();
        let plays = player.active().get() != 0 && matches!(player.controller().get(), 1..=3) && player.index().get() != PlayerId::COUNT;
        if !plays || explored.is_null() {
            continue;
        }
        let explored = array(explored);
        for cell in 0..player.explored_size().get() {
            explored.nth(cell as u32).set(fill);
        }
        share::fill_wide_counts(player, fill);
    }
    for unit in Pool::now().units() {
        if unit.def_index().get() != 0 {
            if let Some(sight) = Sight::of_unit(unit) {
                sight.place();
            }
        }
    }
    redraw_view();
    picture::record_mapped();
    picture::record_units();
}
