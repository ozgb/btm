//! A match on a map whose terrain is a mod's, which is read from the store when the match loads it (`specs/mods.md`,
//! section 4.2). On the made game data.
#![cfg(all(feature = "mods", feature = "jit"))]
mod common;
use common::*;
use std::path::Path;

#[test]
fn a_match_plays_a_map_whose_terrain_is_a_mods() {
    let dir = std::env::temp_dir().join(format!("btm-mods-map-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // the game has the map's description and not its terrain
    let mut files = btm_made_data::files();
    let at = files.iter().position(|(name, _)| name.to_ascii_lowercase().ends_with(".tnt")).unwrap();
    let (path, terrain) = files.remove(at);
    btm_made_data::write_files(&dir.join("game"), &files).unwrap();
    let store = dir.join("store");
    let part = put(&store, &terrain);
    let path = path.replace('\\', "/");
    let set = put(&store, format!(r#"{{"format": 1, "name": "Map", "version": "1", "parts": [{{"kind": "data", "digest": "{part}", "path": "{path}"}}]}}"#).as_bytes());
    let [(red, _), (blue, _)] = btm_made_data::SIDES;
    let scenario = format!("game_type 2\nmap {}\ngame_seed 7\ncrt_seed 9\nstart_positions fixed\nticks 30\nplayer0.side {red}\nplayer1.side {blue}\n", btm_made_data::MAP);
    std::fs::write(dir.join("scenario.txt"), scenario).unwrap();
    let args = ["--mod-store", &store.display().to_string(), "--mod-set", &set].map(String::from);
    let run = play(Path::new(env!("CARGO_BIN_EXE_core")), &dir.join("game").display().to_string(), &dir, "map", "", &args);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(run.said.contains("reached tick 30") && !run.trace.is_empty(), "{}", run.said);
}
