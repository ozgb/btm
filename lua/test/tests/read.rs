//! Read and Feature (specs/lua-read.md), over records written into the fake block by kit:layout.json's offsets.

mod common;
use common::*;

const FIELDS: &str = include_str!("../../src/read_fields.h");
const NEAR_UNITS: &str = include_str!("../../../mods/examples/near-units/main.lua");

fn one() -> Vec<ModSpec> {
    vec![ModSpec::new("a", 4 * MIB).store(65536)]
}

/// Block offsets of the records the tests write.
const CELLS: u32 = 0x30_0000;
const SQUARES: u32 = 0x34_0000;
const DEFS: u32 = 0x35_0000;
const FEATURES: u32 = 0x36_0000;
const SPOTS: u32 = 0x37_0000;
const SHOTS: u32 = 0x38_0000;
const MOTION: u32 = 0x39_0000;
const ORDERS: u32 = 0x3a_0000;
const MODEL: u32 = 0x3b_0000;
const TEXTS: u32 = 0x3c_0000;
const INFO: u32 = 0x3d_0000;
const BUILDS: u32 = 0x3e_0000;
const UNITS: u32 = 0x20_0000;
/// The map is 24 by 16 cells, so 3 by 2 squares of the unit grid.
const WIDTH: u32 = 24;
const HEIGHT: u32 = 16;

fn put<R: Runtime>(t: &mut T<R>, at: u32, bytes: impl AsRef<[u8]>) {
    t.l.rt.write(at, bytes.as_ref());
}
fn put32<R: Runtime>(t: &mut T<R>, at: u32, v: u32) {
    put(t, at, v.to_le_bytes());
}
fn put16<R: Runtime>(t: &mut T<R>, at: u32, v: i32) {
    put(t, at, (v as u16).to_le_bytes());
}
fn putf<R: Runtime>(t: &mut T<R>, at: u32, v: f32) {
    put(t, at, v.to_le_bytes());
}
/// A number with 16 bits of fraction.
fn fixed<R: Runtime>(t: &mut T<R>, at: u32, v: f64) {
    put(t, at, ((v * 65536.0) as i32).to_le_bytes());
}
fn unit_ref(k: u32) -> u32 {
    UNITS + UNIT_SIZE * k
}
fn unit(k: u32) -> u32 {
    BLOCK_BASE + unit_ref(k)
}
fn cell(cx: u32, cz: u32) -> u32 {
    BLOCK_BASE + CELLS + 13 * (cz * WIDTH + cx)
}
fn weapon_ref(i: u32) -> u32 {
    GAME + 11507 + 277 * i - BLOCK_BASE
}

/// A map of ground at 40, three unit types, two feature types and the tables, all else 0.
fn world<R: Runtime>(t: &mut T<R>) {
    for (at, v) in [
        (82483, WIDTH), (82487, HEIGHT), (82567, CELLS), (82591, SQUARES), (82595, 3), (82599, 2), (82831, 3), (82843, DEFS), (82515, 2),
        (82543, FEATURES), (82443, SPOTS), (82423, SHOTS), (82419, 0), (232007, 77),
    ] {
        put32(t, GAME + at, v);
    }
    for i in 0..WIDTH * HEIGHT {
        put(t, BLOCK_BASE + CELLS + 13 * i, [0, 0, 0, 0, 40, 40, 40, 3, 0xff, 0xff, 0, 0, 10 << 3]);
    }
    put(t, BLOCK_BASE + DEFS + 585 + 32, "ARMCOM\0");
    put(t, BLOCK_BASE + DEFS + 2 * 585 + 32, "CORCOM\0");
    put(t, BLOCK_BASE + FEATURES, "Tree\0");
    put(t, BLOCK_BASE + FEATURES + 256, "Wreck01\0");
    for i in 0..3 {
        put(t, GAME + 7011 + 331 * i, 1u32.to_le_bytes());
    }
}

fn error<R: Runtime>(t: &mut T<R>, call: &str) -> String {
    let e = t.probe(0, &format!("return select(2, pcall(function() return {call} end))"));
    e.split_once(": ").map_or(e.clone(), |x| x.1.to_string())
}

