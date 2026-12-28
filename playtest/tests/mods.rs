//! The commands for a program that manages mods (specs/mods.md, section 4.19), run as that program runs them.
#![cfg(feature = "mods")]
use std::process::Command;

fn run(args: &[&str]) -> (Option<i32>, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_btm-playtest")).args(args).env_remove("TA_DIR").output().unwrap();
    (o.status.code(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
}

#[test]
fn the_interfaces_are_json_and_need_no_game() {
    let (code, out, _) = run(&["--mod-interfaces"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, &v["schema"], &v["requires"]["hooks"]), (Some(0), &1.into(), &1.into()));
    assert!(v["version"].as_str().unwrap().starts_with("btm-playtest "));
    assert_eq!(run(&["--mod-interfaces", "x"]).0, Some(1));
}

#[test]
fn a_refused_set_exits_with_1_and_says_why() {
    let set = "7".repeat(64);
    let args = ["--check-mods", "--mod-store", "no-such-store", "--mod-set", &set];
    let (code, out, err) = run(&args);
    assert_eq!((code, out.as_str(), err.starts_with("mods: 777777777777: ")), (Some(1), "", true), "{err}");
    let (code, out, _) = run(&[&args[..], &["--json"]].concat());
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, &v["ok"], v["error"].as_str()), (Some(1), &false.into(), Some(err.trim_end())));
    let (code, out, _) = run(&["--check-mods", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, &v["ok"]), (Some(0), &true.into()));
    assert_eq!(run(&["--check-mods", "--game", "."]).0, Some(1));
}

#[test]
fn a_mod_with_shaders_is_warned_of_as_the_settings_file_says() {
    let dir = std::env::temp_dir().join(format!("btm-playtest-shaders-{}", std::process::id()));
    let (store, file) = (dir.join("store"), dir.join("c.toml"));
    let (store, file) = (store.to_str().unwrap(), file.to_str().unwrap());
    let blobs = dir.join("store").join("blobs");
    let put = |bytes: &[u8]| {
        let d = engine_core::mods::hex(&engine_core::mods::sha256(bytes));
        std::fs::create_dir_all(blobs.join(&d[..2])).unwrap();
        std::fs::write(blobs.join(&d[..2]).join(&d), bytes).unwrap();
        d
    };
    let shader = put(b"fn effect");
    let digest = put(format!(r#"{{"format": 1, "name": "Bloom", "version": "1", "requires": {{"shaders": 1}}, "parts": [{{"kind": "shader", "digest": "{shader}", "name": "a.wgsl"}}]}}"#).as_bytes());
    let warnings = |settings: &str| {
        std::fs::write(file, settings).unwrap();
        let (code, out, err) = run(&["--check-mods", "--mod-store", store, "--client-mod", &digest, "--config", file, "--json"]);
        assert_eq!(code, Some(0), "{err}");
        serde_json::from_str::<serde_json::Value>(&out).unwrap()["warnings"].clone()
    };
    let warned = |available: bool, enabled: bool| serde_json::json!([{"kind": "gpu_renderer", "mods": [], "client_mods": [digest], "available": available, "enabled": enabled, "mod_shaders": false}]);
    let built = cfg!(feature = "gpu-renderer");
    assert_eq!(warnings(""), warned(built, false));
    assert_eq!(warnings("gpu_renderer = true\n"), warned(built, built));
    let all = warnings("gpu_renderer = true\nmod_shaders = true\n");
    assert_eq!(all, if built { serde_json::json!([]) } else { warned(false, false) });
    let missing = dir.join("missing.toml");
    assert_eq!(run(&["--check-mods", "--mod-store", store, "--client-mod", &digest, "--config", missing.to_str().unwrap()]).0, Some(1));
    let _ = std::fs::remove_dir_all(&dir);
}
