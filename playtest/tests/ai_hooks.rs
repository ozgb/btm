//! The hooks of computer players, `AIBuildRating`, `AIBuilderLimit`, `AIStockpile` and `AllowComputerPlay` (`specs/hooks.md`, section
//! 4.9), in matches on made game data.
#![cfg(all(feature = "mods", feature = "jit"))]
mod script_match;
use script_match::Dir;

const COMPUTERS: &str = "player0.controller ai\nplayer1.controller ai\n";
/// What both computer players have at the end, and where: matches that differ in a draw of the computer's differ here.
const PLACES: &str = r#"
at_end(function()
  tell()
  local all = {}
  for _, u in ipairs(Unit.all()) do local x, y, z = Unit.position(u) all[#all + 1] = name(u) .. " " .. x .. " " .. z end
  say(table.concat(all, ", "))
end)
"#;

fn play(name: &str, hooks: &[&str], script: &str) -> Vec<String> {
    // the commander is one that can capture, which is what the game calls a commander
    let dir = Dir::with(name, |files| edit(files, "units/REDBOSS.fbi", "{", "{\n\tcancapture=1;"));
    dir.play(COMPUTERS, "", hooks, &format!("{script}\n{PLACES}"))
}

fn edit(files: &mut [(String, Vec<u8>)], path: &str, from: &str, to: &str) {
    let file = files.iter_mut().find(|f| f.0 == path).unwrap();
    let text = String::from_utf8(file.1.clone()).unwrap();
    assert!(text.contains(from), "{path}: {text}");
    file.1 = text.replacen(from, to, if from == "{" { 1 } else { usize::MAX }).into_bytes();
}

#[test]
fn a_mod_rates_what_a_computer_player_builds() {
    let plain = play("rating-none", &[], "");
    assert!(plain[0].contains("REDBOSS 1, "), "{plain:?}");
    // an answer that keeps the rating changes no draw
    let kept = play("rating-kept", &["AIBuildRating"], "Mod.on('AIBuildRating', function(player, builder, type, rating) return rating end)");
    assert_eq!(kept, plain);
    let none = play("rating-zero", &["AIBuildRating"], "Mod.on('AIBuildRating', function() return 0 end)");
    assert_eq!(none[0], "REDBOSS 1");
    // only towers, whatever the game would rate them
    let towers = r#"
Mod.on('AIBuildRating', function(player, builder, type, rating)
  assert(Unit.player(builder) == player)
  return Unit.typeName(type):sub(4) == "POST" and 100 or 0
end)"#;
    let said = play("rating-posts", &["AIBuildRating"], towers);
    assert!(said[0].starts_with("REDBOSS 1, REDPOST "), "{said:?}");
    assert!(!said[0].contains("REDGEN") && !said[0].contains("REDPIT") && !said[0].contains("REDSHOP"), "{said:?}");
}

#[test]
fn a_mod_says_how_long_a_computer_players_commander_builds() {
    let plain = play("limit-none", &[], "");
    let kept = play("limit-kept", &["AIBuilderLimit"], "Mod.on('AIBuilderLimit', function(player, builders, limit) assert(limit == 5) return limit end)");
    assert_eq!(kept, plain);
    // the commander is the only unit that builds, and at a limit of 1 it builds no more
    let script = r#"
Mod.on('AIBuilderLimit', function(player, builders) return 1 end)"#;
    let none = play("limit-one", &["AIBuilderLimit"], script);
    assert_eq!(none[0], "REDBOSS 1");
}

/// A tower with a weapon that is stockpiled and fired by command, as a missile launcher is.
#[allow(clippy::ptr_arg)] // Dir::with hands the list of files
fn launcher(files: &mut Vec<(String, Vec<u8>)>) {
    edit(files, "units/REDPOST.fbi", "MADELASER", "MADEMISSILE");
    let weapons = files.iter_mut().find(|f| f.0 == "weapons/made.tdf").unwrap();
    weapons.1.extend_from_slice(
        b"[MADEMISSILE]\n{\nID=6;\nname=MADEMISSILE;\nrange=300;\nreloadtime=1;\nweaponvelocity=400;\nareaofeffect=16;\nlineofsight=1;\nturret=1;\nrendertype=0;\ncolor=1;\n\
          tolerance=3000;\nstockpile=1;\ncommandfire=1;\nmetalpershot=5;\nenergypershot=20;\nsoundstart=made;\nsoundhit=made;\n[DAMAGE]\n{\ndefault=25;\n}\n}\n",
    );
}

#[test]
fn a_computer_player_stockpiles_and_fires_when_a_mod_has_it() {
    let scenario = format!("{COMPUTERS}spawn 5 0 REDPOST 800 300\nspawn 5 1 BLUGEN 1000 300\n");
    let count = r#"
local shots, most, orders = 0, 0, 0
local missile = Weapon.find("MADEMISSILE")
Mod.on("WeaponFired", function(unit, slot, weapon) if weapon == missile then shots = shots + 1 end end)
at_end(function() say(shots > 0 and "fired" or "no shot", most, orders > 0) end)
"#;
    let example = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/modding-reference.md")).unwrap();
    let at = example.find("Mod.on(\"AIStockpile\"").unwrap();
    let example = &example[at..at + example[at..].find("```").unwrap()];
    // the reference's example, with a note of what it was told
    let script = format!(
        r#"{count}
local on = Mod.on
Mod.on = function(hook, fn)
  on(hook, function(player, unit, type, slot, held, rounds)
    assert(player == 0 and Unit.typeName(type) == "REDPOST" and slot == 0 and rounds == 0)
    local more = fn(player, unit, type, slot, held, rounds)
    orders, most = orders + more, math.max(most, held + more)
    return more
  end)
end
{example}"#
    );
    let dir = Dir::with("stock-on", launcher);
    assert_eq!(dir.play(&scenario, "", &["AIStockpile", "WeaponFired"], &script), ["fired 3 true"]);
    let dir = Dir::with("stock-off", launcher);
    assert_eq!(dir.play(&scenario, "", &["WeaponFired"], count), ["no shot 0 false"]);
}

#[test]
fn the_references_rating_example_has_a_computer_player_build_a_type() {
    let reference = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/modding-reference.md")).unwrap();
    let at = reference.find("Mod.on(\"AIBuildRating\"").unwrap();
    let example = &reference[at..at + reference[at..].find("```").unwrap()];
    // the made game's tower for the game's launcher, and from the start
    let script = example.replace("ARMSILO", "REDPOST").replace("30 * 60 * 20", "0").replace("return 30 end", "return 1000 end");
    assert_ne!(script, example);
    let said = play("rating-example", &["AIBuildRating"], &script);
    assert!(said[0].contains("REDPOST"), "{said:?}");
}

/// A player's commander: its number, its place and the kind of its first order.
const COMMANDER: &str = r#"
local function commander(player)
  for _, u in ipairs(Unit.all(player)) do
    if name(u):sub(4) == "BOSS" then
      local x, _, z = Unit.position(u)
      return u, x // 1 .. " " .. z // 1, Read.order(u, 1, "kind")
    end
  end
end
"#;

#[test]
fn a_mod_takes_a_computer_players_place() {
    let plain = play("plays-none", &[], "");
    // an answer that is no refusal changes no draw
    let kept = play("plays-kept", &["AllowComputerPlay"], "Mod.on('AllowComputerPlay', function(player, answer) assert(answer == 1) return true end)");
    assert_eq!(kept, plain);
    let quiet = play("plays-refused", &["AllowComputerPlay"], "Mod.on('AllowComputerPlay', function(player) return player ~= 0 end)");
    assert_eq!(quiet[0], "REDBOSS 1");
    // the other computer player plays on
    assert!(quiet[1].matches("BLU").count() > 1, "{quiet:?}");
}

#[test]
fn a_refused_computer_player_leaves_its_units_as_they_are() {
    let scenario = format!("{COMPUTERS}spawn 5 0 REDCART 500 1100\n");
    let script = |answer: &str| {
        format!(
            r#"
Mod.on("AllowComputerPlay", function(player) if player == 0 then return {answer} end end)
at_end(function()
  for _, u in ipairs(Unit.all(0)) do if name(u) == "REDCART" then say(Read.unit(u, "moveOrder"), Read.unit(u, "group") ~= 0) end end
end)"#
        )
    };
    let seen = |name: &str, answer: &str| Dir::new(name).play(&scenario, "", &["AllowComputerPlay"], &script(answer));
    // the made cart's own stance is 1, and the game has it roam in a squad
    assert_eq!(seen("cart-allowed", "true"), ["2 true"]);
    assert_eq!(seen("cart-refused", "false"), ["1 false"]);
    // refused for a while, the game goes on where it is let
    assert_eq!(seen("cart-later", "Game.tick() >= 300"), ["2 true"]);
}

/// A tower beside an enemy building, with a weapon that is fired by command, or not.
fn tower(name: &str, by_command: bool, answer: &str) -> Vec<String> {
    let dir = Dir::with(name, |files| {
        if by_command {
            launcher(files);
            edit(files, "weapons/made.tdf", "stockpile=1;", "");
        }
    });
    let scenario = format!("{COMPUTERS}spawn 5 0 REDPOST 800 300\nspawn 5 1 BLUGEN 900 300\n");
    let script = format!(
        r#"
local shots = 0
Mod.on("AllowComputerPlay", function(player) return {answer} end)
Mod.on("WeaponFired", function(unit) if name(unit) == "REDPOST" then shots = shots + 1 end end)
at_end(function() say(shots > 0) end)"#
    );
    dir.play(&scenario, "", &["AllowComputerPlay", "WeaponFired"], &script)
}

#[test]
fn a_refused_computer_players_weapons_fire_as_a_persons() {
    assert_eq!(tower("command-allowed", true, "true"), ["true"]);
    assert_eq!(tower("command-refused", true, "false"), ["false"]);
    assert_eq!(tower("laser-refused", false, "false"), ["true"]);
}

#[test]
fn an_attack_stops_a_computer_players_commander_only_where_the_game_plays() {
    // the mod plays, and `ANSWER` is for the attack alone: the first question after the hit. The commander is on its way 300 to the right
    let script = r#"
local hit
Mod.on("UnitDamaged", function(unit) if name(unit) == "REDBOSS" then hit = unit end end)
Mod.on("AllowComputerPlay", function(player)
  if hit and player == 0 then
    -- asked while the hit is being applied
    say(Unit.health(hit), Read.unit(hit, "damageKind"))
    hit = nil
    return ANSWER
  end
  return false
end)
each_tick(function(t)
  local u, at, order = commander(0)
  if t == 100 then
    local x, y, z = Unit.position(u)
    Mod.change("ORDERS_COMMAND", {unit = u, type = 26, queue = false, pos = {x + 300, y, z}})
  elseif t == 130 then
    Mod.change("WEAPONS_DAMAGE", {unit = u, amount = 5, damageKind = 1})
  elseif t == 129 or t == 135 or t == 550 then
    say(order == 26 and "moving" or "not moving", at)
  end
end)"#;
    let run = |name: &str, answer: &str| {
        let dir = Dir::with(name, |files| edit(files, "units/REDBOSS.fbi", "{", "{\n\tcancapture=1;"));
        dir.play(COMPUTERS, "", &["AllowComputerPlay", "UnitDamaged"], &(COMMANDER.to_string() + &script.replace("ANSWER", answer)))
    };
    let (stopped, goes_on) = (run("attack-allowed", "true"), run("attack-refused", "false"));
    let x = |said: &str| said.split(' ').rev().nth(1).unwrap().parse::<i32>().unwrap();
    assert!(stopped[0].starts_with("moving ") && stopped[..2] == goes_on[..2], "{stopped:?} {goes_on:?}");
    assert_eq!(stopped[1], "2600 0", "the health and the damage kind of before the hit");
    assert!(stopped[2].starts_with("not moving ") && goes_on[2].starts_with("moving "), "{stopped:?} {goes_on:?}");
    assert!(x(&stopped[3]) < x(&stopped[0]) + 50 && x(&goes_on[3]) > x(&goes_on[0]) + 250, "{stopped:?} {goes_on:?}");
}
