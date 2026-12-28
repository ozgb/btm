//! Computer players that the AIs of mods play, `ComputerTurn` (`specs/hooks.md`, section 4.9), in matches on made game data.
#![cfg(all(feature = "mods", feature = "jit"))]
mod script_match;
use engine_core::mods::{hex, sha256};
use script_match::{lines, lines_of, Dir};

const THREE: &str = "player0.controller ai\nplayer1.controller ai\nplayer2.controller ai\nplayer2.side RED\n";
const TWO_AIS: &str = r#""computers": [{"name": "first", "title": "First"}, {"name": "second", "title": "Second"}],"#;

/// Says at the end which AI took a turn for which player, how often, and from which tick to which.
const COUNTS: &str = r#"
local turns = {}
Mod.on("ComputerTurn", function(player, index)
  local at, t = player .. "/" .. index, Game.tick()
  turns[at] = turns[at] or {n = 0, from = t}
  turns[at].n, turns[at].to = turns[at].n + 1, t
end)
at_end(function() for at, x in pairs(turns) do say(at, x.n, x.from, x.to) end end)
"#;

/// Says at the end for which players each hook of computer players was asked, and the units of each player. `ANSWER` is that of
/// `AllowComputerPlay`.
const ASKED: &str = r#"
local asked = {}
local function note(hook, player)
  asked[hook] = asked[hook] or {}
  asked[hook][player] = true
