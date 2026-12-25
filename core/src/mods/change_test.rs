//! The list of changes that `Mod.change` sends (`lua/src/change_kinds.h`, `specs/lua.md`, section 4.11) against the kinds the engine
//! has: every kind that isn't an effect is in it, under its name and number, with its size and each of its fields where it lies.
//! And changes sent through the runtime in a machine.
use super::hex;
use super::hooks::{apply_target, kind_of, name_of, KINDS_END, OWN_KINDS};
use super::hooks_test::{get, machine, run_cob, set, store_bytes, units, POP_LOCAL, PUSH, RETURN};
use super::input::Entry;
use super::lua_test::set_of;
use super::machine_test::ONE_AT_A_TIME;
use super::store::TestStore;
use crate::play::layout_gen as L;
use crate::play::machine::Machine;
use crate::play::routes::{fields_of, payload_size};
use crate::play::routes_gen::kind_name;

const LIST: &str = include_str!("../../../lua/src/change_kinds.h");
const CODE: &str = include_str!("../../../lua/src/change.c");

struct Field<'a> {
    name: &'a str,
    offset: usize,
    rest: &'a str,
}

struct Listed<'a> {
    name: &'a str,
    kind: u32,
    size: usize,
    refused: Option<&'a str>,
    fields: Vec<Field<'a>>,
}

/// The macro's arguments, the last one with whatever commas it has.
fn args<'a>(line: &'a str, name: &str, count: usize) -> Option<Vec<&'a str>> {
    let inside = line.strip_prefix(name)?.strip_prefix('(')?.strip_suffix(')')?;
    let v: Vec<&str> = inside.splitn(count, ", ").collect();
    assert_eq!(v.len(), count, "{line}");
    Some(v)
}

fn listed() -> Vec<Listed<'static>> {
    let code = &LIST[LIST.find("*/").expect("the list's comment") + 2..];
    let mut out: Vec<Listed> = Vec::new();
    for line in code.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(a) = args(line, "KIND", 3) {
            out.push(Listed { name: a[0], kind: a[1].parse().unwrap(), size: a[2].parse().unwrap(), refused: None, fields: vec![] });
        } else if let Some(a) = args(line, "REFUSED", 4) {
            let why = a[3].strip_prefix('"').and_then(|w| w.strip_suffix('"')).expect("a reason in one string");
            out.push(Listed { name: a[0], kind: a[1].parse().unwrap(), size: a[2].parse().unwrap(), refused: Some(why), fields: vec![] });
        } else if let Some(a) = args(line, "FIELD", 3) {
            let k = out.last_mut().expect("a kind before its fields");
            assert!(k.refused.is_none(), "{} is refused and has a field", k.name);
            k.fields.push(Field { name: a[0], offset: a[1].parse().unwrap(), rest: a[2] });
        } else {
            panic!("a line that is no entry: {line}");
        }
    }
    out
}

/// The number that follows `word(` in a field's type.
fn number(rest: &str, word: &str) -> Option<usize> {
    let from = &rest[rest.find(&format!("{word}("))? + word.len() + 1..];
    from[..from.find([',', ')'])?].parse().ok()
}

fn size_of(rest: &str) -> usize {
    match rest {
        _ if rest.starts_with("TYPES") => 64,
        _ if rest.starts_with("POINT") => 12,
        _ => number(rest, "TEXT").or(number(rest, "LIST").or(number(rest, "UP_TO")).map(|n| 4 * n)).unwrap_or(4),
    }
}

#[test]
fn every_kind_is_listed() {
    let all = listed();
    let numbers: Vec<u32> = all.iter().map(|k| k.kind).collect();
    let kit = (0..KINDS_END).filter(|k| kind_name(*k).is_some_and(|n| !n.contains("_EFFECT_")));
    let engine: Vec<u32> = kit.chain(OWN_KINDS.iter().map(|k| k.0)).collect();
    assert_eq!(numbers, engine);
    assert!((KINDS_END..65536).all(|k| kind_name(k).is_none()));
    let most: usize = CODE.lines().find_map(|l| l.strip_prefix("#define MAX_SIZE ")).unwrap().parse().unwrap();
    for k in &all {
        assert_eq!(name_of(k.kind), Some(k.name));
        let own = OWN_KINDS.iter().find(|o| o.0 == k.kind).map(|o| 4 + 4 * o.2.len());
        assert_eq!(own.or_else(|| payload_size(k.kind)), Some(k.size), "{}", k.name);
        match k.refused {
            Some(why) => assert!(!why.is_empty(), "{}", k.name),
            None => {
                assert_eq!(kind_of(k.name), Some(k.kind), "{} is a change no module takes", k.name);
                assert!(k.size <= most, "{}", k.name);
            }
        }
        assert!(apply_target(k.kind).is_some() || k.refused.is_some(), "{}", k.name);
    }
}

