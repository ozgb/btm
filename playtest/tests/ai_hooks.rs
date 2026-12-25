//! The hooks of computer players, `AIBuildRating`, `AIBuilderLimit` and `AIStockpile` (`specs/hooks.md`, section 4.9), in matches on
//! made game data.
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