fn units<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    world(&mut t);
    t.l.set_unit(2, 1, 1 << 28 | 1 << 31 | 2 << 18 | 1 << 20 | 1 << 11 | 2);
    let u = unit(2);
    fixed(&mut t, u + 106, 100.5);
    fixed(&mut t, u + 110, -3.25);
    fixed(&mut t, u + 114, 64.0);
    put16(&mut t, u + 102, 0xc000);
    put16(&mut t, u + 104, -7);
    put16(&mut t, u + 264, -5);
    put16(&mut t, u + 184, 40000);
    put(&mut t, u + 255, [1]);
    putf(&mut t, u + 260, 0.25);
    put(&mut t, u + 270, [0b1010]);
    put(&mut t, u + 271, [0b100]);
    put(&mut t, u + 249, [255]);
    put(&mut t, u + 244, [10]);
    assert_eq!(t.probe(0, "return Read.unit(2, 'type', 'owner', 'x', 'y', 'z')"), "1 1 100.5 -3.25 64.0");
    assert_eq!(t.probe(0, "return Read.unit(2, 'heading', 'pitch', 'health', 'kills', 'building', 'buildLeft')"), "49152 -7 -5 40000 true 0.25");
    assert_eq!(
        t.probe(0, "return Read.unit(2, 'alive', 'dying', 'structure', 'armed', 'flying', 'cloakOrder', 'moveOrder', 'fireOrder')"),
        "true false false true true true 2 1"
    );
    assert_eq!(t.probe(0, "return Read.unit(2, 'active', 'armored', 'cloaked', 'working', 'yardOpen')"), "false true false true true");
    assert_eq!(t.probe(0, "return Read.unit(2, 'carrierPiece', 'attackerOwner')"), "nil nil", "255 and 10 stand for none");
    // a unit that can't move has no speed, and one that can has its motion's
    assert_eq!(t.probe(0, "return Read.unit(2, 'speed', 'velocityX')"), "nil nil");
    put32(&mut t, u, MOTION);
    fixed(&mut t, BLOCK_BASE + MOTION + 32, 1.5);
    fixed(&mut t, BLOCK_BASE + MOTION + 8, -0.75);
    assert_eq!(t.probe(0, "return Read.unit(2, 'speed', 'velocityX', 'velocityZ')"), "1.5 -0.75 0.0");
    // a unit is its number, and a reference to an empty slot or to something else is nil
    t.l.set_unit(9, 2, 1);
    put32(&mut t, u + 240, unit_ref(9));
    put32(&mut t, u + 134, unit_ref(8));
    put32(&mut t, u + 138, unit_ref(9) + 4);
    assert_eq!(t.probe(0, "return Read.unit(2, 'attacker', 'carrier', 'cargo', 'nextUnit')"), "9 nil nil nil");
    // the values agree with the functions that read the same
    assert_eq!(t.probe(0, "return Read.unit(2, 'type') == Unit.type(2), Read.unit(2, 'owner') == Unit.player(2), Read.unit(2, 'heading') == Unit.heading(2)"), "true true true");
}
both!(a_unit_by_its_fields, one(), units);

