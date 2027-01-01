//! A run that fails says why in a message box and in its log (specs/host-window.md, section 4.9). No run here opens a window:
//! `BTM_ERROR_BOX_FILE` stands a file for the box.
use std::path::Path;
use std::process::{Command, Stdio};

/// What btm put in the box's file and in its log.
fn run(dir: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let (boxed, log) = (dir.join("box.txt"), dir.join("btm.log"));
    let _ = std::fs::remove_file(&boxed);
    let _ = std::fs::remove_file(&log);
    let status = Command::new(env!("CARGO_BIN_EXE_btm-playtest"))
        .args(args)
        .env("BTM_ERROR_BOX_FILE", &boxed)
        .env("BTM_HOST_LOG", &log)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .unwrap()
        .status;
    let read = |p| std::fs::read_to_string(p).unwrap_or_default();
    (status.code(), read(boxed), read(log))
}

#[test]
fn a_run_that_fails_tells_in_one_box_and_in_the_log() {
    let dir = std::env::temp_dir().join(format!("btm-playtest-errors-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let missing = dir.join("no-such-game");
    let missing = missing.to_str().unwrap();
    let why = format!("no game directory {missing}");

    let (code, boxed, log) = run(&dir, &["--game", missing]);
    assert_eq!(code, Some(1));
    let want = format!("btm\nbtm can't find your Total Annihilation folder.\n\n{why}\n\nThe log of this run, to send when you report a problem:\n{}\n", dir.join("btm.log").display());
    assert_eq!(boxed, want);
    assert!(log.contains(&format!("btm-playtest: {why}\n")), "{log}");

    // the lobby reads the reason from --net-out, and a scripted run has nobody to close a box
    let out = dir.join("out");
    for args in [&["--game", missing, "--net-out", out.to_str().unwrap()][..], &["--game", missing, "--headless"]] {
        let (code, boxed, log) = run(&dir, args);
        assert_eq!((code, boxed.as_str()), (Some(1), ""), "{args:?}");
        assert!(log.contains(&why), "{log}");
    }

    // a code typed where it does not belong is in no log
    let (code, _, log) = run(&dir, &["--game", missing, "BTM-25ZG-0001-XT3P-MHTP-ZXSX"]);
    assert_eq!(code, Some(1));
    assert!(log.contains("unknown argument BTM-[hidden]\n"), "{log}");
    let _ = std::fs::remove_dir_all(&dir);
}
