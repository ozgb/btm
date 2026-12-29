//! The custom keys: the custom-key area of the mod region, and the lists that the load makes in it (`specs/mods.md`, sections 3.2 and
//! 3.4; `specs/weapons.md`, "The custom keys").
use super::record::FLAG_KEYS;
use super::tdf::Fields;
use super::text::{Bytes, StoredBytes};
use btm_abi::{record, Array, Pod, Record};

/// The keys that a record reads beside its flags'.
pub const KNOWN: [&[u8]; 41] = [
    b"id",
    b"name",
    b"weaponvelocity",
    b"startvelocity",
    b"weaponacceleration",
    b"range",
    b"coverage",
    b"reloadtime",
    b"energypershot",
    b"metalpershot",
    b"areaofeffect",
    b"edgeeffectiveness",
    b"weapontimer",
    b"turnrate",
    b"burst",
    b"burstrate",
    b"sprayangle",
    b"duration",
    b"randomdecay",
    b"smokedelay",
    b"flighttime",
    b"holdtime",
    b"minbarrelangle",
    b"firestarter",
    b"rendertype",
    b"color",
    b"color2",
    b"accuracy",
    b"tolerance",
    b"pitchtolerance",
    b"shakemagnitude",
    b"shakeduration",
    b"explosiongaf",
    b"explosionart",
    b"lavaexplosiongaf",
    b"lavaexplosionart",
    b"waterexplosiongaf",
    b"waterexplosionart",
    b"soundstart",
    b"soundhit",
    b"soundwater",
];

record! {
    /// The start of the mod region's header.
    struct ModRegion: 64 {
        /// Where the weapons' `Lists` are.
        weapon_custom_keys: u32 = 52,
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

    /// A list's address for each weapon follows, or 0 for a weapon without custom keys.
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

// SAFETY: four words.
unsafe impl Pod for Key {}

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
    fn allocate(self, size: u32) -> u32 {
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

    /// The table of the weapons' lists, which the region's header refers to from now on.
    pub fn weapon_lists(self) -> Lists {
        const WEAPONS: u32 = 256;
        // SAFETY: the allocation has room for the count and the addresses.
        let lists = unsafe { Lists::at(self.allocate(Lists::SIZE + 4 * WEAPONS)) };
        lists.count().set(WEAPONS);
        self.region.weapon_custom_keys().set(lists.addr());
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

    /// Makes the list of a record's custom keys. Its address, or 0 for a record without any.
    pub fn keep_custom_keys(self, fields: &Fields) -> u32 {
        let count = custom_keys(fields).count();
        if count == 0 {
            return 0;
        }
        // SAFETY: the allocation has room for the count and the keys, and is nobody else's.
        let (list, keys) = unsafe {
            let list = List::at(self.allocate(List::SIZE + (size_of::<Key>() * count) as u32));
            (list, core::slice::from_raw_parts_mut((list.addr() + List::SIZE) as usize as *mut Key, count))
        };
        for (used, (name, value)) in custom_keys(fields).enumerate() {
            let (name, value) = (self.keep(name, u8::to_ascii_lowercase), self.keep(value, u8::clone));
            let place = keys[..used].partition_point(|key| key.name.get() < name);
            keys.copy_within(place..used, place + 1);
            keys[place] = Key { name: StoredBytes::new(name), value: StoredBytes::new(value) };
        }
        list.count().set(count as u32);
        list.addr()
    }
}

impl Lists {
    pub fn set(self, weapon: u8, list: u32) {
        // SAFETY: the table has an address for each weapon.
        unsafe { Array::at(self.addr() + Lists::SIZE) }.nth(weapon as u32).set(list);
    }
}

fn is_known(name: &[u8]) -> bool {
    KNOWN.iter().chain(&FLAG_KEYS).any(|known| known.eq_ignore_ascii_case(name))
}

/// The custom keys and their values. Names that differ only in case are next to each other, and count as one key.
fn custom_keys(fields: &Fields) -> impl Iterator<Item = (Bytes, Bytes)> + '_ {
    let mut last = None;
    fields.names().filter_map(move |name| {
        let is_new = last.replace(name).is_none_or(|last: Bytes| !last.eq_ignore_ascii_case(name));
        (is_new && !is_known(name)).then(|| Some((name, fields.find(name)?)))?
    })
}
