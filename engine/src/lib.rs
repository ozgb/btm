#![no_std]

use core::ptr::{read_unaligned, read_volatile, write_bytes, write_unaligned};

#[link(wasm_import_module = "engine_host")]
extern "C" {
    #[link_name = "Fail"]
    fn host_fail(msg: u32, len: u32);
    #[link_name = "Log"]
    fn host_log(msg: u32, len: u32);
    #[link_name = "TestMode"]
    fn host_test_mode() -> i32;
}

#[no_mangle]
pub static mut g_game: u32 = 0;
#[no_mangle]
pub static mut g_simGlobals: u32 = 0;
#[no_mangle]
pub static mut g_blockBase: u32 = 0;

// The block's head (docs/module-abi.md, section 19)
const H_TOP: u32 = 0x00; // the allocator's: the bump offset (0 until the first call)
const H_LARGE: u32 = 0x04; // the allocator's: the free list of the large chunks, a block offset
const H_MERGED: u32 = 0x08; // the allocator's: 1 after a `defrag` until the next free, 0 otherwise
const H_FIRST: u32 = 0x0c; // the allocator's: the block offset of the first chunk, 0 until the first call
const H_MAIN: u32 = 0x10;
const H_LOAD: u32 = 0x14;
const H_SIZE: u32 = 0x18;
const H_DEPTH: u32 = 0x20;
const H_FILL: u32 = 0x24;
const H_MARK: u32 = 0x28;
const H_QUEUE: u32 = 0x2c;
const H_ARENA: u32 = 0x30;
// btm's own (specs/engine.md, section 3): 0 for the kit's sizes
const H_QUEUE_RECORDS: u32 = 0x34;
const H_ARENA_BYTES: u32 = 0x38;
const H_STEPS: u32 = 0x1c; // the search steps per tick the match sets; the module only reads it
const H_MORE: u32 = 0x3c; // the block offset of the extension, 0 for none

// The data records (kit:layout.json)
const GAME_TICKS: u32 = 232007;
const SIM_RANDOM_SEED: u32 = 48172;

const LOAD_BASE: u32 = 0x1010_0000;
const LOAD_SIZE: u64 = 67_108_864;
const QUEUE_RECORDS: u32 = 4096;
const ARENA_BYTES: u32 = 2_097_152;
const BLOCK_CEILING: u32 = 268_435_456;

// The allocator. Every allocation is a chunk: a header of 16 bytes (the chunk's size, the size last asked for, a tag that holds
// the chunk's address while it is live, the next free chunk) and the payload. The head's words 0x00 and 0x04 are the bump offset
// and the large free list; the free chunks of up to MAX_SMALL bytes are in 128 lists, one for each size, whose heads follow the head.
// After them comes the live map: a bit for every 8 bytes of the block, set while a live allocation's address is there. The tag cannot
// answer whether an address is live, because the bytes before an address inside an allocation are the caller's. An extension has a map
// of its own for its bytes, at its start and before its chunks, so that neither the block nor the gap between the two is spent on it.
const BINS: u32 = 64;
const NBINS: u32 = 128;
const LIVE_MAP: u32 = BINS + 4 * NBINS;
const HEADER: u32 = 16;
const MIN_CHUNK: u32 = 24;
const MAX_SMALL: u32 = MIN_CHUNK + 8 * (NBINS - 1);
const LIVE: u32 = 0x4556_494c;
const FREE: u32 = 0x4552_4546;

static MSG_QUEUE_FULL: &[u8] = b"The sim event queue is full.";
static MSG_QUEUE_NONE: &[u8] = b"The sim event queue does not exist.";
static MSG_ARENA_FULL: &[u8] = b"The sim radar arena is full.";
static MSG_ARENA_NONE: &[u8] = b"The sim radar arena does not exist.";
static MSG_LOAD_OUTSIDE: &[u8] = b"load_data: LoadAlloc outside a load";
static MSG_LOAD_FULL: &[u8] = b"load_data: the region is full";

#[inline(always)]
fn rd(a: u32) -> u32 {
    unsafe { read_unaligned(a as *const u32) }
}

#[inline(always)]
fn wr(a: u32, v: u32) {
    unsafe { write_unaligned(a as *mut u32, v) }
}

#[inline(always)]
fn rd8(a: u32) -> u8 {
    unsafe { *(a as *const u8) }
}

#[inline(always)]
fn wr8(a: u32, v: u8) {
    unsafe { *(a as *mut u8) = v }
}

#[inline(always)]
fn wr16(a: u32, v: u16) {
    unsafe { write_unaligned(a as *mut u16, v) }
}

fn zero(a: u32, n: u32) {
    if n != 0 {
        unsafe { write_bytes(a as *mut u8, 0, n as usize) }
    }
}

/// A size the host may give in the head, or the kit's when the word is 0.
fn size_word(at: u32, stock: u32) -> u32 {
    match rd(at) {
        0 => stock,
        n => n,
    }
}

fn base() -> u32 {
    unsafe { read_volatile(&raw const g_blockBase) }
}

/// Ends the run with the message: the host does not return from `Fail`.
fn fail(msg: &[u8]) {
    unsafe {
        host_log(msg.as_ptr() as u32, msg.len() as u32);
        host_fail(msg.as_ptr() as u32, msg.len() as u32);
    }
}

/// A message built from parts: texts and decimal numbers.
struct Msg {
    buf: [u8; 192],
    len: usize,
}

