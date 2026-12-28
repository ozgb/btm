//! The hooks `AllowCommand` and `AllowBuild` (`specs/hooks.md`, section 4.9) in matches on made game data.
#![cfg(all(feature = "mods", feature = "jit"))]
mod script_match;
use script_match::{Dir, PEOPLE};

const CARTS_AND_SHOP: &str = "spawn 5 0 REDCART 1000 1000\nspawn 5 0 REDCART 1060 1000\nspawn 5 0 REDSHOP 700 700\n";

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
    let said = Dir::new("heard").play(&(PEOPLE.to_string() + CARTS_AND_SHOP), orders, &["AllowCommand"], script);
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
    let said = Dir::new("refused").play(&(PEOPLE.to_string() + CARTS_AND_SHOP), orders, &["AllowCommand"], script);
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
    let said = Dir::new("build").play(&(PEOPLE.to_string() + "spawn 5 0 REDSHOP 700 700\n"), orders, &["AllowBuild"], script);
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
    let said = Dir::new("again").play(PEOPLE, orders, &["AllowCommand"], script);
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
    let play = |name: &str, script: &str| Dir::new(name).play(&scenario, orders, &["AllowBuild"], &format!("{script}\nat_end(tell)"));
    assert_eq!(play("limit", example), ["REDBOSS 1, REDCART 3, REDSHOP 3"]);
    assert_eq!(play("no-limit", "Mod.on('AllowBuild', function() end)"), ["REDBOSS 1, REDCART 4, REDSHOP 3"]);
}

#[test]
fn a_computer_player_builds_only_what_a_mod_allows() {
    let play = |name: &str, answer: &str| {
        let script = format!("Mod.on(\"AllowBuild\", function() return {answer} end)\nat_end(tell)");
        Dir::new(name).play("player0.controller ai\nplayer1.controller ai\n", "", &["AllowBuild"], &script)
    };
    assert_eq!(play("ai-no", "false"), ["REDBOSS 1"]);
    let said = play("ai-yes", "nil");
    assert!(said.len() == 1 && said[0].contains(','), "{said:?}");
}
