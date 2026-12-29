//! The vectors of the block, by what they hold.
use crate::block::{address, offset, values_at};
use crate::import::{sim_alloc, sim_free};
use btm_abi::{Array, BlockRef, BlockVector, PlayerAi, Pod, Squad, Unit};
use core::marker::PhantomData;

/// An entry of `PlayerAi::cells`: a cell of the map with metal.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MetalCell {
    pub cell: [i16; 2],
    pub metal: f32,
}

// SAFETY: two halves and a word, with nothing between them.
unsafe impl Pod for MetalCell {}

/// How much a unit type is worth, for itself, as metal and as energy.
pub type BuildWeights = [i8; 3];

pub struct Vector<T> {
    record: BlockVector,
    values: PhantomData<T>,
}

impl<T: Pod> Vector<T> {
    const SIZE: u32 = size_of::<T>() as u32;

    fn new(record: BlockVector) -> Self {
        Vector { record, values: PhantomData }
    }

    #[inline(always)]
    pub fn values(&self) -> Array<T> {
        values_at(address(self.record.first().get()))
    }

    #[inline(always)]
    pub fn count(&self) -> u32 {
        self.record.last().get().wrapping_sub(self.record.first().get()) / Self::SIZE
    }

    pub fn clear(&self) {
        self.record.last().set(self.record.first().get());
    }

    /// Gives an empty vector `count` values of zeros.
    pub fn allocate(&self, count: u32) {
        let first = offset(sim_alloc(Self::SIZE * count));
        self.record.first().set(first);
        self.record.last().set(first + Self::SIZE * count);
        self.record.end().set(first + Self::SIZE * count);
    }

    /// Frees the storage, with a null for a vector that has none.
    pub fn free(&self) {
        sim_free(address(self.record.first().get()));
    }

    pub fn push(&self, value: T) {
        if self.record.last().get() == self.record.end().get() {
            self.grow();
        }
        let last = self.record.last().get();
        values_at(address(last)).nth(0).set(value);
        self.record.last().set(last + Self::SIZE);
    }

    fn grow(&self) {
        let (old, count) = (address(self.record.first().get()), self.count());
        let room = count + count.max(1);
        let new = sim_alloc(Self::SIZE * room);
        if old != 0 {
            // SAFETY: the old storage holds the values, and the new one, which is apart from it, has the room.
            unsafe { core::ptr::copy_nonoverlapping(old as usize as *const T, new as usize as *mut T, count as usize) };
            sim_free(old);
        }
        let first = offset(new);
        self.record.first().set(first);
        self.record.last().set(first + Self::SIZE * count);
        self.record.end().set(first + Self::SIZE * room);
    }
}

impl Vector<BlockRef<Unit>> {
    /// Takes a unit out, and puts the last one in its place.
    pub fn remove(&self, unit: BlockRef<Unit>) {
        let (units, count) = (self.values(), self.count());
        if let Some(place) = (0..count).find(|place| units.nth(*place).get().offset() == unit.offset()) {
            units.nth(place).set(units.nth(count - 1).get());
            self.record.last().update(|last| last - Self::SIZE);
        }
    }
}

pub fn units(squad: Squad) -> Vector<BlockRef<Unit>> {
    Vector::new(squad.units())
}

pub fn cells(ai: PlayerAi) -> Vector<MetalCell> {
    Vector::new(ai.cells())
}

pub fn build_weights(ai: PlayerAi) -> Vector<BuildWeights> {
    Vector::new(ai.build_weights())
}

pub fn counts(ai: PlayerAi) -> Vector<i16> {
    Vector::new(ai.counts())
}

pub fn ratings(ai: PlayerAi) -> Vector<i8> {
    Vector::new(ai.ratings())
}

pub fn weights(ai: PlayerAi) -> Vector<i8> {
    Vector::new(ai.weights())
}

pub fn scales(ai: PlayerAi) -> Vector<u8> {
    Vector::new(ai.scales())
}

pub fn scales_fixed(ai: PlayerAi) -> Vector<i32> {
    Vector::new(ai.scales_fixed())
}

pub fn limits(ai: PlayerAi) -> Vector<i32> {
    Vector::new(ai.limits())
}

pub fn limits_fixed(ai: PlayerAi) -> Vector<i32> {
    Vector::new(ai.limits_fixed())
}
