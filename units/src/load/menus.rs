//! What the builders build: the lists of the sides' data, and the menus of downloaded units, which add to them.
use super::file::{found_files, Files, Path};
use super::import::{allocate_table, allocate_tagged, load_bytes};
use super::tdf::{Section, Tdf};
use super::text::{cut, numbered, Bytes, StoredBytes};
use super::LOADER;
use crate::block::{block_base, game, offset_of, table, type_flags};
use crate::types;
use btm_abi::{Array, BlockArray, BlockRef, BuildMenuPage, Field, UnitDef};

/// The most types that a builder builds.
const MOST: u32 = 30;
const NAME_ROOM: usize = 32;

/// The address of a new list of the types that a builder builds.
pub fn allocate_ids(tag: Path) -> u32 {
    // SAFETY: a path ends with a NUL.
    unsafe { allocate_tagged(tag.as_ptr(), MOST * size_of::<u16>() as u32) }
}

/// Fills a list with the types that the fields `canbuild1`, `canbuild2` and so on name, and counts them.
pub fn fill_ids(ids: u32, names: Section) -> u32 {
    // SAFETY: the list has room for `MOST`.
    let ids = unsafe { Array::<u16>::at(ids) };
    let mut count = 0;
    for number in 1.. {
        if count == MOST {
            break;
        }
        let Some(name) = names.text(numbered(b"canbuild", number, &mut [0; 20]), NAME_ROOM) else { break };
        if let Some(number) = types::find_bytes(name) {
            ids.nth(count).set(number as u16);
            count += 1;
        }
    }
    count
}

pub fn load_menus() {
    // SAFETY: each load slot borrows the loader once.
    let loader = unsafe { LOADER.borrow() };
    let names = &mut loader.menu_files;
    let mut count = 0;
    found_files(c"download\\*.TDF", |name| {
        if let Some(place) = names.get_mut(count) {
            let copy = load_bytes(name.len() + 1);
            copy[..name.len()].copy_from_slice(name);
            *place = StoredBytes::new(&copy[..name.len()]);
            count += 1;
        }
    });
    let lists = BlockRef::<BuildMenuPage>::new(offset_of(allocate_table::<[u8; 189]>(c"DOWNLOADMENU", count as u32)));
    game().build_list_count().set(count as u32);
    game().build_lists().set(lists);
    for (index, name) in names[..count].iter().enumerate() {
        load_menu(table(lists).nth(index as u32), name.get(), &mut loader.files);
    }
}

/// Loads the list of a file. A type that the list names as the menu's builder builds the entry's unit too.
fn load_menu(list: BuildMenuPage, name: Bytes, files: &mut Files) {
    if let Some(text) = files.read(b"download\\", name, b".TDF") {
        for (index, (_, text)) in (0..).zip(Tdf::new(text).sections()) {
            let Some(entry) = list.entry(index) else { break };
            list.count().set(index + 1);
            let section = Section::of(text);
            let builder = section.text(b"UNITMENU", NAME_ROOM).and_then(types::find_bytes);
            let Some(builder) = builder else { continue };
            let page = section.int(b"MENU") as u8;
            entry.type_id().set(builder as u16);
            entry.page().set(page);
            entry.slot().set(section.int(b"BUTTON") as u8);
            set_text(entry.name(), section.text(b"UNITNAME", NAME_ROOM));
            let builder = types::definition(builder);
            builder.build_menu_page_count().update(|count| count.max(page));
            add_id(builder, entry.name());
        }
    }
    if let Some(number) = list.entry(0).and_then(|entry| types::find(types::letters(entry.name()))) {
        types::definition(number).flags1().update(|flags| flags | type_flags::DOWNLOADABLE);
    }
}

/// Adds a type to what a builder builds. A full list counts one more than it holds.
fn add_id(builder: UnitDef, name: Field<[u8; 33]>) {
    let count = builder.build_count().get() as u32;
    let ids = builder.build_ids().get();
    if ids == 0 || count > MOST {
        return;
    }
    let Some(number) = types::find(types::letters(name)) else { return };
    if count < MOST {
        // SAFETY: the list has room for `MOST`.
        unsafe { BlockArray::<u16>::new(ids).get(block_base()) }.nth(count).set(number as u16);
    }
    builder.build_count().set((count + 1) as i32);
}

/// Sets a text field, with zeroes after the text.
pub fn set_text<const N: usize>(field: Field<[u8; N]>, text: Option<Bytes>) {
    let text = cut(text.unwrap_or(b""), N - 1);
    let mut whole = [0; N];
    whole[..text.len()].copy_from_slice(text);
    field.set(whole);
}
