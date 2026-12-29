//! A weapon's record: the fields of its `WeaponDef` (`specs/weapons.md`, "LoadWeaponTypes").
use super::atof::atoi;
use super::text::{bytes_at, compare, cut, keep, Bytes};
use super::Loader;
use crate::block::{copy_records, follow, game, known, reference, table, weapon_flags};
use crate::import::{allocate_table, free, get_mission_params};
use crate::kmath::PI;
use crate::math::truncate;
use btm_abi::{BlockRef, DamageEntry, DamageTable, Field, Record, WeaponDef};

/// The keys of the bits of `WeaponDef.flags`, from bit 0 on.
pub const FLAG_KEYS: [&[u8]; 31] = [
    b"lineofsight",
    b"ballistic",
    b"shellweapon",
    b"beamweapon",
    b"vlaunch",
    b"meteor",
    b"noradar",
    b"paralyzer",
    b"dropped",
    b"startsmoke",
    b"endsmoke",
    b"soundtrigger",
    b"guidance",
    b"tracks",
    b"unitsonly",
    b"groundbounce",
    b"waterweapon",
    b"toairweapon",
    b"smoketrail",
    b"turret",
    b"selfprop",
    b"propeller",
    b"noexplode",
    b"burnblow",
    b"twophase",
    b"cruise",
    b"commandfire",
    b"noautorange",
    b"stockpile",
    b"targetable",
    b"interceptor",
];

/// 65536 units of the block for each unit of the file, and a second's for each of 30 ticks.
const SPEED: f64 = 2184.5333333333333;
const ACCELERATION: f64 = 72.81777777777778;
const TICKS: f64 = 30.0;
const PER_TICK: f64 = 0.03333333333333333;
const RADIANS: f64 = PI / 180.0;

/// Sets a text field to as much of the text as leaves room for its NUL. The bytes after that keep what they have.
fn set_text<const N: usize>(field: Field<[u8; N]>, text: &[u8]) {
    let text = cut(text, N - 1);
    for (place, &byte) in text.iter().chain(&[0]).enumerate() {
        field.item(place).set(byte);
    }
}

impl Loader {
    fn int(&self, name: &[u8]) -> i32 {
        self.fields.int_or(name, 0)
    }

    fn scaled(&self, name: &[u8], scale: f64) -> i32 {
        truncate(self.fields.double_or(name, 0.0) * scale)
    }

    fn single(&self, name: &[u8]) -> f32 {
        self.fields.double_or(name, 0.0) as f32
    }

    /// Sets the weapon that the record's `id` names.
    pub fn load_weapon(&mut self, name: Bytes) {
        let Ok(id) = u8::try_from(self.fields.int_or(b"id", -1)) else { return };
        let weapon = game().weapon(id);
        #[cfg(feature = "mods")]
        if let Some((area, lists)) = self.custom_keys {
            lists.set(id, area.keep_custom_keys(&self.fields));
        }
        set_text(weapon.name(), name);
        set_text(weapon.description(), self.fields.find(b"name").unwrap_or(b""));
        self.set_numbers(weapon);
        self.set_flags(weapon);
        self.set_explosions(weapon);
        weapon.sound().set(self.sound_number(b"soundstart"));
        weapon.sound_hit().set(self.sound_number(b"soundhit"));
        weapon.sound_water().set(self.sound_number(b"soundwater"));
        self.set_damage(weapon);
        set_handler(weapon);
    }

    fn set_numbers(&self, weapon: WeaponDef) {
        weapon.speed().set(self.scaled(b"weaponvelocity", SPEED));
        weapon.start_speed().set(self.scaled(b"startvelocity", SPEED));
        weapon.acceleration().set(self.scaled(b"weaponacceleration", ACCELERATION));
        weapon.range().set(self.fields.int_or(b"range", 32767));
        weapon.coverage().set(self.int(b"coverage"));
        weapon.reload_time().set(self.scaled(b"reloadtime", TICKS) as u16);
        weapon.energy_per_shot().set(self.single(b"energypershot"));
        weapon.metal_per_shot().set(self.single(b"metalpershot"));
        weapon.area_of_effect().set(self.int(b"areaofeffect") as u16);
        weapon.edge_damage().set(self.single(b"edgeeffectiveness"));
        weapon.lifetime().set(self.scaled(b"weapontimer", TICKS) as u16);
        weapon.turn_rate().set(self.scaled(b"turnrate", PER_TICK) as u16);
        weapon.burst().set(self.int(b"burst") as u16);
        weapon.burst_rate().set(self.scaled(b"burstrate", TICKS) as u16);
        weapon.spread().set(self.int(b"sprayangle") as u16);
        weapon.duration().set(self.scaled(b"duration", TICKS) as u16);
        weapon.life_rand().set(self.scaled(b"randomdecay", TICKS) as u16);
        weapon.smoke_rate().set(self.scaled(b"smokedelay", TICKS) as u16);
        weapon.flight_time().set(self.scaled(b"flighttime", TICKS) as u16);
        weapon.hold_time().set(self.scaled(b"holdtime", TICKS) as u16);
        weapon.pitch().set((self.fields.double_or(b"minbarrelangle", -11.25) * RADIANS) as f32);
        weapon.fire_starter().set(self.int(b"firestarter") as u8);
        weapon.shot_kind().set(self.int(b"rendertype") as u8);
        weapon.colors().set([self.int(b"color") as u8, self.int(b"color2") as u8]);
        weapon.accuracy().set(self.int(b"accuracy") as i16);
        weapon.tolerance().set(self.int(b"tolerance") as u16);
        weapon.pitch_tolerance().set(self.int(b"pitchtolerance") as u16);
        weapon.shake_magnitude().set(self.int(b"shakemagnitude"));
        weapon.shake_duration().set(self.scaled(b"shakeduration", TICKS));
    }

