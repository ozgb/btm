//! The setting `frame_rate` (`specs/client-lua.md`, section 4.20): the pictures between two frames change nothing of the match, on made
//! game data. The GPU renderer draws them, so most of this tests nothing on a machine without an adapter.
#![cfg(all(feature = "mods", feature = "jit", feature = "gpu-renderer"))]
mod script_match;
use script_match::Dir;

/// Tells the ticks, and what the units of both players come to: their places and health.
const SUM: &str = r#"
each_tick(function(t)
  if t % 60 ~= 0 then return end
  local sum = 0
  for p = 0, 1 do for _, u in ipairs(Unit.all(p)) do
    local x, y, z = Unit.position(u)
    for _, v in ipairs({u, x, y, z, (Unit.health(u))}) do sum = (sum * 31 + (tonumber(v) or 0) // 1) % 1000003 end
  end end
  say(t, sum)
end)
"#;
const UNITS: &str = "spawn 5 0 REDPOST 1000 300\nspawn 5 0 REDCART 1000 360\nspawn 5 1 BLUHAND 1160 300\nspawn 5 1 BLUPOST 1200 360\nspawn 5 1 BLUCART 1240 300\n";
/// The view scrolls while units are selected and sent somewhere.
const INPUT: &str = "20 key down 39\n40 key down 40\n60 mouse left down 140 40\n62 mouse move 620 440\n64 mouse left up 620 440\n70 mouse right down 400 300\n71 mouse right up 400 300\n90 key up 39\n120 key up 40\n150 mouse move 639 479\n220 mouse move 0 0\n";
const DREW: &str = "pictures between them, sent and finished: finished";

#[test]
fn a_match_is_the_same_with_the_pictures_between_its_frames() {
    let dir = Dir::new("smooth-one");
    let with = |more: &[&str]| dir.bare(UNITS, SUM, INPUT, &dir.at("shots"), |c| {
        c.args(more).env("BTM_SMOOTH", "3");
    });
    let on = with(&["--gpu-renderer", "--frame-rate", "60"]);
    if !on.contains(DREW) {
        assert!(on.contains("warning: no GPU renderer"), "{on}");
        // CI sets it, where a skipped test would look like one that passed
        assert!(std::env::var_os("BTM_NEED_GPU").is_none(), "no graphics adapter: {on}");
        println!("skipped: no graphics adapter");
        return;
    }
    let off = with(&["--gpu-renderer"]);
    assert!(!off.contains(DREW), "{off}");
    let (on, off) = (script_match::lines(&on), script_match::lines(&off));
    assert!(on.len() >= 9, "{on:?}");
    println!("compared: {on:?}");
    assert_eq!(on, off);
}

#[test]
fn two_machines_agree_when_one_has_the_pictures_between_frames() {
    let dir = Dir::new("smooth-two");
    let ends = dir.pair_with(UNITS, SUM, INPUT, [900, 900], |c, host| {
        if host {
            c.args(["--gpu-renderer", "--frame-rate", "60"]).env("BTM_SMOOTH", "2");
        }
    });
    let sums = ends.each_ref().map(|(text, _)| script_match::lines(text));
    assert!(ends.iter().all(|(text, end)| !end.contains("desync") && !text.contains("desync")), "{ends:?}");
    let n = sums[0].len().min(sums[1].len());
    assert!(n >= 8, "{ends:?}");
    assert_eq!(sums[0][..n], sums[1][..n]);
    println!("compared {n} on two machines");
}

/// The setting alone has the mods build of the presentation loaded. Where no adapter can draw more pictures, that is all it does.
#[test]
fn without_mods_the_mods_build_draws_what_the_plain_one_does() {
    let dir = Dir::new("smooth-builds");
    let input = INPUT.to_string() + "30 shot\n63 shot\n72 shot\n130 shot\n200 shot\n300 shot\n560 shot\n";
    let play = |name: &str, more: &[&str]| {
        let shots = dir.at(name);
        std::fs::create_dir_all(&shots).unwrap();
        let said = dir.bare(UNITS, SUM, &input, &shots, |c| {
            c.args(more).env("WGPU_ADAPTER_NAME", "no such adapter");
        });
        let mut files: Vec<_> = std::fs::read_dir(&shots).unwrap().map(|f| f.unwrap().path()).collect();
        files.sort();
        let files: Vec<_> = files.iter().map(|f| (f.file_name().unwrap().to_owned(), std::fs::read(f).unwrap())).collect();
        (said, files)
    };
    let (plain, mods) = (play("plain", &[]), play("mods", &["--gpu-renderer", "--frame-rate", "60"]));
    assert!(mods.0.contains("warning: no GPU renderer") && !mods.0.contains(DREW), "{}", mods.0);
    assert_eq!(script_match::lines(&plain.0), script_match::lines(&mods.0));
    assert_eq!(plain.1.len(), 7);
    let other: Vec<_> = plain.1.iter().zip(&mods.1).filter(|(a, b)| a != b).map(|(a, _)| &a.0).collect();
    assert!(plain.1.len() == mods.1.len() && other.is_empty(), "{other:?}");
}
