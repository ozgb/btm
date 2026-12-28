//! The mods of the folder mods/ with a client part: each manifest names its files by their digests, and is a client mod's
//! (`specs/mods.md`, section 4.16) when it has no match script.
#![cfg(feature = "mods")]

#[test]
fn manifests() {
    let mods = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../mods");
    let mut checked = 0;
    for dir in std::fs::read_dir(mods).unwrap().map(|e| e.unwrap().path()) {
        let Ok(manifest) = std::fs::read(dir.join("mod.json")) else { continue };
        let m: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
        if ["client_lua", "shaders"].iter().all(|k| m["requires"].get(k).is_none()) {
            continue;
        }
        let mut names = Vec::new();
        for part in m["parts"].as_array().unwrap() {
            let name = part["name"].as_str().or(part["path"].as_str()).unwrap();
            let digest = engine_core::mods::hex(&engine_core::mods::sha256(&std::fs::read(dir.join(name)).unwrap()));
            assert_eq!(part["digest"], digest.as_str(), "{}/mod.json names {name} by a digest that is not its file's", dir.display());
            names.push(name.to_string());
        }
        for e in std::fs::read_dir(&dir).unwrap() {
            let name = e.unwrap().file_name().to_string_lossy().into_owned();
            assert!(!(name.ends_with(".lua") || name.ends_with(".wgsl")) || names.contains(&name), "{}/{name} is not a part of the mod", dir.display());
        }
        // one with a match script too is the match's mod, whose client part each player may switch off
        let client = m["requires"].get("lua").is_none();
        assert_eq!(engine_core::mods::manifest::read(&manifest).ok().unwrap().is_client_mod(), client, "{}", dir.display());
        checked += client as u32;
    }
    assert!(checked >= 5);
}
