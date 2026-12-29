//! The table of feature types.
use super::files::find_record;
use super::tdf::{self, Key};
use super::{fatal, gaf, is_named, join, model, text_in, until_nul};
use crate::block::{block_base, feature_type, feature_types, follow, game, has, marker, type_flags};
use crate::import::{self, load_value};
use btm_abi::{BlockRef, Cursor, Feature, Gaf, LoadRef, Pod, Sequence};

const MISSING_RECORD: &[u8] = b"feature record missing: ";
/// The longest name that a type keeps.
const LONGEST_NAME: usize = 127;
/// The most of a text that is read, with its NUL.
const TEXT_SIZE: usize = 256;

/// The sequences in the order of `Feature.sequences`, and whether the type has them play once.
const SEQUENCES: [(Key, bool); 8] = [
    (Key::SeqName, false),
    (Key::SeqNameShad, false),
    (Key::SeqNameBurn, true),
    (Key::SeqNameBurnShad, true),
    (Key::SeqNameDie, true),
    (Key::SeqNameDieShad, true),
    (Key::SeqNameReclamate, true),
    (Key::SeqNameReclamateShad, true),
];

/// The flags, and what a record without the key has.
const FLAGS: [(Key, u16, i32); 11] = [
    (Key::Animating, type_flags::ANIMATING, 0),
    (Key::AnimTrans, type_flags::TRANSLUCENT, 0),
    (Key::ShadTrans, type_flags::SHADOW_TRANSLUCENT, 0),
    (Key::Flamable, type_flags::FLAMMABLE, 0),
    (Key::Geothermal, type_flags::GEOTHERMAL, 0),
    (Key::Blocking, type_flags::BLOCKING, 0),
    (Key::Reclaimable, type_flags::RECLAIMABLE, 0),
    (Key::AutoReclaimable, type_flags::AUTO_RECLAIMABLE, 1),
    (Key::Indestructible, type_flags::INDESTRUCTIBLE, 0),
    (Key::NoDisplayInfo, type_flags::NO_DISPLAY_INFO, 0),
    (Key::NoDrawUnderGray, type_flags::NO_DRAW_UNDER_GRAY, 0),
];

/// The types that are not drawn under unexplored ground, whatever their records say.
const FORTIFICATIONS: [&[u8]; 4] = [b"DragonsTeeth", b"DragonsTeeth_Core", b"Fortification", b"Fortification_Core"];

/// Room for the texts of a record.
#[repr(C)]
#[derive(Clone, Copy)]
struct Scratch {
    object: [u8; 264],
    file: [u8; 264],
    sequence: [u8; 264],
    burn_weapon: [u8; 264],
    path: [u8; 3040],
}

/// Room for a type's name and for that of one it turns into.
#[repr(C)]
#[derive(Clone, Copy)]
struct LinkScratch {
    name: [u8; 256],
    link: [u8; 768],
}

// SAFETY: bytes.
unsafe impl Pod for Scratch {}
// SAFETY: bytes.
unsafe impl Pod for LinkScratch {}

fn record_of(name: &[u8]) -> tdf::Record {
    find_record(name).unwrap_or_else(|| fatal(MISSING_RECORD, name))
}

/// Adds the type of this name to the table, and gives its number.
pub fn load_type(name: &[u8]) -> u16 {
    let record = record_of(name);
    let scratch = load_value::<Scratch>();
    let number = game().feature_count().get();
    let types = import::grow_types(follow(game().features().get()), number.wrapping_add(1));
    game().features().set(BlockRef::new(types.wrapping_sub(block_base())));
    record.text(Key::BurnWeapon, &mut scratch.burn_weapon[..TEXT_SIZE]);
    let burn_weapon = import::find_weapon(text_in(&scratch.burn_weapon));

    let feature = feature_type(number as u16);
    let mut stored_name = [0; LONGEST_NAME + 1];
    let length = name.len().min(LONGEST_NAME);
    stored_name[..length].copy_from_slice(&name[..length]);
    feature.name().set(stored_name);
    let mut description = [0; 20];
    record.text(Key::Description, &mut description);
    feature.description().set(description);
    feature.footprint().set([record.int(Key::FootprintX, 0) as i16, record.int(Key::FootprintZ, 0) as i16]);
    feature.height().set(record.int(Key::Height, 0) as u8);
    feature.spread_chance().set(record.int(Key::SpreadChance, 0) as u8);
    feature.seed_chance().set(record.int(Key::Reproduce, 0) as u8);
    feature.seed_spread().set(record.int(Key::ReproduceArea, 0) as u8);
    feature.metal().set(record.int(Key::Metal, 0) as u16 as f32);
    feature.energy().set(record.int(Key::Energy, 0) as u16 as f32);
    feature.damage().set(record.int(Key::Damage, 0) as u16);
    feature.burn_time().set(low_half(record.double(Key::SparkTime) * 30.0));

    let mut flags = 0;
    for (key, flag, default) in FLAGS {
        if record.int(key, default) & 1 != 0 {
            flags |= flag;
        }
    }
    if FORTIFICATIONS.iter().any(|fortification| fortification.eq_ignore_ascii_case(name)) {
        flags |= type_flags::NO_DRAW_UNDER_GRAY;
    }
    if record.has(Key::Object) {
        record.text(Key::Object, &mut scratch.object[..TEXT_SIZE]);
        let path = join(&mut scratch.path, [b"objects3d\\", stem(until_nul(&scratch.object)), b".3DO"]);
        feature.object().set(LoadRef::to(model::load(path)));
    } else {
        flags |= type_flags::SPRITE;
        let gaf = load_pictures(feature, number, &record, scratch);
        find_sequences(feature, gaf, &record, scratch);
    }
    feature.flags().set(flags);
    if flags & type_flags::ANIMATING != 0 {
        start(feature.anim(), feature.sequences().item(0).get());
        start(feature.shadow_anim(), feature.sequences().item(1).get());
    }
    feature.burn_weapon().set(burn_weapon.map_or(BlockRef::new(0), |weapon| BlockRef::to(weapon, block_base())));
    game().feature_count().set(number + 1);
    number as u16
}