#[test]
fn every_field_lies_where_the_engine_has_it() {
    for k in listed().iter().filter(|k| k.refused.is_none() && k.kind < KINDS_END) {
        let engine = fields_of(k.kind).unwrap();
        assert_eq!(engine[0], ("kind", 0, 4), "{}", k.name);
        let inner = |n: &str| engine.iter().any(|(o, _, _)| o.strip_prefix(n).is_some_and(|r| r.starts_with('.')));
        let whole: Vec<_> = engine[1..].iter().filter(|(n, _, _)| !n.ends_with(']') && !inner(n)).copied().collect();
        let ours: Vec<_> = k.fields.iter().map(|f| (f.name, f.offset, size_of(f.rest))).collect();
        assert_eq!(ours, whole, "{}", k.name);
        let mut keys: Vec<&str> = k.fields.iter().map(|f| f.name.rsplit('.').next().unwrap()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), k.fields.len(), "{} has two fields a script gives by one name", k.name);
        for f in &k.fields {
            // a word that another field sets or looks at is one of the kind's, before it
            for word in ["SETS", "WITH", "PIECE"] {
                if let Some(at) = number(f.rest, word) {
                    let other = k.fields.iter().find(|o| o.offset == at).unwrap_or_else(|| panic!("{}.{}", k.name, f.name));
                    assert!(other.offset < f.offset, "{}.{}", k.name, f.name);
                    let fits = match word {
                        "SETS" => other.rest == "FILLED" || other.rest.starts_with("BITS"),
                        "WITH" => other.rest.starts_with("FLAG"),
                        _ => other.rest.starts_with("UNIT"),
                    };
                    assert!(fits, "{}.{}", k.name, f.name);
                }
            }
        }
    }
}

/// btm's own kinds have no layout in the kit: their words are `OWN_KINDS`'s, and a place is one field for three of them.
#[test]
fn every_field_of_btms_own_kinds_is_one_of_its_words() {
    let all = listed();
    for (kind, name, words, _) in OWN_KINDS {
        let k = all.iter().find(|k| k.kind == kind).unwrap_or_else(|| panic!("{name}"));
        assert_eq!((k.name, kind_of(name)), (name, Some(kind)));
        let mut next = 0;
        for f in &k.fields {
            assert_eq!(f.offset, 4 + 4 * next, "{name}.{}", f.name);
            let want = match f.name {
                "pos" => "x",
                "vel" => "vx",
                "targetPos" => "tx",
                n => n,
            };
            assert_eq!(words[next], want, "{name}.{}", f.name);
            next += size_of(f.rest) / 4;
        }
        assert_eq!(next, words.len(), "{name}");
    }
}

/// A mod of one script that hears a unit script's values, with the `sends` given.
fn mod_of(ts: &TestStore, script: &str, sends: &str) -> Entry {
    let s = ts.put(script.as_bytes());
    let manifest = format!(
        r#"{{"format": 1, "name": "Changer", "version": "0.1", "requires": {{"hooks": 1, "lua": 1}}, "parts": [{{"kind": "lua", "digest": "{}", "name": "main.lua"}}], "hooks": [{{"hook": "CobSetValue", "part": "main.lua"}}, {{"hook": "CobGetValue", "part": "main.lua"}}], "sends": [{sends}], "store": 8192}}"#,
        hex(&s)
    );
    Entry { digest: ts.put(manifest.as_bytes()), settings: Vec::new() }
}

fn text(m: &Machine) -> String {
    let b = store_bytes(m, 0, 8192);
    String::from_utf8_lossy(&b[..b.iter().position(|c| *c == 0).unwrap()]).into_owned()
}

/// A value that the field takes, as Lua writes it.
fn sample(rest: &str) -> String {
    let one = |rest: &str| match rest.split(['(', ',', ')']).next().unwrap() {
        "INT" => rest["INT(".len()..rest.find(')').unwrap()].split(", ").nth(1).unwrap().to_string(),
        "BITS" => rest["BITS(".len()..rest.find(')').unwrap()].to_string(),
        "FLAG" => "true".into(),
        "NUMBER" | "FIXED" => "1.5".into(),
        "TEXT" => "'Go'".into(),
        "PIECE" => "0".into(),
        "UNIT_OR_NONE" | "UNIT_NUMBER" => "2".into(),
        "TYPES" => "{1, 3}".into(),
        "POINT" => "{1, 2.5, 3}".into(),
        "UNIT" | "TYPE" | "WHOLE" | "ANGLE" => "1".into(),
        t => panic!("no sample of a {t}"),
    };
    match number(rest, "LIST").or(number(rest, "UP_TO")).filter(|_| rest.starts_with("LIST") || rest.starts_with("UP_TO")) {
        Some(n) => format!("{{{}}}", vec![one(&rest[rest.find(", ").unwrap() + 2..]); n].join(", ")),
        None => one(rest),
    }
}

