//! The named reads and changes of match scripts (`specs/lua-read.md`; `specs/lua.md`, section 4.10) at the highest unit limit a mod can
//! choose, where unit numbers go past 32767. On the made game data.
#![cfg(all(feature = "mods", feature = "jit"))]
mod common;
use common::*;
use std::path::Path;

/// The highest `max_units` of a manifest (`specs/mods.md`, section 4.2).
const LIMIT: u32 = 6553;
const LAST_PLAYER: u32 = 9;

/// Finds the last player's last unit, hurts it by name and tells what the reads say of it afterwards.
const SCRIPT: &str = r#"
local function last()
  local units, owners = Read.units({"owner"})
  local unit
  for i = 1, #units do
    if owners[i] == 9 then unit = units[i] end
  end
  return unit
end
Mod.on("GameFrame", function(tick)
  if tick == 5 then
    Mod.change("UNITS_SET_HEALTH", {unit = last(), health = 7, dying = false})
  elseif tick == 6 then
    local unit = last()
    local health, owner, x, z = Read.unit(unit, "health", "owner", "cellX", "cellZ")
    local on, near = Read.cell(x, z, "unit", "firstUnit")
    while near and near ~= unit do near = Read.unit(near, "nextUnit") end
    Mod.log(string.format("unit %d of player %d has %d health, stands on its cell: %s, is in its square: %s", unit, owner, health, on == unit, near == unit))
  end
end)
"#;

#[test]
fn a_script_reads_and_changes_the_last_players_units() {
    let dir = std::env::temp_dir().join(format!("btm-unit-limit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    btm_made_data::write(&dir.join("game")).unwrap();
    let store = dir.join("store");
    let part = put(&store, SCRIPT.as_bytes());
    let manifest = format!(
        r#"{{"format": 1, "name": "Last", "version": "1", "requires": {{"hooks": 1, "lua": 1}}, "options": {{"sizes": {{"max_units": {LIMIT}}}}}, "parts": [{{"kind": "lua", "digest": "{part}", "name": "main.lua"}}], "hooks": [{{"hook": "GameFrame", "part": "main.lua"}}], "sends": ["UNITS_SET_HEALTH"]}}"#
    );
    let set = put(&store, manifest.as_bytes());
    let [(red, prefix), (blue, _)] = btm_made_data::SIDES;
    let scenario = format!(
        "game_type 2\nmap {}\ngame_seed 7\ncrt_seed 9\nstart_positions fixed\nticks 10\nplayer0.side {blue}\nplayer0.controller human\nplayer{LAST_PLAYER}.side {red}\nplayer{LAST_PLAYER}.controller human\nspawn 3 {LAST_PLAYER} {prefix}CART 600 600\n",
        btm_made_data::MAP
    );
    std::fs::write(dir.join("scenario.txt"), scenario).unwrap();
    let args = ["--mod-store", &store.display().to_string(), "--mod-set", &set].map(String::from);
    let run = play(Path::new(env!("CARGO_BIN_EXE_core")), &dir.join("game").display().to_string(), &dir, "last", "", &args);
    let _ = std::fs::remove_dir_all(&dir);
    let line = run.said.lines().find(|l| l.contains("of player")).unwrap_or_else(|| panic!("the script said nothing: {}", run.said));
    let unit: u32 = line.split("unit ").nth(1).and_then(|l| l.split(' ').next()).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("{line}"));
    assert!(unit > LAST_PLAYER * LIMIT && unit <= (LAST_PLAYER + 1) * LIMIT, "{line}");
    assert!(line.ends_with("of player 9 has 7 health, stands on its cell: true, is in its square: true"), "{line}");
}
