//! Mod.change (specs/lua.md, section 4.11): the bytes each form of a field becomes, and every error. That the list of kinds
//! is btm's is core/src/mods/change_test.rs's.

mod common;
use common::*;

fn one() -> Vec<ModSpec> {
    vec![ModSpec::new("a", 4 * MIB).store(65536)]
}

/// Units 3 and 4 of type 7, 4 with a model state of three pieces, and eight unit types.
fn setup<R: Runtime>(t: T<R>) -> T<R> {
    let mut t = t.started();
    t.l.set_unit(3, 7, 1);
    t.l.set_unit(4, 7, 1);
    let state = 0x30_0000u32;
    t.l.write_unit(4, 158, &state.to_le_bytes());
    t.l.rt.write(BLOCK_BASE + state, &3u32.to_le_bytes());
    t.l.set_unit_types(8);
    t
}

/// Runs `body` in a handler call of a new script: its results joined by spaces, or "error: " and the error without its place.
fn run<R: Runtime>(t: &mut T<R>, body: &str) -> String {
    let s = t.script(
        0,
        &format!(
            "Mod.on('CobSetValue', function()\nlocal r = table.pack(pcall(function()\n{body}\nend))\nlocal out = {{}}\n\
             for i = 2, r.n do out[#out + 1] = tostring(r[i]) end\n\
             local s = r[1] and table.concat(out, ' ') or 'error: ' .. tostring(r[2]):gsub('^.-:%d+: ', '')\n\
             assert(Store.write(0, string.pack('<s4', s)))\nend)"
        ),
    );
    assert_eq!(t.l.event(0, s, COB_SET_VALUE, &[0, 0, 0]), 0, "{}", t.l.message(0));
    let st = t.l.store_bytes(0);
    let n = u32::from_le_bytes(st[..4].try_into().unwrap()) as usize;
    String::from_utf8_lossy(&st[4..4 + n]).to_string()
}

/// The words of the effect that `Mod.change(<call>)` sends.
fn sent<R: Runtime>(t: &mut T<R>, call: &str) -> Vec<u32> {
    let before = t.l.rt.host().sent.len();
    let got = run(t, &format!("return Mod.change({call})"));
    let h = t.l.rt.host();
    assert_eq!((got, h.sent.len()), (format!("{}", before + 1), before + 1), "{call}: the ticket");
    h.sent[before].1.chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect()
}

/// What `Mod.change(<call>)` raises, having sent nothing.
fn refused<R: Runtime>(t: &mut T<R>, call: &str) -> String {
    let before = t.l.rt.host().sent.len();
    let got = run(t, &format!("return Mod.change({call})"));
    assert_eq!(t.l.rt.host().sent.len(), before, "{call}");
    got.strip_prefix("error: Mod.change: ").unwrap_or_else(|| panic!("{call} gave {got}")).to_string()
}

fn text(s: &str) -> Vec<u32> {
    let mut b = s.as_bytes().to_vec();
    b.resize(32, 0);
    b.chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect()
}