impl Msg {
    fn new() -> Msg {
        Msg { buf: [0; 192], len: 0 }
    }
    fn text(&mut self, s: &[u8]) -> &mut Msg {
        for &c in s {
            if self.len < self.buf.len() {
                self.buf[self.len] = c;
                self.len += 1;
            }
        }
        self
    }
    fn num(&mut self, mut v: u32) -> &mut Msg {
        let mut d = [0u8; 10];
        let mut n = 0;
        loop {
            d[n] = b'0' + (v % 10) as u8;
            n += 1;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        while n > 0 {
            n -= 1;
            let c = [d[n]];
            self.text(&c);
        }
        self
    }
    fn fail(&self) {
        fail(&self.buf[..self.len]);
    }
}

fn fail_out_of_memory(b: u32) {
    Msg::new()
        .text(b"sim block: out of memory, the match setup's block size is too small (size ")
        .num(rd(b + H_SIZE))
        .text(b", ceiling ")
        .num(BLOCK_CEILING)
        .text(b")")
        .fail();
}

fn fail_outside(name: &[u8]) {
    Msg::new().text(b"import ").text(name).text(b": the pointer is outside the sim block").fail();
}

fn round8(v: u32) -> u64 {
    (v as u64 + 7) & !7
}

fn bin_slot(b: u32, chunk: u32) -> u32 {
    b + BINS + 4 * ((chunk - MIN_CHUNK) / 8)
}

/// Puts a free chunk on its list.
fn push_free(b: u32, c: u32, size: u32) {
    wr(c, size);
    wr(c + 4, 0);
    wr(c + 8, FREE ^ c);
    let slot = if size <= MAX_SMALL { bin_slot(b, size) } else { b + H_LARGE };
    wr(c + 12, rd(slot));
    wr(slot, c - b);
}

/// A free chunk of at least `chunk` bytes taken off its list, or 0.
fn take_free(b: u32, chunk: u32) -> u32 {
    if chunk <= MAX_SMALL {
        let slot = bin_slot(b, chunk);
        let head = rd(slot);
        if head != 0 {
            let c = b + head;
            wr(slot, rd(c + 12));
            return c;
        }
    }
    let mut prev = b + H_LARGE;
    let mut at = rd(prev);
    while at != 0 {
        let c = b + at;
        if rd(c) >= chunk {
            wr(prev, rd(c + 12));
            return c;
        }
        prev = c + 12;
        at = rd(prev);
    }
    0
}

/// A free chunk of a size above `chunk` taken off the lists of one size each, the smallest there is, or 0. Asked only when the block
/// has no other room, and after `defrag`: a chunk taken from between free neighbours would keep them from being merged.
fn take_larger(b: u32, chunk: u32) -> u32 {
    let mut size = chunk + 8;
    while size <= MAX_SMALL {
        let slot = bin_slot(b, size);
        let head = rd(slot);
        if head != 0 {
            let c = b + head;
            wr(slot, rd(c + 12));
            return c;
        }
        size += 8;
    }
    0
}

/// Merges every run of neighbouring free chunks and gives the free space back to the lists (the last one to the bump offset): the
/// chunks lie one after the other from the first to the bump offset, each with its size in its first word. Run only when a request
/// found no space, so that a block with room left in pieces holds what it has room for.
fn defrag(b: u32) {
    let top = b + rd(b + H_TOP);
    // the walk is checked first: a header that is not a chunk leaves the lists as they are
    let mut at = b + rd(b + H_FIRST);
    while at < top {
        let held = rd(at);
        if held < MIN_CHUNK || held & 7 != 0 || at as u64 + held as u64 > top as u64 {
            return;
        }
        at += held;
    }
    let mut i = 0;
    while i < NBINS {
        wr(b + BINS + 4 * i, 0);
        i += 1;
    }
    wr(b + H_LARGE, 0);
    let mut at = b + rd(b + H_FIRST);
    let mut run = 0;
    let mut run_len = 0u32;
    while at < top {
        let held = rd(at);
        if rd(at + 8) == FREE ^ at {
            if run == 0 {
                run = at;
            }
            run_len += held;
        } else if run != 0 {
            push_free(b, run, run_len);
            run = 0;
            run_len = 0;
        }
        at += held;
    }
    if run != 0 {
        wr(b + H_TOP, run - b);
    }
    wr(b + H_MERGED, 1);
}

/// The block offsets of the extension's live map, its first chunk and its end, all 0 without one. It starts with a header whose first
/// word is the bytes after it; the map of those bytes is first among them.
fn more(b: u32) -> (u32, u32, u32) {
    match rd(b + H_MORE) {
        0 => (0, 0, 0),
        m => {
            let (map, n) = (m + HEADER, rd(b + m));
            (map, map + round8(n / 64 + 1) as u32, map + n)
        }
    }
}

/// Where a new chunk of `want` bytes goes when the bump offset is `top`: there, or at the start of the extension when the block has no
/// room for it, or 0. With an extension the block always keeps room for the header of the chunk that stands for what lies between them.
fn place(b: u32, top: u32, want: u64) -> u32 {
    let size = rd(b + H_SIZE) as u64;
    let (_, start, end) = more(b);
    let (room, keep) = if start == 0 {
        (size, 0)
    } else if top >= start {
        (end as u64, 0)
    } else {
        (size, HEADER as u64)
    };
    if top as u64 + want + keep <= room {
        top
    } else if top < start && start as u64 + want <= end as u64 {
        start
    } else {
        0
    }
}

fn alloc(size: u32) -> u32 {
    let b = base();
    if rd(b + H_TOP) == 0 {
        let first = round8(LIVE_MAP + rd(b + H_SIZE) / 64 + 1) as u32;
        wr(b + H_FIRST, first);
        wr(b + H_TOP, first);
    }
    let payload = round8(size).max(8);
    let want = payload + HEADER as u64;
    let (_, start, end) = more(b);
    if want > rd(b + H_SIZE).max(end - start) as u64 {
        fail_out_of_memory(b);
        return 0;
    }
    let want = want as u32;
    let mut c = take_free(b, want);
    if c == 0 && place(b, rd(b + H_TOP), want as u64) == 0 {
        // with nothing freed since the last pass there is nothing to merge
        if rd(b + H_MERGED) == 0 {
            defrag(b);
            c = take_free(b, want);
        }
        if c == 0 && place(b, rd(b + H_TOP), want as u64) == 0 {
            c = take_larger(b, want);
        }
    }
    let mut held = want;
    if c != 0 {
        held = rd(c);
        if held - want >= MIN_CHUNK {
            push_free(b, c + want, held - want);
            held = want;
        }
    } else {
        let top = rd(b + H_TOP);
        let at = place(b, top, want as u64);
        if at == 0 {
            fail_out_of_memory(b);
            return 0;
        }
        if at != top {
            // a chunk that is neither live nor free stands for the rest of the block and what lies before the extension, so that the
            // chunks still lie one after the other
            wr(b + top, at - top);
            wr(b + top + 4, 0);
            wr(b + top + 8, 0);
            wr(b + top + 12, 0);
        }
        c = b + at;
        wr(b + H_TOP, at + want);
    }
    wr(c, held);
    wr(c + 4, size);
    wr(c + 8, LIVE ^ c);
    wr(c + 12, 0);
    zero(c + HEADER, held - HEADER);
    let (at, bit) = live_bit(b, c + HEADER);
    wr8(at, rd8(at) | bit);
    c + HEADER
}

/// The byte and the bit of the live map, the block's or the extension's, for an address inside either that is a multiple of 8.
fn live_bit(b: u32, p: u32) -> (u32, u8) {
    let (start, _, _) = more(b);
    let off = p - b;
    let (map, unit) = if start != 0 && off >= start { (b + start, (off - start) / 8) } else { (b + LIVE_MAP, off / 8) };
    (map + unit / 8, 1 << (unit % 8))
}

/// The chunk of a live allocation, or 0 for an address that is none.
fn live_chunk(b: u32, p: u32) -> u32 {
    let top = rd(b + H_TOP);
    if top == 0 || p & 7 != 0 || p < b + rd(b + H_FIRST) + HEADER || p as u64 >= b as u64 + top as u64 {
        return 0;
    }
    let (at, bit) = live_bit(b, p);
    if rd8(at) & bit == 0 {
        return 0;
    }
    // a chunk whose header was written over by a run past an allocation's end is left alone
    let c = p - HEADER;
    if rd(c + 8) != LIVE ^ c {
        return 0;
    }
    let held = rd(c);
    if held < MIN_CHUNK || held & 7 != 0 || c as u64 + held as u64 > b as u64 + top as u64 {
        return 0;
    }
    c
}

fn outside(b: u32, p: u32) -> bool {
    // all of the extension after its header is inside, its map included, where no address is live
    let (start, _, end) = more(b);
    p < b || (p - b >= rd(b + H_SIZE) && !(start..end).contains(&(p - b)))
}

fn release(b: u32, c: u32) {
    let held = rd(c);
    let (at, bit) = live_bit(b, c + HEADER);
    wr8(at, rd8(at) & !bit);
    wr(b + H_MERGED, 0);
    if c + held == b + rd(b + H_TOP) {
        wr(c + 8, FREE ^ c);
        wr(b + H_TOP, c - b);
    } else {
        push_free(b, c, held);
    }
}

#[no_mangle]
pub extern "C" fn GameRand(stream: i32) -> i32 {
    let b = base();
    let at = match stream {
        0 => b + H_MAIN,
        1 => b + H_LOAD,
        _ => return 0,
    };
    let w = rd(at).wrapping_mul(214013).wrapping_add(2531011);
    wr(at, w);
    ((w >> 16) & 0x7fff) as i32
}

#[no_mangle]
pub extern "C" fn RandomInt(range: i32) -> i32 {
    if range < 2 {
        return 0;
    }
    let at = unsafe { read_volatile(&raw const g_simGlobals) } + SIM_RANDOM_SEED;
    let g = rd(at);
    let q = g / 127773;
    let mut t = g.wrapping_mul(16807).wrapping_sub(q.wrapping_mul(2147483647));
    if (t as i32) <= 0 {
        t = t.wrapping_add(2147483647);
    }
    wr(at, t);
    (t % range as u32) as i32
}

#[no_mangle]
pub extern "C" fn SimAlloc(size: u32) -> u32 {
    alloc(size)
}

#[no_mangle]
pub extern "C" fn SimFree(p: u32) {
    if p == 0 {
        return;
    }
    let b = base();
    if outside(b, p) {
        fail_outside(b"SimFree");
        return;
    }
    let c = live_chunk(b, p);
    if c != 0 {
        release(b, c);
    }
}

#[no_mangle]
pub extern "C" fn SimRealloc(p: u32, size: u32) -> u32 {
    if p == 0 {
        return alloc(size);
    }
    let b = base();
    if outside(b, p) {
        fail_outside(b"SimRealloc");
        return 0;
    }
    let c = live_chunk(b, p);
    if c == 0 {
        return 0;
    }
    if size == 0 {
        release(b, c);
        return 0;
    }
    let asked = rd(c + 4);
    let held = rd(c);
    let want = round8(size).max(8) + HEADER as u64;
    if want <= held as u64 {
        // it fits where it is: what the allocation did not hold before reads 0
        if size > asked {
            zero(p + asked, size - asked);
        }
        wr(c + 4, size);
        return p;
    }
    let top = rd(b + H_TOP);
    if c + held == b + top {
        // the last chunk grows into the bump space
        if place(b, top - held, want) == top - held {
            let new = want as u32;
            wr(b + H_TOP, top - held + new);
            wr(c, new);
            wr(c + 4, size);
            zero(p + asked, new - HEADER - asked);
            return p;
        }
    }
    let q = alloc(size);
    if q == 0 {
        return 0;
    }
    let keep = if asked < size { asked } else { size };
    unsafe { core::ptr::copy_nonoverlapping(p as *const u8, q as *mut u8, keep as usize) };
    release(b, c);
    q
}

#[no_mangle]
pub extern "C" fn LoadAlloc(size: u32) -> u32 {
    let b = base();
    if rd(b + H_DEPTH) == 0 {
        fail(MSG_LOAD_OUTSIDE);
        return 0;
    }
    let n = round8(size).max(8);
    let fill = rd(b + H_FILL);
    if fill as u64 + n > LOAD_SIZE {
        fail(MSG_LOAD_FULL);
        return 0;
    }
    zero(LOAD_BASE + fill, n as u32);
    wr(b + H_FILL, fill + n as u32);
    LOAD_BASE + fill
}

#[no_mangle]
pub extern "C" fn LoadBegin(kind: i32) {
    unsafe { read_volatile(&raw const KEEP) };
    let b = base();
    let depth = rd(b + H_DEPTH);
    if depth == 0 && kind == 1 && rd(b + H_MARK) > 0 {
        wr(b + H_FILL, rd(b + H_MARK));
    }
    wr(b + H_DEPTH, depth + 1);
}

#[no_mangle]
pub extern "C" fn LoadEnd(kind: i32) {
    let b = base();
    let depth = rd(b + H_DEPTH);
    if depth == 0 {
        return;
    }
    wr(b + H_DEPTH, depth - 1);
    if depth == 1 && kind == 0 {
        wr(b + H_MARK, rd(b + H_FILL));
    }
}

fn game_tick() -> u32 {
    let g = unsafe { read_volatile(&raw const g_game) };
    if g == 0 {
        0
    } else {
        rd(g + GAME_TICKS)
    }
}

#[no_mangle]
pub extern "C" fn RecordSimEvent(kind: u32, flags: u32, args: u32, count: u32) {
    if kind == 0 || kind == 24 || kind > 35 || (count > 0 && args == 0) {
        return;
    }
    let b = base();
    let qo = rd(b + H_QUEUE);
    if qo == 0 {
        if unsafe { host_test_mode() } != 0 {
            fail(MSG_QUEUE_NONE);
        }
        return;
    }
    let q = b + qo;
    let (head, tail) = (rd(q), rd(q + 4));
    let need = (count as u64).div_ceil(6).max(1);
    let records = size_word(b + H_QUEUE_RECORDS, QUEUE_RECORDS);
    if tail.wrapping_sub(head) as u64 + need > records as u64 {
        if unsafe { host_test_mode() } != 0 {
            fail(MSG_QUEUE_FULL);
        } else {
            wr(q + 8, rd(q + 8).wrapping_add(1));
        }
        return;
    }
    let tick = game_tick();
    let mut t = tail;
    for r in 0..need as u32 {
        let rec = q + 16 + (t % records) * 32;
        wr16(rec, kind as u16);
        wr16(rec + 2, if r == 0 { flags as u16 } else { flags as u16 | 0x8000 });
        wr(rec + 4, tick);
        for j in 0..6u32 {
            let i = 6 * r + j;
            wr(rec + 8 + 4 * j, if i < count { rd(args + 4 * i) } else { 0 });
        }
        t = t.wrapping_add(1);
    }
    wr(q + 4, t);
}

#[no_mangle]
pub extern "C" fn SimCaptureAlloc(bytes: u32, offset: u32) -> u32 {
    if offset == 0 {
        return 0;
    }
    let b = base();
    let ao = rd(b + H_ARENA);
    if ao == 0 {
        if unsafe { host_test_mode() } != 0 {
            fail(MSG_ARENA_NONE);
        }
        return 0;
    }
    let a = b + ao;
    let used = rd(a);
    let n = round8(bytes);
    if used as u64 + n > size_word(b + H_ARENA_BYTES, ARENA_BYTES) as u64 {
        if unsafe { host_test_mode() } != 0 {
            fail(MSG_ARENA_FULL);
        } else {
            wr(a + 4, rd(a + 4).wrapping_add(1));
        }
        return 0;
    }
    let at = a + 16 + used;
    zero(at, n as u32);
    wr(offset, used);
    wr(a, used + n as u32);
    at
}

// The network group, as outside a net game: nothing is sent and nothing is written.
#[no_mangle]
pub extern "C" fn BroadcastPlayerInfo() {}
#[no_mangle]
pub extern "C" fn SendNewUnit(_unit: u32) {}
#[no_mangle]
pub extern "C" fn SendBuilderLink(_builder: u32, _constructed: u32) {}
#[no_mangle]
pub extern "C" fn SendUnitKilled(_unit: u32, _severity: i32, _wreckage: i32, _kill: i32) {}
#[no_mangle]
pub extern "C" fn SendUnitDamage(_source: u32, _target: u32, _amount: i32, _kind: i32, _extra: i32) {}
#[no_mangle]
pub extern "C" fn SendAttach(_unit: u32, _carrier: u32, _piece: i32, _mode: i32) {}
#[no_mangle]
pub extern "C" fn SendOwnershipTransfer(_unit: u32, _owner: u32) {}
#[no_mangle]
pub extern "C" fn SendActivateFlags(_unit: u32) {}
#[no_mangle]
pub extern "C" fn SendWeaponFire(_shooter: u32, _slot: u32, _target: u32, _origin: u32, _aim: u32) {}
#[no_mangle]
pub extern "C" fn SendWeaponFireAt(_weapon: i32, _origin: u32, _aim: u32) {}
#[no_mangle]
pub extern "C" fn SendProjectileDetonated(_attacker: u32, _projectile: u32) {}
#[no_mangle]
pub extern "C" fn SendFeatureHit(_weapon: u32, _x: i32, _z: i32) {}
#[no_mangle]
pub extern "C" fn SendFeatureKilled(_x: i32, _z: i32) {}
#[no_mangle]
pub extern "C" fn SendFeatureBurning(_x: i32, _z: i32) {}
#[no_mangle]
pub extern "C" fn SendFeatureReclaimed(_reclaimer: u32, _x: i32, _z: i32) {}
#[no_mangle]
pub extern "C" fn SendScriptCall(_unit: u32, _index: i32, _argc: i32, _a0: i32, _a1: i32, _a2: i32, _a3: i32) -> i32 {
    0
}
#[no_mangle]
pub extern "C" fn SendScriptCallByName(_unit: u32, _name: u32, _argc: i32, _a0: i32, _a1: i32, _a2: i32, _a3: i32) -> i32 {
    0
}
#[no_mangle]
pub extern "C" fn SendShareMetal(_from: i32, _to: i32, _amount: f32) {}
#[no_mangle]
pub extern "C" fn SendShareEnergy(_from: i32, _to: i32, _amount: f32) {}
#[no_mangle]
pub extern "C" fn SendShareMapInfo(_from: i32, _to: i32) {}
#[no_mangle]
pub extern "C" fn BroadcastPlayerEconomy(_player: u32) {}
#[no_mangle]
pub extern "C" fn SendUnitStates(_owner: u32) {}

// The world views (specs/engine.md, section 4.9). Every slot reads the block and writes only what its arguments point to.
const G_PLAYERS: u32 = 7011;
const G_NUM_PLAYERS: u32 = 10812;
const G_NET_FLAGS: u32 = 10820;
const G_WIDTH: u32 = 82483;
const G_HEIGHT: u32 = 82487;
const G_FEATURE_COUNT: u32 = 82515;
const G_TIDAL: u32 = 82535;
const G_FEATURES: u32 = 82543;
const G_VIS_MASK: u32 = 82547;
const G_SEA_LEVEL: u32 = 82559;
const G_CELLS: u32 = 82567;
const G_UNITS_PER_PLAYER: u32 = 82767;
const G_UNITS: u32 = 82775;
const G_DEFS: u32 = 82843;
const G_WIND: u32 = 229086;
const G_DIFFICULTY: u32 = 229102;

const PLAYER_SIZE: u32 = 331;
const P_ACTIVE: u32 = 0;
const P_INFO: u32 = 39;
const P_UNITS_BEGIN: u32 = 103;
const P_UNITS_END: u32 = 107;
const P_TYPE: u32 = 115;
const P_ALLIED: u32 = 264;
const P_INDEX: u32 = 326;
const P_UNITS_CREATED: u32 = 320;
const P_UNIT_COUNT: u32 = 324;
const P_FLAGS: u32 = 329;
const PI_KIND: u32 = 148;
const PI_SHARE: u32 = 151;

const UNIT_SIZE: u32 = 280;
const U_MOTION: u32 = 0;
const U_EXTRACTION: u32 = 88;
const U_HEADING: u32 = 102;
const U_CELL: u32 = 118;
const U_FOOTPRINT: u32 = 126;
const U_PLAYER: u32 = 150;
const U_SCRIPT: u32 = 154;
const U_DEF_INDEX: u32 = 166;
const U_WORK_TIME: u32 = 176;
const U_PLAYER_INDEX: u32 = 255;
const U_BUILD_LEFT: u32 = 260;
const U_ACTIVATE: u32 = 270;
const U_FLAGS: u32 = 272;

const DEF_SIZE: u32 = 585;
const DEF_FIRST_FLOAT: u32 = 450;
const DEF_MAKES_METAL: u32 = 557;

const CELL_SIZE: u32 = 13;
const C_HIGH: u32 = 5;
const C_LOW: u32 = 6;
const C_METAL: u32 = 7;
const C_FEATURE: u32 = 8;
const C_OFFSET_Y: u32 = 10;
const C_OFFSET_X: u32 = 11;

const S_CLASSES: u32 = 676;
const S_PASS_MAPS: u32 = 48188;
const CLASS_SIZE: u32 = 16;
const PASS_MAP_SIZE: u32 = 32;

#[inline(always)]
fn rd8w(a: u32) -> u32 {
    unsafe { read_unaligned(a as *const u8) as u32 }
}

#[inline(always)]
fn rd16(a: u32) -> u32 {
    unsafe { read_unaligned(a as *const u16) as u32 }
}

#[inline(always)]
fn rd16s(a: u32) -> u32 {
    unsafe { read_unaligned(a as *const i16) as i32 as u32 }
}

#[inline(always)]
fn game() -> u32 {
    unsafe { read_volatile(&raw const g_game) }
}

#[inline(always)]
fn globals() -> u32 {
    unsafe { read_volatile(&raw const g_simGlobals) }
}

/// The linear address of the record at a block offset.
#[inline(always)]
fn at(off: u32) -> u32 {
    base().wrapping_add(off)
}

#[no_mangle]
pub extern "C" fn Tick() -> u32 {
    game_tick()
}

#[no_mangle]
pub extern "C" fn Difficulty() -> u32 {
    rd(game() + G_DIFFICULTY)
}

#[no_mangle]
pub extern "C" fn SharingEnabled() -> u32 {
    let g = game();
    if rd8w(g + G_NET_FLAGS) & 1 != 0 {
        return 1;
    }
    if unsafe { host_test_mode() } != 0 {
        let mut i = 0;
        while i < 10 {
            if rd8w(g + G_PLAYERS + PLAYER_SIZE * i + P_TYPE) == 3 {
                return 1;
            }
            i += 1;
        }
    }
    0
}

#[no_mangle]
pub extern "C" fn Wind() -> f32 {
    unsafe { read_unaligned((game() + G_WIND) as *const f32) }
}

#[no_mangle]
pub extern "C" fn Tide() -> f32 {
    unsafe { read_unaligned((game() + G_TIDAL) as *const f32) }
}

#[inline(always)]
fn player_at(player: u32) -> u32 {
    game() + G_PLAYERS + PLAYER_SIZE * player
}

#[no_mangle]
pub extern "C" fn PlayerInfo(player: u32, out: u32) {
    let p = player_at(player);
    let (mut human, mut metal, mut energy, mut mapping) = (0, 0, 0, 0);
    let info = rd(p + P_INFO);
    if info != 0 {
        let i = at(info);
        human = (rd8w(i + PI_KIND) == 1) as u32;
        let f = rd8w(i + PI_SHARE);
        metal = (f >> 1) & 1;
        energy = (f >> 2) & 1;
        mapping = (f >> 5) & 1;
    }
    let in_game = (rd16(p + P_UNIT_COUNT) != 0 || rd(p + P_UNITS_CREATED) == 0) as u32;
    wr(out, rd(p + P_ACTIVE));
    wr(out + 4, rd8w(p + P_TYPE));
    wr(out + 8, rd8w(p + P_INDEX));
    wr(out + 12, human);
    wr(out + 16, metal);
    wr(out + 20, energy);
    wr(out + 24, mapping);
    wr(out + 28, in_game);
    wr(out + 32, rd16(p + P_FLAGS) & 1);
}

#[no_mangle]
pub extern "C" fn Allied(from: u32, to: u32) -> u32 {
    (rd8w(player_at(from) + P_ALLIED + to) != 0) as u32
}

#[no_mangle]
pub extern "C" fn FirstUnit(player: u32) -> u32 {
    rd(player_at(player) + P_UNITS_BEGIN)
}

#[no_mangle]
pub extern "C" fn LastUnit(player: u32) -> u32 {
    rd(player_at(player) + P_UNITS_END)
}

#[no_mangle]
pub extern "C" fn NextUnit(unit: u32) -> u32 {
    unit.wrapping_add(UNIT_SIZE)
}

#[no_mangle]
pub extern "C" fn UnitSlot(unit: u32) -> i32 {
    let off = unit.wrapping_sub(rd(game() + G_UNITS)) as i32;
    if off % UNIT_SIZE as i32 != 0 {
        return -1;
    }
    off / UNIT_SIZE as i32
}

#[no_mangle]
pub extern "C" fn UnitInfo(unit: u32, out: u32) -> u32 {
    let u = at(unit);
    let flags = rd(u + U_FLAGS);
    wr(out, rd8w(u + U_PLAYER_INDEX));
    wr(out + 4, rd16(u + U_DEF_INDEX));
    wr(out + 8, (flags >> 29) & 1);
    wr(out + 12, rd8w(u + U_ACTIVATE) & 1);
    wr(out + 16, (flags >> 11) & 1);
    wr(out + 20, (flags >> 12) & 1);
    wr(out + 24, (flags & 0xc != 0) as u32);
    wr(out + 28, rd(u + U_WORK_TIME));
    wr(out + 32, rd(u + U_BUILD_LEFT));
    wr(out + 36, rd(u + U_EXTRACTION));
    wr(out + 40, rd16s(u + U_CELL));
    wr(out + 44, rd16s(u + U_CELL + 2));
    wr(out + 48, rd16s(u + U_FOOTPRINT));
    wr(out + 52, rd16s(u + U_FOOTPRINT + 2));
    wr(out + 56, (rd(u + U_SCRIPT) != 0) as u32);
    (flags >> 28) & 1
}

#[no_mangle]
pub extern "C" fn TypeInfo(kind: u32, out: u32) {
    let d = at(rd(game() + G_DEFS)) + DEF_SIZE.wrapping_mul(kind);
    let mut i = 0;
    while i < 10 {
        wr(out + 4 * i, rd(d + DEF_FIRST_FLOAT + 4 * i));
        i += 1;
    }
    wr(out + 40, rd8w(d + DEF_MAKES_METAL));
}

#[no_mangle]
pub extern "C" fn CellMetal(x: i32, y: i32) -> i32 {
    let g = game();
    let (w, h) = (rd(g + G_WIDTH) as i32, rd(g + G_HEIGHT) as i32);
    if x < 0 || y < 0 || x >= w || y >= h {
        return -1;
    }
    let i = (y as u32).wrapping_mul(w as u32).wrapping_add(x as u32);
    rd8w(at(rd(g + G_CELLS)) + i.wrapping_mul(CELL_SIZE) + C_METAL) as i32
}

#[no_mangle]
pub extern "C" fn SearchStepLimit() -> u32 {
    rd(base() + H_STEPS)
}

#[no_mangle]
pub extern "C" fn PlayerCount() -> u32 {
    rd16(game() + G_NUM_PLAYERS)
}

#[no_mangle]
pub extern "C" fn IsPlaying(player: i32) -> u32 {
    if !(0..10).contains(&player) {
        return 0;
    }
    let p = player_at(player as u32);
    let t = rd8w(p + P_TYPE);
    (rd(p + P_ACTIVE) != 0 && (1..=3).contains(&t) && rd8w(p + P_INDEX) != 10) as u32
}

#[no_mangle]
pub extern "C" fn UnitsPerPlayer() -> u32 {
    rd16(game() + G_UNITS_PER_PLAYER)
}

#[no_mangle]
pub extern "C" fn UnitState(unit: u32, out: u32) -> u32 {
    let u = at(unit);
    if rd16(u + U_DEF_INDEX) == 0 {
        return 0;
    }
    let motion = rd(u + U_MOTION);
    if motion == 0 {
        return 0;
    }
    let class = rd(at(motion) + 4);
    if class == 0 {
        return 0;
    }
    let owner = rd(u + U_PLAYER);
    let first = game().wrapping_sub(base()).wrapping_add(G_PLAYERS);
    let player = if owner == 0 { 0 } else { owner.wrapping_sub(first) / PLAYER_SIZE };
    let c = at(class);
    wr(out, player);
    wr(out + 4, rd(u + U_CELL));
    wr16(out + 8, rd16(u + U_HEADING) as u16);
    wr(out + 12, class);
    wr(out + 16, rd16s(c + 4));
    wr(out + 20, rd16s(c + 6));
    1
}

#[no_mangle]
pub extern "C" fn MoveClass(index: i32) -> u32 {
    if !(0..32).contains(&index) {
        return 0;
    }
    let off = globals().wrapping_sub(base()).wrapping_add(S_CLASSES + CLASS_SIZE * index as u32);
    if rd(at(off)) == 0 {
        0
    } else {
        off
    }
}

/// The address of the pass map record of a movement class (a block offset), by its index.
#[inline(always)]
fn pass_map(class: u32) -> u32 {
    let first = globals().wrapping_sub(base()).wrapping_add(S_CLASSES);
    let index = class.wrapping_sub(first) / CLASS_SIZE;
    if index >= 32 {
        return 0;
    }
    globals() + S_PASS_MAPS + PASS_MAP_SIZE * index
}

#[no_mangle]
pub extern "C" fn InBounds(class: u32, x: u32, y: u32) -> u32 {
    let m = pass_map(class);
    if m == 0 {
        return 0;
    }
    (x < rd(m + 16) && y < rd(m + 20)) as u32
}

#[inline(always)]
fn pass_at(m: u32, x: u32, y: u32) -> u32 {
    let w = rd(m + 16);
    let word = w.wrapping_mul(y >> 4).wrapping_add(x);
    (rd(at(rd(m + 24)).wrapping_add(word.wrapping_mul(4))) >> (2 * (y & 15))) & 3
}

#[no_mangle]
pub extern "C" fn Pass(class: u32, x: u32, y: u32) -> u32 {
    let m = pass_map(class);
    if m == 0 {
        return 0;
    }
    pass_at(m, x, y)
}

#[no_mangle]
pub extern "C" fn SeenSize(width: u32, height: u32) {
    let g = game();
    wr(width, ((rd(g + G_WIDTH) as i32) >> 1) as u32);
    wr(height, ((rd(g + G_HEIGHT) as i32) >> 1) as u32);
}

#[no_mangle]
pub extern "C" fn Seen(player: u32, x: u32, y: u32) -> u32 {
    let g = game();
    let w = ((rd(g + G_WIDTH) as i32) >> 1) as u32;
    let entry = rd16(at(rd(g + G_VIS_MASK)).wrapping_add(2u32.wrapping_mul(y.wrapping_mul(w).wrapping_add(x))));
    (entry >> (player & 31)) & 1
}

#[no_mangle]
pub extern "C" fn LineOfSight(class: u32, x0: i32, y0: i32, x1: i32, y1: i32) -> u32 {
    let m = pass_map(class);
    if m == 0 {
        return 0;
    }
    let (w, h) = (rd(m + 16), rd(m + 20));
    if x0 as u32 >= w || y0 as u32 >= h || x1 as u32 >= w || y1 as u32 >= h {
        return 0;
    }
    let open = |x: i32, y: i32| pass_at(m, x as u32, y as u32) >= 1;
    let (nx, ny) = ((x1 as i64 - x0 as i64).abs(), (y1 as i64 - y0 as i64).abs());
    let (sx, sy) = (if x1 >= x0 { 1 } else { -1 }, if y1 >= y0 { 1 } else { -1 });
    let (mut cx, mut cy) = (x0, y0);
    if !open(cx, cy) {
        return 0;
    }
    // the k-th crossing of a column line is at t = (2k - 1) / (2 nx) of the segment, the j-th of a row line at (2j - 1) / (2 ny)
    let (mut k, mut j) = (1i64, 1i64);
    while cx != x1 || cy != y1 {
        let (step_x, step_y) = if nx == 0 {
            (false, true)
        } else if ny == 0 {
            (true, false)
        } else {
            let (a, b) = ((2 * k - 1) * ny, (2 * j - 1) * nx);
            (a <= b, a >= b)
        };
        if step_x && step_y && (!open(cx + sx, cy) || !open(cx, cy + sy)) {
            return 0;
        }
        if step_x {
            cx += sx;
            k += 1;
        }
        if step_y {
            cy += sy;
            j += 1;
        }
        if !open(cx, cy) {
            return 0;
        }
    }
    1
}

/// The pass value of a cell from the terrain and the features alone (specs/map.md, "The pass value of a cell for class k").
fn terrain_cell(g: u32, m: u32, x: i32, y: i32) -> u32 {
    let w = rd(g + G_WIDTH);
    let n = (y as u32).wrapping_mul(w).wrapping_add(x as u32);
    let cells = at(rd(g + G_CELLS));
    let c = cells.wrapping_add(n.wrapping_mul(CELL_SIZE));
    let v = rd16(c + C_FEATURE);
    let count = rd(g + G_FEATURE_COUNT) as i32;
    let blocking = |i: u32| rd8w(at(rd(g + G_FEATURES)) + 256 * i + 254) & 0x40 != 0;
    let blocked = if v == 0xffff {
        false
    } else if v < 0xfffb {
        v as i32 >= count || blocking(v)
    } else if v == 0xfffe {
        let o = cells.wrapping_add(n.wrapping_sub(rd8w(c + C_OFFSET_Y).wrapping_mul(w).wrapping_add(rd8w(c + C_OFFSET_X))).wrapping_mul(CELL_SIZE));
        let v2 = rd16(o + C_FEATURE);
        v2 < 0xfffb && blocking(v2)
    } else {
        true
    };
    if blocked {
        return 0;
    }
    let sea = rd8w(g + G_SEA_LEVEL) as i32;
    let (low, high) = (rd8w(c + C_LOW) as i32, rd8w(c + C_HIGH) as i32);
    let slope = (high - low) & 255;
    let (max_water_depth, min_water_depth) = (rd16s(m + 4) as i32, rd16s(m + 6) as i32);
    if low < sea - max_water_depth || high > sea - min_water_depth {
        return 0;
    }
    let (max_slope, bad_slope, max_water_slope, bad_water_slope) = (rd8w(m + 8) as i32, rd8w(m + 9) as i32, rd8w(m + 10) as i32, rd8w(m + 11) as i32);
    if low < sea {
        if slope > bad_water_slope {
            return (slope <= max_water_slope) as u32;
        }
    } else if slope > bad_slope {
        return (slope <= max_slope) as u32;
    }
    3
}

#[no_mangle]
pub extern "C" fn TerrainPass(class: u32, x: u32, y: u32) -> u32 {
    let m = pass_map(class);
    if m == 0 || x >= rd(m + 16) || y >= rd(m + 20) {
        return 0;
    }
    let g = game();
    let (w, h) = (rd(g + G_WIDTH) as i32, rd(g + G_HEIGHT) as i32);
    let (x, y) = (x as i32, y as i32);
    let (fx, fz) = (rd16s(m) as i32, rd16s(m + 2) as i32);
    if x < 0 || y < 0 || x + fx >= w || y + fz >= h {
        return 0;
    }
    let mut all_open = x >= 1 && y >= 1 && x + fx <= w - 2 && y + fz <= h - 2;
    let mut cy = y - 1;
    while cy <= y + fz {
        let row_inside = cy >= y && cy < y + fz;
        if !all_open && !row_inside {
            // only the footprint is read once a cell outside it was not open
            if cy >= y {
                break;
            }
            cy = y;
            continue;
        }
        let mut cx = x - 1;
        while cx <= x + fx {
            if !all_open && (cx < x || cx >= x + fx) {
                if cx >= x {
                    break;
                }
                cx = x;
                continue;
            }
            let inside = cx >= x && cx < x + fx && cy >= y && cy < y + fz;
            if inside || all_open {
                let v = terrain_cell(g, m, cx, cy);
                if inside && v == 0 {
                    return 0;
                }
                if v != 3 {
                    all_open = false;
                }
            }
            cx += 1;
        }
        cy += 1;
    }
    if all_open {
        3
    } else {
        1
    }
}

// Not observable: keeps the table import and element segment ABI 9.1 requires; the one entry is the first slot's.
static KEEP: [extern "C" fn(i32) -> i32; 1] = [GameRand];

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
