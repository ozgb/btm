//! The hooks `AllowPatrolWork`, `AllowGuardMove` and `AllowSiteClearing` (`specs/hooks.md`, section 4.9) in matches on made game
//! data, with a builder on the ground and one in the air.
#![cfg(all(feature = "mods", feature = "jit"))]
mod script_match;
use script_match::{Dir, PEOPLE};

/// The builder `REDHAND` as an aircraft.
const FLIES: [(&str, &str, &str); 2] = [("REDHAND", "canfly", "1"), ("REDHAND", "cruisealt", "80")];

/// The builder `REDHAND` on hold position.
const HOLDS: (&str, &str, &str) = ("REDHAND", "StandingMoveOrder", "0");

/// A long sight, which is how far a patrol looks for work, so that it finds some of the map's trees, and the speed to reach them.
const SEES: [(&str, &str, &str); 2] = [("REDHAND", "SightDistance", "500"), ("REDHAND", "MaxVelocity", "6")];

fn dir(name: &str, flies: bool) -> Dir {
    Dir::changed(name, if flies { &FLIES } else { &[] })
}

fn patrol_dir(name: &str, flies: bool) -> Dir {
    let mut units = SEES.to_vec();
    if flies {
        units.extend(FLIES);
    }
    Dir::changed(name, &units)
}

/// What a patrolling builder does between tick 370 and tick 550 with a damaged building, an unfinished one and trees about it: whether the
/// damaged one gained health, whether the unfinished one did, and whether a tree was reclaimed. `rule` is the mod's handler.
fn patrol(dir: Dir, flies: bool, rule: &str) -> Vec<String> {
    let script = format!(
        r#"
local damaged, unfinished, last, rose, reclaimed = nil, nil, {{}}, {{false, false}}, false
local function gens()
  for _, u in ipairs(Unit.all(0)) do
    if name(u) == "REDGEN" then
      if Unit.finished(u) then damaged = u else unfinished = u end
    end
  end
end
-- nothing heals itself, and there is energy to repair with and little metal, so that a patrol on the ground reclaims
Mod.on("WorkAmount", function(_, _, _, work) if work == 2 then return 0 end end)
Mod.on("DamageAmount", function(unit) if name(unit) == "REDGEN" then return 200 end end)
Mod.on("FeatureDestroyed", function(_, _, _, cause) if cause == 2 and Game.tick() > 370 then reclaimed = true end end)
each_tick(function(t)
  Mod.send(string.pack("<I4I4I4I4I4f", 197, 0, 0, 0, 0, 1000))
  Mod.send(string.pack("<I4I4I4I4I4f", 197, 0, 0, 1, 0, 150))
  if t == 345 then
    gens()
    local x, y, z = Unit.position(damaged)
    Mod.send(string.pack("<I4I4I4i4i4i4", 265, 0, Weapon.find("MADEPOP"), x << 16, y << 16, z << 16))
  end
  -- whether either has gained health since the patrol began
  if t > 370 then
    for i, u in ipairs({{damaged, unfinished}}) do
      local h = Unit.health(u)
      if h and last[i] and h > last[i] then rose[i] = true end
      last[i] = h
    end
  end
end)
at_end(function() say(rose[1], rose[2], reclaimed) end)
{rule}
"#
    );
    // another builder starts the unfinished one and goes away
    let orders = r#"
  local hands = units("REDHAND")
  table.sort(hands)
  local patrols, other = hands[1], hands[2]
  if t == 20 then Client.log("built " .. tostring(Order.build({other}, kind("REDGEN"), 45, 35, false))) end
  if t == 330 then Order.give({other}, 2, 200, 0, 1500, nil, false) end
  if t == 360 then Order.give({patrols}, 9, 740, 0, 700, nil, false) end
"#;
    // an aircraft looks for features no further than 120 units along x and z, at points 48 apart: from here one of them is on a tree
    let at = if flies { "720 720" } else { "660 700" };
    let scenario = PEOPLE.to_string() + &format!("spawn 5 0 REDHAND {at}\nspawn 5 0 REDHAND 760 520\nspawn 5 0 REDGEN 660 780\n");
    dir.play(&scenario, orders, &["WorkAmount", "DamageAmount", "FeatureDestroyed", "AllowPatrolWork"], &script)
}

/// A rule that allows the works listed and notes each one asked about.
fn only(works: &str) -> String {
    format!(
        r#"Mod.on("AllowPatrolWork", function(unit, work, type, stance, answer, more)
  assert(more == nil and answer == 1 and name(unit) == "REDHAND" and Unit.type(unit) == type and stance == 1 and work >= 1 and work <= 3)
  if not ("{works}"):find(tostring(work)) then return false end
end)"#
    )
}

