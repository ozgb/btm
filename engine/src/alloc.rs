//! The allocator of the block (`specs/engine.md`, 4.3 to 4.5).
//!
//! An allocation is a chunk: a header and the payload. The chunks lie one after the other from `Head.first` to `Head.top`. The free
//! ones of up to `MAX_SMALL` bytes are in 128 lists, one for each size, whose heads follow the block's head. After them comes the
//! live map: a bit for every 8 bytes of the block, set while a live allocation's address is there. The tag of a chunk cannot answer
//! whether an address is live, because the bytes before an address inside an allocation are the caller's. An extension has a map of
//! its own for its bytes, at its start and before its chunks, so that neither the block nor the gap between the two is spent on it.
use crate::block::{follow, head, round_up_to_8, zero, Head};
use crate::fail::Message;
use btm_abi::{record, Array, BlockRef, Field, Record};

const LISTS: u32 = 128;
/// The block offset of the setup's state (`crate::setup`): after the lists, before the live map.
pub const SETUP_AT: u32 = Head::SIZE + 4 * LISTS;
const LIVE_MAP: u32 = SETUP_AT + (core::mem::size_of::<crate::scenario::State>() as u32).next_multiple_of(8);
const MIN_CHUNK: u32 = 24;
const MAX_SMALL: u32 = MIN_CHUNK + 8 * (LISTS - 1);
/// The largest block of the manifest.
const BLOCK_CEILING: u32 = 268_435_456;

record! {
    /// The header of a chunk.
    pub struct Chunk: 16 {
        /// The bytes of the chunk, its header included.
        size: u32 = 0,
        /// The size last asked for.
        asked: u32 = 4,
        /// `LIVE` or `FREE` with the chunk's address, or 0 for a chunk that stands for what lies between the block and its extension.
        tag: u32 = 8,
        next_free: BlockRef<Chunk> = 12,
    }

    /// The header of the memory that goes on after the block.
    pub struct Extension: 16 {
        /// The bytes after the header.
        size: u32 = 0,
    }
}

impl Chunk {
    const LIVE: u32 = 0x4556_494c;
    const FREE: u32 = 0x4552_4546;

    fn payload(self) -> u32 {
        self.addr() + Self::SIZE
    }

    fn is(self, kind: u32) -> bool {
        self.tag().get() == kind ^ self.addr()
    }

    fn mark(self, kind: u32) {
        self.tag().set(kind ^ self.addr());
    }

    fn has_sane_size(self, end: u64) -> bool {
        let size = self.size().get();
        size >= MIN_CHUNK && size.is_multiple_of(8) && self.addr() as u64 + size as u64 <= end
    }

    /// The chunk or the free space `offset` bytes further.
    fn after(self, offset: u32) -> Chunk {
        // SAFETY: the callers go no further than the end of a chunk in the block.
        unsafe { Chunk::at(self.addr() + offset) }
    }
}

/// The block offsets of the parts of the extension.
#[derive(Clone, Copy)]
struct Room {
    live_map: u32,
    first: u32,
    end: u32,
}

/// The size of the chunk for an allocation of `size` bytes.
fn chunk_size(size: u32) -> u64 {
    round_up_to_8(size).max(8) + Chunk::SIZE as u64
}

impl Head {
    fn chunk(self, offset: u32) -> Chunk {
        // SAFETY: the callers give the offset of a chunk, or of free space with room for one.
        unsafe { Chunk::at(self.addr() + offset) }
    }

    fn lists(self) -> Array<BlockRef<Chunk>> {
        // SAFETY: the lists follow the head.
        unsafe { Array::at(self.addr() + Self::SIZE) }
    }

    /// The list of the free chunks of a size up to `MAX_SMALL`.
    fn small(self, size: u32) -> Field<BlockRef<Chunk>> {
        self.lists().nth((size - MIN_CHUNK) / 8)
    }

    fn extension_room(self) -> Option<Room> {
        let extension = follow(self.extension().get())?;
        let size = extension.size().get();
        let live_map = self.extension().get().offset() + Extension::SIZE;
        Some(Room { live_map, first: live_map + round_up_to_8(size / 64 + 1) as u32, end: live_map + size })
    }

    fn put_free(self, chunk: Chunk, size: u32) {
        chunk.size().set(size);
        chunk.asked().set(0);
        chunk.mark(Chunk::FREE);
        let list = if size <= MAX_SMALL { self.small(size) } else { self.large() };
        chunk.next_free().set(list.get());
        list.set(BlockRef::to(chunk, self.addr()));
    }

    /// Takes the first chunk off a list.
    fn take_first(self, list: Field<BlockRef<Chunk>>) -> Option<Chunk> {
        let chunk = follow(list.get())?;
        list.set(chunk.next_free().get());
        Some(chunk)
    }

