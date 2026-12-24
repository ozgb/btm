//! The hooks `AllowCommand` and `AllowBuild` (`specs/hooks.md`, section 4.9) in matches on made game data (`made-data`).
#![cfg(all(feature = "mods", feature = "jit"))]
use engine_core::mods::{hex, sha256};
use std::path::PathBuf;
use std::process::Command;

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Before each match script: `say` shows a line, one in each tick, as the text of a failed handler, which changes nothing; `at_end` has a
/// function called at tick 550; `tell` says how many of each type player 0 has.
const MATCH: &str = r#"
local said, last = {}, nil
local function say(...)
  local words = {...}
  for i, w in ipairs(words) do words[i] = tostring(w) end
  said[#said + 1] = table.concat(words, " ")
end
local function at_end(f) last = f end
Mod.on("GameFrame", function(tick)
  if tick == 550 and last then last() end
  if said[1] then error("say: " .. table.remove(said, 1), 0) end
end)
local function name(u) return Unit.typeName(Unit.type(u)) end
local function tell()
  local count, list = {}, {}
  for _, u in ipairs(Unit.all(0)) do count[name(u)] = (count[name(u)] or 0) + 1 end
  for n, c in pairs(count) do list[#list + 1] = n .. " " .. c end
  table.sort(list)
  say(table.concat(list, ", "))
end
"#;

/// Before the orders that player 0 gives in tick `t`, through a client mod: `units(name)` are the numbers of its units of a type, `kind(name)`
/// is the type's number.
const CLIENT: &str = r#"
local function units(name)
  local all, found = View.units({"id", "type", "own"}), {}
  for i = 1, all.n do if all.own[i] and UnitDefs[all.type[i]].unitname == name then found[#found + 1] = all.id[i] end end
  return found
end
local function kind(name) for t = 1, 100 do if UnitDefs[t] and UnitDefs[t].unitname == name then return t end end end
local last
Client.on("frame", function()
  local t = Client.tick()
  if t == last then return end
  last = t
"#;

const PEOPLE: &str = "player0.controller human\nplayer1.controller human\n";
const CARTS_AND_SHOP: &str = "spawn 5 0 REDCART 1000 1000\nspawn 5 0 REDCART 1060 1000\nspawn 5 0 REDSHOP 700 700\n";

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = Dir(std::env::temp_dir().join(format!("btm-allow-{name}-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&dir.0);
        // what the interface offers to build, which the made data has no menu pages for
        let offered = [("REDBOSS", "REDPIT"), ("REDSHOP", "REDCART"), ("REDSHOP", "REDHAND")];
        let entry = |(i, (unit, name)): (usize, &(&str, &str))| format!("[MENUENTRY{i}]\n\t{{\n\tUNITMENU={unit};\n\tMENU=0;\n\tBUTTON={i};\n\tUNITNAME={name};\n\t}}\n");
        let menu: String = offered.iter().enumerate().map(entry).collect();
        let mut files = btm_made_data::files();
        files.push(("download/menu.tdf".into(), menu.into_bytes()));
        // the cart has a key of the mod's own
        let cart = files.iter_mut().find(|f| f.0 == "units/REDCART.fbi").unwrap();
        cart.1 = String::from_utf8(cart.1.clone()).unwrap().replacen('{', "{\n\tlimited=1;", 1).into_bytes();
        btm_made_data::write_files(&dir.0.join("game"), &files).unwrap();
        dir
    }

    fn put(&self, bytes: &[u8]) -> String {
        let digest = hex(&sha256(bytes));
        let at = self.0.join("store/blobs").join(&digest[..2]);
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(at.join(&digest), bytes).unwrap();
        digest
    }

    /// Plays 600 ticks of `scenario` with a match mod whose script has a handler on `hook`, and player 0 giving `orders`: what the script said.
    fn play(&self, scenario: &str, orders: &str, hook: &str, script: &str) -> Vec<String> {
        let part = self.put(format!("{CLIENT}{orders}\nend)").as_bytes());
        let client = self.put(format!(r#"{{"format": 1, "name": "Orders", "version": "1", "requires": {{"client_lua": 1}}, "parts": [{{"kind": "lua", "name": "main.lua", "digest": "{part}", "synced": false}}]}}"#).as_bytes());
        let part = self.put(format!("{MATCH}{script}").as_bytes());
        let hooks = ["GameFrame", hook].map(|h| format!(r#"{{"hook": "{h}", "part": "main.lua"}}"#)).join(", ");
        let set = self.put(format!(r#"{{"format": 1, "name": "Rules", "version": "1", "requires": {{"hooks": 1, "lua": 1}}, "parts": [{{"kind": "lua", "name": "main.lua", "digest": "{part}"}}], "hooks": [{hooks}], "data_keys": {{"unit": ["limited"]}}}}"#).as_bytes());
        let [(red, _), (blue, _)] = btm_made_data::SIDES;
        let head = format!("map {}\ngame_seed 7\nticks 100000\nstart_positions fixed\nplayer0.side {red}\nplayer1.side {blue}\n", btm_made_data::MAP);
        let at = |file: &str| self.0.join(file).to_str().unwrap().to_string();
        std::fs::write(at("scenario.txt"), head + scenario).unwrap();
        std::fs::write(at("script.txt"), "").unwrap();
        let done = Command::new(env!("CARGO_BIN_EXE_btm-playtest"))
            .args(["--headless", "--game", &at("game"), "--scenario", &at("scenario.txt"), "--script", &at("script.txt"), "--tick-ms", "1", "--frames", "602"])
            .args(["--mod-store", &at("store"), "--mod-set", &set, "--client-mod", &client])
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&done.stdout).into_owned() + &String::from_utf8_lossy(&done.stderr);
        assert!(done.status.success() && !said.contains("Orders: "), "{said}");
        said.lines().filter_map(|l| l.split_once("mods: Rules: ")).map(|l| l.1.trim_start_matches("say: ").to_string()).collect()
    }
}

#[test]
fn a_mod_hears_each_command_with_the_units_it_is_for() {
    let script = r#"
Mod.on("AllowCommand", function(player, command, x, z, target, what, amount, queued, units, answers, more)
  assert(more == nil and #answers == #units and player == 0)
  local list = {}
  for i, u in ipairs(units) do
    assert(#u == 2 and answers[i] == 1)
    list[i] = name(u[1]) .. ":" .. u[2]
  end
  if command == 2 or command == 3 then what = Unit.typeName(what) end
  if target >= 0 then target = name(target) end
  say(command, x, z, target, what, amount, queued, table.concat(list, " "))
end)
"#;
    let orders = r#"
  local carts, boss, shop = units("REDCART"), units("REDBOSS")[1], units("REDSHOP")[1]
  if t == 20 then Order.give({carts[1], carts[2], boss, shop}, 2, 1200, 0, 1100, nil, false) end
  if t == 30 then Order.produce(shop, kind("REDCART"), 2) end
  if t == 40 then Order.build({carts[1], boss}, kind("REDPIT"), 60, 50, false) end
  if t == 50 then Order.give({carts[1]}, 9, 800, 0, 900, nil, true) end
  if t == 60 then Order.give({carts[1], carts[2]}, 7, 0, 0, 0, carts[2], false) end
  if t == 70 then Order.produce(shop, kind("REDCART"), -1) end
  if t == 80 then Order.stop(carts) end
"#;
    let said = Dir::new("heard").play(&(PEOPLE.to_string() + CARTS_AND_SHOP), orders, "AllowCommand", script);
    let expected = [
        "1 1200 1100 -1 2 0 0 REDBOSS:26 REDCART:26 REDCART:26",
        "3 -1 -1 -1 REDCART 2 0 REDSHOP:12",
        "2 976 816 -1 REDPIT 1 0 REDBOSS:25",
        "1 800 900 -1 9 0 1 REDCART:29",
        "1 0 0 REDCART 7 0 0 REDCART:18",
        "3 -1 -1 -1 REDCART -1 0 REDSHOP:12",
        "1 -1 -1 -1 0 0 0 REDCART:45 REDCART:45",
    ];
    assert_eq!(said, expected);
}

#[test]
fn a_refused_unit_gets_no_order_and_the_others_do() {
    let script = r#"
local stays, goes
Mod.on("AllowCommand", function(_, command, _, _, _, what, _, _, units)
  if command == 3 then return {Unit.typeName(what) ~= "REDHAND"} end
  goes, stays = units[1][1], units[2][1]
  return {nil, false}
end)
at_end(function()
  local x, _, z = Unit.position(stays)
  say(x, z, Unit.position(goes) > 1000)
  tell()
end)
"#;
    let orders = r#"
  if t == 20 then Order.give(units("REDCART"), 2, 1200, 0, 1100, nil, false) end
  if t == 30 then Order.produce(units("REDSHOP")[1], kind("REDHAND"), 1) end
"#;
    let said = Dir::new("refused").play(&(PEOPLE.to_string() + CARTS_AND_SHOP), orders, "AllowCommand", script);
    assert_eq!(said, ["1060 1000 true", "REDBOSS 1, REDCART 2, REDSHOP 1"]);
}

#[test]
fn a_refused_build_ends_its_order() {
    let script = r#"
Mod.on("AllowBuild", function(player, unit, type, x, z, answer, more)
  assert(more == nil and player == 0 and answer == 1)
  say(name(unit), Unit.typeName(type), x, z)
  return x == 496
end)
at_end(tell)
"#;
    // the commander's second building and the factory's carts are refused, and the commander goes on to its third
    let orders = r#"
  local boss, shop = units("REDBOSS"), units("REDSHOP")[1]
  if t == 20 then
    Order.build(boss, kind("REDPIT"), 30, 60, false)
    Order.build(boss, kind("REDPIT"), 34, 60, true)
    Order.build(boss, kind("REDPIT"), 30, 66, true)
  end
  if t == 30 then Order.produce(shop, kind("REDCART"), 5) end
"#;
    let said = Dir::new("build").play(&(PEOPLE.to_string() + "spawn 5 0 REDSHOP 700 700\n"), orders, "AllowBuild", script);
    let expected = [
        "REDSHOP REDCART 696 608",
        "REDBOSS REDPIT 496 976",
        "REDBOSS REDPIT 560 976",
        "REDBOSS REDPIT 496 1072",
        "REDBOSS 1, REDPIT 2, REDSHOP 1",
    ];
    assert_eq!(said, expected);
}

#[test]
fn a_queued_order_given_again_is_cancelled_and_not_given() {
    // the mod refuses the building, by command 2, and may not keep the player from taking an earlier one back
    let script = r#"
local builds = 0
Mod.on("AllowCommand", function(_, command, x, z, target, what, amount, queued, units)
  local list = {}
  for i, u in ipairs(units) do list[i] = name(u[1]) .. ":" .. u[2] end
  say(command, x, z, target, what == -1 and what or Unit.typeName(what), amount, queued, table.concat(list, " "))
  if command == 2 then builds = builds + 1 end
  return {command ~= 2 or builds < 3}
end)
at_end(tell)
"#;
    let orders = r#"
  local boss = units("REDBOSS")
  if t == 20 then
    Order.build(boss, kind("REDPIT"), 30, 60, false)
    Order.build(boss, kind("REDPIT"), 34, 60, true)
  end
  if t == 22 then Order.build(boss, kind("REDPIT"), 34, 60, true) end
  if t == 24 then Order.build(boss, kind("REDPIT"), 30, 66, true) end
"#;
    let said = Dir::new("again").play(PEOPLE, orders, "AllowCommand", script);
    let expected = [
        "2 496 976 -1 REDPIT 1 0 REDBOSS:25",
        "2 560 976 -1 REDPIT 1 1 REDBOSS:25",
        "4 560 976 -1 -1 0 1 REDBOSS:25",
        "2 496 1072 -1 REDPIT 1 1 REDBOSS:25",
        "REDBOSS 1, REDPIT 1",
    ];
    assert_eq!(said, expected);
}

/// The example of `docs/modding.md`.
#[test]
fn a_mod_limits_the_units_of_a_type() {
    let guide = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/modding.md")).unwrap().replace("\r\n", "\n");
    let at = guide.find("Mod.on(\"AllowBuild\"").unwrap();
    let example = &guide[at..at + guide[at..].find("```").unwrap()];
    let orders = r#"
  if t == 20 then for _, shop in ipairs(units("REDSHOP")) do Order.produce(shop, kind("REDCART"), 1) end end
"#;
    let scenario = PEOPLE.to_string() + "spawn 5 0 REDCART 1000 1000\nspawn 5 0 REDSHOP 700 700\nspawn 5 0 REDSHOP 1000 700\nspawn 5 0 REDSHOP 1300 700\n";
    let play = |name: &str, script: &str| Dir::new(name).play(&scenario, orders, "AllowBuild", &format!("{script}\nat_end(tell)"));
    assert_eq!(play("limit", example), ["REDBOSS 1, REDCART 3, REDSHOP 3"]);
    assert_eq!(play("no-limit", "Mod.on('AllowBuild', function() end)"), ["REDBOSS 1, REDCART 4, REDSHOP 3"]);
}

#[test]
fn a_computer_player_builds_only_what_a_mod_allows() {
    let play = |name: &str, answer: &str| {
        let script = format!("Mod.on(\"AllowBuild\", function() return {answer} end)\nat_end(tell)");
        Dir::new(name).play("player0.controller ai\nplayer1.controller ai\n", "", "AllowBuild", &script)
    };
    assert_eq!(play("ai-no", "false"), ["REDBOSS 1"]);
    let said = play("ai-yes", "nil");
    assert!(said.len() == 1 && said[0].contains(','), "{said:?}");
}