/// Every kind that isn't refused is sent by a manifest that names it, with a value in each field; the handler then fails, which
/// takes them all back.
#[test]
fn a_script_can_send_every_kind_that_is_not_refused() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("change-all");
    let (mut calls, mut names) = (String::new(), Vec::new());
    for k in listed().iter().filter(|k| k.refused.is_none()) {
        // a script is started by its name or by its number
        let given = k.fields.iter().filter(|f| f.rest != "FILLED" && !(k.name == "SCRIPTS_START" && f.name == "index"));
        // in brackets, since `until` is a word of Lua
        let table: Vec<String> = given.map(|f| format!("['{}'] = {}", f.name.rsplit('.').next().unwrap(), sample(f.rest))).collect();
        calls += &format!("try('{}', {{{}}})\n", k.name, table.join(", "));
        names.push(format!("\"{}\"", k.name));
    }
    let script = format!(
        r#"
Mod.on("CobSetValue", function()
  local sent, bad = 0, {{}}
  local function try(name, fields)
    local ok, ticket = pcall(Mod.change, name, fields)
    if ok and ticket then sent = sent + 1 else bad[#bad + 1] = name .. ": " .. tostring(ticket) end
  end
  {calls}
  Store.write(0, sent .. " sent; " .. table.concat(bad, "; ") .. "\0")
  error("and none is applied")
end)
Mod.on("CobGetValue", function(u, ticket) return Mod.outcome(ticket) end)
"#
    );
    let mut m = machine(&set_of(&ts, &[mod_of(&ts, &script, &names.join(", "))]));
    let us = units(&mut m);
    let state = crate::play::machine::sim_alloc(&mut m.store, L::ModelState::SIZE).unwrap();
    let h = m.store.data();
    h.mem.w32(state + L::ModelState::count, 1);
    for u in &us[1..3] {
        h.mem.w32(u + L::Unit::state, h.off(state));
    }
    h.gw32(L::Game::unitDefCount, 8);
    let before = h.mem.read(us[1], 280);
    set(&mut m, 5000, 0);
    assert_eq!(text(&m), format!("{} sent; ", names.len()));
    assert_eq!(m.store.data().mem.read(us[1], 280), before, "the failed handler's changes are taken back");
    assert_eq!((get(&mut m, 1000), get(&mut m, names.len() as u32)), (-1, 0), "each has the outcome refused");
}

#[test]
fn a_change_is_applied_when_the_run_that_raised_the_hook_ends() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("change-applied");
    let script = r#"
local t
Mod.on("CobSetValue", function(_, value, u)
  if value == 5002 then
    Mod.change("UNITS_SET_ANGLES", {unit = u, heading = 9})
    Mod.change("UNITS_SET_ANGLES", {unit = 77, heading = 9})
  end
  t = Mod.change("UNITS_SET_ANGLES", {unit = u, heading = 1234})
  Mod.change("PLAYERS_SET_STORE", {player = 2, resource = 0, add = true, amount = -60.5})
  local _, why = pcall(Mod.change, "UNITS_KILL", {unit = u, selfDestruct = false})
  Store.write(0, why .. "\0")
end, {subjects = {5000, 5002}})
Mod.on("CobGetValue", function() return Mod.outcome(t) end, {subjects = {5001}})
"#;
    let mut m = machine(&set_of(&ts, &[mod_of(&ts, script, r#"363, "PLAYERS_SET_STORE""#)]));
    let us = units(&mut m);
    let store = m.store.data().game + L::Game::players + 2 * L::Player::SIZE + L::Player::energy;
    m.store.data().mem.wf32(store, 100.0);
    let heading = |m: &Machine| m.store.data().mem.r16(us[1] + L::Unit::heading);
    // one unit script: SET_UNIT_VALUE 5000 to unit 1's number, then GET_UNIT_VALUE 5001 into its first local
    let waiting = run_cob(&mut m, &[PUSH, 5000, PUSH, 1, 0x1008_2000, PUSH, 5001, 0x1004_2000, POP_LOCAL, 0, PUSH, 0, RETURN, 0]);
    assert_eq!(waiting, 2, "not yet applied while the scripts run");
    assert_eq!((heading(&m), m.store.data().mem.rf32(store)), (1234, 39.5));
    assert_eq!(get(&mut m, 5001), 1);
    assert!(text(&m).ends_with("Mod.change: UNITS_KILL is not in the manifest's sends"), "{}", text(&m));
    // a handler that fails takes back what it sent before
    set(&mut m, 5002, 1);
    assert_eq!(heading(&m), 1234);
    assert_eq!(m.store.data().mem.rf32(store), 39.5);
}