fn wrong<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    world(&mut t);
    t.l.set_unit(2, 1, 1);
    // an empty slot gives nil for each field, and a wrong name is an error there too
    assert_eq!(t.probe(0, "return Read.unit(3, 'x', 'health'), Read.unit(0, 'x')"), "nil nil");
    for (call, message) in [
        ("Read.unit(2, 'helth')", "Read.unit: no field 'helth'"),
        ("Read.unit(3, 'helth')", "Read.unit: no field 'helth'"),
        ("Read.unit(2, 'x', 'maxSpeed')", "Read.unit: no field 'maxSpeed'"),
        ("Read.unit(2, 'type\\0x')", "Read.unit: no field 'type'"),
        ("Read.unit(2)", "Read.unit: a field's name expected"),
        ("Read.unit(2, 7)", "Read.unit: a field's name expected, got number"),
        ("Read.unit(300, 'x')", "Read.unit: no unit 300"),
        ("Read.unit(-1, 'x')", "Read.unit: no unit -1"),
        ("Read.unit(1 << 40, 'x')", "Read.unit: no unit 1099511627776"),
        ("Read.unit('2', 'x')", "bad argument #1 to 'unit' (integer expected)"),
        ("Read.unitType(3, 'name')", "Read.unitType: no unit type 3"),
        ("Read.weapon(256, 'name')", "Read.weapon: no weapon 256"),
        ("Read.player(10, 'metal')", "Read.player: no player 10"),
        ("Read.slot(2, 3, 'weapon')", "Read.slot: no weapon slot 3"),
        ("Read.order(2, 0, 'kind')", "Read.order: no order 0"),
        ("Read.shot(300, 'x')", "Read.shot: no shot 300"),
        ("Read.cell(24, 0, 'metal')", "Read.cell: no cell 24, 0"),
        ("Read.cell(0, -1, 'metal')", "Read.cell: no cell 0, -1"),
        ("Read.feature(0, 16, 'type')", "Read.feature: no cell 0, 16"),
        ("Read.featureType(2, 'name')", "Read.featureType: no feature type 2"),
        ("Read.units('x')", "Read.units: a list of fields' names expected"),
        ("Read.units({'x', 'speeed'})", "Read.units: no field 'speeed'"),
        ("Read.units({'x', 5})", "Read.units: a field's name expected, got number"),
        ("Read.units({}, 10)", "Read.units: no player 10"),
        ("Read.features(0, 0, 1, 1, 2)", "Read.features: no feature type 2"),
        // what differs between machines has no name
        ("Read.unit(2, 'selected')", "Read.unit: no field 'selected'"),
        ("Read.unit(2, 'flags')", "Read.unit: no field 'flags'"),
        ("Read.game('localPlayer')", "Read.game: no field 'localPlayer'"),
        ("Read.game('playerIndex')", "Read.game: no field 'playerIndex'"),
    ] {
        assert_eq!(error(&mut t, call), message, "{call}");
    }
}
both!(what_is_wrong_is_named, one(), wrong);

fn slots_orders_shots<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    world(&mut t);
    t.l.set_unit(2, 1, 1);
    t.l.set_unit(9, 2, 1);
    let s = unit(2) + 4 + 28;
    put32(&mut t, s + 12, weapon_ref(16));
    put16(&mut t, s + 20, 65535);
    put(&mut t, s + 26, [4, 2]);
    put16(&mut t, s, 9);
    put16(&mut t, s + 2, -32768);
    let slot = "return Read.slot(2, 1, 'weapon', 'reload', 'stockpile', 'target', 'targetX', 'targetZ')";
    assert_eq!(t.probe(0, slot), "16 65535 4 9 nil nil");
    put16(&mut t, s, 0);
    assert_eq!(t.probe(0, slot), "16 65535 4 nil nil nil", "no target");
    put16(&mut t, s + 2, -20);
    assert_eq!(t.probe(0, slot), "16 65535 4 nil 0.0 -20.0", "a place");
    assert_eq!(t.probe(0, "return Read.slot(2, 0, 'weapon'), Read.slot(3, 1, 'weapon')"), "nil nil");

    // three orders: a move, a factory's build order and an attack
    let names: Vec<&str> = (0..68).map(|k| match k { 6 => "Attack_Chase", 12 => "BuildingBuild", 26 => "Move_Ground", _ => "" }).collect();
    put32(&mut t, SIM + 652 + 4, TEXTS);
    put32(&mut t, SIM + 652 + 8, TEXTS + 68 * 25);
    for (k, n) in names.iter().enumerate() {
        let at = BLOCK_BASE + TEXTS + 0x1000 + 32 * k as u32;
        put(&mut t, at, format!("{n}\0"));
        put32(&mut t, BLOCK_BASE + TEXTS + 25 * k as u32 + 21, at);
    }
    put32(&mut t, unit(2) + 92, ORDERS);
    for (i, kind) in [(0u32, 26u8), (1, 12), (2, 6)] {
        let o = BLOCK_BASE + ORDERS + 86 * i;
        put(&mut t, o + 4, [kind, 1]);
        fixed(&mut t, o + 34, 10.5 * i as f64);
        put32(&mut t, o + 54, 2);
        put32(&mut t, o + 58, 5);
        put32(&mut t, o + 74, if i < 2 { ORDERS + 86 * (i + 1) } else { 0 });
    }
    put32(&mut t, BLOCK_BASE + ORDERS + 86 * 2 + 22, unit_ref(9));
    let order = |n: u32| format!("return Read.order(2, {n}, 'kind', 'name', 'type', 'count', 'target', 'x', 'state')");
    assert_eq!(t.probe(0, &order(1)), "26 Move_Ground nil nil nil 0.0 1");
    assert_eq!(t.probe(0, &order(2)), "12 BuildingBuild 2 5 nil 10.5 1");
    assert_eq!(t.probe(0, &order(3)), "6 Attack_Chase nil nil 9 21.0 1");
    assert_eq!(t.probe(0, &order(4)), "nil nil nil nil nil nil nil", "past the end");
    assert_eq!(t.probe(0, "return Read.order(9, 1, 'kind')"), "nil");

    // three shots, the second over
    put32(&mut t, GAME + 82419, 3);
    for i in 0..3 {
        let p = BLOCK_BASE + SHOTS + 107 * i;
        put32(&mut t, p, weapon_ref(i));
        fixed(&mut t, p + 4, 8.25 + i as f64);
        fixed(&mut t, p + 58, 20.0);
        put(&mut t, p + 102, [i as u8]);
        put32(&mut t, p + 78, unit_ref(9));
        put16(&mut t, p + 105, if i == 1 { 2 } else { 0 });
    }
    assert_eq!(t.probe(0, "return Read.shot(0, 'weapon', 'owner', 'x', 'speed', 'target', 'attacker')"), "0 0 8.25 20.0 9 nil");
    assert_eq!(t.probe(0, "return Read.shot(1, 'weapon'), Read.shot(3, 'weapon'), Read.shot(299, 'weapon')"), "nil nil nil");
    assert_eq!(
        t.probe(0, "local n, w, a = Read.shots({'weapon', 'attacker'}) return table.concat(n, ','), table.concat(w, ','), #a, a[1]"),
        "0,2 0,2 2 false"
    );
}
both!(slots_orders_and_shots, one(), slots_orders_shots);

