//! The custom keys: the custom-key area of the mod region, and the lists that the load makes in it (`specs/mods.md`, sections 3.2 and
//! 3.4; `specs/units.md`, "The custom keys").
use super::fbi::{FLAG_KEYS, FLAG_KEYS_2};
use super::tdf::Tdf;
use super::text::{Bytes, StoredBytes};
use btm_abi::{record, Array, Record};

/// The keys that a type reads beside its flags'.
pub const KNOWN: [&[u8]; 73] = [
    b"unitname",
    b"name",
    b"description",
    b"defaultmissiontype",
    b"wpri_badTargetCategory",
    b"wsec_badTargetCategory",
    b"wspe_badTargetCategory",
    b"noChaseCategory",
    b"objectname",
    b"selfdestructcountdown",
    b"category",
    b"soundcategory",
    b"corpse",
    b"movementclass",
    b"Weapon1",
    b"Weapon2",
    b"Weapon3",
    b"explodeas",
    b"selfdestructas",
    b"YardMap",
    b"FootPrintX",
    b"FootPrintZ",
    b"maxwaterdepth",
    b"minwaterdepth",
    b"maxslope",
    b"badslope",
    b"maxwaterslope",
    b"badwaterslope",
    b"buildcostenergy",
    b"buildcostmetal",
    b"maxvelocity",
    b"brakerate",
    b"acceleration",
    b"bankscale",
    b"damagemodifier",
    b"pitchscale",
    b"moverate1",
    b"moverate2",
    b"turnrate",
    b"waterline",
    b"transportsize",
    b"transportcapacity",
    b"energymake",
    b"energyuse",
    b"metalmake",
    b"extractsmetal",
    b"makesmetal",
    b"windgenerator",
    b"tidalgenerator",
    b"energystorage",
    b"metalstorage",
    b"buildtime",
    b"workertime",
    b"healtime",
    b"maxdamage",
    b"sightdistance",
    b"radardistance",
    b"sonardistance",
    b"radardistancejam",
    b"sonardistancejam",
    b"bmcode",
    b"cloakcost",
    b"cloakcostmoving",
    b"mincloakdistance",
    b"buildangle",
    b"builddistance",
    b"sortbias",
    b"cruisealt",
    b"maneuverleashlength",
    b"attackrunlength",
    b"kamikazedistance",
    b"standingmoveorder",
    b"standingfireorder",
];

record! {
    /// The start of the mod region's header.
    struct ModRegion: 64 {
        /// Where the unit types' `Lists` are.
        unit_custom_keys: u32 = 48,
        area_count: u32 = 56,
        /// Where the areas' entries are, in the region.
        directory: u32 = 60,
    }

    struct AreaEntry: 16 {
        id: u32 = 0,
        /// Where the area is, in the region.
        start: u32 = 4,
        len: u32 = 8,
    }

    /// A list's address for each unit type follows, or 0 for a type without custom keys.
    pub struct Lists: 4 {
        count: u32 = 0,
    }

    /// `count` of `Key` follow, in the order of their names.
    struct List: 4 {
        count: u32 = 0,
    }
}

/// The name, in lower case, and the value. Each has a NUL after it.
#[repr(C)]
#[derive(Clone, Copy)]
struct Key {
    name: StoredBytes,
    value: StoredBytes,
}

/// The custom-key area, whose first word is how much of it is used.
#[derive(Clone, Copy)]
pub struct Area {
    region: ModRegion,
    start: u32,
    len: u32,
}

impl Area {
    /// The area of the mods that are loaded, when they have one.
    pub fn of_mods() -> Option<Self> {
        const CUSTOM_KEYS: u32 = 5;
        let addr = crate::hooks::g_modRegion.get();
        if addr == 0 {
            return None;
        }
        // SAFETY: the engine sets `g_modRegion` to the mod region, whose directory has `area_count` entries.
        let (region, entry) = unsafe {
            let region = ModRegion::at(addr);
            let first = addr.wrapping_add(region.directory().get());
            let entry = (0..region.area_count().get())
                .map(|number| AreaEntry::at(first + AreaEntry::SIZE * number))
                .find(|entry| entry.id().get() == CUSTOM_KEYS && entry.len().get() != 0)?;
            (region, entry)
        };
        Some(Area { region, start: addr + entry.start().get(), len: entry.len().get() })
    }