    fn set_flags(&self, weapon: WeaponDef) {
        let from_keys = FLAG_KEYS.iter().enumerate().fold(0, |flags, (bit, key)| flags | (self.int(key) as u32 & 1) << bit);
        weapon.flags().update(|flags| flags & weapon_flags::UNKNOWN | from_keys);
    }

    fn set_explosions(&mut self, weapon: WeaponDef) {
        weapon.explosion().set(self.sequence(b"explosiongaf", b"explosionart"));
        get_mission_params(self.params);
        weapon.splash().set(if self.params.has_lava() {
            self.sequence(b"lavaexplosiongaf", b"lavaexplosionart")
        } else {
            self.sequence(b"waterexplosiongaf", b"waterexplosionart")
        });
    }

    fn set_damage(&self, weapon: WeaponDef) {
        const DEFAULT: &[u8] = b"default";
        if !self.has_damage {
            weapon.damage().set(0);
            return;
        }
        weapon.damage().set(self.damage.int_or(DEFAULT, 0) as u16);
        for name in self.damage.names().filter(|name| !name.eq_ignore_ascii_case(DEFAULT)) {
            // of names that differ only in case the first one's value counts for all
            set_unit_damage(weapon, name, self.damage.find(name).map_or(0, atoi));
        }
    }
}

/// Sets the damage to the units of a name, in the weapon's table.
fn set_unit_damage(weapon: WeaponDef, name: &[u8], value: i32) {
    let damages = follow(weapon.table().get()).unwrap_or_else(|| {
        let damages: DamageTable = allocate_table(1);
        weapon.table().set(reference(damages));
        damages
    });
    let first = damages.first().get();
    let entries = |from: BlockRef<DamageEntry>, to: BlockRef<DamageEntry>| to.offset().wrapping_sub(from.offset()) / DamageEntry::SIZE;
    let count = entries(first, damages.last().get());
    let old = table(first);
    // SAFETY: an entry's name is a text of the load region that stays.
    let name_of = |place: u32| unsafe { bytes_at(old.nth(place).name().get().addr()) };
    let place = first_not_below(count, |place| compare(name_of(place), name).is_lt());
    if place < count && name_of(place) == name {
        old.nth(place).value().set(value);
        return;
    }
    let name = keep(name);
    let room = if first.is_null() { 0 } else { entries(first, damages.end().get()) };
    let mut to = old;
    if count >= room {
        let new_room = if first.is_null() { 1 } else { room * 2 };
        let new: DamageEntry = allocate_table(new_room);
        to = table(reference(new));
        damages.first().set(reference(new));
        damages.end().set(reference(to.nth(new_room)));
        // SAFETY: both tables have room for the entries before the new one.
        unsafe { copy_records(old.nth(0), new, place) };
    }
    // SAFETY: the table has room for one more entry than the old ones.
    unsafe { copy_records(old.nth(place), to.nth(place + 1), count - place) };
    to.nth(place).name().set(name);
    to.nth(place).value().set(value);
    damages.last().set(reference(to.nth(count + 1)));
    if count >= room && !first.is_null() {
        // SAFETY: the weapon's table refers to the new allocation now.
        unsafe { free(known(first)) };
    }
}

/// The first of `count` places in order that isn't below what is looked for.
fn first_not_below(count: u32, is_below: impl Fn(u32) -> bool) -> u32 {
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = (low + high) / 2;
        if is_below(middle) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    low
}

/// Sets the number of the handler that fires the weapon. A weapon that none does keeps the number it has.
fn set_handler(weapon: WeaponDef) {
    let flags = weapon.flags().get();
    let has = |flag: u32| flags & flag != 0;
    let handler = if has(weapon_flags::TURRET) {
        1
    } else if has(weapon_flags::VERTICAL_LAUNCH) {
        2
    } else if has(weapon_flags::LINE_OF_SIGHT | weapon_flags::SELF_PROPELLED) {
        3
    } else if has(weapon_flags::DROPPED) {
        4
    } else {
        return;
    };
    weapon.fire().set(handler);
}
