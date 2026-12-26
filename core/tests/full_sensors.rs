//! The change `LOS_RADAR_SET_FULL_SENSORS` (`specs/los_radar.md`, "The mods build") in a match on one machine, where the radar and sonar bits
//! of the units are the viewed player's and every player's units go by them. `playtest/tests/full_sensors.rs` has the matches between people.
#![cfg(feature = "mods")]
mod common;
use common::put;
use std::process::Command;

/// Player 1, a computer, has a gun at the lake, and player 2, another, a generator on the lake's bed in the gun's sight, with its top under
/// water. Player 0 is viewed: the generator can't be its own, as the viewed player's units are always on the sonar of these bits. Whether the
/// gun is offered the generator, with full sensors from tick 100 on for `player`, or for nobody.
fn offered(name: &str, player: Option<u32>) -> bool {
    let dir = std::env::temp_dir().join(format!("btm-full-sensors-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut files = btm_made_data::files();
    for (_, text) in files.iter_mut().filter(|f| f.0.starts_with("weapons/")) {
        *text = String::from_utf8(text.clone()).unwrap().replace("[MADELASER]\n\t{", "[MADELASER]\n\t{\n\twaterweapon=1;").into_bytes();
    }
    // a third start position, away from the gun
    let ota = files.iter_mut().find(|f| f.0.eq_ignore_ascii_case(&format!("maps/{}.ota", btm_made_data::MAP))).unwrap();
    let text = String::from_utf8(ota.1.clone()).unwrap();
    let last = text.find("XPos=1648;").unwrap();
    let end = last + text[last..].find('}').unwrap() + 1;
    ota.1 = format!("{}\n[special2]\n{{\nspecialwhat=StartPos3;\nXPos=400;\nZPos=1700;\n}}{}", &text[..end], &text[end..]).into_bytes();
    btm_made_data::write_files(&dir.join("game"), &files).unwrap();
    let store = dir.join("store");
    let change = player.map_or(String::new(), |p| format!(r#"Mod.change("LOS_RADAR_SET_FULL_SENSORS", {{player = {p}, on = true}})"#));
    let script = format!(
        r#"
local offered = false
Mod.on("CanTarget", function(_, _, _, targets)
  for _, u in ipairs(targets) do if Unit.typeName(Unit.type(u)) == "REDGEN" then offered = true end end
end)
Mod.on("GameFrame", function(tick)
  if tick == 100 then assert(not offered) {change} end
  if tick == 300 then Mod.log("offered " .. tostring(offered)) end
end)
"#
    );
    let part = put(&store, script.as_bytes());
    let set = put(
        &store,
        format!(
            r#"{{"format": 1, "name": "Test", "version": "1", "requires": {{"hooks": 1, "lua": 1}}, "parts": [{{"kind": "lua", "digest": "{part}", "name": "main.lua"}}], "hooks": [{{"hook": "CanTarget", "part": "main.lua"}}, {{"hook": "GameFrame", "part": "main.lua"}}], "sends": ["LOS_RADAR_SET_FULL_SENSORS"]}}"#
        )
        .as_bytes(),
    );
    let [(red, _), (blue, _)] = btm_made_data::SIDES;
    let scenario = format!(
        "map {}\ngame_type 2\ngame_seed 7\ncrt_seed 9\nticks 310\nstart_positions fixed\nline_of_sight 1\nmapping 1\nplayer0.controller human\nplayer0.side {red}\n\
         player1.controller ai\nplayer1.side {blue}\nplayer2.controller ai\nplayer2.side {red}\nspawn 5 2 REDGEN 1104 1024\nspawn 5 1 BLUPOST 1310 1024\n",
        btm_made_data::MAP
    );
    std::fs::write(dir.join("scenario.txt"), scenario).unwrap();
    // without CORE_LOCKSTEP, which plays as a match between people does
    let run = Command::new(env!("CARGO_BIN_EXE_core"))
        .args(["play", "--game"])
        .arg(dir.join("game"))
        .arg(dir.join("scenario.txt"))
        .arg("--out")
        .arg(dir.join("out"))
        .arg("--mod-store")
        .arg(&store)
        .args(["--mod-set", &set])
        .env("CORE_NOPRES", "1")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&run.stderr).into_owned() + &String::from_utf8_lossy(&run.stdout);
    let _ = std::fs::remove_dir_all(&dir);
    let told = said.split_once("offered ").unwrap_or_else(|| panic!("{said}")).1;
    told.starts_with("true")
}

#[test]
fn a_gun_finds_no_unit_under_water_without_full_sensors() {
    assert!(!offered("nobody", None));
}

#[test]
fn full_sensors_of_the_viewed_player_tell_a_computer_player_nothing() {
    assert!(!offered("viewed", Some(0)));
}

#[test]
fn a_computer_player_can_have_full_sensors() {
    assert!(offered("computer", Some(1)));
}