fn definitions<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    world(&mut t);
    let d = BLOCK_BASE + DEFS + 585;
    put(&mut t, d, "Commander\0");
    fixed(&mut t, d + 402, 1.25);
    put32(&mut t, d + 506, 3000);
    putf(&mut t, d + 390, 2500.0);
    put16(&mut t, d + 514, 40000);
    put32(&mut t, d + 577, 1 << 6 | 2);
    put32(&mut t, d + 581, 1 << 18 | 5 << 20);
    put32(&mut t, d + 494, weapon_ref(0));
    put32(&mut t, d + 498, weapon_ref(255));
    put16(&mut t, d + 444, 1);
    put32(&mut t, d + 338, 2);
    put32(&mut t, d + 342, BUILDS);
    put(&mut t, BLOCK_BASE + BUILDS, [2, 0, 1, 0, 9, 9]);
    assert_eq!(
        t.probe(0, "return Read.unitType(1, 'name', 'unitname', 'maxSpeed', 'health', 'energy', 'sight', 'builder', 'commander', 'flying')"),
        "Commander ARMCOM 1.25 3000 2500.0 40000 true true false"
    );
    assert_eq!(t.probe(0, "return Read.unitType(1, 'moveOrder', 'fireOrder', 'selfDestructTime', 'weapon1', 'weapon2', 'corpse')"), "2 0 5 nil 255 1");
    assert_eq!(t.probe(0, "return table.concat(Read.unitType(1, 'builds'), ','), #Read.unitType(2, 'builds'), Read.unitType(0, 'name')"), "2,1 0 nil");

    let w = GAME + 11507 + 277 * 255;
    put(&mut t, w, "A_NAME_OF_THIRTY_TWO_CHARACTERS_");
    put32(&mut t, w + 220, 700);
    fixed(&mut t, w + 104, 10.5);
    put32(&mut t, w + 273, 1 << 7 | 1 << 29);
    assert_eq!(
        t.probe(0, "return Read.weapon(255, 'name', 'range', 'speed', 'paralyzer', 'targetable', 'interceptor')"),
        "A_NAME_OF_THIRTY_TWO_CHARACTERS_ 700 10.5 true true false"
    );
    assert_eq!(t.probe(0, "return Read.weapon(7, 'name', 'range')"), "nil nil", "an ID with no weapon");

    let p = GAME + 7011 + 331;
    put(&mut t, p + 43, "Ann\0");
    putf(&mut t, p + 144, 25.5);
    put(&mut t, p + 188, 1e10f64.to_le_bytes());
    put32(&mut t, p + 39, INFO);
    put(&mut t, BLOCK_BASE + INFO + 149, [1, 9]);
    put(&mut t, p + 264, [0, 1, 7]);
    put(&mut t, p + 115, [2]);
    assert_eq!(
        t.probe(0, "return Read.player(1, 'name', 'energyIncome', 'energyUsed', 'side', 'color', 'controller')"),
        "Ann 25.5 10000000000.0 1 9 2"
    );
    assert_eq!(t.probe(0, "local a = Read.player(1, 'allied') return a[0], a[1], a[2], a[3], a[9], a[10]"), "false true true false false nil");
    assert_eq!(t.probe(0, "return Read.player(0, 'side'), Read.player(3, 'metal')"), "nil nil", "no info record, and no such player");

    put(&mut t, GAME + 82559, [50]);
    putf(&mut t, GAME + 229086, 0.5);
    fixed(&mut t, GAME + 82531, 0.125);
    put16(&mut t, GAME + 82769, POOL as i32);
    assert_eq!(
        t.probe(0, "return Read.game('tick', 'cellsX', 'cellsZ', 'seaLevel', 'windStrength', 'gravity', 'unitSlots', 'unitTypes')"),
        "77 24 16 50 0.5 0.125 300 3"
    );
}
both!(types_weapons_players_and_the_match, one(), definitions);

