//! The list of the fields that a match script can read (`lua/src/read_fields.h`, `specs/lua-read.md`) against the layout and
//! the sync hash: each field is where the layout has it, each field of the layout is in the list or refused there with a
//! reason, and each is the same on every machine by what its class says.
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const LIST: &str = include_str!("../../../lua/src/read_fields.h");
const LAYOUT: &str = include_str!("layout_gen.rs");
const SCHEMA: &str = include_str!("../statehash/trace_schema.json");

struct Field {
    record: String,
    name: String,
    kind: String,
    source: String,
    field: String,
    offset: u32,
    arg: u32,
    class: String,
    mark: String,
    meaning: String,
}

struct Refused {
    record: String,
    reason: String,
    names: Vec<String>,
}

/// The list's two sorts of line. A line of another sort, but for a comment, fails.
fn list() -> (Vec<Field>, Vec<Refused>) {
    let mut code = String::new();
    let mut rest = LIST;
    while let Some(i) = rest.find("/*") {
        code += &rest[..i];
        rest = &rest[i + rest[i..].find("*/").expect("a comment ends") + 2..];
    }
    code += rest;
    let (mut fields, mut refused) = (Vec::new(), Vec::new());
    let mut lines = code.lines().map(str::trim).filter(|l| !l.is_empty());
    while let Some(line) = lines.next() {
        let mut entry = line.to_string();
        while !entry.ends_with("\")") {
            entry += lines.next().unwrap_or_else(|| panic!("no end: {line}"));
        }
        let inside = &entry[entry.find('(').expect("an entry") + 1..entry.len() - 1];
        let texts: Vec<&str> = inside.split('"').collect();
        if entry.starts_with("REFUSED(") {
            refused.push(Refused {
                record: texts[0].trim_end_matches([',', ' ']).to_string(),
                reason: texts[1].to_string(),
                names: texts[3..].iter().step_by(2).flat_map(|t| t.split_whitespace()).map(str::to_string).collect(),
            });
        } else {
            assert!(entry.starts_with("F(") && texts.len() == 3, "{entry}");
            let p: Vec<&str> = texts[0].split(',').map(str::trim).collect();
            assert_eq!(p.len(), 9, "{entry}");
            let (source, field) = p[3].split_once('.').expect(&entry);
            fields.push(Field {
                record: p[0].into(),
                name: p[1].into(),
                kind: p[2].into(),
                source: source.into(),
                field: field.into(),
                offset: p[4].parse().expect(&entry),
                arg: p[5].parse().expect(&entry),
                class: p[6].into(),
                mark: p[7].into(),
                meaning: texts[1].into(),
            });
        }
    }
    (fields, refused)
}

/// Each record of the layout: its fields' offsets and sizes, a bit of a word having no size.
fn layout() -> BTreeMap<String, BTreeMap<String, (u32, Option<u32>)>> {
    let mut records = BTreeMap::new();
    let mut record = String::new();
    for line in LAYOUT.lines() {
        if let Some(name) = line.strip_prefix("pub mod ").and_then(|l| l.strip_suffix(" {")) {
            record = name.to_string();
            records.insert(record.clone(), BTreeMap::new());
        } else if let Some((name, value)) = line.trim().strip_prefix("pub const ").and_then(|l| l.split_once(": u32 = ")) {
            let value = value.trim_end_matches(';').parse().expect(line);
            let fields: &mut BTreeMap<String, (u32, Option<u32>)> = records.get_mut(&record).expect(line);
            match name.strip_suffix("_SZ") {
                Some(of) => fields.get_mut(of).expect(line).1 = Some(value),
                None if name == "SIZE" => {}
                None => drop(fields.insert(name.to_string(), (value, None))),
            }
        }
    }
    records
}

/// The bytes that a kind reads from its offset on; none for a bit or a few of a word.
fn width(f: &Field) -> Option<u32> {
    Some(match f.kind.as_str() {
        "U8" | "YES8" | "PLAYER" | "PIECE" | "INFO" | "ORDER_NAME" | "FEATURE_BURNS" => 1,
        "U16" | "I16" | "UNITID" | "TYPE" | "FEATURE" | "SLOT_UNIT" | "SLOT_PLACE" | "CELL_FEATURE" | "PLACE" | "FEATURE_DAMAGE" => 2,
        "I32" | "F32" | "FIX" | "YESF" | "UNIT" | "TYPES" | "WEAPON" | "ARM" | "MOTION" | "ORDER_TYPE" | "ORDER_COUNT" | "CELL_UNITS" => 4,
        "F64" => 8,
        "TEXT" => f.arg,
        "PLAYERS" => 10,
        "FLAG" | "BITS2" | "BITS3" | "AIR" | "FEATURE_OWNER" => return None,
        k => panic!("{}.{}: no kind {k}", f.record, f.name),
    })
}

