//! `RefreshUnitInfo` (`specs/units.md`, section 4, "`RefreshUnitInfo()`"): the table of unit types that the load starts from.
use super::file::{found_entries, Files};
use super::import::allocate_tagged;
use super::tdf::{Section, Tdf};
use super::text::Bytes;
use crate::block::{game, offset_of, type_flags};
use btm_abi::{BlockRef, Field, Record, UnitDef};

#[link(wasm_import_module = "services")]
unsafe extern "C" {
    #[link_name = "SimAlloc"]
    safe fn sim_alloc(size: i32) -> u32;
    #[link_name = "SimFree"]
    fn sim_free(allocation: u32);
}

/// `UnitDef.aiLimit`, `.fbiChecksum` and `.weaponHashXor`, which the block's records do not name.
const AI_LIMIT: u32 = 254;
const FBI_CHECKSUM: u32 = 318;
const WEAPON_HASH_XOR: u32 = 326;
/// The offsets of the fields that `btm_abi::UnitDef` names (`name`, `unit_name`, `object_name`, `side`, `ai_weight`, `max_this_unit`), and of the
/// costs, the type flags and `flags2`, which it does not.
const NAME: u32 = 0;
const UNIT_NAME: u32 = 32;
const OBJECT_NAME: u32 = 128;
const SIDE: u32 = 160;
const AI_WEIGHT: u32 = 190;
const MAX_THIS_UNIT: u32 = 346;
const BUILD_COST_ENERGY: u32 = 390;
const BUILD_COST_METAL: u32 = 394;
const TYPE_FLAGS: u32 = 577;
const FLAGS2: u32 = 581;
const NORESTRICT: u32 = 1 << 15;
const WACKY: u32 = 1 << 16;
const COPYRIGHT: &[u8] = b"Copyright 0000 Humongous Entertainment. All rights reserved.";
const NO_COPYRIGHT: &[u8] = b"Run to the Village!  Warn your brother!";
/// A section of a weapon file, as the index keeps it.
const INDEX_ENTRY: u32 = 16;

/// The checksum of the unit files and of the sections of the weapon files: four 8-bit running values.
fn checksum(bytes: &[u8]) -> u32 {
    let (mut a, mut x, mut c, mut d) = (0u8, 0u8, 0u8, 0u8);
    for (at, &byte) in bytes.iter().enumerate() {
        let at = at as u8;
        a = a.wrapping_add(byte);
        x ^= byte;
        c = c.wrapping_add(at ^ byte);
        d ^= at.wrapping_add(byte);
    }
    (d as u32) << 24 | (c as u32) << 16 | (x as u32) << 8 | a as u32
}

/// Makes blanks of the comments of a file. An unclosed `/*` blanks everything up to the last byte, which stays.
fn blank_comments(text: &mut [u8]) {
    let mut at = 0;
    while at + 1 < text.len() {
        let rest = &text[at..];
        let end = match (rest[0], rest[1]) {
            (b'/', b'/') => at + rest.iter().position(|&byte| byte == b'\n').unwrap_or(rest.len()),
            (b'/', b'*') => match rest[2..].windows(2).position(|pair| pair == b"*/") {
                Some(len) => at + 2 + len + 2,
                None => text.len() - 1,
            },
            _ => {
                at += 1;
                continue;
            }
        };
        text[at..end].fill(b' ');
        at = end;
    }
}

/// A buffer of the block that holds a file, which is given back with `free`.
struct Buffer {
    address: u32,
    len: usize,
}

fn read(files: &mut Files, folder: &[u8], name: &[u8], extension: &[u8]) -> Option<Buffer> {
    let path = files.path(&[folder, super::text::stem(name), extension]);
    let size = path.file_size();
    if size <= 0 {
        return None;
    }
    let address = sim_alloc(size);
    // SAFETY: the allocation is of the size asked for, and nobody else's.
    let buffer = unsafe { core::slice::from_raw_parts_mut(address as usize as *mut u8, size as usize) };
    if path.read_into(buffer) == 0 {
        // SAFETY: the allocation is ours.
        unsafe { sim_free(address) };
        return None;
    }
    Some(Buffer { address, len: buffer.len() })
}

impl Buffer {
    /// The bytes, which stay until `free`.
    fn bytes(&self) -> &'static mut [u8] {
        // SAFETY: the allocation holds `len` bytes, and the callers keep one view of it at a time.
        unsafe { core::slice::from_raw_parts_mut(self.address as usize as *mut u8, self.len) }
    }

    fn free(self) {
        // SAFETY: the buffer is a `SimAlloc` allocation, and nothing refers to it after this.
        unsafe { sim_free(self.address) };
    }
}

fn floor(value: f64) -> f64 {
    let whole = value as i64 as f64;
    if whole > value { whole - 1.0 } else { whole }
}

