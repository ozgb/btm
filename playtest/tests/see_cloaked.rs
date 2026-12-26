//! The change `LOS_RADAR_SET_SEE_CLOAKED` (`specs/los_radar.md`, "The mods build") in matches between people on made game data.
#![cfg(all(feature = "mods", feature = "jit"))]
mod script_match;
use script_match::{Dir, PEOPLE};

const CHANGE: &str = r#"
local function cloaked(player, on) return Mod.send(string.pack("<I4I4I4I4", 65540, 0, player, on)) end
"#;

/// Player 0 has a cart, without radar or sonar. Player 1's posts cloak: one is in the cart's sight on land, one there on the lake's bed with
/// its top under water, and one is far from all that player 0 has.
const POSTS: &str = "line_of_sight 1\nmapping 1\nspawn 5 0 REDCART 800 1024\nspawn 5 1 BLUPOST 640 1024\nspawn 5 1 BLUPOST 960 1024\nspawn 5 1 BLUPOST 1500 400\n";

/// Which of the posts the view of player 0 draws in the ticks 90, 190, 290 and so on.
const TELL: &str = r#"
if t % 100 == 90 and View.player() == 0 then
  local of, all = {}, View.units({"owner", "type", "x"})
  for i = 1, all.n do
    if all.owner[i] == 1 and UnitDefs[all.type[i]].unitname == "BLUPOST" then of[#of + 1] = all.x[i] < 800 and "land" or all.x[i] < 1200 and "lake" or "far" end
  end
  table.sort(of)
  Client.log("seen: " .. table.concat(of, ", "))
end
"#;

/// What is drawn of the posts, `script` being run in each tick `t`. They cloak when `cloak` is "1".
fn seen(name: &str, cloak: &str, script: &str) -> Vec<String> {
    let keys = [("BLUPOST", "cloakcost", "1"), ("BLUPOST", "init_cloaked", cloak), ("BLUPOST", "mincloakdistance", "20")];
    let said = Dir::changed(name, &keys).input(&(PEOPLE.to_string() + POSTS), TELL, &[], &format!("{CHANGE}each_tick(function(t) {script} end)"), ("", "", None));
    said.lines().filter_map(|l| l.split_once("seen: ")).map(|l| l.1.to_string()).collect()
}

#[test]
fn a_player_who_sees_cloaked_units_sees_those_in_sight() {
    let from_100_to_300 = "if t == 100 then cloaked(0, 1) elseif t == 300 then cloaked(0, 0) end";
    assert_eq!(seen("cloaked-shown", "1", from_100_to_300), ["", "land", "land", "", "", ""]);
    // as if they weren't cloaked: the one under water needs sonar in either case
    assert_eq!(seen("cloaked-not", "0", ""), ["land"; 6]);
}

#[test]
fn it_is_for_the_named_player_alone_and_full_sensors_dont_give_it() {
    assert_eq!(seen("cloaked-other", "1", "if t == 100 then cloaked(1, 1) end"), [""; 6]);
    let sensors = "if t == 100 then assert(Mod.send(string.pack('<I4I4I4I4', 65539, 0, 0, 1)) > 0) elseif t == 300 then cloaked(0, 1) end";
    assert_eq!(seen("cloaked-sensors", "1", sensors), ["", "", "", "lake, land", "lake, land", "lake, land"]);
}

#[test]
fn units_find_no_cloaked_target_with_it() {
    let offered = |name: &str, cloak: &str| {
        let keys = [("REDPOST", "cloakcost", "1"), ("REDPOST", "init_cloaked", cloak), ("REDPOST", "mincloakdistance", "20")];
        let script = format!(
            "{CHANGE}
local offered = false
Mod.on('CanTarget', function(_, _, _, targets)
  for _, u in ipairs(targets) do offered = offered or name(u) == 'REDPOST' end
end)
each_tick(function(t) if t == 10 then cloaked(1, 1) end end)
at_end(function() say(offered) end)"
        );
        let players = "player0.controller human\nplayer1.controller ai\nline_of_sight 1\nmapping 1\nspawn 5 0 REDPOST 800 400\nspawn 5 1 BLUPOST 1000 400\n";
        Dir::changed(name, &keys).play(players, "", &["CanTarget"], &script)
    };
    assert_eq!(offered("cloaked-target", "1"), ["false"]);
    assert_eq!(offered("cloaked-target-not", "0"), ["true"]);
}

/// An order to attack is no search for a target: it is carried out on a cloaked unit too, with the change and without it.
#[test]
fn a_unit_attacks_a_cloaked_one_when_ordered_to() {
    let hurt = |name: &str, script: &str| {
        let keys = [("REDPOST", "cloakcost", "1"), ("REDPOST", "init_cloaked", "1"), ("REDPOST", "mincloakdistance", "20")];
        let script = format!(
            "{CHANGE}
local function first(player, type) for _, u in ipairs(Unit.all(player)) do if name(u) == type then return u end end end
local before, cloaked_before, hit_while_cloaked
each_tick(function(t)
  local u = first(0, 'REDPOST')
  if t < 10 or not u then return end
  if t == 10 then before = Unit.health(u) end
  if t > 10 and hit_while_cloaked == nil and Unit.health(u) < before then hit_while_cloaked = cloaked_before end
  cloaked_before = Read.unit(u, 'cloaked')
  {script}
end)
at_end(function() say(tostring(hit_while_cloaked), cloaked_before) end)"
        );
        let players = "player0.controller human\nplayer1.controller ai\nline_of_sight 1\nmapping 1\nspawn 5 0 REDPOST 800 400\nspawn 5 1 BLUPOST 1000 400\n";
        Dir::changed(name, &keys).play(players, "", &[], &script)
    };
    let order = "if t == 20 then assert(Mod.change('ORDERS_COMMAND', {unit = first(1, 'BLUPOST'), type = 8, queue = false, target = first(0, 'REDPOST')})) end";
    // never hit, and cloaked to the end; hit while it was cloaked
    assert_eq!(hurt("cloaked-left", ""), ["nil true"]);
    assert!(hurt("cloaked-ordered", order)[0].starts_with("true "));
}

#[test]
fn a_change_that_names_no_player_or_no_flag_is_refused() {
    let script = "local sent each_tick(function(t)
  if t == 100 then sent = {cloaked(1, 1), cloaked(9, 0), cloaked(10, 1), cloaked(0, 2), cloaked(-1 & 0xffffffff, 1)} end
  if t == 101 then for i, s in ipairs(sent) do sent[i] = Mod.outcome(s) end say(table.unpack(sent)) end
end)";
    assert_eq!(Dir::new("cloaked-refused").play(PEOPLE, "", &[], &format!("{CHANGE}{script}")), ["1 1 0 0 0"]);
}