/// The low 16 bits of a double without its fraction, 0 for one that no 64-bit integer holds.
fn low_half(value: f64) -> u16 {
    const LIMIT: f64 = 9_223_372_036_854_775_808.0;
    if value.abs() < LIMIT {
        value as i64 as u16
    } else {
        0
    }
}

/// The name of a file without its last extension.
fn stem(file: &[u8]) -> &[u8] {
    let end = file.iter().rposition(|&byte| byte == b'.').unwrap_or(file.len());
    &file[..end]
}

/// Gives a sprite type its `filename`, and the GAF: that of the first type of the same file, or else one of its own.
fn load_pictures(feature: Feature, number: i32, record: &tdf::Record, scratch: &mut Scratch) -> Option<Gaf> {
    const REUSED: [u8; 16] = *b"REUSE\0\0\0\0\0\0\0\0\0\0\0";
    let length = record.text(Key::Filename, &mut scratch.file[..TEXT_SIZE]);
    let mut filename = [0; 16];
    let length = length.min(filename.len());
    filename[..length].copy_from_slice(&scratch.file[..length]);
    let holder = (0..number as u16).map(feature_type).find(|&other| has(other, type_flags::SPRITE) && other.filename().get() == filename);
    if let Some(holder) = holder {
        feature.filename().set(REUSED);
        // SAFETY: the load gave the type null or a GAF.
        return unsafe { holder.anims().get().get() };
    }
    feature.filename().set(filename);
    let gaf = gaf::load(join(&mut scratch.path, [b"anims\\", stem(until_nul(&scratch.file)), b".GAF"]));
    feature.anims().set(gaf.map_or(LoadRef::NULL, LoadRef::to));
    gaf
}

fn find_sequences(feature: Feature, gaf: Option<Gaf>, record: &tdf::Record, scratch: &mut Scratch) {
    for (index, (key, plays_once)) in SEQUENCES.into_iter().enumerate() {
        let length = record.text(key, &mut scratch.sequence[..TEXT_SIZE]);
        let Some(gaf) = gaf.filter(|_| length > 0) else { continue };
        let Some(sequence) = gaf::find_sequence(gaf, until_nul(&scratch.sequence)) else { continue };
        if plays_once {
            sequence.loops().set(0);
        }
        feature.sequences().item(index).set(LoadRef::to(sequence));
    }
}

/// Starts a cursor, which is all zeroes, on a sequence.
fn start(cursor: Cursor, sequence: LoadRef<Sequence>) {
    // SAFETY: null, or a sequence that `find_sequences` found.
    let Some(found) = (unsafe { sequence.get() }) else { return };
    cursor.sequence().set(sequence);
    cursor.value().set(found.frames().nth(0).duration().get());
    cursor.kind().set(found.loops().get());
}

/// The number of the first type of this name, which is loaded when there is none.
pub fn find_or_load(name: &[u8]) -> u16 {
    match feature_types().position(|feature| is_named(feature.name(), name)) {
        Some(number) => number as u16,
        None => load_type(name),
    }
}

/// Gives each type the numbers of those it turns into, and loads the ones that are missing. They come last, and are linked too.
pub fn link_types() {
    let scratch = load_value::<LinkScratch>();
    let mut number = 0;
    while (number as i32) < game().feature_count().get() {
        // A copy: the table moves when it grows.
        let stored = feature_type(number).name().get();
        let name = until_nul(&stored[..LONGEST_NAME]);
        scratch.name[..name.len()].copy_from_slice(name);
        scratch.name[name.len()] = 0;
        let record = record_of(name);
        let mut link = |key| {
            if !record.has(key) {
                return marker::NONE;
            }
            record.text(key, &mut scratch.link[..TEXT_SIZE]);
            find_or_load(until_nul(&scratch.link))
        };
        let dead = link(Key::FeatureDead);
        feature_type(number).dead().set(dead);
        let reclamate = link(Key::FeatureReclamate);
        feature_type(number).reclamate().set(reclamate);
        let burnt = link(Key::FeatureBurnt);
        feature_type(number).burnt().set(burnt);
        number += 1;
    }
}