#[test]
fn a_patrol_looks_only_for_the_work_that_a_mod_allows() {
    for flies in [false, true] {
        let play = |name: &str, works: &str| patrol(patrol_dir(&format!("{name}-{flies}"), flies), flies, &only(works));
        assert_eq!(play("none", ""), ["false false false"], "{flies}");
        assert_eq!(play("repair", "1"), ["true false false"], "{flies}");
        assert_eq!(play("help", "2"), ["false true false"], "{flies}");
        assert_eq!(play("reclaim", "3"), ["false false true"], "{flies}");
        // with no opinion the patrol repairs and helps as ever
        let all = patrol(patrol_dir(&format!("all-{flies}"), flies), flies, "Mod.on('AllowPatrolWork', function() end)");
        assert!(all[0].starts_with("true ") || all[0].starts_with("false true "), "{all:?}");
    }
}

/// The example of `docs/modding-reference.md` that starts with `start`.
fn example(start: &str) -> String {
    let guide = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/modding-reference.md")).unwrap().replace("\r\n", "\n");
    let at = guide.find(start).unwrap();
    guide[at..at + guide[at..].find("```").unwrap()].to_string()
}

#[test]
fn a_patrol_on_hold_position_only_reclaims_with_the_example() {
    let rule = example("Mod.on(\"AllowPatrolWork\"");
    assert_eq!(patrol(Dir::changed("hold", &[HOLDS, SEES[0], SEES[1]]), false, &rule), ["false false true"]);
    assert_ne!(patrol(patrol_dir("maneuver", false), false, &rule), ["false false true"]);
}

/// A builder sent to guard a factory from afar, which makes one cart from tick 200 on: where it is when the cart is done and at tick 550,
/// and whether a guard asked about it with and without work done.
fn guard(dir: Dir, rule: &str) -> Vec<String> {
    let script = format!(
        r#"
local done, settled, hand
local asked = 0
local function place() local x, _, z = Unit.position(hand) return {{x, z}} end
-- an aircraft with nowhere to go still drifts a little
local function there(p) local q = place() return math.abs(p[1] - q[1]) + math.abs(p[2] - q[2]) < 48 end
Mod.on("WorkAmount", function(_, _, _, work) if work == 0 then return 3000 end end)
Mod.on("UnitFinished", function(unit, type, player, builder)
  if name(unit) == "REDCART" then done = place() end
end)
each_tick(function(t)
  if not hand then for _, u in ipairs(Unit.all(0)) do if name(u) == "REDHAND" then hand = u end end end
  -- at tick 199 where it is before the factory has anything to build
  if t == 199 then local p = place() say(p[1] .. "," .. p[2]) end
  if t == 450 then settled = place() end
end)
local on = Mod.on
function Mod.on(hook, handler)
  on(hook, function(...)
    if hook == "AllowGuardMove" then asked = asked + 1 end
    return handler(...)
  end)
end
at_end(function()
  local p = place()
  say(there(done), there(settled), p[1] .. "," .. p[2])
  -- about once a second, so no more than one a second and a few over the 600 ticks
  if asked > 25 then say("asked", asked) end
end)
{rule}
"#
    );
    let orders = r#"
  if t == 20 then Order.give(units("REDHAND"), 7, 0, 0, 0, units("REDSHOP")[1], false) end
  if t == 200 then Order.produce(units("REDSHOP")[1], kind("REDCART"), 1) end
"#;
    let scenario = PEOPLE.to_string() + "spawn 5 0 REDSHOP 700 700\nspawn 5 0 REDHAND 1000 700\n";
    dir.play(&scenario, orders, &["WorkAmount", "UnitFinished", "AllowGuardMove"], &script)
}

#[test]
fn a_guard_stays_where_it_is_when_a_mod_refuses() {
    for flies in [false, true] {
        let play = |name: &str, rule: &str| guard(dir(&format!("{name}-{flies}"), flies), rule);
        let goes = play("goes", "Mod.on('AllowGuardMove', function() end)");
        assert!(goes[0] != "1000,700" && goes[1].starts_with("false "), "{flies}: {goes:?}");
        // the builder of the example stays where the build left it
        let stays = play("stays", &example("Mod.on(\"AllowGuardMove\""));
        assert!(stays[0] == goes[0] && stays[1].starts_with("true "), "{flies}: {stays:?}");
        // refused from the first, it doesn't leave its spawn place until there is something to help with
        let never = play("never", "Mod.on('AllowGuardMove', function() return false end)");
        assert_eq!(never[0], "1000,700", "{flies}");
        for said in [&goes, &stays, &never] {
            assert!(!said.iter().any(|l| l.starts_with("asked")), "{flies}: {said:?}");
        }
    }
}

#[test]
fn a_guard_tells_whether_it_has_given_work() {
    let rule = r#"
local told = {}
Mod.on("AllowGuardMove", function(unit, guarded, type, worked, answer, more)
  assert(more == nil and answer == 1 and name(unit) == "REDHAND" and name(guarded) == "REDSHOP" and Unit.type(unit) == type)
  if not told[worked] then told[worked] = true say("worked", worked, Game.tick() > 200) end
end)
"#;
    let said = guard(Dir::new("worked"), rule);
    let words: Vec<&String> = said.iter().filter(|l| l.starts_with("worked")).collect();
    assert_eq!(words, ["worked 0 false", "worked 1 true"], "{said:?}");
}