/// The bits of the word that a field without a width reads, counted from the word's first.
fn bits(f: &Field) -> std::ops::Range<u32> {
    let n = match f.kind.as_str() {
        "FLAG" => 1,
        "BITS3" => 3,
        "FEATURE_OWNER" => 4,
        _ => 2,
    };
    f.arg..f.arg + n
}

#[test]
fn every_field_is_where_the_layout_has_it() {
    let layout = layout();
    let mut names = BTreeSet::new();
    for f in list().0 {
        let what = format!("{}.{} ({}.{})", f.record, f.name, f.source, f.field);
        assert!(names.insert((f.record.clone(), f.name.clone())), "{what} is there twice");
        assert!(f.name.chars().all(|c| c.is_ascii_alphanumeric()) && f.name.starts_with(|c: char| c.is_ascii_lowercase()), "{what}: the name");
        assert!(!f.meaning.is_empty() && ["sure", "trial"].contains(&f.mark.as_str()), "{what}: its meaning and its mark");
        let (at, size) = *layout.get(&f.source).and_then(|r| r.get(&f.field)).unwrap_or_else(|| panic!("{what}: not in the layout"));
        match (width(&f), size) {
            // one of a few numbers of a kind, such as the x of a place, or the whole field
            (Some(w), Some(size)) => {
                let few = matches!(f.kind.as_str(), "FIX" | "MOTION" | "ARM") && size == 12
                    || matches!(f.kind.as_str(), "I16" | "U16") && (size == 6 || ["cell", "footprint"].contains(&f.field.as_str()))
                    || f.kind == "PLAYERS" && size == 11;
                assert!(w == size || few, "{what} reads {w} bytes of {size}");
                assert!(f.offset >= at && f.offset + w <= at + size && (f.offset - at) % w == 0, "{what} is at {at}, not {}", f.offset);
            }
            // a bit of a word by the word's name, or by the bit's own, whose offset is that of its byte
            (None, Some(size)) => assert!(f.offset == at && bits(&f).end <= 8 * size, "{what} is at {at}"),
            (None, None) => assert_eq!(f.offset + f.arg / 8, at, "{what}"),
            (Some(w), None) => panic!("{what} reads {w} bytes of a bit"),
        }
        // read.c reads the bits from one byte
        if width(&f).is_none() {
            assert_eq!(bits(&f).start / 8, (bits(&f).end - 1) / 8, "{what} is in two bytes");
        }
    }
    assert!(names.len() > 300, "{} fields", names.len());
}

/// What is wrong with how the list sorts the layout's fields: each must be read or refused, and once.
fn unsorted(layout: &BTreeMap<String, BTreeMap<String, (u32, Option<u32>)>>) -> Vec<String> {
    let (fields, refused) = list();
    let records: BTreeSet<&String> = fields.iter().map(|f| &f.source).chain(refused.iter().map(|r| &r.record)).collect();
    let mut wrong = Vec::new();
    for record in records {
        let read: BTreeSet<&str> = fields.iter().filter(|f| f.source == *record).map(|f| f.field.as_str()).collect();
        let mut no = BTreeSet::new();
        for r in refused.iter().filter(|r| r.record == *record) {
            assert!(!r.reason.is_empty(), "{record}: a refusal has no reason");
            for n in &r.names {
                if !no.insert(n.as_str()) {
                    wrong.push(format!("{record}.{n} is refused twice"));
                }
                if read.contains(n.as_str()) {
                    wrong.push(format!("{record}.{n} is read and refused"));
                }
                if !layout[record].contains_key(n) {
                    wrong.push(format!("{record}.{n} is refused and not in the layout"));
                }
            }
        }
        for n in layout[record].keys().filter(|n| !n.starts_with("pad_") && !n.starts_with("unknown_")) {
            if !read.contains(n.as_str()) && !no.contains(n.as_str()) {
                wrong.push(format!("{record}.{n} is neither read nor refused: add it to lua/src/read_fields.h"));
            }
        }
    }
    wrong
}

/// A field that a new layout brings must be put in the list, or refused there with a reason.
#[test]
fn every_field_of_the_layout_is_read_or_refused() {
    let mut layout = layout();
    let wrong = unsorted(&layout);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    layout.get_mut("Unit").unwrap().insert("brandNew".into(), (0, Some(4)));
    assert_eq!(unsorted(&layout), ["Unit.brandNew is neither read nor refused: add it to lua/src/read_fields.h"]);
}