end
Mod.on("AllowComputerPlay", function(player) note("play", player) return ANSWER end)
Mod.on("AIBuildRating", function(player, _, _, rating) note("rating", player) return rating end)
Mod.on("AIBuilderLimit", function(player, _, limit) note("limit", player) return limit end)
at_end(function()
  for _, hook in ipairs({"play", "rating", "limit"}) do
    local list = {}
    for player = 0, 2 do if asked[hook] and asked[hook][player] then list[#list + 1] = player end end
    say(hook, table.unpack(list))
  end
  for player = 0, 2 do say("units", player, #Unit.all(player)) end
end)
"#;
const ASKS: [&str; 3] = ["AllowComputerPlay", "AIBuildRating", "AIBuilderLimit"];

/// The made game with a third place to start at.
fn three_places(name: &str) -> Dir {
    Dir::with(name, |files| {
        let map = files.iter_mut().find(|f| f.0 == format!("maps/{}.ota", btm_made_data::MAP)).unwrap();
        let text = String::from_utf8(map.1.clone()).unwrap();
        map.1 = text.replacen("[special0]", "[special2]\n{\nspecialwhat=StartPos3;\nXPos=1024;\nZPos=1500;\n}\n[special0]", 1).into_bytes();
    })
}

#[test]
fn the_ais_of_two_mods_and_the_games_each_play_one_player() {
    let dir = three_places("computer-three");
    let one = dir.named_mod("One", &["ComputerTurn"], COUNTS, TWO_AIS);
    let two = dir.named_mod("Two", &["ComputerTurn"], COUNTS, TWO_AIS);
    let play = |answer: &str| {
        let rules = dir.named_mod("Rules", &ASKS, &ASKED.replace("ANSWER", answer), "");
        let said = dir.with_set(&format!("{THREE}player0.computer 2 second\nplayer1.computer 1 first\n"), &format!("{one},{two},{rules}"));
        // the script's end is before the players' pass of tick 550
        assert_eq!(lines_of(&said, "One"), ["1/0 549 1 549"], "{said}");
        assert_eq!(lines_of(&said, "Two"), ["0/1 549 1 549"], "{said}");
        lines(&said)
    };
    let said = play("true");
    assert_eq!(said[..5], ["play 2", "rating 2", "limit 2", "units 0 1", "units 1 1"], "{said:?}");
    assert!(said[5].strip_prefix("units 2 ").unwrap().parse::<u32>().unwrap() > 1, "the game's AI builds: {said:?}");
    // a mod that takes the computer players away from the game takes none from the other mods
    assert_eq!(play("false"), ["play 2", "rating", "limit", "units 0 1", "units 1 1", "units 2 1"]);
}

#[test]
fn a_match_that_gives_no_player_to_a_mod_is_as_without_it() {
    let dir = three_places("computer-none");
    let places = r#"at_end(function()
  local all = {}
  for _, u in ipairs(Unit.all()) do local x, y, z = Unit.position(u) all[#all + 1] = name(u) .. " " .. x .. " " .. z end
  say(table.concat(all, ", "))
end)"#;
    let one = dir.named_mod("One", &["ComputerTurn"], COUNTS, TWO_AIS);
    let rules = dir.named_mod("Rules", &[], places, "");
    let with = dir.with_set(THREE, &format!("{rules},{one}"));
    assert_eq!(lines_of(&with, "One"), [""; 0]);
    let with = lines(&with);
    assert!(with[0].contains("REDBOSS") && with[0].matches(", ").count() > 3, "{with:?}");
    assert_eq!(with, lines(&dir.with_set(THREE, &rules)));
}

#[test]
fn the_games_ai_goes_on_for_a_dropped_mod() {
    let dir = three_places("computer-drop");
    // the match in C runs until the call's fuel is gone, which drops the mod
    let spin = r#"Mod.on("ComputerTurn", function(player) if Game.tick() == 200 then string.find(string.rep("a", 60000), ".-.-.-b") end end)"#;
    let one = dir.named_mod("One", &["ComputerTurn"], spin, TWO_AIS);
    let two = dir.named_mod("Two", &["ComputerTurn"], COUNTS, TWO_AIS);
    let watch = r#"
local first = {}
Mod.on("AllowComputerPlay", function(player) first[player] = first[player] or Game.tick() end)
each_tick(function(t)
  if t == 200 or t == 550 then say(t, #Unit.all(0) > 1, #Unit.all(1) > 1, tostring(first[0]), tostring(first[1]), first[2]) end
end)"#;
    let rules = dir.named_mod("Rules", &["AllowComputerPlay"], watch, "");
    let said = dir.with_set(&format!("{THREE}player0.computer 1 first\nplayer1.computer 2 first\n"), &format!("{one},{two},{rules}"));
    assert!(said.contains("One: dropped"), "{said}");
    assert_eq!(lines(&said)[..2], ["200 false false nil nil 0", "550 true false 201 nil 0"], "{said}");
    assert_eq!(lines_of(&said, "Two"), ["1/0 549 1 549"], "{said}");
}

#[test]
fn an_attack_does_not_stop_the_commander_that_a_mod_plays() {
    let script = r#"
local unit, start
Mod.on("ComputerTurn", function(player)
  local t = Game.tick()
  unit = unit or Unit.all(player)[1]
  local x, y, z = Unit.position(unit)
  if t == 100 then
    start = x
    Mod.change("ORDERS_COMMAND", {unit = unit, type = 26, queue = false, pos = {x + 300, y, z}})
  elseif t == 130 then
    Mod.change("WEAPONS_DAMAGE", {unit = unit, amount = 5, damageKind = 1})
  end
end)
at_end(function() say(Unit.position(unit) - start > 250, Unit.health(unit)) end)"#;
    // the commander is one that can capture, which is what the game calls a commander
    let dir = Dir::changed("computer-attack", &[("REDBOSS", "cancapture", "1"), ("REDBOSS", "HealTime", "0")]);
    let one = dir.named_mod("One", &["ComputerTurn"], script, TWO_AIS);
    let said = dir.with_set("player0.controller ai\nplayer1.controller ai\nplayer0.computer 1 first\n", &one);
    assert_eq!(lines_of(&said, "One"), ["true 2595 2600"], "{said}");
}

#[test]
fn the_example_mods_two_ais_build_and_attack() {
    let dir = Dir::new("computer-example");
    let file = |name: &str| std::fs::read(format!("{}/../mods/examples/rivals/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let (script, manifest) = (file("main.lua"), file("mod.json"));
    assert!(String::from_utf8_lossy(&manifest).contains(&hex(&sha256(&script))), "mods/examples/rivals/mod.json names main.lua by its digest, {}", hex(&sha256(&script)));
    dir.put(&script);
    let watch = r#"
local made, most = {[0] = {}, {}}, {0, 0}
Mod.on("UnitFinished", function(u, type, player) made[player][Unit.typeName(type):sub(4)] = true end)
each_tick(function(t)
  for player = 0, 1 do
    local moving = 0
    for _, u in ipairs(Unit.all(player)) do if name(u):sub(4) == "CART" and Read.order(u, 1, "kind") == 26 then moving = moving + 1 end end
    most[player + 1] = math.max(most[player + 1], moving)
  end
end)
at_end(function()
  for player = 0, 1 do
    local list = {}
    for n in pairs(made[player]) do list[#list + 1] = n end
    table.sort(list)
    say(player, table.concat(list, ","), most[player + 1])
  end
end)"#;
    let rules = dir.named_mod("Rules", &["UnitFinished"], watch, "");
    let shops = "spawn 5 0 REDSHOP 500 300\nspawn 5 1 BLUSHOP 1500 300\nspawn 5 0 REDCART 600 300\nspawn 5 1 BLUCART 1400 300\n";
    let said = dir.with_set(&format!("player0.controller ai\nplayer1.controller ai\nplayer0.computer 1 settler\nplayer1.computer 1 raider\n{shops}"), &format!("{},{rules}", dir.put(&manifest)));
    assert!(!said.contains("Rivals: "), "{said}");
    // the settler waits for an army, and the raider's one tank is on its way
    assert_eq!(lines(&said), ["0 GEN,PIT 0", "1 GEN,PIT 1"], "{said}");
}

#[test]
fn an_ai_names_the_players_it_plays() {
    let dir = three_places("computer-names");
    let ais = r#""computers": [{"name": "first", "title": "First", "player": "Dan", "color": "4A1470"}, {"name": "second", "title": "Second"}],"#;
    let one = dir.named_mod("One", &["ComputerTurn"], r#"Mod.on("ComputerTurn", function() end) at_end(function() for p = 0, 2 do say(p, Read.player(p, "name")) end end)"#, ais);
    let names = |more: &str| lines_of(&dir.with_set(&format!("{THREE}{more}"), &one), "One");
    // the game's own AI, and one with no name to give, leave a player the name of its side
    assert_eq!(names(""), ["0 Arm", "1 Core", "2 Arm"]);
    assert_eq!(names("player0.computer 1 first\nplayer1.computer 1 first\nplayer2.computer 1 second\n"), ["0 Dan", "1 Dan", "2 Arm"]);
    // a name in the match text counts for more
    assert_eq!(names("player0.computer 1 first\nplayer0.name Ann\n"), ["0 Ann", "1 Core", "2 Arm"]);
}

#[test]
fn the_guides_example_sends_its_units_to_another_player() {
    let guide = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/modding.md")).unwrap().replace("\r\n", "\n");
    let at = guide.find("local MOVE = 26").unwrap();
    let example = &guide[at..at + guide[at..].find("```").unwrap()];
    let from = guide.find(r#""computers": ["#).unwrap();
    let keys = &guide[from..from + guide[from..].find("],").unwrap() + 2];
    let dir = Dir::new("computer-guide");
    let one = dir.named_mod("One", &["ComputerTurn"], &format!("{example}\nlocal function apart() say(math.abs(Unit.position(Unit.all(0)[1]) - Unit.position(Unit.all(1)[1]))) end\neach_tick(function(t) if t == 1 or t == 550 then apart() end end)"), keys);
    let nearer = |computers: &str| {
        let said = dir.with_set(&format!("player0.controller ai\nplayer1.controller human\n{computers}"), &one);
        let apart: Vec<f64> = lines_of(&said, "One").iter().map(|l| l.parse().unwrap()).collect();
        apart[0] - apart[1]
    };
    let (easy, hard) = (nearer("player0.computer 1 easy\n"), nearer("player0.computer 1 hard\n"));
    assert!(easy > 100.0 && hard > easy, "{easy} {hard}");
}

#[test]
fn a_computers_line_or_flag_that_names_no_ai_is_refused() {
    let dir = Dir::new("computer-refused");
    let one = dir.named_mod("One", &["ComputerTurn"], COUNTS, TWO_AIS);
    let host = |args: &[&str]| {
        let mut c = dir.command("1", 10);
        c.args(["--host", "--map", btm_made_data::MAP, "--players", "3", "--mod-set", &one, "--advertise", "127.0.0.1", "--no-stun", "--net-out", &dir.at("host")]).args(args);
        let done = c.output().unwrap();
        assert!(!done.status.success());
        String::from_utf8_lossy(&done.stderr).into_owned()
    };
    for (args, why) in [
        (["--ai", "1", "--computers", "-,1:third,-"], "player1.computer names \"third\", which is no AI of One 1"),
        (["--ai", "1", "--computers", "-,2:first,-"], "player1.computer 2 is not a position of the mod lines"),
        (["--ai", "1", "--computers", "-,-,1:first"], "--computers gives an AI to seat 2, which --ai doesn't name"),
        (["--ai", "1", "--computers", "-,1:first"], "--computers needs a value for each of the 3 seats"),
    ] {
        let said = host(&args);
        assert!(said.contains(why), "{args:?}: {said}");
    }
}
