//! The queue of the sim events and its radar arena (`specs/engine.md`, 4.6 and 4.7).
use crate::block::{follow, game_if_any, head, round_up_to_8, zero};
use crate::fail::{fail, is_test_mode};
use btm_abi::{record, Array, Record};

const QUEUE_RECORDS: u32 = 4096;
const ARENA_BYTES: u32 = 2_097_152;
const RECORD_ARGS: u32 = 6;
/// The flag of each record of an event after its first.
const CONTINUES: u16 = 0x8000;

record! {
    /// The header of the arena, before its bytes.
    pub struct Arena: 16 {
        used: u32 = 0,
        /// The snapshots that found the arena full.
        dropped: u32 = 4,
    }

    pub struct OutWord: 4 {
        value: u32 = 0,
    }
}

/// A size that the host may give in the head, where 0 stands for the kit's.
fn or_stock(size: u32, stock: u32) -> u32 {
    if size == 0 {
        stock
    } else {
        size
    }
}

fn is_event_kind(kind: u32) -> bool {
    kind <= 35 && kind != 24
}

#[no_mangle]
pub extern "C" fn RecordSimEvent(kind: u32, flags: u32, args: u32, count: u32) {
    if !is_event_kind(kind) || (count > 0 && args == 0) {
        return;
    }
    let Some(queue) = follow(head().queue().get()) else {
        if is_test_mode() {
            fail(b"The sim event queue does not exist.");
        }
        return;
    };
    let (first, tail) = (queue.head().get(), queue.tail().get());
    let needed = count.div_ceil(RECORD_ARGS).max(1);
    let capacity = or_stock(head().queue_records().get(), QUEUE_RECORDS);
    if tail.wrapping_sub(first) as u64 + needed as u64 > capacity as u64 {
        if is_test_mode() {
            fail(b"The sim event queue is full.");
        }
        queue.dropped().update(|dropped| dropped.wrapping_add(1));
        return;
    }
    let tick = game_if_any().map_or(0, |game| game.ticks().get());
    // SAFETY: the caller's `count` words.
    let args = unsafe { Array::<u32>::at(args) };
    for number in 0..needed {
        let event = queue.records().nth(tail.wrapping_add(number) % capacity);
        event.kind().set(kind as u16);
        event.flags().set(if number == 0 { flags as u16 } else { flags as u16 | CONTINUES });
        event.tick().set(tick);
        for place in 0..RECORD_ARGS {
            let index = RECORD_ARGS * number + place;
            event.args().item(place as usize).set(if index < count { args.nth(index).get() } else { 0 });
        }
    }
    queue.tail().set(tail.wrapping_add(needed));
}

/// `offset` may be null.
#[no_mangle]
pub extern "C" fn SimCaptureAlloc(bytes: u32, offset: OutWord) -> u32 {
    if offset.addr() == 0 {
        return 0;
    }
    let Some(arena) = follow(head().arena().get()) else {
        if is_test_mode() {
            fail(b"The sim radar arena does not exist.");
        }
        return 0;
    };
    let used = arena.used().get();
    let size = round_up_to_8(bytes);
    if used as u64 + size > or_stock(head().arena_bytes().get(), ARENA_BYTES) as u64 {
        if is_test_mode() {
            fail(b"The sim radar arena is full.");
        }
        arena.dropped().update(|dropped| dropped.wrapping_add(1));
        return 0;
    }
    let snapshot = arena.addr() + Arena::SIZE + used;
    // SAFETY: the bytes lie in the arena, and no snapshot has them yet.
    unsafe { zero(snapshot, size as u32) };
    offset.value().set(used);
    arena.used().set(used + size as u32);
    snapshot
}
