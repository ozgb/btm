//! The load slots (`specs/units.md`, section 4, "The load slots").
mod atof;
mod categories;
#[cfg(feature = "mods")]
mod ckeys;
mod classes;
mod fbi;
mod file;
mod import;
mod menus;
mod mission;
mod model;
mod pool;
mod refresh;
mod tdf;
#[cfg(all(test, feature = "mods"))]
mod tests;
mod text;
mod type_list;

pub use classes::movement_limits;
pub use menus::load_menus;
pub use mission::find_mission_unit;
pub use pool::allocate_units;
pub use refresh::refresh_unit_info;

use crate::block::{follow, game, offset_of, type_flags, with_bits};
use crate::types;
use btm_abi::{Array, BlockArray, BlockRef, Field, LoadRef, ModelNode, Record, Static, Text, UnitDef, UnitTypeSet};
use categories::Categories;
use fbi::{Sounds, UnitInfo};
use file::Files;
use import::{allocate_table, load_script};
use model::Models;
use tdf::{Fields, Section, Tdf};
use text::{callers_text, stem, until_nul, StoredBytes, TextBuffer};

/// What the load slots work with. It is too large for the stack.
struct Loader {
    /// The only part that lasts from one slot to another.
    categories: Categories,
    sounds: Sounds,
    fields: Fields,
    files: Files,
    models: Models,
    text: TextBuffer,
    /// The names of the files with menus.
    menu_files: [StoredBytes; 256],
    moved_type: type_list::Buffer,
}

static LOADER: Static<Loader> = Static::new(Loader {
    categories: Categories::new(),
    sounds: Sounds::new(),
    fields: Fields::new(),
    files: Files::new(),
    models: Models::new(),
    text: TextBuffer::new(),
    menu_files: [StoredBytes::NONE; 256],
    moved_type: [0; UnitDef::SIZE as usize],
});

pub fn forget_categories() {
    // SAFETY: each load slot borrows the loader once, and gives it to what it calls.
    unsafe { LOADER.borrow() }.categories.clear();
}

/// What a reload works with, which is all 0 again when it returns, as it is before the first (the statics are hashed, ABI 12).
struct Reload {
    sounds: Sounds,
    fields: Fields,
    files: Files,
    text: TextBuffer,
}

static RELOAD: Static<Reload> =
    Static::new(Reload { sounds: Sounds::new(), fields: Fields::new(), files: Files::new(), text: TextBuffer::new() });

fn type_numbers() -> core::ops::Range<u32> {
    1..types::count()
}

pub fn load_types() {
    // SAFETY: as in `forget_categories`.
    let loader = unsafe { LOADER.borrow() };
    if let Some(text) = loader.files.read(b"gamedata\\", b"moveinfo", b".TDF") {
        classes::load(Tdf::new(text));
    }
    type_list::drop_unused();
    type_list::sort(&mut loader.moved_type);
    let count = types::count();
    game().unit_def_count_bits().set(u32::BITS - count.leading_zeros());
    #[cfg(feature = "mods")]
    let custom_keys = ckeys::Area::of_mods().map(|area| (area, area.type_lists(count)));
    loader.sounds.clear();
    if let Some(text) = loader.files.read(b"gamedata\\", b"sound", b".TDF") {
        loader.sounds.load(Tdf::new(text));
    }
    let models = allocate_table::<LoadRef<ModelNode>>(c"MODEL PTRS", count);
    game().models().set(BlockArray::new(offset_of(models)));
    for number in type_numbers() {
        let unit_type = types::definition(number);
        game().units_load_progress().set((number * 100 / count) as u8);
        unit_type.id().set(number as u16);
        let text = loader.files.read(b"units\\", until_nul(&unit_type.unit_name().get()), b".FBI");
        if let Some(body) = text.and_then(|text| Tdf::new(text).find_section(b"UNITINFO")) {
            UnitInfo {
                unit_type,
                number,
                fields: loader.fields.list(body),
                categories: &mut loader.categories,
                sounds: &loader.sounds,
                text: &mut loader.text,
            }
            .load();
            #[cfg(feature = "mods")]
            if let Some((area, lists)) = custom_keys {
                lists.set(number, area.keep_custom_keys(body));
            }
        }
        // SAFETY: the table has a word for each unit type.
        let model = unsafe { Array::at(models) }.nth(number);
        loader.load_files(unit_type, |file| model.set(file));
    }
    loader.load_build_lists();
    const DONE: u8 = 100;
    game().units_load_progress().set(DONE);
    game().unit_defs_changed().set(1);
}