    /// Takes a free chunk of `size` bytes, or a large one of at least that.
    fn take_free(self, size: u32) -> Option<Chunk> {
        if size <= MAX_SMALL {
            if let Some(chunk) = self.take_first(self.small(size)) {
                return Some(chunk);
            }
        }
        let mut list = self.large();
        while let Some(chunk) = follow(list.get()) {
            if chunk.size().get() >= size {
                return self.take_first(list);
            }
            list = chunk.next_free();
        }
        None
    }

    /// Takes the smallest free chunk of the small lists that is larger than `size`. Asked only when the block has no other room, and
    /// after a merge: a chunk taken from between free neighbours would keep them from being merged.
    fn take_larger(self, size: u32) -> Option<Chunk> {
        (size + 8..=MAX_SMALL).step_by(8).find_map(|size| self.take_first(self.small(size)))
    }

    /// Merges every run of neighbouring free chunks, and gives the last one back to the space above `top`. Run only when a request
    /// found no space, so that a block with room left in pieces holds what it has room for.
    fn merge_free(self) {
        let first = self.chunk(self.first().get());
        let top = self.addr() + self.top().get();
        // The walk is checked first: a header that is not a chunk leaves the lists as they are.
        let mut chunk = first;
        while chunk.addr() < top {
            if !chunk.has_sane_size(top as u64) {
                return;
            }
            chunk = chunk.after(chunk.size().get());
        }
        // SAFETY: the lists lie in the block.
        unsafe { zero(self.lists().nth(0).addr(), 4 * LISTS) };
        self.large().set(BlockRef::new(0));

        let mut run: Option<Chunk> = None;
        let mut chunk = first;
        while chunk.addr() < top {
            let next = chunk.after(chunk.size().get());
            if chunk.is(Chunk::FREE) {
                run = run.or(Some(chunk));
            } else if let Some(start) = run.take() {
                self.put_free(start, chunk.addr() - start.addr());
            }
            chunk = next;
        }
        if let Some(start) = run {
            self.top().set(start.addr() - self.addr());
        }
        self.merged().set(1);
    }

    /// The offset of a new chunk of `size` bytes when the unused space starts at `top`: there, or at the start of the extension when the
    /// block has no room for it.
    fn place(self, top: u32, size: u64) -> Option<u32> {
        let block_end = self.size().get() as u64;
        let end = top as u64 + size;
        let Some(room) = self.extension_room() else {
            return (end <= block_end).then_some(top);
        };
        if top >= room.first {
            return (end <= room.end as u64).then_some(top);
        }
        // The block keeps room for the header of the chunk that stands for what lies between the two.
        if end + Chunk::SIZE as u64 <= block_end {
            Some(top)
        } else {
            (room.first as u64 + size <= room.end as u64).then_some(room.first)
        }
    }

    fn has_place(self, size: u32) -> bool {
        self.place(self.top().get(), size as u64).is_some()
    }

    /// Takes a free chunk for `size` bytes, or gives `None` when the chunk's place is in the unused space.
    fn reuse(self, size: u32) -> Option<Chunk> {
        let chunk = self.take_free(size);
        if chunk.is_some() || self.has_place(size) {
            return chunk;
        }
        // With nothing freed since the last merge there is nothing to merge.
        if self.merged().get() == 0 {
            self.merge_free();
            let chunk = self.take_free(size);
            if chunk.is_some() || self.has_place(size) {
                return chunk;
            }
        }
        self.take_larger(size)
    }

    /// Makes a chunk of `size` bytes in the unused space.
    fn extend(self, size: u32) -> Chunk {
        let top = self.top().get();
        let Some(place) = self.place(top, size as u64) else { self.fail_out_of_memory() };
        if place != top {
            // A chunk that is neither live nor free, so that the chunks still lie one after the other.
            let between = self.chunk(top);
            between.size().set(place - top);
            between.asked().set(0);
            between.tag().set(0);
            between.next_free().set(BlockRef::new(0));
        }
        self.top().set(place + size);
        self.chunk(place)
    }

    pub fn alloc(self, size: u32) -> u32 {
        if self.top().get() == 0 {
            let first = round_up_to_8(LIVE_MAP + self.size().get() / 64 + 1) as u32;
            self.first().set(first);
            self.top().set(first);
        }
        let wanted = chunk_size(size);
        let extension_size = self.extension_room().map_or(0, |room| room.end - room.first);
        if wanted > self.size().get().max(extension_size) as u64 {
            self.fail_out_of_memory();
        }
        let wanted = wanted as u32;

        let mut held = wanted;
        let chunk = match self.reuse(wanted) {
            Some(chunk) => {
                let rest = chunk.size().get() - wanted;
                if rest >= MIN_CHUNK {
                    self.put_free(chunk.after(wanted), rest);
                } else {
                    held += rest;
                }
                chunk
            }
            None => self.extend(wanted),
        };
        chunk.size().set(held);
        chunk.asked().set(size);
        chunk.mark(Chunk::LIVE);
        chunk.next_free().set(BlockRef::new(0));
        // SAFETY: the payload lies in the chunk, which nothing else holds.
        unsafe { zero(chunk.payload(), held - Chunk::SIZE) };
        let (live, bit) = self.live_bit(chunk.payload());
        live.set(live.get() | bit);
        chunk.payload()
    }

