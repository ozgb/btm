//! The starter mods of `mods/starters` load and do what `docs/modding.md` says, on made game data (`made-data`).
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

fn text(path: &str) -> String {
    std::fs::read_to_string(repo(path)).unwrap()
}

impl Dir {
    /// A folder with the made game, and a store with the starter mods.
    fn new(name: &str) -> Dir {
        let dir = Dir(std::env::temp_dir().join(format!("btm-starter-{name}-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&dir.0);
        btm_made_data::write(&dir.0.join("game")).unwrap();
        dir
    }

    fn put(&self, bytes: &[u8]) -> String {
        let digest = hex(&sha256(bytes));
        let at = self.0.join("store/blobs").join(&digest[..2]);
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(at.join(&digest), bytes).unwrap();
        digest
    }

    /// Puts a starter mod in the store as `tools/mod_store.py` does without `--fix`: its digests must be right.
    fn starter(&self, name: &str) -> String {
        let manifest = text(&format!("mods/starters/{name}/mod.json"));
        let v: serde_json::Value = serde_json::from_str(&manifest).unwrap();
        for part in v["parts"].as_array().unwrap() {
            let file = part["name"].as_str().unwrap();
            let digest = self.put(text(&format!("mods/starters/{name}/{file}")).as_bytes());
            assert_eq!(part["digest"], digest.as_str(), "{name}/{file}: run tools/mod_store.py --fix");
        }
        self.put(manifest.as_bytes())
    }

    /// A client mod of one script, to look at a match with.
    fn probe(&self, script: &str) -> String {
        let part = self.put(script.as_bytes());
        self.put(format!(r#"{{"format": 1, "name": "Probe", "version": "1", "requires": {{"client_lua": 1}}, "parts": [{{"kind": "lua", "name": "main.lua", "digest": "{part}", "synced": false}}]}}"#).as_bytes())
    }

    fn btm(&self, args: &[&str]) -> String {
        let done = Command::new(env!("CARGO_BIN_EXE_btm-playtest")).args(args).arg("--mod-store").arg(self.0.join("store")).output().unwrap();
        let said = String::from_utf8_lossy(&done.stdout).into_owned() + &String::from_utf8_lossy(&done.stderr);
        assert!(done.status.success(), "{said}");
        said
    }

    /// Plays about 400 ticks of a match on the made map, with a shot at the end, and gives what btm says and the shot.
    fn play(&self, run: &str, scenario: &str, script: &str, args: &[&str]) -> (String, Vec<u8>) {
        let [(red, _), (blue, _)] = btm_made_data::SIDES;
        let head = format!(
            "map {}\ngame_seed 7\nticks 100000\nstart_positions fixed\nplayer0.controller human\nplayer0.side {red}\nplayer1.controller human\nplayer1.side {blue}\n",
            btm_made_data::MAP
        );
        let at = |file: &str| self.0.join(run).join(file).to_str().unwrap().to_string();
        std::fs::create_dir_all(self.0.join(run)).unwrap();
        std::fs::write(at("scenario.txt"), head + scenario).unwrap();
        std::fs::write(at("script.txt"), format!("{script}400 shot\n")).unwrap();
        let game = self.0.join("game").to_str().unwrap().to_string();
        let (scenario, script) = (at("scenario.txt"), at("script.txt"));
        let fixed = ["--headless", "--game", &game, "--scenario", &scenario, "--script", &script, "--shots", &at("."), "--tick-ms", "1", "--frames", "402"];
        let said = self.btm(&[&fixed, args].concat());
        let shot = std::fs::read_dir(self.0.join(run)).unwrap().map(|f| f.unwrap().path()).find(|p| p.extension().is_some_and(|e| e == "png"));
        (said, std::fs::read(shot.expect("a shot")).unwrap())
    }
}

#[test]
fn every_starter_mod_loads() {
    let dir = Dir::new("load");
    for folder in std::fs::read_dir(repo("mods/starters")).unwrap().map(|f| f.unwrap()).filter(|f| f.path().is_dir()) {
        let name = folder.file_name().into_string().unwrap();
        let digest = dir.starter(&name);
        let client = text(&format!("mods/starters/{name}/mod.json")).contains("client_lua");
        dir.btm(&["--check-mods", if client { "--client-mod" } else { "--mod-set" }, &digest]);
    }
}

/// Has RED's carts attack BLUE's, and says at each tick how much metal RED has.
const ATTACK: &str = "Client.on('frame', function()
  local units, metal = View.units({'id', 'type', 'own'}), View.players({'metal'}).metal[1]
  local carts, target = {}
  for i = 1, units.n do
    if UnitDefs[units.type[i]].unitname == 'BLUCART' then target = units.id[i] elseif units.own[i] and i > 1 then carts[#carts + 1] = units.id[i] end
  end
  if Client.tick() == 10 then Order.give(carts, 3, 0, 0, 0, target) end
  Client.log(('%d %d'):format(Client.tick(), metal))
end)";

#[test]
fn the_match_starter_pays_and_pays_more_for_kills() {
    let dir = Dir::new("match");
    let mods = dir.starter("match");
    let probe = dir.probe(ATTACK);
    let args = ["--mod-set", &mods, "--mod-setting", "1:pay=50", "--mod-setting", "1:bonus=300", "--mod-setting", "1:seconds=2", "--client-mod", &probe];
    let mut scenario = String::from("player0.metal 100\nplayer0.metal_storage 5000\nspawn 5 1 BLUCART 1360 960\n");
    for i in 0..5 {
        scenario += &format!("spawn 5 0 REDCART {} 1060\n", 1280 + 40 * i);
    }
    let (said, _) = dir.play("run", &scenario, "", &args);
    assert!(!said.contains("Payday"), "{said}");
    let metal: Vec<(i32, i32)> = said.lines().filter_map(|l| l.strip_prefix("Probe: ")?.split_once(' ')).map(|(t, m)| (t.parse().unwrap(), m.parse().unwrap())).collect();
    // the commander makes a little metal of its own
    let gains: Vec<(i32, i32)> = metal.windows(2).map(|w| (w[1].0, w[1].1 - w[0].1)).filter(|(_, gain)| *gain >= 50).collect();
    assert!(gains.iter().map(|g| g.0).eq((1..=6).map(|i| 60 * i)), "paid at the wrong ticks: {gains:?}");
    assert_eq!(gains.iter().filter(|g| g.1 >= 350).count(), 1, "one unit was destroyed: {gains:?}");
}

#[test]
fn the_client_starter_draws_the_ranges_of_the_selected_units() {
    let dir = Dir::new("client");
    let digest = dir.starter("client");
    let probe = dir.probe("Client.on('frame', function() if Client.tick() == 5 then UI.select({View.units({'id'}).id[1]}) end end)");
    let play = |run: &str, script: &str| {
        let (said, shot) = dir.play(run, "", script, &["--client-mod", &digest, "--client-mod", &probe]);
        assert!(!said.contains("Ranges"), "{said}");
        shot
    };
    let (shown, again) = (play("shown", ""), play("again", ""));
    assert!(shown == again, "the same match looks different");
    assert!(shown != play("hidden", "100 key down Q\n102 key up Q\n"), "Q changes nothing");
}

/// What the guide has the reader write is the starter mod, but for the digest that `mod_store.py --fix` fills in.
#[test]
fn the_walkthrough_ends_in_the_match_starter() {
    let guide = text("docs/modding.md");
    let manifest = text("mods/starters/match/mod.json");
    let at = manifest.find("\"digest\": \"").unwrap() + 11;
    let end = at + manifest[at..].find('"').unwrap();
    for file in [text("mods/starters/match/main.lua"), format!("{}{}", &manifest[..at], &manifest[end..])] {
        assert!(guide.contains(&file), "docs/modding.md doesn't have this:\n{file}");
    }
}