    /// The next `size` bytes of the area, aligned to 8.
    pub fn allocate(self, size: u32) -> u32 {
        // SAFETY: the area starts with the word.
        let used = unsafe { btm_abi::Field::<u32>::at(self.start) };
        let place = used.get().checked_next_multiple_of(8);
        match place.and_then(|place| Some((place, place.checked_add(size)?))) {
            Some((place, end)) if end <= self.len => {
                used.set(end);
                self.start + place
            }
            _ => panic!("mods: the custom-key area is full"),
        }
    }

    /// The table of the lists of `count` types, which the region's header refers to from now on.
    pub fn type_lists(self, count: u32) -> Lists {
        // SAFETY: the allocation has room for the count and the addresses.
        let lists = unsafe { Lists::at(self.allocate(Lists::SIZE + 4 * count)) };
        lists.count().set(count);
        self.region.unit_custom_keys().set(lists.addr());
        lists
    }

    fn keep(self, text: Bytes, change: fn(&u8) -> u8) -> Bytes {
        let len = text.len();
        // SAFETY: the allocation has room for the text and its NUL, and is nobody else's.
        let copy = unsafe { core::slice::from_raw_parts_mut(self.allocate(len as u32 + 1) as usize as *mut u8, len + 1) };
        for (to, from) in copy.iter_mut().zip(text) {
            *to = change(from);
        }
        copy[len] = 0;
        &copy[..len]
    }

    /// Makes the list of the custom keys of a type's section. Its address, or 0 for a section without any.
    pub fn keep_custom_keys(self, section: Bytes) -> u32 {
        let count = custom_keys(section).count();
        if count == 0 {
            return 0;
        }
        // SAFETY: the allocation has room for the count and the keys, and is nobody else's.
        let (list, keys) = unsafe {
            let list = List::at(self.allocate(List::SIZE + (size_of::<Key>() * count) as u32));
            (list, core::slice::from_raw_parts_mut((list.addr() + List::SIZE) as usize as *mut Key, count))
        };
        for (used, (name, value)) in custom_keys(section).enumerate() {
            let (name, value) = (self.keep(name, u8::to_ascii_lowercase), self.keep(value, u8::clone));
            let place = keys[..used].partition_point(|key| key.name.get() < name);
            keys.copy_within(place..used, place + 1);
            keys[place] = Key { name: StoredBytes::new(name), value: StoredBytes::new(value) };
            list.count().set(used as u32 + 1);
        }
        list.addr()
    }
}

impl Lists {
    pub fn set(self, unit_type: u32, list: u32) {
        // SAFETY: the table has an address for each type.
        unsafe { Array::at(self.addr() + Lists::SIZE) }.nth(unit_type).set(list);
    }
}

fn is_known(name: &[u8]) -> bool {
    let flags = FLAG_KEYS.iter().chain(&FLAG_KEYS_2).map(|(key, _)| key);
    KNOWN.iter().chain(flags).any(|known| known.eq_ignore_ascii_case(name))
}

/// The custom keys and their values. Of names that differ only in case the last one counts.
fn custom_keys(section: Bytes) -> impl Iterator<Item = (Bytes, Bytes)> {
    let mut fields = Tdf::of(section).fields();
    core::iter::from_fn(move || loop {
        let (name, value) = fields.next()?;
        let is_last = || !fields.clone().any(|(other, _)| other.eq_ignore_ascii_case(name));
        if !is_known(name) && is_last() {
            return Some((name, value));
        }
    })
}