/// Whether the version rule keeps a type of this version: `Game.version` and `Game.versionMinor` are signed bytes.
fn version_kept(version: f64) -> bool {
    // SAFETY: the two bytes are in the game record.
    let (major, minor) = unsafe {
        let at = game().addr();
        (Field::<i8>::at(at + 1).get() as i32, Field::<i8>::at(at + 2).get() as i32)
    };
    let whole = floor(version);
    let tenths = floor((version - whole) * 10.0);
    let (whole, tenths) = (whole as i32, tenths as i32);
    whole < major || (whole == major && tenths <= minor)
}

fn copyright_kept(text: &[u8]) -> bool {
    text.len() == COPYRIGHT.len() && text.iter().zip(COPYRIGHT).enumerate().all(|(at, (a, b))| (10..14).contains(&at) || a == b)
}

/// Where in a block a record of the table is.
fn record(table: u32, number: u32) -> u32 {
    table + number * UnitDef::SIZE
}

fn put_text(record: u32, offset: u32, text: Option<Bytes>) {
    if let Some(text) = text {
        // SAFETY: the text was cut to the room of its field, which the record has.
        unsafe { core::ptr::copy_nonoverlapping(text.as_ptr(), (record + offset) as usize as *mut u8, text.len()) };
    }
}

fn put_32(record: u32, offset: u32, value: u32) {
    // SAFETY: the offset is in the record.
    unsafe { Field::<u32>::at(record + offset) }.set(value);
}

fn store(at: u32, bytes: Bytes) {
    // SAFETY: the callers' tables have room for the two words.
    unsafe {
        Field::<u32>::at(at).set(bytes.as_ptr() as usize as u32);
        Field::<u32>::at(at + 4).set(bytes.len() as u32);
    }
}

fn load(at: u32) -> Bytes {
    // SAFETY: the words were made by `store`, from bytes that stay.
    unsafe {
        let (address, len) = (Field::<u32>::at(at).get(), Field::<u32>::at(at + 4).get());
        if address == 0 {
            return &[];
        }
        core::slice::from_raw_parts(address as usize as *const u8, len as usize)
    }
}

/// The weapon sections: the files that were read, and an index of the sections of them, in the order of the files.
struct Weapons {
    files: u32,
    file_count: u32,
    index: u32,
    index_count: u32,
}

impl Weapons {
    fn file(&self, number: u32) -> Bytes {
        load(self.files + number * 8)
    }

    fn read(files: &mut Files) -> Self {
        // one search counts the entries, so that the table has room for every file
        let mut listed = 0u32;
        found_entries(c"Weapons\\*.tdf", |_, _, _| listed += 1);
        let table = sim_alloc((listed.max(1) * 8) as i32);
        let mut weapons = Weapons { files: table, file_count: 0, index: 0, index_count: 0 };
        found_entries(c"Weapons\\*.tdf", |name, attributes, written| {
            const DIRECTORY: u32 = 0x10;
            if written != 0 || attributes & DIRECTORY != 0 || weapons.file_count == listed {
                return;
            }
            if let Some(buffer) = read(files, b"Weapons\\", name, b".TDF") {
                blank_comments(buffer.bytes());
                let text: Bytes = buffer.bytes();
                store(table + weapons.file_count * 8, text);
                weapons.file_count += 1;
            }
        });
        let sections: u32 = (0..weapons.file_count).map(|n| Tdf::of(weapons.file(n)).sections().count() as u32).sum();
        weapons.index = sim_alloc((sections.max(1) * INDEX_ENTRY) as i32);
        for number in 0..weapons.file_count {
            for (name, body) in Tdf::of(weapons.file(number)).sections() {
                let at = weapons.index + weapons.index_count * INDEX_ENTRY;
                // SAFETY: the index has room for every section.
                unsafe {
                    store(at, name);
                    Field::<u32>::at(at + 8).set(if body.len() < 3 { 0 } else { checksum(&body[..body.len() - 2]) });
                }
                weapons.index_count += 1;
            }
        }
        weapons
    }

    /// 0 for an empty value, and for one that no weapon file has a section of.
    fn hash(&self, value: Option<Bytes>) -> u32 {
        let Some(value) = value.filter(|value| !value.is_empty()) else { return 0 };
        for entry in 0..self.index_count {
            let at = self.index + entry * INDEX_ENTRY;
            // SAFETY: the entry is in the index.
            let (name, sum) = unsafe { (load(at), Field::<u32>::at(at + 8).get()) };
            if name.eq_ignore_ascii_case(value) {
                return sum;
            }
        }
        0
    }

    fn free(self) {
        for number in 0..self.file_count {
            // SAFETY: the table holds `SimAlloc` buffers.
            unsafe { sim_free(self.file(number).as_ptr() as usize as u32) };
        }
        // SAFETY: both are ours.
        unsafe {
            sim_free(self.files);
            sim_free(self.index);
        }
    }
}

/// What a unit file makes of the table.
enum Made {
    Record,
    NoSection,
}