fn map<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    world(&mut t);
    // a feature of 2 by 3 cells at (4, 5), and one of one cell with a spot at (9, 1)
    let f = BLOCK_BASE + FEATURES;
    put16(&mut t, f + 148, 2);
    put16(&mut t, f + 150, 3);
    put16(&mut t, f + 256 + 148, 1);
    put16(&mut t, f + 256 + 150, 1);
    putf(&mut t, f + 256 + 240, 12.5);
    put16(&mut t, f + 256 + 244, 0xffff);
    put16(&mut t, f + 256 + 254, 1 << 7 | 1 << 6);
    for z in 0..3u8 {
        for x in 0..2u8 {
            let c = cell(4 + x as u32, 5 + z as u32);
            put16(&mut t, c + 8, if x + z == 0 { 0 } else { 0xfffe });
            put(&mut t, c + 10, if x + z == 0 { [77, 0] } else { [z, x] });
        }
    }
    put16(&mut t, cell(9, 1) + 8, 1);
    put16(&mut t, cell(9, 1) + 10, 300);
    put(&mut t, cell(9, 1) + 12, [1 | 3 << 3]);
    let spot = BLOCK_BASE + SPOTS + 48 * 300;
    put16(&mut t, spot + 38, 5);
    put(&mut t, spot + 47, [1]);
    put16(&mut t, cell(0, 0) + 8, 0xfffd);
    t.l.set_unit(3, 1, 1);
    put16(&mut t, cell(4, 5), 3);
    put16(&mut t, cell(4, 5) + 2, 5);
    assert_eq!(t.probe(0, "return Read.cell(4, 5, 'height', 'metal', 'unit', 'airUnit', 'feature')"), "40 3 3 nil 0", "the unit in the air is gone");
    assert_eq!(t.probe(0, "return Read.cell(5, 7, 'feature'), Read.cell(6, 7, 'feature'), Read.cell(0, 0, 'feature')"), "0 nil nil");
    let feature = |cx: u32, cz: u32| format!("return Read.feature({cx}, {cz}, 'type', 'cx', 'cz', 'x', 'y', 'z', 'owner', 'damage', 'burning')");
    assert_eq!(t.probe(0, &feature(5, 7)), "0 4 5 80.0 40.0 104.0 nil 77 false", "any cell of it");
    assert_eq!(t.probe(0, &feature(9, 1)), "1 9 1 152.0 40.0 24.0 3 5 true", "with a spot");
    assert_eq!(t.probe(0, &feature(0, 1)), "nil nil nil nil nil nil nil nil nil");
    let sprite = f + 256 + 254;
    put16(&mut t, sprite, 1);
    assert_eq!(t.probe(0, "return Read.feature(9, 1, 'damage')"), "nil", "a sprite's spot keeps no damage");
    put16(&mut t, sprite, 1 << 7 | 1 << 6);
    let list = |args: &str| format!("local cx, cz, types = Read.features({args}) return table.concat(cx, ',') .. ' ' .. table.concat(cz, ',') .. ' ' .. table.concat(types, ',')");
    assert_eq!(t.probe(0, &list("0, 0, 23, 15")), "9,4 1,5 1,0", "row by row");
    assert_eq!(t.probe(0, &list("-100, -100, 1 << 40, 1 << 40")), "9,4 1,5 1,0", "cut to the map");
    assert_eq!(t.probe(0, &list("0, 0, 23, 15, 1")), "9 1 1");
    assert_eq!(t.probe(0, &list("5, 6, 5, 7")), "  ", "only its first cell counts");
    assert_eq!(t.probe(0, &list("9, 1, 8, 1")), "  ");
    assert_eq!(t.probe(0, &list("-5, -5, -1, -1")), "  ");
    assert_eq!(t.probe(0, &list("30, 30, 40, 40")), "  ");
    assert_eq!(t.probe(0, "return Read.featureType(1, 'name', 'metal', 'reclaimable', 'blocking', 'geothermal', 'dead')"), "Wreck01 12.5 true true false nil");
    assert_eq!(t.probe(0, "return Feature.find('WRECK01'), Feature.find('Wreck'), Feature.find(''), Feature.name(0), Feature.name(2), Feature.name(-1)"), "1 nil nil Tree nil nil");
    assert_eq!(error(&mut t, "Feature.find(1)"), "bad argument #1 to 'find' (string expected, got number)");
}
both!(cells_and_features, one(), map);

