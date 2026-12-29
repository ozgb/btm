//! The state block as the module reads it: the data words, references and arrays.
use btm_abi::{Array, BlockArray, BlockRef, Field, Game, Pod, Record, Table, Word};

pub type Vec3 = [i32; 3];

#[no_mangle]
pub static g_game: Word = Word::new(0);
#[no_mangle]
pub static g_blockBase: Word = Word::new(0);

#[inline]
pub fn game() -> Game {
    // SAFETY: the engine sets `g_game` to the game record before it calls a slot.
    unsafe { Game::at(g_game.get()) }
}

/// The record a field of the block refers to, or `None` for null.
#[inline]
pub fn follow<R: Record>(reference: BlockRef<R>) -> Option<R> {
    // SAFETY: the engine and this module keep the block's references null or good.
    unsafe { reference.get(g_blockBase.get()) }
}

#[inline]
pub fn reference<R: Record>(record: R) -> BlockRef<R> {
    BlockRef::to(record, g_blockBase.get())
}

/// The offset in the block of an address, 0 for 0.
#[inline]
pub fn offset_of(address: u32) -> u32 {
    if address == 0 {
        0
    } else {
        address.wrapping_sub(g_blockBase.get())
    }
}

/// The records from the one referred to on. Null gives a table at address 0: a faulty script that writes there must not reach the
/// block's own first words.
#[inline]
pub fn records<R: Record>(first: BlockRef<R>) -> Table<R> {
    let base = if first.is_null() { 0 } else { g_blockBase.get() };
    // SAFETY: as in `follow`. A null table has no records to ask for.
    unsafe { first.table(base) }
}

/// The values of an array in the block. Null gives an array at address 0, for the reason of `records`.
#[inline]
pub fn array<T: Pod>(array: BlockArray<T>) -> Array<T> {
    let base = if array.is_null() { 0 } else { g_blockBase.get() };
    // SAFETY: as in `records`.
    unsafe { array.get(base) }
}

/// The values of a field, unchecked: a faulty script's index past their end reaches the bytes there on every machine alike, where a
/// check would end the game.
#[inline]
pub fn values<T: Pod, const N: usize>(field: Field<[T; N]>) -> Array<T> {
    // SAFETY: the field's address is good. An index past its end reaches plain bytes of the linear memory, or traps.
    unsafe { Array::at(field.addr()) }
}

/// Copies `size` bytes, which may overlap.
///
/// # Safety
/// `size` bytes are the shared memory's at both addresses.
#[inline]
pub unsafe fn copy_bytes(to: u32, from: u32, size: u32) {
    core::ptr::copy(from as usize as *const u8, to as usize as *mut u8, size as usize);
}

#[inline]
pub fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0].wrapping_add(b[0]), a[1].wrapping_add(b[1]), a[2].wrapping_add(b[2])]
}
