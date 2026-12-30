use core::marker::PhantomData;

/// A value the shared memory can hold.
///
/// # Safety
/// Every bit pattern is a valid value, and the type has no padding.
pub unsafe trait Pod: Copy {}

unsafe impl Pod for u8 {}
unsafe impl Pod for i8 {}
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

    #[inline]
    pub fn update(self, change: impl FnOnce(T) -> T) {
        self.set(change(self.get()));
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

impl<R> Field<LoadRef<R>> {
    /// The address itself, which in a file that is being loaded is still an offset.
    #[inline]
    pub fn bits(self) -> Field<u32> {
        Field { addr: self.addr, value: PhantomData }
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

/// Records in a row in the shared memory.
pub struct Table<R> {
    first: u32,
    record: PhantomData<R>,
}

impl<R> Clone for Table<R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R> Copy for Table<R> {}

impl<R: Record> Table<R> {
    /// # Safety
    /// As for [`Record::at`], for each record that the table is asked for.
    #[inline]
    pub const unsafe fn at(first: u32) -> Self {
        Table { first, record: PhantomData }
    }

    /// The record `index` places after the first. An index of -1 as a `u32` is the record before it.
    #[inline]
    pub fn nth(self, index: u32) -> R {
        // SAFETY: whoever made the table promised the records it is asked for.
        unsafe { R::at(self.first.wrapping_add(R::SIZE.wrapping_mul(index))) }
    }
}

impl<R: Record> BlockRef<R> {
    /// The records that start at the one referred to.
    ///
    /// # Safety
    /// As for [`Table::at`], with the block at `block_base`.
    #[inline]
    pub unsafe fn table(self, block_base: u32) -> Table<R> {
        Table::at(block_base.wrapping_add(self.offset))
    }
}

/// Values in a row in the shared memory.
pub struct Array<T> {
    first: u32,
    value: PhantomData<T>,
}

impl<T> Clone for Array<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Array<T> {}

impl<T: Pod> Array<T> {
    /// # Safety
    /// As for [`Field::at`], for each value that the array is asked for.
    #[inline]
    pub const unsafe fn at(first: u32) -> Self {
        Array { first, value: PhantomData }
    }

    /// The value `index` places after the first.
    #[inline]
    pub fn nth(self, index: u32) -> Field<T> {
        // SAFETY: whoever made the array promised the values it is asked for.
        unsafe { Field::at(self.first.wrapping_add((size_of::<T>() as u32).wrapping_mul(index))) }
    }
}

/// The offset of an [`Array`] in the state block, as records store one. 0 is null.
#[repr(transparent)]
pub struct BlockArray<T> {
    offset: u32,
    value: PhantomData<T>,
}

impl<T> Clone for BlockArray<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for BlockArray<T> {}

// SAFETY: a transparent `u32`.
unsafe impl<T> Pod for BlockArray<T> {}

impl<T: Pod> BlockArray<T> {
    #[inline]
    pub const fn new(offset: u32) -> Self {
        BlockArray { offset, value: PhantomData }
    }

    #[inline]
    pub const fn is_null(self) -> bool {
        self.offset == 0
    }

    #[inline]
    pub const fn offset(self) -> u32 {
        self.offset
    }

    /// The array, which for null has no values to ask for.
    ///
    /// # Safety
    /// As for [`Array::at`], with the block at `block_base`.
    #[inline]
    pub unsafe fn get(self, block_base: u32) -> Array<T> {
        Array::at(block_base.wrapping_add(self.offset))
    }
}

/// The linear address of a record in the load region, as records store one. 0 is null.
#[repr(transparent)]
pub struct LoadRef<R> {
    addr: u32,
    record: PhantomData<R>,
}

impl<R> Clone for LoadRef<R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R> Copy for LoadRef<R> {}

// SAFETY: a transparent `u32`.
unsafe impl<R> Pod for LoadRef<R> {}

impl<R: Record> LoadRef<R> {
    pub const NULL: Self = Self::new(0);

    #[inline]
    pub const fn new(addr: u32) -> Self {
        LoadRef { addr, record: PhantomData }
    }

    #[inline]
    pub fn to(record: R) -> Self {
        Self::new(record.addr())
    }

    #[inline]
    pub const fn addr(self) -> u32 {
        self.addr
    }

    #[inline]
    pub const fn is_null(self) -> bool {
        self.addr == 0
    }

    /// The record referred to, or `None` for null.
    ///
    /// # Safety
    /// A reference that isn't null is to an `R`.
    #[inline]
    pub unsafe fn get(self) -> Option<R> {
        (!self.is_null()).then(|| R::at(self.addr))
    }
}

/// Whether a field at `offset` lies in a record of `size` bytes.
#[doc(hidden)]
pub const fn fits<T>(offset: usize, size: usize) -> bool {
    offset + size_of::<T>() <= size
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
                    const { assert!($crate::fits::<$ty>($offset, $size)) };
                    // SAFETY: the field lies in the record, whose address was promised to `at`.
                    unsafe { $crate::Field::at(self.0.wrapping_add($offset)) }
                }
            )*
        }
    )*};
}