/// The bits of byte `at` of a record that the sync hash takes in, by the plan of the hash's table.
fn hashed(plan: &Value, at: u32) -> u32 {
    let mut found = 0;
    for e in plan.as_array().expect("a plan") {
        let n = |k: &str| e[k].as_u64().map(|v| v as u32);
        let (from, size) = (n("offset").unwrap(), n("size").unwrap());
        if (from..from + size).contains(&at) {
            found |= n("mask").unwrap_or(u32::MAX) >> (8 * (at - from).min(3)) & 0xff;
        }
    }
    found
}

/// The class `hash` is for what the sync hash takes in on every machine: core/src/statehash.rs hashes by the plans of its
/// schema, and core/src/play/lockstep.rs masks what is this machine's own.
#[test]
fn a_hashed_field_is_in_the_sync_hash() {
    let schema: Value = serde_json::from_str(SCHEMA).unwrap();
    let plan = |t: &str| schema["tables"][t]["plan"].clone();
    let game = Value::Array([&schema["game_scalars"], &schema["wind"]].iter().flat_map(|v| v.as_array().unwrap().clone()).collect());
    let mut checked = 0;
    for f in list().0.iter().filter(|f| f.class == "hash") {
        // the tables that take the record in; a spot is of one of two
        let (tables, joined): (Vec<Value>, bool) = match f.source.as_str() {
            "Unit" | "UnitWeaponSlot" => (vec![plan("Unit")], false),
            "UnitMotion" | "Projectile" | "Player" => (vec![plan(&f.source)], false),
            "Order" => (vec![plan("Order"), plan("OrderPosY")], true),
            "Spot" => (vec![plan("SpotAnim"), plan("SpotObject")], false),
            "ModelPiece" => (vec![plan("PieceTransform")], false),
            "Game" => (vec![game.clone()], false),
            "Cell" => (vec![], false),
            r => panic!("{}.{}: the hash takes in no {r}", f.record, f.name),
        };
        let bases: &[u32] = if f.source == "UnitWeaponSlot" { &[4, 32, 60] } else { &[0] };
        let first = if width(f).is_some() { 0 } else { bits(f).start / 8 };
        for base in bases {
            for k in first..first + width(f).unwrap_or(1) {
                let at = base + f.offset + k;
                let mut wanted = match width(f) {
                    Some(_) => 0xff,
                    None => bits(f).fold(0, |m, b| m | 1 << (b % 8)),
                };
                if f.kind == "YESF" && k == 3 {
                    wanted = 0x7f;
                }
                let own = match (f.source.as_str(), at) {
                    ("Unit", 273) => 0x07,
                    ("Player", 248..=251) | ("Game", 10818 | 10819) => 0xff,
                    _ => 0,
                };
                let got = match f.source.as_str() {
                    // every cell's bytes but two bits of the last, and the tick by itself
                    "Cell" => if at == 12 { 0xff & !0x84 } else { 0xff },
                    "Game" if (232007..232011).contains(&at) => 0xff,
                    _ if joined => tables.iter().fold(0, |m, t| m | hashed(t, at)),
                    _ => tables.iter().fold(0xff, |m, t| m & hashed(t, at)),
                };
                assert_eq!(wanted & !(got & !own), 0, "{}.{}: the hash leaves out bits of byte {at} of {}", f.record, f.name, f.source);
            }
        }
        checked += 1;
    }
    assert!(checked > 100, "{checked} fields");
}

/// The class `load` is for the records that the load alone writes, and for the numbers of the match that it sets. The class
/// `sim` is for these fields and no other: a new one is argued for in specs/lua-read.md, section 5.
#[test]
fn the_other_classes_are_for_what_they_say() {
    let mut sim = BTreeSet::new();
    for f in &list().0 {
        let what = format!("{}.{}", f.record, f.name);
        match f.class.as_str() {
            "hash" => {}
            "load" => assert!(
                ["UnitDef", "WeaponDef", "Feature", "PlayerInfo"].contains(&f.source.as_str())
                    || f.source == "Game"
                        && ["width", "height", "gravity", "tidal", "poolCount", "unitsPerPlayer", "unitDefCount", "featureCount", "difficulty", "commanderDeath"]
                            .contains(&f.field.as_str()),
                "{what}: {}.{} is not known to be the load's alone",
                f.source,
                f.field
            ),
            "sim" => drop(sim.insert(what)),
            c => panic!("{what}: no class {c}"),
        }
    }
    let known = "cell.firstUnit game.playableX game.playableZ game.seaLevel game.shots order.count order.created order.kind order.name order.state order.type \
         shot.endTick shot.fireTick shot.heading shot.pitch shot.speed shot.startX shot.startY shot.startZ shot.target shot.velocityX shot.velocityY \
         shot.velocityZ slot.heading slot.pitch slot.reload";
    assert_eq!(sim.iter().map(String::as_str).collect::<Vec<_>>(), known.split_whitespace().collect::<Vec<_>>());
}