/// A builder ordered to build where two idle carts turn up before it arrives: what the hook said, and what there is at tick 550.
fn site(dir: Dir, answer: &str) -> Vec<String> {
    let script = format!(
        r#"
local first = {{}}
Mod.on("AllowSiteClearing", function(player, builder, type, x, z, unit, tries, engine, more)
  assert(more == nil and engine == 2 and player == 0)
  if not first[unit] then first[unit] = true say(name(builder), Unit.typeName(type), x, z, name(unit), unit, tries) end
  return {answer}
end)
at_end(tell)
"#
    );
    let orders = r#"
  if t == 10 then Client.log("built " .. tostring(Order.build(units("REDHAND"), kind("REDPIT"), 20, 56, false))) end
"#;
    let scenario = PEOPLE.to_string() + "spawn 5 0 REDHAND 200 900\nspawn 20 0 REDCART 318 912\nspawn 20 0 REDCART 354 912\n";
    dir.play(&scenario, orders, &["AllowSiteClearing"], &script)
}

#[test]
fn a_blocked_site_is_cleared_of_idle_units_when_a_mod_says_so() {
    for flies in [false, true] {
        let asks = ["REDHAND REDPIT 336 912 REDCART 3 0", "REDHAND REDPIT 336 912 REDCART 4 0"];
        let cleared = site(dir(&format!("cleared-{flies}"), flies), "true");
        assert_eq!(cleared, [asks[0], asks[1], "REDBOSS 1, REDCART 2, REDHAND 1, REDPIT 1"], "{flies}");
        // the game says no, and the builder gives up as ever
        let blocked = site(dir(&format!("blocked-{flies}"), flies), "nil");
        assert_eq!(blocked, [asks[0], asks[1], "REDBOSS 1, REDCART 2, REDHAND 1"], "{flies}");
    }
}

#[test]
fn the_example_clears_a_site() {
    let script = example("Mod.on(\"AllowSiteClearing\"") + "at_end(tell)";
    let orders = r#"
  if t == 10 then Order.build(units("REDHAND"), kind("REDPIT"), 20, 56, false) end
"#;
    let scenario = PEOPLE.to_string() + "spawn 5 0 REDHAND 200 900\nspawn 20 0 REDCART 336 912\n";
    let said = Dir::new("example-site").play(&scenario, orders, &["AllowSiteClearing"], &script);
    assert_eq!(said, ["REDBOSS 1, REDCART 1, REDHAND 1, REDPIT 1"]);
}

/// A longer match between two copies of btm with the three hooks in use, as the examples use them: both see the same and stay in step.
#[cfg(feature = "jit")]
#[test]
fn two_machines_agree_on_what_builders_do() {
    let script = format!(
        r#"
local counts = {{ AllowPatrolWork = 0, AllowGuardMove = 0, AllowSiteClearing = 0 }}
local on = Mod.on
function Mod.on(hook, handler)
  on(hook, function(...)
    counts[hook] = counts[hook] + 1
    return handler(...)
  end)
end
{}
{}
{}
each_tick(function(t)
  if t == 600 then for _, hook in ipairs({{"AllowPatrolWork", "AllowGuardMove", "AllowSiteClearing"}}) do say(hook, counts[hook]) end end
end)
"#,
        "Mod.on('AllowPatrolWork', function(unit, work) if work == 2 then return false end end)",
        example("Mod.on(\"AllowGuardMove\""),
        example("Mod.on(\"AllowSiteClearing\"")
    );
    // the host's builders: one patrols, one guards a factory, and one builds where two idle carts stand
    let scenario = "spawn 5 0 REDSHOP 700 700\nspawn 5 0 REDHAND 1000 700\nspawn 5 0 REDHAND 200 900\nspawn 5 0 REDHAND 660 300\nspawn 60 0 REDCART 318 912\nspawn 60 0 REDCART 354 912\n";
    let orders = r#"
  if not units("REDBOSS")[1] then return end
  local function hand(i) return {units("REDHAND")[i]} end
  -- a frame may come after more than one tick, so each order is given at the first frame it is due
  done = done or {}
  local function due(name, tick) if t >= tick and not done[name] then done[name] = true return true end end
  if due("build", 8) then Order.build(hand(2), kind("REDPIT"), 20, 56, false) end
  if due("others", 30) then
    Order.give(hand(1), 7, 0, 0, 0, units("REDSHOP")[1], false)
    Order.give(hand(3), 9, 760, 0, 300, nil, false)
  end
  if due("carts", 200) then Order.produce(units("REDSHOP")[1], kind("REDCART"), 2) end
"#;
    let hooks = ["AllowPatrolWork", "AllowGuardMove", "AllowSiteClearing"];
    let [(host, a), (guest, b)] = Dir::new("pair-builders").pair(scenario, orders, &hooks, &script, [6000, 6000]);
    assert_eq!(host, guest);
    // the two compare the hash of the match and of the mods' memory as they go
    assert!(!a.contains("desync") && !b.contains("desync"), "{a}{b}");
    assert_eq!(host.len(), 3, "{host:?}");
    assert!(host.iter().all(|l| !l.ends_with(" 0")), "{host:?}");
}
