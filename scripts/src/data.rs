//! The script data of a unit type: what `LoadScript` keeps of a compiled script, and the look-up of its names.
use crate::import::{length_by_name, load_alloc, read_at};
use btm_abi::{address_or_null, record, Array, Record, Text, UnitDef};

record! {
    /// The addresses lead into the file, which stays in the load region.
    pub struct ScriptData: 48 {
        version: u32 = 0,
        count: i32 = 4,
        piece_count: i32 = 8,
        checksum: u32 = 12,
        static_count: i32 = 16,
        unused: u32 = 20,
        /// The place in the code of each script's first word.
        entries: u32 = 24,
        /// The address of each script's name, and of each piece's.
        names: u32 = 28,
        piece_names: u32 = 32,
        code: u32 = 36,
    }

    /// The header of a compiled script file. A table's field is its offset in the file, as are the words of the two tables of names.
    struct FileHeader: 44 {
        version: u32 = 0,
        count: i32 = 4,
        piece_count: i32 = 8,
        static_count: i32 = 16,
        entries: u32 = 24,
        names: u32 = 28,
        piece_names: u32 = 32,
        code: u32 = 36,
    }
}

/// NUL-terminated bytes.
#[derive(Clone, Copy)]
pub struct Name(Array<u8>);

impl Name {
    /// # Safety
    /// `address` is that of bytes that a NUL ends.
    #[inline]
    pub unsafe fn at(address: u32) -> Self {
        Name(Array::at(address))
    }

    pub fn of(text: &core::ffi::CStr) -> Self {
        // SAFETY: a NUL ends the text.
        unsafe { Name::at(text.as_ptr() as usize as u32) }
    }

    #[inline(always)]
    pub fn is(self, other: Self) -> bool {
        self.matches(other, |byte| byte)
    }

    #[inline(always)]
    pub fn is_but_for_case(self, other: Self) -> bool {
        self.matches(other, |byte| byte.to_ascii_lowercase())
    }

    #[inline(always)]
    fn matches(self, other: Self, form: impl Fn(u8) -> u8) -> bool {
        let byte = |at: u32| form(self.0.nth(at).get());
        let same = |at: u32| byte(at) == form(other.0.nth(at).get());
        // Most names differ in the first byte, and are told apart without a pass of the loop.
        if !same(0) {
            return false;
        }
        let mut at = 0;
        while byte(at) != 0 {
            at += 1;
            if !same(at) {
                return false;
            }
        }
        true
    }
}

impl ScriptData {
    /// The data at `address`, or `None` for 0.
    #[inline]
    pub fn new(address: u32) -> Option<Self> {
        // SAFETY: the address is one that `LoadScript` stored in a unit type.
        (address != 0).then(|| unsafe { Self::at(address) })
    }

    #[inline]
    pub fn entry(self, script: i32) -> i32 {
        // SAFETY: the table has an entry for each script.
        unsafe { Array::at(self.entries().get()) }.nth(script as u32).get()
    }

    pub fn piece_name(self, piece: i32) -> Name {
        // SAFETY: the table has the address of a name for each piece.
        unsafe { Name::at(Array::at(self.piece_names().get()).nth(piece as u32).get()) }
    }

    /// The number of the first script of a name.
    pub fn find(self, name: Name) -> Option<i32> {
        // SAFETY: the table has the address of a name for each script.
        let names = unsafe { Array::<u32>::at(self.names().get()) };
        // SAFETY: as above.
        (0..self.count().get()).find(|&script| unsafe { Name::at(names.nth(script as u32).get()) }.is(name))
    }
}

/// Loads a unit type's script from the file `name`. A type whose file is missing, empty or unreadable gets none.
pub fn load(unit_type: UnitDef, name: Text) -> bool {
    let data = read(name);
    unit_type.script_data().set(address_or_null(data));
    data.is_some()
}

fn read(name: Text) -> Option<ScriptData> {
    let size = length_by_name(name);
    if size <= 0 {
        return None;
    }
    let file = load_alloc(size as u32);
    // SAFETY: the buffer has the file's size.
    if unsafe { read_at(name, file, 0, size) } == 0 {
        return None;
    }
    // SAFETY: the file starts with its header, and the data has its size allocated.
    let (header, data) = unsafe { (FileHeader::at(file), ScriptData::at(load_alloc(ScriptData::SIZE))) };
    data.version().set(header.version().get());
    data.count().set(header.count().get());
    data.piece_count().set(header.piece_count().get());
    data.checksum().set(checksum(file, size as u32));
    data.static_count().set(header.static_count().get());
    data.unused().set(0);
    data.entries().set(file + header.entries().get());
    data.names().set(names_to_addresses(file, header.names().get(), header.count().get()));
    data.piece_names().set(names_to_addresses(file, header.piece_names().get(), header.piece_count().get()));
    data.code().set(file + header.code().get());
    Some(data)
}

/// Turns the offsets of a table of names into addresses, and returns the table's own.
fn names_to_addresses(file: u32, table: u32, count: i32) -> u32 {
    let address = file + table;
    // SAFETY: the table lies in the file.
    let names = unsafe { Array::<u32>::at(address) };
    for name in 0..count as u32 {
        names.nth(name).update(|offset| file + offset);
    }
    address
}

/// The four bytes that the file's checksum is made of (section 5).
#[derive(Default)]
struct Checksum([u8; 4]);

impl Checksum {
    #[inline(always)]
    fn add(&mut self, at: u32, byte: u8) {
        let [a, b, c, d] = &mut self.0;
        let at = at as u8;
        *a = a.wrapping_add(byte);
        *b ^= byte;
        *c = c.wrapping_add(at ^ byte);
        *d ^= at.wrapping_add(byte);
    }
}

fn checksum(file: u32, size: u32) -> u32 {
    let mut sum = Checksum::default();
    let whole = size / 4;
    // SAFETY: the file's bytes.
    let (words, bytes) = unsafe { (Array::<[u8; 4]>::at(file), Array::<u8>::at(file)) };
    // Four bytes a pass: a pass is what costs fuel.
    for word in 0..whole {
        let [a, b, c, d] = words.nth(word).get();
        let at = 4 * word;
        sum.add(at, a);
        sum.add(at + 1, b);
        sum.add(at + 2, c);
        sum.add(at + 3, d);
    }
    for at in 4 * whole..size {
        sum.add(at, bytes.nth(at).get());
    }
    u32::from_le_bytes(sum.0)
}
