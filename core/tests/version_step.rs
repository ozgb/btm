//! The version step of every build script (specs/TEMPLATE.md, NaNs item): a build whose WASM_TOOLS names a program that is not
//! wasm-tools 1.262.0 stops at the version step, even when 1.262.0 is first on PATH. The step runs before any compile, so this is quick.
//! The scripts run as copies in a temporary directory with none of the sources, so nothing here writes to the checkout.
use std::path::{Path, PathBuf};
use std::process::Command;

const CRATES: [&str; 17] = [
    "engine", "wind_meteors", "economy", "features", "ai", "pathfinding", "weapons", "targeting", "los_radar", "orders", "units", "players", "map",
    "scripts", "movement", "mission", "presentation",
];

/// A temporary directory laid out as the repository, with copies of the build scripts and nothing else.
fn scripts(tag: &str) -> PathBuf {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let dir = std::env::temp_dir().join(format!("version_step_{}_{tag}", std::process::id()));
    for script in CRATES.iter().map(|c| format!("{c}/build.sh")).chain(["playtest/build-modules.sh".to_string()]) {
        let copy = dir.join(&script);
        std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
        std::fs::copy(repo.join(&script), copy).unwrap();
    }
    dir
}

/// A program that answers `--version` with `line` and does nothing else.
fn fake(dir: &Path, name: &str, line: &str) -> PathBuf {
    use std::io::Write;
    let path = dir.join(name);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o755);
    options.open(&path).unwrap().write_all(format!("#!/bin/sh\necho '{line}'\n").as_bytes()).unwrap();
    path
}

#[test]
fn every_build_stops_on_another_wasm_tools() {
    let dir = scripts("other");
    for (i, line) in ["wasm-tools 1.100.0", "wasm-tools 1.262.01", "wasm-tools 1.262", "not wasm-tools"].iter().enumerate() {
        let program = fake(&dir, &format!("other{i}"), line);
        for c in CRATES {
            let out = Command::new("sh").arg(dir.join(c).join("build.sh")).env("WASM_TOOLS", &program).output().unwrap();
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(!out.status.success(), "{c} built with WASM_TOOLS={line}");
            assert!(err.contains("wasm-tools 1.262.0 is required"), "{c}: {err}");
        }
        let out = Command::new("sh").arg(dir.join("playtest/build-modules.sh")).env("WASM_TOOLS", &program).output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "playtest/build-modules.sh built with WASM_TOOLS={line}");
        assert!(err.contains("wasm-tools 1.262.0 is required"), "playtest: {err}");
    }
    // the script that builds every module keeps its logs beside the modules: in the copy, not in the checkout
    assert!(dir.join("core/modules/engine.log").is_file());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn an_unset_or_empty_wasm_tools_uses_path() {
    // An empty WASM_TOOLS is the same as an unset one, as the passes read it; the one on PATH is the one checked.
    let dir = scripts("path");
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    fake(&bin, "wasm-tools", "wasm-tools 1.100.0");
    let path = std::env::join_paths(std::iter::once(bin).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap()))).unwrap();
    let out = Command::new("sh").arg(dir.join("wind_meteors/build.sh")).env("WASM_TOOLS", "").env("PATH", path).output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("wasm-tools 1.262.0 is required"));
    std::fs::remove_dir_all(&dir).ok();
}
