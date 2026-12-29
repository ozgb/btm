use core::marker::PhantomData;

/// A value the shared memory can hold.
///
/// # Safety
/// Every bit pattern is a valid value, and the type has no padding.
pub unsafe trait Pod: Copy {}

unsafe impl Pod for u8 {}
unsafe impl Pod for i16 {}
unsafe impl Pod for u16 {}
unsafe impl Pod for i32 {}
unsafe impl Pod for u32 {}
unsafe impl Pod for f32 {}
unsafe impl Pod for f64 {}
unsafe impl<T: Pod, const N: usize> Pod for [T; N] {}

/// One field of a record in the shared memory.
pub struct Field<T> {
    addr: u32,
    value: PhantomData<T>,
}

impl<T> Clone for Field<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Field<T> {}

impl<T: Pod> Field<T> {
    /// # Safety
    /// As for [`Record::at`], with the size of a `T`.
    #[inline]
    pub const unsafe fn at(addr: u32) -> Self {
        Field { addr, value: PhantomData }
    }

    #[inline]
    pub const fn addr(self) -> u32 {
        self.addr
    }

    #[inline]
    pub fn get(self) -> T {
        // SAFETY: whoever made the field promised its address.
        unsafe { (self.addr as usize as *const T).read_unaligned() }
    }

    #[inline]
    pub fn set(self, value: T) {
        // SAFETY: as in `get`.
        unsafe { (self.addr as usize as *mut T).write_unaligned(value) }
    }
}

impl<T: Pod, const N: usize> Field<[T; N]> {
    /// The element `index` of an array that has one.
    #[inline]
    pub fn item(self, index: usize) -> Field<T> {
        assert!(index < N);
        // SAFETY: the element lies in the array, whose address was promised to `at`.
        unsafe { Field::at(self.addr.wrapping_add((index * size_of::<T>()) as u32)) }
    }
}

impl Field<f32> {
    #[inline]
    pub fn add(self, value: f32) {
        self.set(self.get() + value);
    }

    #[inline]
    pub fn sub(self, value: f32) {
        self.set(self.get() - value);
    }
}

impl Field<f64> {
    #[inline]
    pub fn add(self, value: f64) {
        self.set(self.get() + value);
    }
}

/// A record of the shared memory, declared with [`record!`](crate::record).
pub trait Record: Copy {
    const SIZE: u32;

    /// # Safety
    /// For as long as the handle is used, the `SIZE` bytes from `addr` are in the linear memory, and no Rust reference to them
    /// is live during an access.
    unsafe fn at(addr: u32) -> Self;

    fn addr(self) -> u32;
}

/// The address of a record as the slots return one: 0 for none.
#[inline]
pub fn address_or_null<R: Record>(record: Option<R>) -> u32 {
    record.map_or(0, R::addr)
}

/// The offset of a record in the state block, as records store references to each other. 0 is null.
#[repr(transparent)]
pub struct BlockRef<R> {
    offset: u32,
    record: PhantomData<R>,
}

impl<R> Clone for BlockRef<R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R> Copy for BlockRef<R> {}

// SAFETY: a transparent `u32`.
unsafe impl<R> Pod for BlockRef<R> {}

impl<R: Record> BlockRef<R> {
    #[inline]
    pub const fn new(offset: u32) -> Self {
        BlockRef { offset, record: PhantomData }
    }

    #[inline]
    pub const fn offset(self) -> u32 {
        self.offset
    }

    #[inline]
    pub const fn is_null(self) -> bool {
        self.offset == 0
    }

    /// The reference to `record`, in the block at `block_base`.
    #[inline]
    pub fn to(record: R, block_base: u32) -> Self {
        Self::new(record.addr().wrapping_sub(block_base))
    }

    /// The record referred to, or `None` for null.
    ///
    /// # Safety
    /// `block_base` is the block's address, and a reference that isn't null is to an `R` in it.
    #[inline]
    pub unsafe fn get(self, block_base: u32) -> Option<R> {
        (!self.is_null()).then(|| R::at(block_base.wrapping_add(self.offset)))
    }
}

/// Declares records: `struct Name: SIZE { field: Type = OFFSET, ... }`. A field that doesn't fit in its record doesn't compile.
///
/// A record is transparent over its address, so an exported slot can take one as an argument.
#[macro_export]
macro_rules! record {
    ($(
        $(#[$meta:meta])*
        $vis:vis struct $name:ident: $size:literal {
            $($(#[$field_meta:meta])* $field:ident: $ty:ty = $offset:expr),* $(,)?
        }
    )*) => {$(
        $(#[$meta])*
        #[derive(Clone, Copy)]
        #[repr(transparent)]
        $vis struct $name(u32);

        impl $crate::Record for $name {
            const SIZE: u32 = $size;

            #[inline]
            unsafe fn at(addr: u32) -> Self {
                $name(addr)
            }

            #[inline]
            fn addr(self) -> u32 {
                self.0
            }
        }

        #[allow(dead_code)]
        impl $name {
            $(
                $(#[$field_meta])*
                #[inline]
                $vis fn $field(self) -> $crate::Field<$ty> {
                    const { assert!($offset + ::core::mem::size_of::<$ty>() <= $size) };
                    // SAFETY: the field lies in the record, whose address was promised to `at`.
                    unsafe { $crate::Field::at(self.0.wrapping_add($offset)) }
                }
            )*
        }
    )*};
}