fn pieces<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    world(&mut t);
    t.l.set_unit(2, 1, 1);
    assert_eq!(t.probe(0, "return Read.piece(2, 0, 'moveX'), Read.piece(2, 'base', 'moveX')"), "nil nil", "no model");
    put32(&mut t, unit(2) + 158, MODEL);
    put32(&mut t, BLOCK_BASE + MODEL, 2);
    for (i, name) in ["base", "Turret"].iter().enumerate() {
        let (p, node) = (BLOCK_BASE + MODEL + 34 + 54 * i as u32, BLOCK_BASE + MODEL + 0x1000 + 52 * i as u32);
        let text = BLOCK_BASE + MODEL + 0x2000 + 32 * i as u32;
        put32(&mut t, p, node);
        put32(&mut t, node + 28, text);
        put(&mut t, text, format!("{name}\0"));
        fixed(&mut t, p + 8, 2.5 * i as f64);
        put16(&mut t, p + 18, -300 * i as i32);
        put16(&mut t, p + 40, i as i32);
    }
    let fields = "'moveX', 'moveY', 'turnY', 'visible'";
    assert_eq!(t.probe(0, &format!("return Read.piece(2, 1, {fields})")), "0.0 2.5 -300 true");
    assert_eq!(t.probe(0, &format!("return Read.piece(2, 'TURRET', {fields})")), "0.0 2.5 -300 true");
    assert_eq!(t.probe(0, &format!("return Read.piece(2, 'turre', {fields})")), "nil nil nil nil", "no such piece");
    assert_eq!(error(&mut t, "Read.piece(2, 2, 'moveX')"), "Read.piece: no piece 2");
    assert_eq!(error(&mut t, "Read.piece(2, -1, 'moveX')"), "Read.piece: no piece -1");
    assert_eq!(t.probe(0, "return Read.piece(3, 5, 'moveX')"), "nil", "an empty slot");
}
both!(pieces_by_number_and_name, one(), pieces);

