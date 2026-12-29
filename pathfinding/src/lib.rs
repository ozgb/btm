//! The pathfinding module (`specs/pathfinding.md`): the slots of its manifest entry.
#![no_std]

mod events;
mod goal;
mod grid;
mod import;
mod open_list;
mod probe;
mod region;
mod requests;
mod search;

use btm_abi::{address_or_null, record, BlockRef, Record, Word};
use import::{PathHandle, PathUnit, PLAYERS};
use region::{g_blockBase, game, Bucket, DirtyWord, Parts, Region};
use requests::{Entry, PathRequest};

// The data words don't start at 0: zeroed ones would lie outside the data segment, and give the module a start function.
#[no_mangle]
pub static g_simGlobals: Word = Word::new(1);
/// The bytes `tdf\0`.
#[no_mangle]
pub static g_extTdf: Word = Word::new(u32::from_le_bytes(*b"tdf\0"));

const EVENT_CAPACITY: u32 = 512;
/// The weight of the estimate, 1.5 in 16.16.
const DEFAULT_SCALE: i32 = 0x18000;
/// The steps between two refreshes of the players' weights.
const REFRESH_STEPS: i32 = 150;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

record! {
    pub struct MapInfo: 16 {
        width: i32 = 0,
        height: i32 = 4,
        unit_slots: u32 = 8,
    }
}

struct Layout {
    node_limit: u32,
    request_capacity: u32,
    buckets: u32,
    parts: Parts,
    size: u32,
}

const fn round_up_to_8(cells: i32) -> u32 {
    (cells as u32).wrapping_add(7) & !7
}

impl Layout {
    fn of(map: MapInfo) -> Self {
        let cell_count = round_up_to_8(map.width().get().wrapping_mul(map.height().get()));
        let node_limit = (cell_count + 1).min(1 << 16);
        let request_capacity = map.unit_slots().get().wrapping_add(16);
        let buckets = request_capacity.max(16).checked_next_power_of_two().unwrap_or(1 << 31);

        let mut size = 0;
        let mut part = |bytes: u32| {
            let start = size;
            size += bytes;
            start
        };
        part(Region::SIZE);
        let parts = Parts {
            pool: part(open_list::Node::SIZE * node_limit),
            items: part(region::Item::SIZE * node_limit),
            cells: part(grid::Cell::SIZE * cell_count),
            dirty: part(DirtyWord::SIZE * cell_count.div_ceil(256)),
            requests: part(Entry::SIZE * request_capacity),
            requester_buckets: part(Bucket::SIZE * buckets),
            unit_buckets: part(Bucket::SIZE * buckets),
            events: part(events::EventRecord::SIZE * EVENT_CAPACITY),
        };
        Layout { node_limit, request_capacity, buckets, parts, size }
    }
}

#[no_mangle]
pub extern "C" fn RegionSize(map: MapInfo) -> u32 {
    Layout::of(map).size
}

/// `region` is zeroed.
#[no_mangle]
pub extern "C" fn Init(map: MapInfo, region: Region, _size: u32) {
    let layout = Layout::of(map);
    region.node_limit().set(layout.node_limit as i32);
    region.goal_capacity().set(2 * (map.width().get() + map.height().get()) + 256);
    region.request_capacity().set(layout.request_capacity as i32);
    region.bucket_mask().set(layout.buckets - 1);
    region.event_capacity().set(EVENT_CAPACITY as i32);
    region.parts().set(layout.parts);
    region.first_free().set(1);
    region.budget_cap().set([DEFAULT_SCALE; PLAYERS]);
    for number in 1..layout.request_capacity {
        region.entry(number).next_by_requester().set(number + 1);
    }

    region.clear_open_list();
    let (width, height) = (game().width().get(), game().height().get());
    region.width().set(width);
    region.height().set(height);
    region.cell_count().set(round_up_to_8(width.wrapping_mul(height)) as i32);
    region.cells().set(region.reference(layout.parts.cells));
    region.dirty().set(region.reference(layout.parts.dirty));
    region.steps_per_tick().set(import::steps_per_tick());
    region.base_scale().set(DEFAULT_SCALE);
    for player in 0..PLAYERS {
        region.cursor().item(player).set(import::first_unit(player as i32));
    }
    game().pathfinder().set(BlockRef::to(region, g_blockBase.get()).offset());
}

