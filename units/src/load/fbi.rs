//! The FBI: what a unit type's file sets in its `UnitDef` (`specs/units.md`, "The FBI rules").
use super::atof::atoi;
use super::categories::Categories;
use super::classes::{self, Limits};
use super::import::allocate_table;
use super::menus::set_text;
use super::tdf::{Section, Tdf};
use super::text::{StoredBytes, TextBuffer};
use crate::block::{game, offset_of, reference, type_flags, type_flags2, with_bits};
use crate::math::truncate;
use btm_abi::{Array, BlockArray, BlockRef, UnitDef, WeaponDef};

/// The keys of single bits of `UnitDef.flags1`.
pub const FLAG_KEYS: [(&[u8], u32); 24] = [
    (b"init_cloaked", type_flags::INIT_CLOAKED),
    (b"downloadable", type_flags::DOWNLOADABLE),
    (b"builder", type_flags::BUILDER),
    (b"zbuffer", type_flags::Z_BUFFER),
    (b"stealth", 1 << 8),
    (b"isairbase", type_flags::AIR_BASE),
    (b"istargetingupgrade", 1 << 10),
    (b"canfly", type_flags::CAN_FLY),
    (b"canhover", type_flags::CAN_HOVER),
    (b"teleporter", 1 << 13),
    (b"hidedamage", 1 << 14),
    (b"shootme", 1 << 15),
    (b"armoredstate", 1 << 17),
    (b"activatewhenbuilt", type_flags::ACTIVATE_WHEN_BUILT),
    (b"floater", type_flags::FLOATER),
    (b"upright", type_flags::UPRIGHT),
    (b"amphibious", type_flags::AMPHIBIOUS),
    (b"isfeature", type_flags::IS_FEATURE),
    (b"noshadow", 1 << 25),
    (b"immunetoparalyzer", 1 << 26),
    (b"hoverattack", 1 << 27),
    (b"kamikaze", 1 << 28),
    (b"antiweapons", 1 << 29),
    (b"digger", 1 << 30),
];

/// The keys of bits of `UnitDef.flags2`.
pub const FLAG_KEYS_2: [(&[u8], u32); 17] = [
    (b"mobilestandorders", 1),
    (b"firestandorders", 1 << 1),
    (b"onoffable", 1 << 2),
    (b"canstop", 1 << 3),
    (b"canattack", 1 << 4),
    (b"canguard", 1 << 5),
    (b"canpatrol", 1 << 6),
    (b"canmove", 1 << 7),
    (b"canload", type_flags2::CAN_LOAD),
    (b"canreclamate", type_flags2::CAN_REPAIR | type_flags2::CAN_RECLAIM),
    (b"canresurrect", 1 << 11),
    (b"cancapture", type_flags2::CAN_CAPTURE),
    (b"candgun", 1 << 14),
    (b"norestrict", 1 << 15),
    (b"showplayername", 1 << 17),
    (b"commander", 1 << 18),
    (b"cantbetransported", type_flags2::CANT_BE_TRANSPORTED),
];

/// The names of the sound categories, whose places are their numbers.
pub struct Sounds {
    names: [StoredBytes; 128],
    count: usize,
}

impl Sounds {
    pub const fn new() -> Self {
        Sounds { names: [StoredBytes::NONE; 128], count: 0 }
    }

    pub fn clear(&mut self) {
        self.count = 0;
    }

    pub fn load(&mut self, file: Tdf) {
        const LONGEST: usize = 63;
        for (place, (name, _)) in self.names.iter_mut().zip(file.sections()) {
            *place = StoredBytes::new(&name[..name.len().min(LONGEST)]);
            self.count += 1;
        }
    }

    fn number(&self, name: &[u8]) -> Option<i32> {
        let place = self.names[..self.count].iter().position(|other| other.get().eq_ignore_ascii_case(name));
        place.map(|place| place as i32)
    }
}

/// A type and the `UNITINFO` section of its file.
pub struct UnitInfo<'a> {
    pub unit_type: UnitDef,
    pub number: u32,
    pub fields: Section<'a>,
    pub categories: &'a mut Categories,
    pub sounds: &'a Sounds,
    pub text: &'a mut TextBuffer,
}

/// The room for the texts that the record doesn't keep.
const TEXT_ROOM: usize = 100;