fn many<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    world(&mut t);
    for k in [2u32, 5, 9] {
        t.l.set_unit(k, (k % 3 + 1) as u16, 1);
        put(&mut t, unit(k) + 255, [(k % 2) as u8]);
        fixed(&mut t, unit(k) + 106, k as f64 + 0.5);
    }
    put32(&mut t, unit(9) + 240, unit_ref(2));
    let show = "local r = table.pack(Read.units({'x', 'owner', 'attacker'} PLAYER)) local s = {} for i = 1, r.n do local l = {} for j, v in ipairs(r[i]) do l[j] = tostring(v) end s[i] = table.concat(l, ',') end return table.concat(s, ' ')";
    assert_eq!(t.probe(0, &show.replace("PLAYER", "")), "2,5,9 2.5,5.5,9.5 0,1,1 false,false,2");
    assert_eq!(t.probe(0, &show.replace("PLAYER", ", 1")), "5,9 5.5,9.5 1,1 false,2");
    assert_eq!(t.probe(0, &show.replace("PLAYER", ", 7")), "   ");
    assert_eq!(t.probe(0, "return #Read.units({}), select('#', Read.units({}))"), "3 1");
    assert_eq!(error(&mut t, "Read.units((function() local t = {} for i = 1, 65 do t[i] = 'x' end return t end)())"), "Read.units: more than 64 fields");
}
both!(many_units_in_one_call, one(), many);

/// Every name of the list is one its function takes, over a world where each record is there, and gives a value for none
/// that errs.
fn every_field<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    world(&mut t);
    t.l.set_unit(2, 1, 1 << 28);
    put(&mut t, unit(2) + 4 + 27, [2]);
    put32(&mut t, unit(2) + 92, ORDERS);
    put32(&mut t, unit(2) + 158, MODEL);
    put32(&mut t, BLOCK_BASE + MODEL, 1);
    put32(&mut t, GAME + 82419, 1);
    put(&mut t, GAME + 11507 + 277 * 3, "GUN\0");
    put16(&mut t, cell(1, 1) + 8, 0);
    let mut n = 0;
    for line in FIELDS.lines().filter_map(|l| l.strip_prefix("F(")) {
        let mut parts = line.split(", ");
        let (record, name) = (parts.next().unwrap(), parts.next().unwrap());
        let of = match record {
            "unit" => "2, ",
            "slot" => "2, 0, ",
            "order" => "2, 1, ",
            "piece" => "2, 0, ",
            "shot" => "0, ",
            "unitType" => "1, ",
            "weapon" => "3, ",
            "player" => "1, ",
            "game" => "",
            "cell" | "feature" => "1, 1, ",
            "featureType" => "0, ",
            r => panic!("no function for {r}"),
        };
        let got = t.probe(0, &format!("return select('#', Read.{record}({of}'{name}')), type(Read.{record}({of}'{name}'))"));
        assert!(got.starts_with("1 ") && !got.contains("error"), "Read.{record}'s {name}: {got}");
        n += 1;
    }
    assert!(n > 300, "{n} fields");
}
both!(every_field_of_the_list, one(), every_field);

/// A name is searched for once: the same read again costs less, and as much whatever the field's place in the list.
fn looked_up_once<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    world(&mut t);
    t.l.set_unit(2, 1, 1);
    let s = t.script(0, "local names = {'alive', 'yardOpen', 'x'} Mod.on('GameFrame', function(tick) Read.unit(2, names[tick]) end)");
    let mut cost = |tick| {
        assert_eq!(t.l.event(0, s, 11, &[tick, 0]), 0);
        t.l.burnt
    };
    for name in 1..=2 {
        let (first, again) = (cost(name), cost(name));
        eprintln!("{first} then {again}");
        assert!(again < first, "{first} then {again}");
    }
    let (near, far) = (cost(1), cost(2));
    assert!((near - far).abs() < near / 10, "{near} and {far}");
}
both!(a_name_is_looked_up_once, one(), looked_up_once);

/// Files the units in the grid as map does (specs/map.md, "Filing a unit in a bucket"), each at the front of its square.
fn file<R: Runtime>(t: &mut T<R>, k: u32, x: f64, z: f64) {
    fixed(t, unit(k) + 106, x);
    fixed(t, unit(k) + 114, z);
    let head = BLOCK_BASE + SQUARES + 10 * (z as u32 / 128 * 3 + x as u32 / 128) + 6;
    let next = t.l.rt.read(head, 4);
    put(t, unit(k) + 142, next);
    put32(t, head, unit_ref(k));
}

