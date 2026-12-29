//! The three load slots (`specs/weapons.md`, section 4), and the search of what they load by name.
mod atof;
#[cfg(feature = "mods")]
mod ckeys;
mod explosions;
mod file;
mod gaf;
mod record;
mod sounds;
mod tdf;
#[cfg(all(test, feature = "mods"))]
mod tests;
mod text;

pub use explosions::set_up_explosions;

use crate::block::{game, reference};
use crate::hooks;
use crate::import::{allocate_tagged, load_slice, MissionParams};
use btm_abi::{Array, Projectile, Record, Text, WeaponDef};
use file::{found_files, FileReader};
use gaf::Gafs;
use sounds::Sounds;
use tdf::{Fields, Tdf};

pub fn weapons() -> impl Iterator<Item = WeaponDef> {
    (0..=u8::MAX).map(|number| game().weapon(number))
}

/// The weapon of this name, without regard to case.
pub fn find_weapon(name: Text) -> Option<WeaponDef> {
    if name.addr() == 0 || name.is_empty() {
        return None;
    }
    // SAFETY: the caller's text is in the linear memory up to its end, where each walk stops.
    let name = unsafe { Array::<u8>::at(name.addr()) };
    weapons().find(|weapon| {
        // a weapon's name can take all the 32 bytes, with no NUL after it
        let field = weapon.name();
        for index in 0..32 {
            let letter = field.item(index).get().to_ascii_lowercase();
            if letter != name.nth(index as u32).get().to_ascii_lowercase() {
                return false;
            }
            if letter == 0 {
                return true;
            }
        }
        name.nth(32).get() == 0
    })
}

pub fn allocate_projectiles() {
    game().projectiles().set(reference(allocate_tagged::<Projectile>(c"WEAPON ARRAY", 32100)));
    hooks::no_projectiles();
}

/// What a load keeps while it reads the files. Its tables are in the load region, in this order.
struct Loader {
    /// The fields of the record that is read, and those of its first `[DAMAGE]`, when it has one.
    fields: Fields,
    damage: Fields,
    has_damage: bool,
    sounds: Sounds,
    gafs: Gafs,
    files: FileReader,
    params: &'static mut MissionParams,
    #[cfg(feature = "mods")]
    custom_keys: Option<(ckeys::Area, ckeys::Lists)>,
}

impl Loader {
    fn new() -> Self {
        Loader {
            fields: Fields::new(),
            damage: Fields::new(),
            has_damage: false,
            sounds: Sounds::new(),
            gafs: Gafs::new(),
            files: FileReader::new(),
            params: &mut load_slice(1)[0],
            #[cfg(feature = "mods")]
            custom_keys: ckeys::Area::of_mods().map(|area| (area, area.weapon_lists())),
        }
    }
}

pub fn load_weapons() {
    for (number, weapon) in weapons().enumerate() {
        weapon.index().set(number as u8);
        weapon.name().item(0).set(0);
    }
    let mut loader = Loader::new();
    if let Some(text) = loader.files.read(b"gamedata\\", b"allsound", b".TDF") {
        let mut tdf = Tdf::new(text);
        while let Some(name) = tdf.next_record(&mut loader) {
            loader.load_sound(name);
        }
    }
    found_files(c"Weapons\\*.tdf", |name| {
        let Some(text) = loader.files.read(b"Weapons\\", name, b".TDF") else { return };
        let mut tdf = Tdf::new(text);
        while let Some(name) = tdf.next_record(&mut loader) {
            loader.load_weapon(name);
        }
    });
}