    /// The byte and the bit of a live map for an address in the block or the extension that is a multiple of 8.
    fn live_bit(self, address: u32) -> (Field<u8>, u8) {
        let offset = address - self.addr();
        let (map, unit) = match self.extension_room() {
            Some(room) if offset >= room.live_map => (room.live_map, (offset - room.live_map) / 8),
            _ => (LIVE_MAP, offset / 8),
        };
        // SAFETY: the maps have a bit for each such address.
        (unsafe { Field::at(self.addr() + map + unit / 8) }, 1 << (unit % 8))
    }

    /// The chunk of a live allocation, or `None` for an address that is none.
    fn live_chunk(self, address: u32) -> Option<Chunk> {
        let top = self.top().get();
        let end = self.addr() as u64 + top as u64;
        if top == 0 || !address.is_multiple_of(8) || address < self.addr() + self.first().get() + Chunk::SIZE || address as u64 >= end {
            return None;
        }
        let (live, bit) = self.live_bit(address);
        if live.get() & bit == 0 {
            return None;
        }
        // SAFETY: a live allocation has a header before it.
        let chunk = unsafe { Chunk::at(address - Chunk::SIZE) };
        // A chunk whose header was written over by a run past an allocation's end is left alone.
        (chunk.is(Chunk::LIVE) && chunk.has_sane_size(end)).then_some(chunk)
    }

    /// Whether an address is neither in the block nor in the extension after its header.
    fn is_outside(self, address: u32) -> bool {
        address < self.addr() || {
            let offset = address - self.addr();
            offset >= self.size().get() && !self.extension_room().is_some_and(|room| (room.live_map..room.end).contains(&offset))
        }
    }

    fn release(self, chunk: Chunk) {
        let (live, bit) = self.live_bit(chunk.payload());
        live.set(live.get() & !bit);
        self.merged().set(0);
        let size = chunk.size().get();
        if chunk.addr() + size == self.addr() + self.top().get() {
            chunk.mark(Chunk::FREE);
            self.top().set(chunk.addr() - self.addr());
        } else {
            self.put_free(chunk, size);
        }
    }

    pub fn free(self, address: u32) {
        if let Some(chunk) = self.live_chunk(address) {
            self.release(chunk);
        }
    }

    fn realloc(self, address: u32, size: u32) -> u32 {
        let Some(chunk) = self.live_chunk(address) else { return 0 };
        if size == 0 {
            self.release(chunk);
            return 0;
        }
        let (held, asked) = (chunk.size().get(), chunk.asked().get());
        let wanted = chunk_size(size);
        if wanted <= held as u64 {
            if size > asked {
                // SAFETY: the bytes lie in the allocation, which holds `size`.
                unsafe { zero(address + asked, size - asked) };
            }
            chunk.asked().set(size);
            return address;
        }
        let start = chunk.addr() - self.addr();
        let is_last = start + held == self.top().get();
        if is_last && self.place(start, wanted) == Some(start) {
            let wanted = wanted as u32;
            self.top().set(start + wanted);
            chunk.size().set(wanted);
            chunk.asked().set(size);
            // SAFETY: the bytes lie in the chunk as it is now.
            unsafe { zero(address + asked, wanted - Chunk::SIZE - asked) };
            return address;
        }
        let new = self.alloc(size);
        // SAFETY: both allocations are live, and hold that many bytes.
        unsafe { (address as *const u8).copy_to_nonoverlapping(new as *mut u8, asked.min(size) as usize) };
        self.release(chunk);
        new
    }

    fn fail_out_of_memory(self) -> ! {
        Message::new()
            .text(b"sim block: out of memory, the match setup's block size is too small (size ")
            .decimal(self.size().get())
            .text(b", ceiling ")
            .decimal(BLOCK_CEILING)
            .text(b")")
            .fail()
    }
}

fn refuse_outside(address: u32, import: &[u8]) {
    if head().is_outside(address) {
        Message::new().text(b"import ").text(import).text(b": the pointer is outside the sim block").fail()
    }
}

#[no_mangle]
pub extern "C" fn SimAlloc(size: u32) -> u32 {
    head().alloc(size)
}

#[no_mangle]
pub extern "C" fn SimFree(address: u32) {
    if address != 0 {
        refuse_outside(address, b"SimFree");
        let head = head();
        // As `Head::free`, without the call, which costs fuel.
        if let Some(chunk) = head.live_chunk(address) {
            head.release(chunk);
        }
    }
}

#[no_mangle]
pub extern "C" fn SimRealloc(address: u32, size: u32) -> u32 {
    if address == 0 {
        return head().alloc(size);
    }
    refuse_outside(address, b"SimRealloc");
    head().realloc(address, size)
}