impl Loader {
    /// Loads the files that a type has beside its FBI: the model, the build menus, which are only counted, and the script.
    fn load_files(&mut self, unit_type: UnitDef, set_model: impl FnOnce(LoadRef<ModelNode>)) {
        const NAME_ROOM: usize = 31;
        let object_name = unit_type.object_name().get();
        let file = self.files.read(b"objects3d\\", until_nul(&object_name[..NAME_ROOM]), b".3DO");
        if let Some(model) = file.and_then(|file| self.models.load(file)) {
            set_model(LoadRef::to(model));
            let height = model::height(model);
            unit_type.model_min().item(1).set(0);
            unit_type.model_max().item(1).set(height);
            unit_type.model_size().item(1).set(height);
        }
        let name = unit_type.unit_name().get();
        let name = until_nul(&name);
        let mut has_menu = |page: u32| self.files.has_numbered(b"guis\\", name, page, b".GUI");
        let has_first = has_menu(0);
        unit_type.flags1().update(|flags| with_bits(flags, type_flags::GUI, has_first as u32));
        let mut pages = 1;
        while has_menu(pages) {
            pages += 1;
        }
        unit_type.build_menu_page_count().set(if pages > 1 { pages as u8 } else { has_first as u8 });
        load_script(unit_type, self.files.path(&[b"scripts\\", stem(name), b".COB"]));
    }

    /// Finds what each builder builds.
    fn load_build_lists(&mut self) {
        let text = self.files.read(b"gamedata\\", b"sidedata", b".TDF");
        let lists = text.and_then(|text| Tdf::new(text).find_section(b"CANBUILD"));
        for unit_type in type_numbers().map(types::definition) {
            unit_type.build_count().set(0);
            unit_type.build_ids().set(0);
            if unit_type.flags1().get() & type_flags::BUILDER == 0 {
                continue;
            }
            let name = unit_type.unit_name().get();
            let name = until_nul(&name);
            let list = lists.and_then(|lists| Tdf::of(lists).find_section(name));
            let ids = menus::allocate_ids(self.files.path(&[b"CANBUILD ", name]));
            unit_type.build_ids().set(offset_of(ids));
            if let Some(list) = list.filter(|_| ids != 0) {
                unit_type.build_count().set(menus::fill_ids(ids, Section::of(list)) as i32);
            }
        }
    }
}

/// `UnitTypeSetAddTypeOrCategory`: adds to the set the type that the text names, or else the types of the category it names, and
/// says in `out` which.
pub fn add_type_or_category(set: UnitTypeSet, text: Text, out: Field<u32>) {
    /// The sets have room for the types 0 to 511.
    const ROOM: u32 = 512;
    if let Some(number) = types::find_text(text) {
        if number < ROOM {
            set.bits().item(number as usize / 8).update(|bits| bits | 1 << (number % 8));
            out.set(1);
        }
        return;
    }
    out.set(0);
    // SAFETY: as in `forget_categories`.
    let known = unsafe { LOADER.borrow() }.categories.find(callers_text(text.addr()));
    if let Some(types) = follow(known.unwrap_or(BlockRef::new(0))) {
        for index in 0..UnitTypeSet::SIZE as usize {
            set.bits().item(index).update(|bits| bits | types.bits().item(index).get());
        }
    }
}

/// `ReloadUnitType`: reads the file of a type again (`specs/units.md`, "`ReloadUnitType(id)`"), and its script.
pub fn reload_type(number: u32) {
    // SAFETY: as in `forget_categories`.
    let work = unsafe { RELOAD.borrow() };
    reload(work, number);
    // SAFETY: all 0 is a valid `Reload`, which is how it starts.
    unsafe { core::ptr::write_bytes(work, 0, 1) };
}

fn reload(work: &mut Reload, number: u32) {
    if number == 0 || number >= types::count() {
        return;
    }
    let unit_type = types::definition(number);
    if unit_type.flags1().get() & type_flags::KEPT == 0 {
        return;
    }
    let name = unit_type.unit_name().get();
    if work.files.path(&[b"units\\", stem(until_nul(&name)), b".FBI"]).file_size() == 0 {
        return;
    }
    work.sounds.clear();
    if let Some(text) = work.files.read(b"gamedata\\", b"sound", b".TDF") {
        work.sounds.load(Tdf::new(text));
    }
    let text = work.files.read(b"units\\", until_nul(&name), b".FBI");
    if let Some(body) = text.and_then(|text| Tdf::new(text).find_section(b"UNITINFO")) {
        UnitInfo {
            unit_type,
            number,
            fields: work.fields.list(body),
            // SAFETY: as in `forget_categories`.
            categories: &mut unsafe { LOADER.borrow() }.categories,
            sounds: &work.sounds,
            text: &mut work.text,
        }
        .load();
    }
    let name = unit_type.unit_name().get();
    load_script(unit_type, work.files.path(&[b"scripts\\", stem(until_nul(&name)), b".COB"]));
}
