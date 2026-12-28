//! The hooks `MatchResult` and `MatchEnded` and the alliances a mod sets (`specs/hooks.md`, sections 4.5 and 4.9) in matches between people
//! on made game data.
#![cfg(all(feature = "mods", feature = "jit"))]
mod script_match;
use script_match::{Dir, PEOPLE};

/// `destroy(player)` destroys the player's units, and `ally(a, b, on)` makes two players allies or enemies.
const CHANGES: &str = r#"
local function destroy(player) assert(Mod.send(string.pack("<I4I4I4", 193, 0, player)) > 0) end
local function ally(a, b, on)
  assert(Mod.send(string.pack("<I4I4I4I4I4", 65536, 0, a, b, on)) > 0 and Mod.send(string.pack("<I4I4I4I4I4", 65536, 0, b, a, on)) > 0)
end
"#;

/// What the script said, and the tick that the match ended at, with an event of its end heard by the script.
fn watch(name: &str, scenario: &str, script: &str) -> (Vec<String>, Option<u32>) {
    let ended = "local ends = {}
Mod.on('MatchEnded', function(player, result) ends[#ends + 1] = player .. ' ' .. result if #ends == 2 then error('say: ' .. table.concat(ends, ', '), 0) end end)
";
    let hooks: Vec<&str> = ["MatchEnded", "MatchResult"].into_iter().filter(|h| script.contains(h) || *h == "MatchEnded").collect();
    Dir::new(name).watch(&(PEOPLE.to_string() + scenario), "", &hooks, &format!("{CHANGES}{ended}{script}"))
}

#[test]
fn the_end_of_a_match_is_told_with_each_players_result() {
    // decided at tick 100: the checks from 120 to 270 count to the end
    let (said, over) = watch("end-told", "", "each_tick(function(t) if t == 100 then destroy(1) end end)");
    assert_eq!((said, over), (vec!["0 1, 1 2".to_string()], Some(270)));
}

#[test]
fn a_mod_keeps_a_decided_match_going_and_ends_an_open_one() {
    let (said, over) = watch("end-never", "", "each_tick(function(t) if t == 100 then destroy(1) end end) Mod.on('MatchResult', function(player, result) return 0 end)");
    assert_eq!((said, over), (vec![], None));

    // the player with units has lost, by the mod's own rule from tick 200 on
    let own = "local rule each_tick(function(t) rule = t >= 200 end)
Mod.on('MatchResult', function(player, result) assert(result == 0) if rule then return player == 1 and 1 or 2 end end)";
    assert_eq!(watch("end-own", "", own), (vec!["0 2, 1 1".to_string()], Some(360)));

    // decided for one of the two only: it goes on
    let half = "Mod.on('MatchResult', function(player) return 1 end, {subjects = {0}})";
    assert_eq!(watch("end-half", "", half), (vec![], None));
}

#[test]
fn a_wait_that_a_mod_breaks_off_starts_anew() {
    // decided from tick 90 to 180 and again from tick 240
    let script = "local on each_tick(function(t) on = t >= 90 and t <= 180 or t >= 240 end) Mod.on('MatchResult', function() return on and 1 or 0 end)";
    assert_eq!(watch("end-anew", "", script), (vec!["0 1, 1 1".to_string()], Some(390)));
}

#[test]
fn an_alliance_leaves_nobody_to_fight() {
    let play = |name: &str, script: &str| watch(name, "", &format!("each_tick(function(t) if t == 100 then {script} end end)"));
    assert_eq!(play("ally-both", "ally(0, 1, 1)"), (vec!["0 1, 1 1".to_string()], Some(270)));
    // one of the two is not enough, and an alliance can be broken again
    assert_eq!(play("ally-one", "ally(0, 1, 1) assert(Mod.send(string.pack('<I4I4I4I4I4', 65536, 0, 1, 0, 0)) > 0)"), (vec![], None));
    assert_eq!(play("ally-broken", "ally(0, 1, 1) elseif t == 200 then ally(0, 1, 0)"), (vec![], None));
}
