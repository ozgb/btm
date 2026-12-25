//! A shot's number, the hook `ProjectileCreated`, and the changes that steer, move and end one shot (`specs/hooks.md`, sections 4.5 and 4.9)
//! in matches on made game data.
#![cfg(all(feature = "mods", feature = "jit"))]
mod script_match;
use script_match::{Dir, PEOPLE};

/// On dry land: player 0's tower and cart, which fire at the nearer one of player 1's two builders.
const FIGHT: &str = "spawn 5 0 REDPOST 1000 300\nspawn 5 0 REDCART 1000 360\nspawn 5 1 BLUHAND 1160 300\nspawn 5 1 BLUHAND 1210 300\n";
const ATTACK: &str = r#"
  if t == 20 then
    local seen, first = View.units({"id", "x", "own"}), nil
    for i = 1, seen.n do if not seen.own[i] and math.abs(seen.x[i] - 1160) < 16 then first = seen.id[i] end end
    Order.give(units("REDPOST"), 3, 1160, 0, 300, first, false)
    Order.give(units("REDCART"), 3, 1160, 0, 300, first, false)
  end
"#;

/// `set(shot, what, {...})` sets parts of a shot, with places and speeds in world units, and `finish(shot, explode)` ends it. `hands()` are the
/// two builders, the nearer one first.
const CHANGES: &str = r#"
local PLACE, VELOCITY, TARGET, TARGET_PLACE, TICKS, OWNER = 1, 2, 4, 8, 16, 32
local function set(shot, what, v)
  local function at(p) p = p or {0, 0, 0} return p[1] << 16, p[2] << 16, p[3] << 16 end
  local x, y, z = at(v.place)
  local vx, vy, vz = at(v.velocity)
  local tx, ty, tz = at(v.aim)
  return Mod.send(string.pack("<I4I4i4I4i4i4i4i4i4i4i4i4i4i4i4i4", 65537, 0, shot, what, x, y, z, vx, vy, vz, v.target or -1, tx, ty, tz, v.ticks or 0, v.owner or -1))