fn fields<R: Runtime>(t: T<R>) {
    let mut t = setup(t);
    let (u3, u4) = (Lua::<R>::unit_offset(3), Lua::<R>::unit_offset(4));
    let f = |v: f32| v.to_bits();
    let int = |v: i32| v as u32;
    // the issue's example: the unused head is left out, a flag is 1 or true, a float takes an integer
    let store = [197, 0, 5, 0, 1, f(-60.0)];
    assert_eq!(sent(&mut t, "'PLAYERS_SET_STORE', {player = 5, resource = 0, add = 1, amount = -60}"), store);
    assert_eq!(sent(&mut t, "'PLAYERS_SET_STORE', {player = 5.0, resource = 0, add = true, amount = -60.0, unit = 0}"), store);
    // units by number, positions in map units rounded down to 1/65536, whatever else the table's metatable says
    let place = [356, u3, 100 << 16, int(-0x18000), (2000 << 16) + 0x4000, 1];
    assert_eq!(sent(&mut t, "'UNITS_SET_POSITION', {unit = 3, pos = {100, -1.5, 2000.25}, mode = 1}"), place);
    assert_eq!(sent(&mut t, "'UNITS_SET_POSITION', setmetatable({unit = 3, pos = {100, -1.5, 2000.25}, mode = 1}, {__index = error})"), place);
    assert_eq!(sent(&mut t, "'UNITS_MOVE', {unit = 4, pos = {-32768, 32767.99999, -0.000001}}"), [366, u4, 0x8000_0000, 0x7fff_ffff, u32::MAX]);
    // no unit: 0, nil or the -1 of the hooks
    for none in ["source = 0,", "", "source = -1,"] {
        let call = format!("'WEAPONS_DAMAGE', {{unit = 3, {none} amount = 40, damageKind = 1}}");
        assert_eq!(sent(&mut t, &call), [256, u3, 0, 40, 1, 0]);
    }
    assert_eq!(sent(&mut t, "'WEAPONS_DAMAGE', {unit = 3, source = 4, amount = -40, damageKind = 1, direction = 0x4000}"), [256, u3, u4, int(-40), 1, 0x4000]);
    // the fields that btm fills in from what is given
    assert_eq!(sent(&mut t, "'ORDERS_COMMAND', {unit = 3, type = 9, queue = false, target = 4}"), [295, u3, 9, 0, u4, 0, 0, 0, 0, 0, 0]);
    let order = [295, u3, 9, 1, 0, 1, 1 << 16, 2 << 16, 3 << 16, 7, int(-8)];
    assert_eq!(sent(&mut t, "'ORDERS_COMMAND', {unit = 3, type = 9, queue = true, pos = {1, 2, 3}, params = {7, -8}}"), order);
    assert_eq!(sent(&mut t, "'ORDERS_ADD', {unit = 3, type = 13, queue = false, params = {2, 5}}"), [288, u3, 13, 0, 0, 0, 0, 0, 0, 2, 5]);
    assert_eq!(sent(&mut t, "'UNITS_SET_STANCE', {unit = 3, fireOrder = 2}"), [362, u3, 2, 0, 2, 0]);
    // -1 is a unit in no group
    assert_eq!(sent(&mut t, "'UNITS_SET_STANCE', {unit = 3, group = -1}"), [362, u3, 4, 0, 0, u32::MAX]);
    assert_eq!(sent(&mut t, "'UNITS_SET_ANGLES', {unit = 3, bank = -5, heading = 65535, pitch = 1}"), [363, u3, 7, int(-5), 65535, 1]);
    assert_eq!(sent(&mut t, "'ECONOMY_REQUEST', {player = 1, unit = 4, energy = 2.5}"), [2, 1, u4, 1, f(2.5), 0]);
    assert_eq!(sent(&mut t, "'ECONOMY_INCOME', {player = 1, energy = 2.5, metal = 1}"), [4, 1, 0, 3, f(2.5), f(1.0)]);
    let place = [32, 10, 11, 6, 1 | 4, 10, 1 << 16, 0, 1 << 16, 0, 0, 0];
    assert_eq!(sent(&mut t, "'FEATURES_PLACE', {x = 10, z = 11, feature = 6, flags = 4, owner = 10, pos = {1, 0, 1}}"), place);
    // fields that go with another
    let capture = |rest: [u32; 9]| [&[394, u3, 1][..], &rest].concat();
    assert_eq!(sent(&mut t, "'UNITS_CAPTURE', {unit = 3, player = 1}"), capture([0; 9]));
    let whole = "present = true, hitPoints = 500, buildPercent = 0, angles = {1, 2, 3}, stockpiles = {4, 5, 6}";
    assert_eq!(sent(&mut t, &format!("'UNITS_CAPTURE', {{unit = 3, player = 1, {whole}}}")), capture([1, 500, 0, 1, 2, 3, 4, 5, 6]));
    let give = sent(&mut t, &format!("'PLAYERS_GIVE_UNIT', {{unit = 3, player = 1, {whole}}}"));
    assert_eq!(give[3..], [1, 500, 0, 1, 2, 3, 4, 5, 6], "record.hitPoints is hitPoints");
    // texts, sets, pieces, bits, unit types
    let build = sent(&mut t, "'ORDERS_QUEUE_BUILD', {unit = 3, count = -2, name = 'ARMCOM'}");
    assert_eq!(build, [vec![289, u3, int(-2)], text("ARMCOM")].concat());
    let set = sent(&mut t, "'AI_LIMIT', {limit = 3, fix = true, types = {1, 7, 1}}");
    assert_eq!((set.len(), &set[..5]), (20, &[229, 0, 3, 1, 1 << 1 | 1 << 7][..]));
    assert_eq!(sent(&mut t, "'UNITS_ATTACH_TO_PIECE', {unit = 3, target = 4, piece = 2, mode = 0}"), [357, u3, u4, 2, 0]);
    assert_eq!(sent(&mut t, "'UNITS_ATTACH_TO_PIECE', {unit = 3, piece = -1, mode = 1}"), [357, u3, 0, u32::MAX, 1]);
    assert_eq!(sent(&mut t, "'UNITS_SET_FLAGS', {unit = 3, clear = 0xffffffff, set = -2}"), [353, u3, u32::MAX, int(-2)]);
    assert_eq!(sent(&mut t, "'UNITS_CREATE', {player = 0, type = 7, pos = {0, 0, 0}}"), [395, 0, 0, 7, 0, 0, 0]);
    // the forms of a script's start
    let start = |form: u32, index: u32, name: &str, update: u32, args: &[u32]| {
        let mut v = [vec![416, u3, form, index], text(name), vec![0, update, args.len() as u32], args.to_vec()].concat();
        v.resize(19, 0);
        v
    };
    assert_eq!(sent(&mut t, "'SCRIPTS_START', {unit = 3, name = 'Go'}"), start(0, 0, "Go", 0, &[]));
    assert_eq!(sent(&mut t, "'SCRIPTS_START', {unit = 3, name = 'Go', args = {5, -6}, update = true}"), start(1, 0, "Go", 1, &[5, int(-6)]));
    assert_eq!(sent(&mut t, "'SCRIPTS_START', {unit = 3, index = 12, args = {}}"), start(2, 12, "", 0, &[]));
    // a kind with no fields needs no table
    assert_eq!(sent(&mut t, "'WIND_METEORS_START'"), [67]);
    assert_eq!(sent(&mut t, "'PATHFINDING_SET_SEARCH', {steps = 0, scale = 1.5}"), [448, 0, 1, 0x18000]);
}