fn fill_record(table: u32, number: u32, name: &[u8], on_disk: bool, files: &mut Files, weapons: &Weapons) -> Made {
    let unit_def = record(table, number);
    // SAFETY: the table has a record for each entry.
    unsafe { UnitDef::at(unit_def) }.id().set(number as u16);
    let Some(buffer) = read(files, b"units\\", name, b".FBI") else { return Made::Record };
    put_32(unit_def, FBI_CHECKSUM, checksum(buffer.bytes()));
    blank_comments(buffer.bytes());
    let text: Bytes = buffer.bytes();
    let Some(body) = Tdf::of(text).find_section(b"UNITINFO") else {
        buffer.free();
        return Made::NoSection;
    };
    let info = Section::of(body);
    put_text(unit_def, NAME, info.text(b"name", 32));
    put_text(unit_def, UNIT_NAME, info.text(b"unitname", 32));
    put_text(unit_def, SIDE, info.text(b"side", 30));
    put_text(unit_def, AI_WEIGHT, info.text(b"ai_weight", 64));
    put_text(unit_def, AI_LIMIT, info.text(b"ai_limit", 64));
    match info.text(b"objectname", 32) {
        Some(object_name) => put_text(unit_def, OBJECT_NAME, Some(object_name)),
        None => put_text(unit_def, OBJECT_NAME, info.text(b"unitname", 32)),
    }
    // SAFETY: the offsets are in the record.
    unsafe {
        Field::<f32>::at(unit_def + BUILD_COST_ENERGY).set(info.int(b"buildcostenergy") as f32);
        Field::<f32>::at(unit_def + BUILD_COST_METAL).set(info.int(b"buildcostmetal") as f32);
    }
    let mut flags2 = 0;
    if info.int(b"norestrict") & 1 != 0 {
        flags2 |= NORESTRICT;
    }
    if info.int(b"wacky") & 1 != 0 {
        flags2 |= WACKY;
    }
    put_32(unit_def, FLAGS2, flags2);
    let weapon = |key: &[u8]| info.find(key);
    let mut xor = 0;
    for key in [&b"weapon1"[..], b"weapon2", b"weapon3", b"explodeas", b"selfdestructas"] {
        xor ^= weapons.hash(weapon(key));
    }
    put_32(unit_def, WEAPON_HASH_XOR, xor);
    put_32(unit_def, MAX_THIS_UNIT, -1i32 as u32);
    let version = info.double(b"version").unwrap_or(0.0);
    let copyright = info.text(b"copyright", 128).unwrap_or(NO_COPYRIGHT);
    let kept = version_kept(version) && !on_disk && copyright_kept(copyright);
    put_32(unit_def, TYPE_FLAGS, if kept { type_flags::KEPT } else { 0 });
    buffer.free();
    Made::Record
}

pub fn refresh_unit_info() {
    let game = game();
    if game.unit_def_count().get() != 0 && game.unit_defs_changed().get() == 0 {
        return;
    }
    let mut files = Files::new();
    let weapons = Weapons::read(&mut files);
    let old = game.unit_defs().get();
    if old.offset() != 0 {
        // SAFETY: the table is a `SimAlloc` allocation of the block.
        unsafe { sim_free(crate::block::block_base().wrapping_add(old.offset())) };
        game.unit_defs().set(BlockRef::new(0));
    }
    let mut entries = 0u32;
    found_entries(c"units\\*.FBI", |_, _, _| entries += 1);
    let mut count = entries + 1;
    game.unit_def_count().set(count as i32);
    // SAFETY: the tag ends with a NUL.
    let table = unsafe { allocate_tagged(c"UNITINFO".as_ptr(), UnitDef::SIZE * count) };
    game.unit_defs().set(BlockRef::new(offset_of(table)));
    put_text(record(table, 0), 32, Some(b"None"));
    put_32(record(table, 0), 577, type_flags::KEPT);
    let (mut number, mut ended) = (0, false);
    found_entries(c"units\\*.FBI", |name, _, written| {
        number += 1;
        if ended || number >= count {
            return;
        }
        if let Made::NoSection = fill_record(table, number, name, written != 0, &mut files, &weapons) {
            ended = true;
        }
    });
    if !ended {
        // the unusable types give their place to the last ones that are left
        for at in (1..count).rev() {
            // SAFETY: the record is in the table.
            let kept = |number| unsafe { Field::<u32>::at(record(table, number) + 577) }.get() & type_flags::KEPT != 0;
            if !kept(at) {
                if at != count - 1 {
                    // SAFETY: two different records of the table.
                    unsafe {
                        core::ptr::copy_nonoverlapping(
                            record(table, count - 1) as usize as *const u8,
                            record(table, at) as usize as *mut u8,
                            UnitDef::SIZE as usize,
                        )
                    };
                    // SAFETY: the record is in the table.
                    unsafe { UnitDef::at(record(table, at)) }.id().set(at as u16);
                }
                count -= 1;
            }
        }
        game.unit_def_count().set(count as i32);
    }
    weapons.free();
    game.unit_defs_changed().set(0);
}
