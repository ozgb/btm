//! `UI.keepPanel` (`specs/client-lua.md`, section 4.17.4), which the mod `mods/keep-panel` switches on, on made game data
//! (`made-data`): what the side panel shows after a commander dies. The made orders page has no buttons, so it is given two here.
#![cfg(all(feature = "mods", feature = "jit"))]
use engine_core::mods::{hex, sha256};
use std::path::{Path, PathBuf};
use std::process::Command;

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn repo(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(path)
}

/// `guis/REDGEN.GUI` with the buttons `REDMOVE` and `REDSTOP`, of the order buttons' group.
fn orders_page() -> Vec<u8> {
    let gadget = |n: u32, id: u32, name: &str, [x, y, w, h]: [u32; 4], rest: &str| {
        format!("[GADGET{n}]\n{{\n[COMMON]\n{{\nid={id};\nname={name};\nxpos={x};\nypos={y};\nwidth={w};\nheight={h};\nattribs={};\nactive=1;\nassoc={};\n}}\n{rest}}}\n", if n == 1 { 66 } else { 2 }, u32::from(n > 0))
    };
    let panel = gadget(0, 0, "REDGEN", [0, 128, 128, 352], "totalgadgets=2;\n");
    let mv = gadget(1, 1, "REDMOVE", [16, 40, 96, 20], "text=MOVE;\nstages=0;\n");
    let stop = gadget(2, 1, "REDSTOP", [16, 80, 96, 20], "text=STOP;\n");
    format!("{panel}{mv}{stop}").into_bytes()
}

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = Dir(std::env::temp_dir().join(format!("btm-panel-{name}-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&dir.0);
        let mut files = btm_made_data::files();
        files.iter_mut().find(|f| f.0 == "guis/REDGEN.GUI").unwrap().1 = orders_page();
        // and a third start position, for a match that goes on after a commander dies
        let map = files.iter_mut().find(|f| f.0 == format!("maps/{}.ota", btm_made_data::MAP)).unwrap();
        let third = "[special2]\n{\nspecialwhat=StartPos3;\nXPos=1024;\nZPos=400;\n}\n[special0]";
        let text = String::from_utf8(map.1.clone()).unwrap();
        assert!(text.contains("[special0]"), "{text}");
        map.1 = text.replacen("[special0]", third, 1).into_bytes();
        btm_made_data::write_files(&dir.0.join("game"), &files).unwrap();
        dir
    }

    fn put(&self, bytes: &[u8]) -> String {
        let digest = hex(&sha256(bytes));
        let at = self.0.join("store/blobs").join(&digest[..2]);
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(at.join(&digest), bytes).unwrap();
        digest
    }

    /// Puts `mods/keep-panel` in the store as `tools/mod_store.py` does without `--fix`: its digest must be right.
    fn keep_panel(&self) -> String {
        let read = |file: &str| std::fs::read_to_string(repo("mods/keep-panel").join(file)).unwrap().replace("\r\n", "\n");
        let manifest = read("mod.json");
        let digest = self.put(read("main.lua").as_bytes());
        assert!(manifest.contains(&digest), "run tools/mod_store.py --fix on mods/keep-panel");
        self.put(manifest.as_bytes())
    }

    /// A client mod that selects the player's commander at tick 20 and then runs `then` in each tick `t`.
    fn player(&self, then: &str) -> String {
        let script = format!(
            "local last
Client.on('frame', function()
  local t = Client.tick()
  if t == last then return end
  last = t
  if t == 20 then
    local all, own = View.units({{'id', 'type', 'own'}}), {{}}
    for i = 1, all.n do if all.own[i] and UnitDefs[all.type[i]].unitname == 'REDBOSS' then own[#own + 1] = all.id[i] end end
    UI.select(own)
  end
  if t == 60 or t == 300 then Client.log(t .. ' selected ' .. #UI.selection() .. ' mode ' .. UI.state().mode) end
  {then}
end)"
        );
        let part = self.put(script.as_bytes());
        self.put(format!(r#"{{"format": 1, "name": "Player", "version": "1", "requires": {{"client_lua": 1}}, "parts": [{{"kind": "lua", "name": "main.lua", "digest": "{part}", "synced": false}}]}}"#).as_bytes())
    }

    /// Plays a match of `players` players, the viewer and others who give no orders, with `input` as a headless script's lines, and gives
    /// each of the `shots` frames, with what btm said.
    fn play(&self, run: &str, mods: &[&str], players: u32, scenario: &str, input: &str, shots: &[u32]) -> (Vec<Vec<u8>>, String) {
        let [(red, _), (blue, _)] = btm_made_data::SIDES;
        let mut text = format!("map {}\ngame_seed 7\nticks 100000\nstart_positions fixed\nplayer0.controller human\nplayer0.side {red}\n", btm_made_data::MAP);
        for p in 1..players {
            text += &format!("player{p}.controller human\nplayer{p}.side {blue}\n");
        }
        let out = self.0.join(run);
        std::fs::create_dir_all(&out).unwrap();
        let at = |file: &str| out.join(file).to_str().unwrap().to_string();
        std::fs::write(at("scenario.txt"), text + scenario).unwrap();
        let lines: String = shots.iter().map(|f| format!("{f} shot\n")).collect();
        std::fs::write(at("script.txt"), format!("{input}{lines}")).unwrap();
        let mut c = Command::new(env!("CARGO_BIN_EXE_btm-playtest"));
        c.args(["--headless", "--game"]).arg(self.0.join("game"));
        c.args(["--scenario", &at("scenario.txt"), "--script", &at("script.txt"), "--shots", &at("shots"), "--tick-ms", "1"]);
        c.args(["--frames", &(shots.iter().max().unwrap() + 2).to_string()]).arg("--mod-store").arg(self.0.join("store"));
        for m in mods {
            c.args(["--client-mod", m]);
        }
        let done = c.output().unwrap();
        let said = String::from_utf8_lossy(&done.stdout).into_owned() + &String::from_utf8_lossy(&done.stderr);
        assert!(done.status.success(), "{said}");
        let mut pictures: Vec<PathBuf> = std::fs::read_dir(out.join("shots")).unwrap().map(|f| f.unwrap().path()).collect();
        pictures.sort_by_key(|p| p.file_stem().unwrap().to_string_lossy().trim_matches(|c: char| !c.is_ascii_digit()).parse::<u32>().unwrap());
        assert_eq!(pictures.len(), shots.len(), "{said}");
        (pictures.iter().map(|p| picture(p)).collect(), said)
    }
}

/// The frame's pixels, 640 by 480.
fn picture(file: &Path) -> Vec<u8> {
    let mut reader = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(file).unwrap())).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((info.width, info.height), (640, 480));
    pixels
}

/// The side panel: left of the battle view, between the minimap and the bottom bar.
fn panel(picture: &[u8]) -> Vec<u8> {
    let row = picture.len() / 480;
    (128..448).flat_map(|y| picture[y * row..][..row / 640 * 128].to_vec()).collect()
}

/// Twelve of the player's tanks beside the second player's commander, which they attack from tick 25, so that it dies at about tick
/// 170. With two players that ends the match.
const ARMY: &str = "if t == 25 then
    local all, carts, boss = View.units({'id', 'type', 'owner'}), {}, nil
    for i = 1, all.n do
      local name = UnitDefs[all.type[i]].unitname
      if name == 'REDCART' then carts[#carts + 1] = all.id[i] elseif name == 'BLUBOSS' and all.owner[i] == 1 then boss = all.id[i] end
    end
    assert(boss and Order.give(carts, 3, 1648, 0, 1024, boss))
  end";

/// Twelve tanks of a player around a start position.
fn tanks(player: u32, name: &str, x: i32) -> String {
    (0..12).map(|i| format!("spawn 5 {player} {name} {} {}\n", x + 30 * (i % 3), 940 + 40 * (i / 3))).collect()
}

/// A click on the made orders page's MOVE button, after the commander is selected.
const CLICK_MOVE: &str = "40 mouse move 64 178\n41 mouse left down 64 178\n43 mouse left up 64 178\n50 mouse move 300 300\n";

/// The frames of a match, without the mod and with it.
fn both(dir: &Dir, players: u32, scenario: &str, then: &str, input: &str, shots: &[u32]) -> [(Vec<Vec<u8>>, String); 2] {
    let player = dir.player(then);
    let keep = dir.keep_panel();
    [("off", vec![player.as_str()]), ("on", vec![player.as_str(), keep.as_str()])]
        .map(|(run, mods)| dir.play(&format!("{run}{players}"), &mods, players, scenario, input, shots))
}

#[test]
fn the_panel_stays_closed_without_the_mod_and_comes_back_with_it() {
    let dir = Dir::new("back");
    // before the selection, with the commander selected and MOVE pressed, and after the other commander's death
    let [off, on] = both(&dir, 3, &tanks(0, "REDCART", 1520), ARMY, CLICK_MOVE, &[15, 60, 700]);
    for (_, said) in [&off, &on] {
        assert!(said.contains("300 selected 1 mode 2"), "{said}");
    }
    let [off, on] = [off.0, on.0].map(|f| f.iter().map(|p| panel(p)).collect::<Vec<_>>());
    assert!(off[1] != off[0] && off[1] == on[1], "the orders page wasn't open before the death");
    assert!(off[2] == off[0], "without the mod the page closes, as in 3.1c");
    assert!(on[2] == on[1], "with it the page is back, its button pressed");
}

#[test]
fn a_menu_that_is_open_closes_as_without_the_mod() {
    let dir = Dir::new("menu");
    let input = format!("{CLICK_MOVE}100 key down f2\n101 key up f2\n");
    let [off, on] = both(&dir, 3, &tanks(0, "REDCART", 1520), ARMY, &input, &[15, 60, 130, 700]);
    let [off, on] = [off.0, on.0].map(|f| f.iter().map(|p| panel(p)).collect::<Vec<_>>());
    assert!(off[2] != off[1] && off[2] == on[2], "the options menu isn't open");
    assert!(off[3] == off[0]);
    assert!(on[3] == on[1]);
}

#[test]
fn a_match_that_the_death_ends_ends_as_without_the_mod() {
    let dir = Dir::new("end");
    // the match is decided at the death and over at tick 330
    let [off, on] = both(&dir, 2, &tanks(0, "REDCART", 1520), ARMY, CLICK_MOVE, &[15, 60, 250, 700]);
    for (_, said) in [&off, &on] {
        assert!(said.contains("the match is over after tick 330"), "{said}");
    }
    assert!(off.0[3] == on.0[3], "the screen after the match differs");
    let [off, on] = [off.0, on.0].map(|f| f.iter().map(|p| panel(p)).collect::<Vec<_>>());
    assert!(off[2] == off[0]);
    assert!(on[2] == on[1]);
}

#[test]
fn the_players_own_defeat_looks_the_same() {
    let dir = Dir::new("defeat");
    // the viewer destroys its own commander, selected, with Ctrl+D, and all it has goes with it
    let input = format!("{CLICK_MOVE}100 key down ctrl\n101 key down d\n103 key up d\n104 key up ctrl\n");
    let [off, on] = both(&dir, 3, &tanks(0, "REDCART", 1520), "", &input, &[60, 1500]);
    for (_, said) in [&off, &on] {
        assert!(said.contains("300 selected 0 mode"), "{said}");
    }
    assert!(off.0[1] == on.0[1]);
}