/// The example mod finds the units within a radius with the map's own grid, and the same ones a look at every unit finds.
fn near_units<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    world(&mut t);
    let mut x = 12345u32;
    let mut next = |below: u32| {
        x = x.wrapping_mul(1103515245).wrapping_add(12345);
        (x >> 16) % below
    };
    for k in 1..60 {
        t.l.set_unit(k, 1, 1);
        let (ux, uz) = (next(16 * WIDTH), next(16 * HEIGHT));
        file(&mut t, k, ux as f64 + 0.5, uz as f64);
    }
    let s = t.script(0, NEAR_UNITS);
    for (x, z, r) in [(100, 100, 60), (0, 0, 130), (383, 255, 40), (200, 128, 1000), (190, 10, 0), (-50, 300, 100)] {
        let body = format!(
            "local found, all = unitsNear({x}, {z}, {r}), {{}}\n\
             local units, xs, zs = Read.units({{'x', 'z'}})\n\
             for i = 1, #units do if (xs[i] - {x}) ^ 2 + (zs[i] - {z}) ^ 2 <= {r} ^ 2 then all[#all + 1] = units[i] end end\n\
             table.sort(found) return table.concat(found, ',') == table.concat(all, ','), #all"
        );
        let got = t.probe(0, &body);
        assert!(got.starts_with("true "), "{x}, {z}, {r}: {got}");
    }
    // the mod pays player 0 for the 58 others when unit 1 is a commander in reach of all
    put32(&mut t, BLOCK_BASE + DEFS + 2 * 585 + 581, 1 << 18);
    put16(&mut t, unit(1) + 166, 2);
    assert_eq!(t.l.event(0, s, 11, &[30, 0]), 0, "{}", t.l.message(0));
    let sent = t.l.rt.host().sent.clone();
    assert_eq!(sent.len(), 1);
    let word = |i: usize| u32::from_le_bytes(sent[0].1[4 * i..4 * i + 4].try_into().unwrap());
    assert_eq!((word(0), word(1), word(2), word(3), word(4)), (4, 0, 0, 2, 0));
    let near = f32::from_bits(word(5));
    assert!(near > 20.0 && near <= 58.0, "{near}");
}
both!(the_units_near_a_place, one(), near_units);

/// Any arguments to any function, over a match with no records and over one with them, end in values or a Lua error, never a
/// trap.
fn hostile<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    let body = "local odd = {false, 0, -1, 1, 2, 3, 23, 24, 255, 256, 299, 300, 1 << 31, 1 << 32, (1 << 32) + 2, math.maxinteger, \
        math.mininteger, 1.5, -0.0, 2.0, 1 / 0, -1 / 0, 0 / 0, 'x', '2', '', 'type\\0', {}, {'x'}, {{}}, {n = 1}, \
        setmetatable({}, {__index = function() error('no') end, __len = function() return 65 end}), print}\n\
        local lasts, fns = {'x', 'type', 'name', 'metal', 'moveX', 'kind', 'weapon', 'feature', 'nosuch'}, {}\n\
        for _, f in pairs(Read) do fns[#fns + 1] = f end\n\
        for _, f in pairs(Feature) do fns[#fns + 1] = f end\n\
        local calls, seed = 0, 1\n\
        local function pick(t) seed = (seed * 1103515245 + 12345) & 0x7fffffff return t[(seed >> 8) % #t + 1] end\n\
        for _, f in ipairs(fns) do\n\
          for i = 1, 150 do\n\
            local a, b, c, d, e = pick(odd), pick(odd), pick(odd), pick(odd), pick(lasts)\n\
            if i % 3 == 0 then b = pick(lasts) elseif i % 3 == 1 then c = pick(lasts) end\n\
            pcall(f) pcall(f, nil) pcall(f, a) pcall(f, a, b) pcall(f, a, b, c) pcall(f, a, b, c, d) pcall(f, a, b, c, d, e)\n\
            calls = calls + 1\n\
          end\n\
        end\n\
        return calls > 2000, (Read.game('tick'))";
    assert_eq!(t.probe(0, body), "true 0");
    world(&mut t);
    t.l.set_unit(2, 1, 1);
    put(&mut t, unit(2) + 4 + 27, [2]);
    put32(&mut t, GAME + 82419, 300);
    assert_eq!(t.probe(0, body), "true 77");
}
both!(any_arguments_are_refused_or_answered, one(), hostile);
