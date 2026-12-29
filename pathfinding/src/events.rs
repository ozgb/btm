//! The path events of a step, which the engine polls after it.
use crate::import::{self, PathHandle, PathUnit};
use crate::region::{Point, Region};
use btm_abi::{record, Record};

pub const MAX_POINTS: usize = 64;

record! {
    pub struct EventRecord: 284 {
        kind: i32 = 0,
        status: i32 = 4,
        unit: PathUnit = 8,
        requester: PathHandle = 12,
        target: PathHandle = 16,
        tick: u32 = 20,
        /// How many of the points are the route's.
        count: i32 = 24,
        points: [Point; MAX_POINTS] = 28,
        whole: [u32; 71] = 0,
    }
}

const STARTED: i32 = 0;
const PROGRESS: i32 = 1;
const FINISHED: i32 = 2;

pub enum PathEvent {
    Started { direct: bool },
    Finished(Outcome),
}

pub enum Outcome {
    Found = 0,
    /// The route has more corners than an event holds.
    Partial = 1,
    Failed = 2,
}

/// The header that `Poll` gives, of which an event has the first bytes.
#[repr(C)]
pub struct EventHeader {
    kind: i32,
    unit: PathUnit,
    requester: PathHandle,
    target: PathHandle,
    tick: u32,
    detail: [i32; 2],
}

impl EventRecord {
    /// The event's header, and the size of the part that events of its kind have.
    pub fn header(self) -> (EventHeader, usize) {
        let (status, count) = (self.status().get(), self.count().get());
        let (detail, size) = match self.kind().get() {
            STARTED => ([status, 0], 24),
            PROGRESS => ([count, 0], 24),
            FINISHED => ([status, count], 28),
            _ => ([0, 0], 20),
        };
        let header = EventHeader {
            kind: self.kind().get(),
            unit: self.unit().get(),
            requester: self.requester().get(),
            target: self.target().get(),
            tick: self.tick().get(),
            detail,
        };
        (header, size)
    }
}

impl Region {
    fn event(self, index: i32) -> EventRecord {
        self.part(self.events_at(), index as u32)
    }

    /// Records an event of the running search, or returns `None` when there is no room.
    pub fn add_event(self, event: PathEvent) -> Option<EventRecord> {
        let index = self.event_count().get();
        if index >= self.event_capacity().get() {
            return None;
        }
        let (kind, status) = match event {
            PathEvent::Started { direct } => (STARTED, !direct as i32),
            PathEvent::Finished(outcome) => (FINISHED, outcome as i32),
        };
        let record = self.event(index);
        record.kind().set(kind);
        record.status().set(status);
        record.unit().set(self.object().get());
        record.requester().set(self.path().get());
        record.target().set(self.target().get());
        record.tick().set(import::tick());
        record.count().set(0);
        self.event_count().set(index + 1);
        Some(record)
    }

    pub fn next_unpolled(self) -> Option<EventRecord> {
        let next = self.next_event().get();
        if next >= self.event_count().get() {
            return None;
        }
        self.next_event().set(next + 1);
        Some(self.event(next))
    }

    /// Drops the unpolled events of a requester, and moves the others up.
    pub fn drop_events(self, requester: PathHandle) {
        let next = self.next_event().get();
        let mut kept = next;
        for index in next..self.event_count().get() {
            let record = self.event(index);
            if record.requester().get() != requester {
                if index != kept {
                    self.event(kept).whole().set(record.whole().get());
                }
                kept += 1;
            }
        }
        self.event_count().set(kept);
    }
}

const _: () = assert!(EventRecord::SIZE as usize == size_of::<[u32; 71]>() && size_of::<EventHeader>() == 28);
