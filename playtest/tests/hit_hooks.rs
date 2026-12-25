//! The hooks `ProjectileHit` and `WorkAmount` (`specs/hooks.md`, section 4.9) in matches on made game data.
#![cfg(all(feature = "mods", feature = "jit"))]
mod script_match;
use script_match::{Dir, PEOPLE};

/// On dry land, away from the lake: two builders of player 1, one behind the other, and player 0's tower, whose laser fires at the first.
const FIGHT: &str = "spawn 5 0 REDPOST 1000 300\nspawn 5 1 BLUHAND 1160 300\nspawn 5 1 BLUHAND 1210 300\n";
const ATTACK: &str = r#"
  if t == 20 then
    local seen, first = View.units({"id", "x", "own"}), nil
    for i = 1, seen.n do if not seen.own[i] and math.abs(seen.x[i] - 1160) < 16 then first = seen.id[i] end end
    Order.give(units("REDPOST"), 3, 1160, 0, 300, first, false)
    Order.give(units("REDCART"), 3, 1160, 0, 300, first, false)
  end
"#;

/// Before a script: `hands()` are the two builders, the nearer one first.
const HANDS: &str = r#"
local function hands()
  local list = {}
  for _, u in ipairs(Unit.all(1)) do if name(u) == "BLUHAND" then list[#list + 1] = u end end
  table.sort(list, function(a, b) return Unit.position(a) < Unit.position(b) end)
  return list
end
"#;

#[test]
fn a_shot_that_a_mod_refuses_does_no_damage() {
    let play = |name: &str, answer: &str| {
        let script = format!(
            "{HANDS}Mod.on('ProjectileHit', function(unit, weapon, target, cause) return {answer} end)
at_end(function() local s = hands() say(Unit.health(s[1]) < 600, Unit.health(s[2]) < 600) end)"
        );
        Dir::new(name).play(&(PEOPLE.to_string() + FIGHT), ATTACK, &["ProjectileHit"], &script)
    };
    assert_eq!(play("hit-all", "nil"), ["true false"]);
    assert_eq!(play("hit-none", "false"), ["false false"]);
    // what the first one lets through goes on to the second
    assert_eq!(play("hit-through", "target ~= hands()[1]"), ["false true"]);
}

#[test]
fn a_shot_that_hits_has_its_words() {
    let script = r#"
local heard = {}
Mod.on("ProjectileHit", function(unit, weapon, target, cause, x, y, z, player, shot, answer, more)
  assert(more == nil and shot > 0 and answer == 1 and player == 0 and Unit.player(unit) == 0)
  assert(Weapon.name(weapon) == (name(unit) == "REDPOST" and "MADELASER" or "MADECANNON"))
  assert((cause == 0) == (target ~= -1))
  if target ~= -1 then
    local ux, uy, uz = Unit.position(target)
    assert(name(target) == "BLUHAND" and math.abs(x - ux) <= 32 and math.abs(z - uz) <= 32 and y >= uy and y <= uy + 40)
  end
  heard[Weapon.name(weapon) .. " " .. cause] = true
end)
at_end(function()
  local list = {}
  for h in pairs(heard) do list[#list + 1] = h end
  table.sort(list)
  say(table.concat(list, ", "))
end)
"#;
    let said = Dir::new("hit-words").play(&(PEOPLE.to_string() + FIGHT + "spawn 5 0 REDCART 1000 360\n"), ATTACK, &["ProjectileHit"], script);
    assert_eq!(said, ["MADECANNON 0, MADELASER 0"]);
}

#[test]
fn a_shot_refused_at_a_feature_or_the_sea_goes_on_to_the_ground() {
    // a gun fires into the lake, and a laser at the ground behind the tree at 1160, 392
    let guns = PEOPLE.to_string() + "spawn 5 0 REDCART 1360 960\nspawn 5 0 REDPOST 1060 392\n";
    let orders = r#"
  if t == 20 then
    Order.give(units("REDCART"), 3, 1160, 0, 1000, nil, false)
    Order.give(units("REDPOST"), 3, 1200, 0, 392, nil, false)
  end
"#;
    let script = r#"
local fired, landed, met, lowest = 0, 0, {[2] = 0, [3] = 0}, 100
Mod.on("WeaponFired", function() fired = fired + 1 end)
Mod.on("ProjectileHit", function(_, weapon, _, cause, x, y)
  if cause == 1 then
    landed, lowest = landed + 1, math.min(lowest, y)
    return
  end
  assert(cause == (Weapon.name(weapon) == "MADELASER" and 2 or 3))
  met[cause] = met[cause] + 1
  return false
end)
-- every shot but those in the air lands, on the bed of the lake too, whose water is at 50
at_end(function() say(fired - landed <= 2, met[2] > 0, met[3] > 5, lowest < 50) end)
"#;
    let said = Dir::new("hit-on").play(&guns, orders, &["WeaponFired", "ProjectileHit"], script);
    assert_eq!(said, ["true true true true"]);
}

#[test]
fn a_mod_sets_how_fast_a_unit_builds() {
    let orders = r#"
  if t == 20 then Order.build(units("REDBOSS"), kind("REDPIT"), 30, 60, false) end
"#;
    let play = |name: &str, answer: &str| {
        let script = format!(
            r#"
local began
Mod.on("UnitCreated", function(_, ty) if Unit.typeName(ty) == "REDPIT" then began = Game.tick() end end)
Mod.on("UnitFinished", function(_, ty) if Unit.typeName(ty) == "REDPIT" then say(Game.tick() - began) end end)
Mod.on("WorkAmount", function(unit, target, ty, work, amount, more)
  assert(more == nil and amount == 1000 and Unit.type(unit) == ty and name(target) == "REDPIT")
  if work == 2 then return end -- what is being built heals itself too
  assert(work == 0 and name(unit) == "REDBOSS")
  return {answer}
end)
at_end(tell)"#
        );
        Dir::new(name).play(PEOPLE, orders, &["UnitCreated", "UnitFinished", "WorkAmount"], &script)
    };
    let ticks = |said: &[String]| said[0].parse::<i32>().unwrap_or_else(|_| panic!("{said:?}"));
    let (as_ever, twice, half) = (ticks(&play("work-as", "nil")), ticks(&play("work-twice", "2000")), ticks(&play("work-half", "500")));
    assert!((as_ever - 2 * twice).abs() <= 4 && (half - 2 * as_ever).abs() <= 4, "{as_ever} {twice} {half}");
    assert_eq!(play("work-none", "0"), ["REDBOSS 1, REDPIT 1"], "it is begun and never finished");
}

#[test]
fn a_mod_sets_how_fast_a_unit_heals() {
    // the first builder under fire
    let fight = PEOPLE.to_string() + FIGHT;
    let health = |name: &str, answer: &str| {
        let script = format!(
            r#"
Mod.on("WorkAmount", function(unit, target, ty, work) assert(work == 2 and unit == target) return {answer} end)
at_end(function() say((Unit.health(hands()[1]))) end)"#
        );
        let said = Dir::new(name).play(&fight, ATTACK, &["WorkAmount"], &format!("{HANDS}{script}"));
        said[0].parse::<i32>().unwrap_or_else(|_| panic!("{said:?}"))
    };
    let none = health("heal-none", "0");
    let [half, as_ever, thrice] = [("heal-half", "500"), ("heal-as", "nil"), ("heal-thrice", "3000")].map(|(n, a)| health(n, a) - none);
    assert!(none < 600 && as_ever > 20, "{none} {as_ever}");
    assert!((2 * half - as_ever).abs() <= 1 && thrice == 3 * as_ever, "{half} {as_ever} {thrice}");
}

#[test]
fn a_shot_refused_at_the_ground_is_gone_at_once() {
    // every shot goes through the first builder and stops in the ground behind it, where it is asked about once
    let one = PEOPLE.to_string() + "spawn 5 0 REDPOST 1000 300\nspawn 5 1 BLUHAND 1160 300\n";
    let script = r#"
local fired, landed, others = 0, 0, 0
Mod.on("WeaponFired", function() fired = fired + 1 end)
Mod.on("ProjectileHit", function(_, _, _, cause)
  if cause == 1 then landed = landed + 1 elseif cause ~= 0 then others = others + 1 end
  return false
end)
at_end(function() say(fired > 10, fired - landed <= 1, others) end)
"#;
    assert_eq!(Dir::new("hit-ground").play(&one, ATTACK, &["WeaponFired", "ProjectileHit"], script), ["true true 0"]);
}

#[test]
fn a_mod_sets_how_fast_a_unit_repairs() {
    let site = PEOPLE.to_string() + "spawn 5 0 REDGEN 1000 300\nspawn 5 0 REDHAND 1090 300\n";
    let orders = r#"
  if t == 500 then Order.give(units("REDHAND"), 8, 1000, 0, 300, units("REDGEN")[1], false) end
"#;
    let health = |name: &str, answer: &str| {
        let script = format!(
            r#"
Mod.on("UnitCreated", function(unit, ty)
  if Unit.typeName(ty) ~= "REDGEN" then return end
  local x, y, z = Unit.position(unit)
  for _ = 1, 6 do Mod.send(string.pack("<I4I4I4i4i4i4", 265, 0, 3, x << 16, y << 16, z << 16)) end
end)
Mod.on("WorkAmount", function(unit, target, ty, work, amount)
  if work == 2 then return end
  assert(work == 1 and name(unit) == "REDHAND" and name(target) == "REDGEN" and amount == 1000)
  return {answer}
end)
at_end(function() for _, u in ipairs(Unit.all(0)) do if name(u) == "REDGEN" then say((Unit.health(u))) end end end)"#
        );
        let said = Dir::new(name).play(&site, orders, &["UnitCreated", "WorkAmount"], &script);
        said[0].parse::<i32>().unwrap_or_else(|_| panic!("{said:?}"))
    };
    let none = health("repair-none", "0");
    let [half, as_ever, thrice] = [("repair-half", "500"), ("repair-as", "nil"), ("repair-thrice", "3000")].map(|(n, a)| health(n, a) - none);
    assert!(as_ever > 20 && none + thrice < 300, "{none} {as_ever} {thrice}");
    assert!((2 * half - as_ever).abs() <= 1 && thrice == 3 * as_ever, "{half} {as_ever} {thrice}");
}
