//! The state block as the module reads it: the data words, the head, and the references of its records.
use crate::alloc::{Chunk, Extension};
use crate::events::Arena;
use btm_abi::{record, Array, BlockArray, BlockRef, Game, Pod, Record, SimEventQueue, SimGlobals, Table, Word};

#[no_mangle]
pub static g_game: Word = Word::new(0);
#[no_mangle]
pub static g_simGlobals: Word = Word::new(0);
#[no_mangle]
pub static g_blockBase: Word = Word::new(0);

record! {
    /// The first bytes of the block. The first four words are the allocator's own, all 0 in a new block.
    pub struct Head: 64 {
        /// The block offset from which nothing was allocated yet, 0 until the first call.
        top: u32 = 0x00,
        /// The free chunks that are too large for a list of one size.
        large: BlockRef<Chunk> = 0x04,
        /// 1 from a merge of the free chunks to the next free.
        merged: u32 = 0x08,
        /// The block offset of the first chunk, 0 until the first call.
        first: u32 = 0x0c,
        main_stream: u32 = 0x10,
        load_stream: u32 = 0x14,
        size: u32 = 0x18,
        search_steps: u32 = 0x1c,
        load_depth: u32 = 0x20,
        load_fill: u32 = 0x24,
        load_mark: u32 = 0x28,
        queue: BlockRef<SimEventQueue> = 0x2c,
        arena: BlockRef<Arena> = 0x30,
        // btm's own (specs/engine.md, "Larger sizes"): 0 for the kit's sizes, and for no extension.
        queue_records: u32 = 0x34,
        arena_bytes: u32 = 0x38,
        extension: BlockRef<Extension> = 0x3c,
    }
}

pub fn head() -> Head {
    // SAFETY: the host sets `g_blockBase` to the block before it calls a slot.
    unsafe { Head::at(g_blockBase.get()) }
}

/// The game record, or `None` before the host has made one.
pub fn game_if_any() -> Option<Game> {
    given(game())
}

pub fn game() -> Game {
    // SAFETY: the host sets `g_game` to the game record before it calls a slot that reads it.
    unsafe { Game::at(g_game.get()) }
}

pub fn sim() -> SimGlobals {
    // SAFETY: as in `game`, for `g_simGlobals`.
    unsafe { SimGlobals::at(g_simGlobals.get()) }
}

/// A slot's argument, or `None` for null.
pub fn given<R: Record>(record: R) -> Option<R> {
    (record.addr() != 0).then_some(record)
}

/// The record a field of the block refers to, or `None` for null.
pub fn follow<R: Record>(reference: BlockRef<R>) -> Option<R> {
    // SAFETY: the engine keeps the block's references null or good.
    unsafe { reference.get(g_blockBase.get()) }
}

/// The records from the one a field of the block refers to.
pub fn table<R: Record>(first: BlockRef<R>) -> Table<R> {
    // SAFETY: the tables of the block hold every record that the spec asks them for.
    unsafe { first.table(g_blockBase.get()) }
}

/// The values that a field of the block refers to.
pub fn array<T: Pod>(values: BlockArray<T>) -> Array<T> {
    // SAFETY: as in `table`, for the arrays of the block.
    unsafe { values.get(g_blockBase.get()) }
}

/// # Safety
/// The `len` bytes from `address` are in the linear memory, and no Rust reference to them is live.
pub unsafe fn zero(address: u32, len: u32) {
    (address as *mut u8).write_bytes(0, len as usize);
}

/// `size` rounded up to a multiple of 8, as a number: it does not wrap.
pub fn round_up_to_8(size: u32) -> u64 {
    (size as u64).next_multiple_of(8)
}