end
local function finish(shot, explode) return Mod.send(string.pack("<I4I4i4I4", 65538, 0, shot, explode)) end
local function hands()
  local list = {}
  for _, u in ipairs(Unit.all(1)) do if name(u) == "BLUHAND" then list[#list + 1] = u end end
  table.sort(list, function(a, b) return Unit.position(a) < Unit.position(b) end)
  return list
end
"#;

fn play(name: &str, hooks: &[&str], script: &str) -> Vec<String> {
    Dir::new(name).play(&(PEOPLE.to_string() + FIGHT), ATTACK, hooks, &format!("{CHANGES}{script}"))
}

#[test]
fn a_shot_keeps_its_number_from_its_start_to_its_end() {
    let script = r#"
local made, hit, last = {}, 0, 0
Mod.on("ProjectileCreated", function(unit, weapon, target, shot, x, y, z, player, more)
  assert(more == nil and player == 0 and Unit.player(unit) == 0 and shot == last + 1)
  assert(Weapon.name(weapon) == (name(unit) == "REDPOST" and "MADELASER" or "MADECANNON"))
  local ux, _, uz = Unit.position(unit)
  assert(math.abs(x - ux) < 40 and math.abs(z - uz) < 40 and y > 0)
  made[shot], last = {unit, weapon}, shot
end)
Mod.on("ProjectileHit", function(unit, weapon, _, _, _, _, _, _, shot)
  assert(made[shot][1] == unit and made[shot][2] == weapon)
  made[shot], hit = nil, hit + 1
end)
at_end(function()
  local left = 0
  for _ in pairs(made) do left = left + 1 end
  say(last > 5, hit > 5, left <= 3)
end)
"#;
    assert_eq!(play("shot-number", &["ProjectileCreated", "ProjectileHit"], script), ["true true true"]);
}

#[test]
fn a_mod_ends_a_shot() {
    // at the farther builder, which nobody aims at
    let script = |explode: u32| {
        format!(
            r#"
local hits, hurt, far = 0, {{}}, nil
Mod.on("ProjectileCreated", function(_, _, _, shot)
  far = far or hands()[2]
  if (Unit.health(far) or 0) < 1 then return finish(shot, 0) end
  local x, y, z = Unit.position(far)
  set(shot, PLACE, {{place = {{x, y + 6, z}}}})
  finish(shot, {explode})
end)
Mod.on("ProjectileHit", function() hits = hits + 1 end)
Mod.on("UnitDamaged", function(unit) hurt[unit] = true end)
at_end(function() say(hits, hurt[far] == true) end)
"#
        )
    };
    let hooks = ["ProjectileCreated", "ProjectileHit", "UnitDamaged"];
    assert_eq!(play("shot-gone", &hooks, &script(0)), ["0 false"]);
    assert_eq!(play("shot-boom", &hooks, &script(1)), ["0 true"]);
}

#[test]
fn a_mod_moves_a_shot() {
    let script = r#"
local met, near, far = {}, nil, nil
Mod.on("ProjectileCreated", function(_, _, _, shot)
  if not far then near, far = hands()[1], hands()[2] end
  if (Unit.health(far) or 0) < 1 then return finish(shot, 0) end
  local x, y, z = Unit.position(far)
  assert(set(shot, PLACE, {place = {x - 14, y + 6, z}}) > 0)
end)
Mod.on("ProjectileHit", function(_, _, target, cause) if cause == 0 then met[target] = true end end)
at_end(function() say(met[near] == true, met[far] == true) end)
"#;
    assert_eq!(play("shot-place", &["ProjectileCreated", "ProjectileHit"], script), ["false true"]);
}

#[test]
fn a_mod_turns_a_shot_back_on_the_one_who_fired_it() {
    let script = r#"
local met, whose, away = nil, nil, nil
Mod.on("ProjectileCreated", function(unit, weapon, _, shot)
  local x, y, z = Unit.position(unit)
  if name(unit) == "REDPOST" then
    -- from the builder's side, at the tower, and now the builder's
    set(shot, PLACE | VELOCITY | OWNER | TICKS, {place = {x + 60, y + 8, z}, velocity = {-8, 0, 0}, ticks = 60, owner = hands()[1]})
  else
    set(shot, VELOCITY, {velocity = {0, 0, 6}})
  end
end)
Mod.on("ProjectileHit", function(unit, weapon, target, cause, x, y, z, player)
  if Weapon.name(weapon) == "MADELASER" then
    if cause == 0 and name(target) == "REDPOST" then met, whose = true, name(unit) .. " " .. player end
  else
    away = z > 380
  end
end)
at_end(function() say(met, whose, away) end)
"#;
    assert_eq!(play("shot-back", &["ProjectileCreated", "ProjectileHit"], script), ["true BLUHAND 1 true"]);
}

#[test]
fn a_change_of_no_shot_or_with_a_bad_part_is_refused() {
    let script = r#"
local sent, first = nil, nil
Mod.on("ProjectileCreated", function(_, _, _, shot)
  if sent then return end
  sent, first = {
    set(shot, TICKS, {ticks = 50}), set(shot, 0, {}), set(shot, 64, {}), set(shot + 1000, TICKS, {}), set(0, TICKS, {}), set(shot, TICKS, {ticks = -1}),
    set(shot, TARGET, {target = -2}), set(shot, OWNER, {owner = 5000}), set(shot, VELOCITY, {velocity = {32767, 32767, 0}}), set(shot, TARGET | TARGET_PLACE, {}),
    finish(shot, 2), finish(shot, 0), finish(shot, 0),
  }, Game.tick()
end)
each_tick(function(t)
  if first and t == first + 1 then
    local list = {}
    for i, s in ipairs(sent) do list[i] = Mod.outcome(s) end
    say(table.concat(list, ""))
  end
end)
"#;
    assert_eq!(play("shot-bad", &["ProjectileCreated"], script), ["1000000001010"]);
}

#[test]
fn the_references_shield_sends_a_shot_back() {
    let page = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/modding-reference.md")).unwrap().replace("\r\n", "\n");
    let part = page.split_once("### Steering a shot").unwrap().1;
    let example = part.split_once("```lua\n").unwrap().1.split_once("```").unwrap().0;
    assert!(example.contains("\"ARMSHLD\"") && example.contains("end, {key = \"laser\"})"));
    let example = example.replace("ARMSHLD", "BLUHAND").replace(", {key = \"laser\"}", "");
    let script = format!(
        "do {example} end
local hurt = {{}}
Mod.on('UnitDamaged', function(unit, _, _, by) hurt[name(unit) .. ' by ' .. (by == -1 and 'none' or name(by))] = true end)
at_end(function() say(hurt['REDPOST by BLUHAND'] == true, hurt['BLUHAND by REDPOST'] == true) end)"
    );
    assert_eq!(Dir::new("shot-shield").play(&(PEOPLE.to_string() + FIGHT), ATTACK, &["ProjectileHit", "UnitDamaged"], &script), ["true false"]);
}
