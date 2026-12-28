//! Mods from their folders, and what btm tells their maker (`specs/mods.md`, sections 4.2 and 4.20), on made game data (`made-data`).
#![cfg(all(feature = "mods", feature = "jit"))]
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What a run said, the code it ended with and the pictures it made, by tick.
struct Played {
    said: String,
    code: Option<i32>,
    shots: Vec<(i32, Vec<u8>)>,
}

impl Played {
    fn lines(&self, start: &str) -> Vec<&str> {
        self.said.lines().filter(|l| l.starts_with(start)).collect()
    }
}

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = Dir(std::env::temp_dir().join(format!("btm-folders-{name}-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&dir.0);
        btm_made_data::write(&dir.0.join("game")).unwrap();
        dir
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).to_str().unwrap().to_string()
    }

    fn write(&self, name: &str, text: &str) {
        let p = self.0.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    /// A folder with a mod for the match of one script on `GameFrame`, which may send income.
    fn match_mod(&self, name: &str, script: &str) -> String {
        self.write(
            &format!("{name}/mod.json"),
            &format!(r#"{{"format": 1, "name": "{name}", "version": "1", "requires": {{"hooks": 1, "lua": 1}}, "parts": [{{"kind": "lua", "name": "main.lua"}}], "hooks": [{{"hook": "GameFrame", "part": "main.lua"}}], "sends": [4]}}"#),
        );
        self.write(&format!("{name}/main.lua"), script);
        self.path(name)
    }

    /// A folder with a client mod of one script.
    fn client_mod(&self, name: &str, script: &str) -> String {
        self.write(&format!("{name}/mod.json"), &format!(r#"{{"format": 1, "name": "{name}", "version": "1", "parts": [{{"kind": "lua", "name": "main.lua", "synced": false}}]}}"#));
        self.write(&format!("{name}/main.lua"), script);
        self.path(name)
    }

    /// Plays `frames` frames, a tick each: of a match on the made map, or from the menus. `seen` is told each line that btm says.
    fn play(&self, run: &str, alone: bool, script: &str, frames: u32, args: &[&str], mut seen: impl FnMut(&str)) -> Played {
        let [(red, _), (blue, _)] = btm_made_data::SIDES;
        let at = |file: &str| self.path(&format!("{run}/{file}"));
        self.write(&format!("{run}/script.txt"), script);
        self.write(
            &format!("{run}/scenario.txt"),
            &format!(
                "map {}\ngame_seed 7\nticks 100000\nstart_positions fixed\nplayer0.controller human\nplayer0.side {red}\nplayer1.controller human\nplayer1.side {blue}\nspawn 5 0 REDCART 1360 1060\n",
                btm_made_data::MAP
            ),
        );
        let mut btm = Command::new(env!("CARGO_BIN_EXE_btm-playtest"));
        btm.args(["--headless", "--game", &self.path("game"), "--script", &at("script.txt"), "--shots", &at("."), "--tick-ms", "1", "--frames", &frames.to_string()]);
        if alone {
            btm.args(["--scenario", &at("scenario.txt")]);
        }
        let mut child = btm.args(args).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let mut out = child.stdout.take().unwrap();
        let out = std::thread::spawn(move || std::io::read_to_string(&mut out).unwrap());
        let mut said = String::new();
        for line in BufReader::new(child.stderr.take().unwrap()).lines() {
            let line = line.unwrap();
            seen(&line);
            said += &(line + "\n");
        }
        let code = child.wait().unwrap().code();
        let shot = |l: &str| {
            let (frame, tick) = l.strip_prefix("shot of frame ")?.split_once(", tick ")?;
            let frame: u32 = frame.parse().ok()?;
            Some((tick.parse().ok()?, std::fs::read(at(&format!("frame-{frame:05}.png"))).ok()?))
        };
        let shots = out.join().unwrap().lines().filter_map(shot).collect();
        Played { said, code, shots }
    }
}

#[test]
fn a_match_mod_from_its_folder_tells_what_it_does() {
    let dir = Dir::new("tells");
    let script = "Mod.log('loading')
Mod.on('GameFrame', function(tick)
  if tick == 5 then
    Mod.log('five\\nlines')
    Mod.send(string.pack('<I4I4I4I4ff', 4, 0, 0, 2, 0, 50))
  elseif tick == 6 then
    for i = 1, 150 do Mod.log('many ' .. i) end
  elseif tick > 20 then
    error('too late')
  end
end)";
    let folder = dir.match_mod("Own", script);
    let p = dir.play("told", true, "", 60, &["--mod-dir", &folder, "--log-changes", "--mod-costs"], |_| {});
    assert_eq!(p.code, Some(1), "{}", p.said);
    assert_eq!(p.lines("Own: tick 0: "), ["Own: tick 0: loading"], "{}", p.said);
    assert_eq!(p.lines("Own: tick 5: "), ["Own: tick 5: five lines"], "{}", p.said);
    let many = p.lines("Own: tick 6: ");
    assert_eq!((many.len(), many[99], many[100]), (101, "Own: tick 6: many 100", "Own: tick 6: more than 100 lines in a tick: the others are left out"));
    assert_eq!(p.lines("mods: Own: "), ["mods: Own: main.lua:9: too late"], "{}", p.said);
    assert_eq!(p.said.lines().filter(|l| l.contains(" by Own")).collect::<Vec<_>>(), ["change: tick 5: ECONOMY_INCOME by Own: applied"], "{}", p.said);
    assert!(p.lines("change: ").len() > 1, "the modules' own changes: {}", p.said);
    let [cost] = p.lines("cost: ")[..] else { panic!("{}", p.said) };
    assert!(cost.starts_with("cost: Own: ") && cost.contains(" steps a tick on average, "), "{cost}");

    // without an error, and without the flags
    dir.match_mod("Own", "Mod.log('loading')");
    let p = dir.play("quiet", true, "", 60, &["--mod-dir", &folder], |_| {});
    assert_eq!(p.code, Some(0), "{}", p.said);
    assert!(p.lines("change: ").is_empty() && p.lines("cost: ").is_empty() && p.lines("mods: ").is_empty(), "{}", p.said);
}

#[test]
fn a_folder_with_a_mistake_is_refused_at_its_line() {
    let dir = Dir::new("mistake");
    let folder = dir.client_mod("Own", "");
    dir.write("Own/mod.json", "{\"format\": 1,\n \"name\" \"Own\"}");
    let p = dir.play("refused", true, "", 10, &["--mod-dir", &folder], |_| {});
    assert_eq!(p.code, Some(1));
    let said: Vec<&str> = p.said.lines().collect();
    assert!(said.len() == 1 && said[0].ends_with("mod.json:2: this is not JSON"), "{}", p.said);
}

#[test]
fn client_scripts_follow_the_files_of_their_folder() {
    let dir = Dir::new("client");
    let script = |text: &str| format!("Client.on('frame', function() if Client.tick() % 5 == 0 then Client.log('{text}') end end)");
    let folder = dir.client_mod("Own", &script("one"));
    // two looks at the files, a quarter of a second apart, after each change
    let look = |frame: u32, file: &str| format!("{frame} wait file {}\n{} wait ms 300\n{} wait ms 300\n", dir.path(file), frame + 1, frame + 2);
    let steps = look(40, "second") + &look(80, "broken") + &look(120, "third");
    let mut step = 0;
    let p = dir.play("follow", true, &steps, 160, &["--mod-dir", &folder], |line| {
        let next = match line {
            "Own: one" if step == 0 => Some(("second", "Own/main.lua", script("two"))),
            "Own: two" if step == 1 => Some(("broken", "Own/mod.json", "{".to_string())),
            l if l.starts_with("mods: not taken") && step == 2 => {
                dir.client_mod("Own", "");
                Some(("third", "Own/main.lua", script("three") + " error('soon')"))
            }
            _ => None,
        };
        if let Some((told, file, text)) = next {
            step += 1;
            dir.write(file, &text);
            dir.write(told, "");
        }
    });
    // what the script says, once each, among what btm says
    let own: Vec<&str> = p.said.lines().filter(|l| l.starts_with("Own: ") || l.starts_with("mods: ")).fold(Vec::new(), |mut v, l| {
        if l.starts_with("mods: ") || !v.contains(&l) {
            v.push(l);
        }
        v
    });
    let anew = "mods: Own: a file of its folder changed: its client side starts anew";
    let json = format!("mods: not taken: {}:1: this is not JSON", dir.0.join("Own").join("mod.json").display());
    let dropped = "Own: dropped until it is set anew in the mod menu, or the match ends: ";
    assert_eq!(own[..5], ["Own: one", anew, "Own: two", &json, anew], "{}", p.said);
    assert!(own[5].starts_with(dropped) && own[5].contains("main.lua:1: soon"), "{}", p.said);
    assert_eq!(p.code, Some(1), "{}", p.said);
}

/// A mod of a shader alone: its folder loads, and starts anew when the shader changes.
#[test]
fn a_shader_follows_the_file_of_its_folder() {
    let dir = Dir::new("shader");
    dir.write("Mist/mod.json", r#"{"format": 1, "name": "Mist", "version": "1", "requires": {"shaders": 1}, "parts": [{"kind": "shader", "name": "mist.wgsl"}]}"#);
    dir.write("Mist/mist.wgsl", "fn effect(at: vec2<f32>) -> vec3<f32> { return btm_world(at); }");
    let steps = format!("40 wait file {}\n41 wait ms 300\n42 wait ms 300\n", dir.path("changed"));
    let p = dir.play("follow", true, &steps, 60, &["--mod-dir", &dir.path("Mist")], |line| {
        if line.contains("the loaded mods' shaders are off") {
            dir.write("Mist/mist.wgsl", "fn effect(at: vec2<f32>) -> vec3<f32> { return 1.0 - btm_world(at); }");
            dir.write("changed", "");
        }
    });
    assert_eq!(p.lines("mods: "), ["mods: Mist: a file of its folder changed: its client side starts anew"], "{}", p.said);
    assert_eq!(p.code, Some(0), "{}", p.said);
}

/// Ctrl+F12 in the first match; the shots are of ticks of the second one.
#[test]
fn a_match_starts_again_with_the_files_of_its_folder() {
    let dir = Dir::new("again");
    let script = |text: &str| format!("Mod.log('{text}') Mod.on('GameFrame', function(t) if t % 20 == 0 then Mod.log('{text}') Mod.send(string.pack('<I4I4I4I4ff', 4, 0, 0, 2, 0, #'{text}')) end end)");
    let shots = |from: u32| (from..from + 40).map(|f| format!("{f} shot\n")).collect::<String>();
    let folder = dir.match_mod("Own", &script("one"));
    let steps = format!("40 wait file {}\n42 key down ctrl\n43 key down f12\n44 key up f12\n45 key up ctrl\n{}", dir.path("changed"), shots(80));
    let p = dir.play("again", true, &steps, 130, &["--mod-dir", &folder], |line| {
        if line == "Own: tick 20: one" {
            dir.match_mod("Own", &script("longer"));
            dir.write("changed", "");
        }
    });
    assert_eq!(p.code, Some(0), "{}", p.said);
    assert_eq!(p.lines("Own: tick 0: "), ["Own: tick 0: one", "Own: tick 0: longer"], "{}", p.said);
    assert_eq!(p.lines("Own: tick 20: "), ["Own: tick 20: one", "Own: tick 20: longer"], "{}", p.said);

    // the same as a match that starts with these files
    let fresh = dir.play("fresh", true, &shots(20), 70, &["--mod-dir", &folder], |_| {});
    let same: Vec<bool> = p.shots.iter().filter_map(|(tick, a)| Some(*a == fresh.shots.iter().find(|(t, _)| t == tick)?.1)).collect();
    assert!(same.len() > 20 && same.iter().all(|s| *s), "{same:?}: {} {}", p.said, fresh.said);
}

/// The steps of a script that start a skirmish from the menus.
fn skirmish() -> String {
    let mut steps = String::new();
    // the buttons, as `menus.rs` has them
    for (x, y) in [(308, 210), (320, 220), (540, 410)] {
        for what in ["move", "left down", "left up"] {
            step(&mut steps, &format!("mouse {what} {x} {y}"));
        }
        (0..3).for_each(|_| step(&mut steps, "mouse move 0 0"));
    }
    (0..30).for_each(|_| step(&mut steps, "mouse move 0 0"));
    steps
}

/// Adds a step two frames after the last.
fn step(steps: &mut String, what: &str) {
    let frame = 8 + 2 * steps.lines().count();
    *steps += &format!("{frame} {what}\n");
}

/// In a match from the menus as in one between people, a client mod has a computer player speak, which the chat's callbacks are told; and
/// it asks nothing when the player has set no language model.
#[test]
fn a_computer_player_speaks_in_a_skirmish_from_the_menus() {
    let dir = Dir::new("speaks");
    let folder = dir.client_mod(
        "Bot",
        "local said Client.on('chat', function(line) Client.log('heard ' .. line.player .. ' ' .. line.text) end)
         Client.on('frame', function() if said or Client.tick() < 5 then return end said = true
           Client.log(tostring(Client.ask('', 'hi')) .. ' ' .. tostring(Client.say(1, 'Nice base.')) .. ' ' .. tostring(Client.say(0, 'Not mine.'))) end)",
    );
    let p = dir.play("speaks", false, &skirmish(), 150, &["--mod-dir", &folder], |_| {});
    assert_eq!(p.lines("Bot: "), ["Bot: nil true false", "Bot: heard 1 Nice base."], "{}", p.said);
    assert_eq!(p.code, Some(0), "{}", p.said);
}

/// From the menus, with new files that no match can be loaded with: the match starts again with the mod as it was.
#[test]
fn a_match_that_cannot_be_loaded_again_is_played_as_it_was() {
    let dir = Dir::new("back");
    let folder = dir.match_mod("Own", "Mod.on('GameFrame', function(t) if t == 9 then Mod.log('here') end end)");
    let mut steps = skirmish();
    step(&mut steps, &format!("wait file {}", dir.path("changed")));
    for key in ["down ctrl", "down f12", "up f12", "up ctrl"] {
        step(&mut steps, &format!("key {key}"));
    }
    let mut told = false;
    let p = dir.play("back", false, &steps, 250, &["--mod-dir", &folder], |line| {
        if line == "Own: tick 9: here" && !std::mem::replace(&mut told, true) {
            let manifest = std::fs::read_to_string(dir.path("Own/mod.json")).unwrap();
            dir.write("Own/mod.json", &manifest.replacen('{', r#"{"hides": ["maps"], "#, 1));
            dir.write("changed", "");
        }
    });
    assert!(p.said.contains("the match starts again with the mods as they were"), "{}", p.said);
    assert_eq!(p.lines("Own: tick 9: "), ["Own: tick 9: here"; 2], "{}", p.said);
    assert_eq!(p.code, Some(0), "{}", p.said);
}