fn errors<R: Runtime>(t: T<R>) {
    let mut t = setup(t);
    for (call, why) in [
        ("'UNITS_TELEPORT', {}", "no kind named 'UNITS_TELEPORT'"),
        ("'PLAYERS_EFFECT_KILL_UNIT', {}", "no kind named 'PLAYERS_EFFECT_KILL_UNIT'"),
        ("'', {}", "no kind named ''"),
        ("'PLAYERS_SET_VIEW', {player = 1}", "PLAYERS_SET_VIEW is not for scripts: it sets which player this machine shows"),
        ("'ECONOMY_LOAD'", "ECONOMY_LOAD is not for scripts: it is for loading a saved game"),
        ("'UNITS_KILL', {unit = 3, selfdestruct = true}", "UNITS_KILL has no field 'selfdestruct'"),
        ("'UNITS_KILL', {3, true}", "UNITS_KILL: a field is given by its name"),
        ("'UNITS_KILL', {unit = 3}", "UNITS_KILL needs the field 'selfDestruct'"),
        ("'UNITS_KILL'", "UNITS_KILL needs the field 'unit'"),
        ("'UNITS_KILL', {unit = 3, selfDestruct = 2}", "UNITS_KILL: selfDestruct must be true or false"),
        ("'UNITS_KILL', {unit = 5, selfDestruct = 1}", "UNITS_KILL: unit: there is no unit with the number 5"),
        ("'UNITS_KILL', {unit = 1 << 40, selfDestruct = 1}", "UNITS_KILL: unit: there is no unit with the number 1099511627776"),
        ("'UNITS_KILL', {unit = 0, selfDestruct = 1}", "UNITS_KILL: unit must be a unit's number"),
        ("'UNITS_KILL', {unit = '3', selfDestruct = 1}", "UNITS_KILL: unit must be a unit's number"),
        ("'WEAPONS_DAMAGE', {unit = 3, source = -2, amount = 1, damageKind = 1}", "WEAPONS_DAMAGE: source must be a unit's number, or 0 or nil for none"),
        ("'PLAYERS_SET_STORE', {player = 10, resource = 0, add = 1, amount = 1}", "PLAYERS_SET_STORE: player must be an integer from 0 to 9"),
        ("'PLAYERS_SET_STORE', {player = 1.5, resource = 0, add = 1, amount = 1}", "PLAYERS_SET_STORE: player must be an integer from 0 to 9"),
        ("'PLAYERS_SET_STORE', {player = 1, resource = 0, add = 1, amount = 1e39}", "PLAYERS_SET_STORE: amount must be a number a 32-bit float can hold"),
        ("'PLAYERS_SET_STORE', {player = 1, resource = 0, add = 1, amount = 0/0}", "PLAYERS_SET_STORE: amount must be a number a 32-bit float can hold"),
        ("'PLAYERS_SET_CHEATS', {clear = 0, set = 1}", "PLAYERS_SET_CHEATS: set must be an integer with no other bits than those of 0x788"),
        ("'ORDERS_ADD', {unit = 3, type = 1, queue = 0, hasPos = 1}", "ORDERS_ADD: hasPos is filled in by btm, not by a script"),
        ("'UNITS_CAPTURE', {unit = 3, player = 1, hitPoints = 5}", "UNITS_CAPTURE: hitPoints goes with present = true"),
        ("'UNITS_CAPTURE', {unit = 3, player = 1, present = true, hitPoints = 5}", "UNITS_CAPTURE needs the field 'buildPercent'"),
        ("'ORDERS_QUEUE_BUILD', {unit = 3, count = 1, name = ('x'):rep(32)}", "ORDERS_QUEUE_BUILD: name must be a string of at most 31 bytes, none of them 0"),
        ("'ORDERS_QUEUE_BUILD', {unit = 3, count = 1, name = 'a\\0b'}", "ORDERS_QUEUE_BUILD: name must be a string of at most 31 bytes, none of them 0"),
        ("'UNITS_CREATE', {player = 0, type = 8, pos = {0, 0, 0}}", "UNITS_CREATE: type must be a unit type from 1 to 7"),
        ("'AI_LIMIT', {limit = 3, fix = true, types = {1, 8}}", "AI_LIMIT: types must be a list of unit types from 1 to 7"),
        ("'SCRIPTS_DETACH_PIECE', {unit = 4, piece = 3, pose = false}", "SCRIPTS_DETACH_PIECE: piece must be a piece of the unit, from 0 to 2"),
        ("'SCRIPTS_DETACH_PIECE', {unit = 3, piece = 0, pose = false}", "SCRIPTS_DETACH_PIECE: piece must be a piece of the unit, which has none"),
        ("'SCRIPTS_START', {unit = 3, name = 'Go', index = 1}", "SCRIPTS_START needs the field 'name' or the field 'index', and not both"),
        ("'SCRIPTS_START', {unit = 3}", "SCRIPTS_START needs the field 'name' or the field 'index', and not both"),
        ("'SCRIPTS_START', {unit = 3, name = 'Go', args = {1, 2, 3, 4, 5}}", "SCRIPTS_START: args must be a list of at most 4, each an integer from -2147483648 to 2147483647"),
        // a set written as a map, and a list with a hole or another key, are not an empty or a shorter set
        ("'AI_LIMIT', {limit = 3, fix = true, types = {[3] = true}}", "AI_LIMIT: types must be a list of unit types from 1 to 7"),
        ("'AI_LIMIT', {limit = 3, fix = true, types = {1, 2, x = 3}}", "AI_LIMIT: types must be a list of unit types from 1 to 7"),
        ("'AI_LIMIT', {limit = 3, fix = true, types = {ARMPW = 1}}", "AI_LIMIT: types must be a list of unit types from 1 to 7"),
        // a name is all of its bytes
        ("'ECONOMY_INCOME', {player = 1, ['metal\\0x'] = 5}", "ECONOMY_INCOME has no field 'metal'"),
        ("'WIND_METEORS_START\\0x'", "no kind named 'WIND_METEORS_START'"),
        // the search takes its steps every tick, so a huge number would stop the match
        ("'PATHFINDING_SET_SEARCH', {steps = 100001}", "PATHFINDING_SET_SEARCH: steps must be an integer from 0 to 100000"),
        // a stockpile order reads the weapon slot it is given, and a unit has three
        ("'ORDERS_ADD', {unit = 3, type = 13, queue = false, params = {3, 1}}", "ORDERS_ADD: params: order type 13 takes a weapon slot from 0 to 2 first"),
        ("'ORDERS_COMMAND', {unit = 3, type = 13, queue = false, params = {-1, 1}}", "ORDERS_COMMAND: params: order type 13 takes a weapon slot from 0 to 2 first"),
        ("'UNITS_SET_STANCE', {unit = 3, group = -2}", "UNITS_SET_STANCE: group must be an integer from -1 to 255"),
    ] {
        assert_eq!(refused(&mut t, call), why, "{call}");
    }
    for pos in ["{1, 2}", "{1, 2, 3, 4}", "{1, 2, 32768}", "{1, 2, 3, x = 4}", "{1, 2, 0/0}", "{1, 2, '3'}", "{x = 1, y = 2, z = 3}", "7"] {
        let why = "UNITS_MOVE: pos must be a list of 3, each a number from -32768 to below 32768";
        assert_eq!(refused(&mut t, &format!("'UNITS_MOVE', {{unit = 3, pos = {pos}}}")), why, "{pos}");
    }
    assert!(run(&mut t, "Mod.change(197, {})").contains("string expected, got number"));
    assert!(run(&mut t, "Mod.change('WIND_METEORS_START', 5)").contains("table expected, got number"));
    // while a script loads there is no handler call
    assert!(t.probe(0, "Mod.change('WIND_METEORS_START')").contains("Mod.change: only in a handler call"));
}

fn refusals<R: Runtime>(t: T<R>) {
    let mut t = setup(t);
    t.l.rt.host().refuses = true;
    t.l.set_sent(0, 2047, 1024);
    assert_eq!(refused(&mut t, "'WIND_METEORS_START'"), "WIND_METEORS_START is not in the manifest's sends");
    t.l.set_sent(0, 2048, 1024);
    assert_eq!(run(&mut t, "return Mod.change('WIND_METEORS_START')"), "nil", "the tick's 1024 are sent");
    assert_eq!(run(&mut t, "return Mod.send(string.pack('<I4', 67))"), "nil", "Mod.send names no reason");
}

both!(the_fields_of_a_change, one(), fields);
both!(what_a_change_refuses, one(), errors);
both!(a_send_the_engine_refuses, one(), refusals);