/// The region that `Game.pathfinder` refers to.
fn stored_region() -> Option<Region> {
    // SAFETY: the word is 0 or what `Init` stored.
    unsafe { BlockRef::<Region>::new(game().pathfinder().get()).get(g_blockBase.get()) }
}

#[no_mangle]
pub extern "C" fn Shutdown() -> u32 {
    let region = stored_region();
    game().pathfinder().set(0);
    address_or_null(region)
}

#[no_mangle]
pub extern "C" fn Submit(request: PathRequest) {
    let Some(region) = Region::current() else { return };
    let searching = region.object().get() != PathUnit::default() && region.path().get() == request.requester().get();
    if !searching {
        region.submit(request);
    }
}

#[no_mangle]
pub extern "C" fn Cancel(requester: PathHandle) {
    let Some(region) = Region::current() else { return };
    // A running search is dropped with no `EndSearch` (Q5).
    if region.path().get() == requester {
        region.object().set(PathUnit::default());
        region.path().set(PathHandle::default());
        region.target().set(PathHandle::default());
        region.owner().set(import::PathClass::default());
    }
    if let Some(entry) = region.request_by(requester) {
        region.remove_request(entry);
    }
    region.drop_events(requester);
}

#[no_mangle]
pub extern "C" fn CellsChanged(_left: i32, _top: i32, _right: i32, _bottom: i32, _classes: i32, _cause: i32) {}

#[no_mangle]
pub extern "C" fn Step() {
    let Some(region) = Region::current() else { return };
    region.event_count().set(0);
    region.next_event().set(0);
    let players = import::player_count();
    if players == 0 {
        return;
    }
    let steps = import::steps_per_tick();
    region.steps_per_tick().set(steps);
    let share = steps.wrapping_div(players);

    let refresh = region.refresh_counter();
    refresh.set(refresh.get() + 1);
    if refresh.get() >= REFRESH_STEPS {
        refresh.set(0);
        refresh_weights(region);
    }

    let mut total = 0i32;
    for player in 0..PLAYERS {
        if import::is_playing(player as i32) != 0 {
            let budget = region.budget().item(player);
            budget.set(budget.get().wrapping_add(share));
            total = total.wrapping_add(budget.get());
        }
    }
    // A turn adds at most 3 events.
    while total > 0 && region.event_count().get() + 3 <= region.event_capacity().get() {
        region.steps().set(0);
        region.take_turn();
        let steps = region.steps().get();
        total = total.wrapping_sub(steps);
        let budget = region.budget().item(region.player().get() as usize);
        budget.set(budget.get().wrapping_sub(steps));
    }
}

/// Weighs the estimate more for the players whose units were visited less.
fn refresh_weights(region: Region) {
    for player in 0..PLAYERS {
        let load = region.tick_load().item(player);
        let visits = load.get().wrapping_div(import::units_per_player());
        let factor = match visits {
            ..1 => 6,
            1 => 3,
            _ => 1,
        };
        region.budget_cap().item(player).set(region.base_scale().get().wrapping_mul(factor));
        load.set(0);
    }
}

/// Gives the next event: the start of its header to `out`, and the start of its route to `points`.
#[no_mangle]
pub extern "C" fn Poll(out: u32, size: u32, points: u32, capacity: i32) -> i32 {
    let Some(event) = Region::current().and_then(Region::next_unpolled) else { return 0 };
    let (header, header_size) = event.header();
    let count = event.count().get().min(capacity).max(0) as usize;
    // SAFETY: the caller's buffers are `size` bytes and `capacity` points, and apart from the module's own memory.
    unsafe {
        let from = (&raw const header).cast::<u8>();
        from.copy_to_nonoverlapping(out as usize as *mut u8, header_size.min(size as usize));
        let from = event.points().addr() as usize as *const region::Point;
        from.copy_to_nonoverlapping(points as usize as *mut region::Point, count);
    }
    header_size as i32
}

#[no_mangle]
pub extern "C" fn SetSearchScale(scale: i32) {
    if let Some(region) = stored_region() {
        region.base_scale().set(scale);
    }
}