impl UnitInfo<'_> {
    /// Sets the record. The order is that of the imports, which see what is set before them.
    pub fn load(&mut self) {
        let unit_type = self.unit_type;
        self.set_names();
        self.set_numbers();
        let (flags, flags2) = self.flags();
        self.categories.add_all(self.fields.text(b"category", TEXT_ROOM).unwrap_or(b""), self.number);
        self.set_sounds_and_corpse();
        let footprint = self.set_limits();
        let is_armed = self.set_weapons();
        self.set_yard_map(footprint);
        self.set_size(footprint);
        const DEFAULT_CLOAK_DISTANCE: i16 = 80;
        if flags2 & type_flags2::CAN_CLOAK != 0 && unit_type.min_cloak_distance().get() == 0 {
            unit_type.min_cloak_distance().set(DEFAULT_CLOAK_DISTANCE);
        }
        unit_type.flags1().set(with_bits(flags, type_flags::ARMED, is_armed as u32));
        unit_type.flags2().set(flags2);
    }

    fn set_names(&mut self) {
        let (unit_type, fields) = (self.unit_type, self.fields);
        let unit_name = fields.text(b"unitname", 32);
        set_text(unit_type.unit_name(), unit_name);
        set_text(unit_type.name(), fields.text(b"name", 32));
        set_text(unit_type.description(), fields.text(b"description", 64));
        let mission_type = fields.text(b"defaultmissiontype", TEXT_ROOM).unwrap_or(b"");
        unit_type.default_order().set(self.text.mission_type(mission_type) as u8);
        let bad_targets: [&[u8]; 3] = [b"wpri_badTargetCategory", b"wsec_badTargetCategory", b"wspe_badTargetCategory"];
        for (weapon, key) in bad_targets.into_iter().enumerate() {
            unit_type.weapon_categories().item(weapon).set(self.category(key));
        }
        unit_type.categories().set(self.category(b"noChaseCategory"));
        set_text(unit_type.object_name(), fields.text(b"objectname", 32).or(unit_name));
    }

    /// The types of the category that a field names.
    fn category(&mut self, key: &[u8]) -> BlockRef<btm_abi::UnitTypeSet> {
        self.categories.types(self.fields.text(key, TEXT_ROOM).unwrap_or(b"none"))
    }

    fn single(&self, key: &[u8]) -> f32 {
        self.fields.double(key).unwrap_or(0.0) as f32
    }

    /// A number in 65536ths.
    fn fixed(&self, key: &[u8], default: i32) -> i32 {
        self.fields.double(key).map_or(default, |value| truncate(value * 65536.0))
    }

    fn set_numbers(&self) {
        const ONE: i32 = 65536;
        let (unit_type, fields) = (self.unit_type, self.fields);
        unit_type.energy_cost().set(fields.int(b"buildcostenergy") as f32);
        unit_type.metal_cost().set(fields.int(b"buildcostmetal") as f32);
        let max_velocity = self.fixed(b"maxvelocity", 0);
        unit_type.max_velocity().set(max_velocity);
        unit_type.brake_rate().set(self.fixed(b"brakerate", 0));
        unit_type.acceleration().set(self.fixed(b"acceleration", 0));
        unit_type.bank_scale().set(self.fixed(b"bankscale", ONE));
        unit_type.damage_modifier().set(self.fixed(b"damagemodifier", ONE));
        unit_type.pitch_scale().set(self.fixed(b"pitchscale", 0));
        unit_type.move_rate_1().set(self.fixed(b"moverate1", max_velocity.wrapping_mul(2)));
        unit_type.move_rate_2().set(self.fixed(b"moverate2", max_velocity.wrapping_mul(2)));
        unit_type.turn_rate().set(fields.int(b"turnrate") as u16);
        unit_type.draft().set(fields.int(b"waterline") as u8);
        unit_type.capacity().set(fields.int(b"transportsize") as u8);
        unit_type.transport_capacity().set(fields.int(b"transportcapacity") as u8);
        unit_type.energy_make().set(self.single(b"energymake"));
        unit_type.energy_use().set(self.single(b"energyuse"));
        unit_type.metal_make().set(self.single(b"metalmake"));
        unit_type.extracts_metal().set(self.single(b"extractsmetal"));
        unit_type.makes_metal().set(fields.int(b"makesmetal") as u8);
        unit_type.wind_generator().set(self.single(b"windgenerator"));
        unit_type.tidal_generator().set(self.single(b"tidalgenerator"));
        unit_type.energy_storage().set(self.single(b"energystorage"));
        unit_type.metal_storage().set(self.single(b"metalstorage"));
        unit_type.build_time().set(fields.int(b"buildtime"));
        unit_type.build_rate().set(fields.int(b"workertime") as u16);
        unit_type.heal_time().set(fields.int(b"healtime") as u16);
        unit_type.max_health().set(fields.int(b"maxdamage") as u32);
        unit_type.range().set(fields.int(b"sightdistance") as i16);
        unit_type.radar_distance().set(fields.int(b"radardistance") as i16);
        unit_type.sonar_distance().set(fields.int(b"sonardistance") as i16);
        unit_type.radar_jam_distance().set(fields.int(b"radardistancejam") as i16);
        unit_type.sonar_jam_distance().set(fields.int(b"sonardistancejam") as i16);
        unit_type.mobile().set(fields.int(b"bmcode") as u8);
        let cloak_cost = fields.int(b"cloakcost");
        unit_type.cloak_cost().set(cloak_cost as f32);
        unit_type.cloak_cost_moving().set(fields.int_or(b"cloakcostmoving", cloak_cost) as f32);
        unit_type.min_cloak_distance().set(fields.int(b"mincloakdistance") as i16);
        unit_type.build_angle().set(fields.int(b"buildangle") as u16);
        unit_type.build_range().set(fields.int(b"builddistance") as u16);
        unit_type.sort_bias().set(fields.int(b"sortbias") as u16);
        unit_type.altitude().set(fields.int(b"cruisealt") as i16);
        unit_type.leash_length().set(fields.int(b"maneuverleashlength") as u16);
        unit_type.attack_run_length().set(fields.int(b"attackrunlength") as u16);
        unit_type.kamikaze_distance().set(fields.int(b"kamikazedistance") as u16);
    }

    /// The new `flags1` and `flags2`. The bits that no key sets stay.
    fn flags(&self) -> (u32, u32) {
        const DEFAULT_STANCE: i32 = 2;
        const DEFAULT_COUNTDOWN: i32 = 5;
        let fields = self.fields;
        let with_keys = |flags: u32, keys: &[(&[u8], u32)]| {
            keys.iter().fold(flags, |flags, &(key, bits)| if fields.int(key) & 1 != 0 { flags | bits } else { flags & !bits })
        };
        let stance = |flags, bits, key| with_bits(flags, bits, fields.int_or(key, DEFAULT_STANCE) as u32);
        let flags = with_keys(self.unit_type.flags1().get(), &FLAG_KEYS);
        let flags = stance(flags, type_flags::MOVE_ORDER, b"standingmoveorder");
        let flags = stance(flags, type_flags::FIRE_ORDER, b"standingfireorder");
        let flags2 = with_keys(self.unit_type.flags2().get(), &FLAG_KEYS_2);
        let flags2 = with_bits(flags2, type_flags2::CAN_CLOAK, (fields.int(b"cloakcost") > 0) as u32);
        let countdown = fields.int_or(b"selfdestructcountdown", DEFAULT_COUNTDOWN) as u32;
        (flags, with_bits(flags2, type_flags2::SELF_DESTRUCT_COUNTDOWN, countdown))
    }

    fn set_sounds_and_corpse(&mut self) {
        const NO_CORPSE: u16 = 0xffff;
        // a text that names no category is read as a number
        let sound = self.fields.text(b"soundcategory", TEXT_ROOM);
        let number = sound.map_or(0, |name| self.sounds.number(name).unwrap_or_else(|| atoi(name)));
        self.unit_type.sound_category().set(number as u16);
        let corpse = self.fields.text(b"corpse", TEXT_ROOM);
        self.unit_type.corpse().set(corpse.map_or(NO_CORPSE, |name| self.text.feature_type(name) as u16));
    }

    /// Sets where the units can stand, by their movement class or by the file itself. Gives the footprint.
    fn set_limits(&self) -> [i16; 2] {
        let unit_type = self.unit_type;
        let class = self.fields.text(b"movementclass", TEXT_ROOM).and_then(classes::find);
        unit_type.movement_class().set(class.map_or(0, |class| reference(class).offset()));
        let limits = class.map_or_else(|| Limits::OPEN.read(self.fields), Limits::of);
        unit_type.footprint().set(limits.footprint);
        unit_type.max_water_depth().set(limits.max_water_depth);
        unit_type.min_water_depth().set(limits.min_water_depth);
        unit_type.max_slope().set(limits.max_slope);
        unit_type.max_water_slope().set(limits.max_water_slope);
        unit_type.max_slope_velocity().set(unit_type.max_velocity().get() / (limits.max_slope as i32 + 1));
        limits.footprint
    }

    /// Sets the weapons, of which weapon 0 stands for none. Whether the unit has one to fire.
    fn set_weapons(&mut self) -> bool {
        let unit_type = self.unit_type;
        let none = reference(game().weapon(0));
        let mut is_armed = false;
        for (slot, key) in [b"Weapon1", b"Weapon2", b"Weapon3"].into_iter().enumerate() {
            let weapon = self.weapon(key, none);
            unit_type.weapons().item(slot).set(weapon);
            is_armed |= weapon.offset() != none.offset();
        }
        unit_type.explode_as().set(self.weapon(b"explodeas", none));
        unit_type.self_destruct_as().set(self.weapon(b"selfdestructas", none));
        is_armed
    }

    fn weapon(&mut self, key: &[u8], none: BlockRef<WeaponDef>) -> BlockRef<WeaponDef> {
        let weapon = self.text.weapon(self.fields.text(key, 128).unwrap_or(b""));
        if weapon.is_null() { none } else { weapon }
    }

    /// Makes the yard map of a building: a code for each cell of the footprint, from the letters of the file. The last letter stands for
    /// all the cells after it.
    fn set_yard_map(&self, [columns, rows]: [i16; 2]) {
        const TEXT_ROOM: usize = 1024;
        let unit_type = self.unit_type;
        unit_type.yardmap().set(BlockArray::new(0));
        if unit_type.mobile().get() != 0 {
            return;
        }
        let letters = self.fields.text(b"YardMap", TEXT_ROOM).unwrap_or(b"");
        let cells = (columns as i32 * rows as i32).max(0) as u32;
        let map = allocate_table::<u8>(c"BUILDING YARD", cells);
        unit_type.yardmap().set(BlockArray::new(offset_of(map)));
        let Some(last) = letters.len().checked_sub(1).filter(|_| map != 0) else { return };
        // SAFETY: the table has a byte for each cell.
        let map = unsafe { Array::<u8>::at(map) };
        let mut at = 0;
        for cell in 0..cells {
            while at < last && yard_code(letters[at]).is_none() {
                at += 1;
            }
            map.nth(cell).set(yard_code(letters[at]).unwrap_or(GEOTHERMAL));
            at = (at + 1).min(last);
        }
    }

    /// Sets the box of the model to the footprint, but for its height, which is the model's.
    fn set_size(&self, footprint: [i16; 2]) {
        const CELL: i32 = 0x100000;
        let unit_type = self.unit_type;
        let [min, max, size] = [unit_type.model_min(), unit_type.model_max(), unit_type.model_size()];
        for (axis, cells) in [(0, footprint[0]), (2, footprint[1])] {
            min.item(axis).set((cells as i32).wrapping_mul(-CELL) / 2);
            max.item(axis).set((cells as i32).wrapping_mul(CELL) / 2);
        }
        for axis in 0..3 {
            size.item(axis).set(max.item(axis).get().wrapping_sub(min.item(axis).get()));
        }
        unit_type.radius().set(size.item(2).get().wrapping_add(size.item(0).get()) / 3);
    }
}

const GEOTHERMAL: u8 = 0x8f;

/// What a letter of a yard map says of its cell, or `None` for one that is passed over.
fn yard_code(letter: u8) -> Option<u8> {
    Some(match letter {
        b'.' => 0,
        b'f' => 0x6f,
        b'o' => 0x2f,
        b'c' => 0x2d,
        b'O' => 0x2b,
        b'w' => 0x37,
        b'C' => 0x35,
        b'y' => 0x29,
        b'Y' => 0x31,
        b'G' => GEOTHERMAL,
        _ => return None,
    })
}
