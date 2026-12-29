//! The pending requests: entries numbered from 1, each in a chain by its requester and in one by its unit.
use crate::goal::Goal;
use crate::import::{PathHandle, PathUnit};
use crate::region::{Bucket, Region};
use btm_abi::{record, Field, Record};

record! {
    /// The argument of `Submit`.
    pub struct PathRequest: 56 {
        unit: PathUnit = 0,
        not_before: u32 = 4,
        goal: Goal = 8,
        requester: PathHandle = 40,
        target: PathHandle = 44,
    }

    pub struct Entry: 56 {
        requester: PathHandle = 0,
        unit: PathUnit = 4,
        target: PathHandle = 8,
        /// The first tick at which the search may start.
        not_before: u32 = 12,
        goal: Goal = 16,
        /// The next entry of the chain, or of the free ones. 0 ends both.
        next_by_requester: u32 = 48,
        next_by_unit: u32 = 52,
    }
}

impl Region {
    /// The entry of a number that isn't 0.
    #[inline]
    pub fn entry(self, number: u32) -> Entry {
        self.part(self.requests_at(), number - 1)
    }

    fn entry_number(self, entry: Entry) -> u32 {
        (entry.addr() - self.addr() - self.requests_at().get()) / Entry::SIZE + 1
    }

    #[inline]
    fn bucket(self, part: Field<u32>, key: u32) -> Field<u32> {
        let hash = key.wrapping_mul(0x9E37_79B1) >> 16;
        self.part::<Bucket>(part, hash & self.bucket_mask().get()).first()
    }

    fn requester_bucket(self, requester: PathHandle) -> Field<u32> {
        self.bucket(self.requester_buckets_at(), requester.0)
    }

    fn unit_bucket(self, unit: PathUnit) -> Field<u32> {
        self.bucket(self.unit_buckets_at(), unit.0)
    }

    pub fn request_by(self, requester: PathHandle) -> Option<Entry> {
        let mut next = self.requester_bucket(requester).get();
        while next != 0 {
            let entry = self.entry(next);
            if entry.requester().get() == requester {
                return Some(entry);
            }
            next = entry.next_by_requester().get();
        }
        None
    }

    pub fn request_for(self, unit: PathUnit) -> Option<Entry> {
        let mut next = self.unit_bucket(unit).get();
        while next != 0 {
            let entry = self.entry(next);
            if entry.unit().get() == unit {
                return Some(entry);
            }
            next = entry.next_by_unit().get();
        }
        None
    }

    /// Takes an entry out of the chain that starts at `link` and goes on at the `next` of each entry.
    #[inline]
    fn unlink(self, mut link: Field<u32>, next: impl Fn(Entry) -> Field<u32>, entry: Entry) {
        let number = self.entry_number(entry);
        while link.get() != number {
            if link.get() == 0 {
                return;
            }
            link = next(self.entry(link.get()));
        }
        link.set(next(entry).get());
    }

    fn unlink_from_unit(self, entry: Entry) {
        self.unlink(self.unit_bucket(entry.unit().get()), Entry::next_by_unit, entry);
    }

    fn link_to_unit(self, entry: Entry, unit: PathUnit) {
        let bucket = self.unit_bucket(unit);
        entry.unit().set(unit);
        entry.next_by_unit().set(bucket.get());
        bucket.set(self.entry_number(entry));
    }

    /// Adds a request, in place of the one that its requester has.
    pub fn submit(self, request: PathRequest) {
        let requester = request.requester().get();
        let unit = request.unit().get();
        let entry = match self.request_by(requester) {
            Some(entry) => {
                if entry.unit().get() != unit {
                    self.unlink_from_unit(entry);
                    self.link_to_unit(entry, unit);
                }
                entry
            }
            None => {
                let number = self.first_free().get();
                if number == 0 {
                    return;
                }
                let entry = self.entry(number);
                self.first_free().set(entry.next_by_requester().get());
                self.request_count().set(self.request_count().get() + 1);
                entry.requester().set(requester);
                let bucket = self.requester_bucket(requester);
                entry.next_by_requester().set(bucket.get());
                bucket.set(number);
                self.link_to_unit(entry, unit);
                entry
            }
        };
        entry.target().set(request.target().get());
        entry.not_before().set(request.not_before().get());
        entry.goal().set(request.goal().get());
    }

    /// Frees an entry, whose other fields stay.
    pub fn remove_request(self, entry: Entry) {
        self.unlink(self.requester_bucket(entry.requester().get()), Entry::next_by_requester, entry);
        self.unlink_from_unit(entry);
        entry.requester().set(PathHandle::default());
        entry.next_by_requester().set(self.first_free().get());
        self.first_free().set(self.entry_number(entry));
        self.request_count().set(self.request_count().get() - 1);
    }
}
