//! The starter mods of `mods/starters` load and do what `docs/modding.md` says, on made game data (`made-data`), and so do the
//! examples `mods/pads` and `mods/finish-moves`.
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

    /// Puts a mod of `mods` in the store as `tools/mod_store.py` does without `--fix`: its digests must be right.
    fn add(&self, folder: &str) -> String {
        let manifest = text(&format!("mods/{folder}/mod.json"));
        let v: serde_json::Value = serde_json::from_str(&manifest).unwrap();
        for part in v["parts"].as_array().unwrap() {
            let file = part["name"].as_str().unwrap();
            let digest = self.put(text(&format!("mods/{folder}/{file}")).as_bytes());
            assert_eq!(part["digest"], digest.as_str(), "{folder}/{file}: run tools/mod_store.py --fix");
        }
        self.put(manifest.as_bytes())
    }

    fn starter(&self, name: &str) -> String {
        self.add(&format!("starters/{name}"))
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
#[ignore = "needs a storage capacity for a slot that is not remote: the kit lists player<N>.metal_storage for a remote slot only"]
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

/// Sends each of RED's carts to one spot, says at each tick the kind of its first order, and at the end how far from the spot it is.
const GATHER: &str = "Client.on('frame', function()
  local units, orders, far = View.units({'id', 'type', 'own', 'x', 'z', 'order'}), {}, {}
  for i = 1, units.n do
    if units.own[i] and UnitDefs[units.type[i]].unitname == 'REDCART' then
      if Client.tick() == 10 then Order.give({units.id[i]}, 2, 1400, 0, 1100) end
      orders[#orders + 1] = units.order[i]
      far[#far + 1] = math.max(math.abs(units.x[i] - 1400), math.abs(units.z[i] - 1100)) // 1
    end
  end
  Client.log(table.concat(orders, ' ') .. ' | ' .. table.concat(far, ' '))
end)";

#[test]
fn a_move_to_a_taken_spot_ends_with_finish_moves_alone() {
    let dir = Dir::new("finish");
    let (mods, probe) = (dir.add("finish-moves"), dir.probe(GATHER));
    let scenario = "spawn 5 0 REDCART 1300 1100\nspawn 5 0 REDCART 1240 1100\nspawn 5 0 REDCART 1300 1040\n";
    let play = |run: &str, args: &[&str]| -> Vec<Vec<Vec<i32>>> {
        let (said, _) = dir.play(run, scenario, "", &[args, &["--client-mod", &probe]].concat());
        assert!(!said.contains("Finish Moves"), "{said}");
        let numbers = |part: &str| part.split_whitespace().map(|n| n.parse().unwrap()).collect();
        said.lines().filter_map(|l| l.strip_prefix("Probe: ")).map(|l| l.split('|').map(numbers).collect()).collect()
    };
    let moving = |ticks: &[Vec<Vec<i32>>]| ticks.last().unwrap()[0].iter().filter(|kind| **kind == 26).count();
    let without = play("without", &[]);
    assert_eq!(moving(&without), 2, "one cart has the spot, and the others go on trying: {:?}", without.last());
    let with = play("with", &["--mod-set", &mods, "--mod-setting", "1:patience=90"]);
    assert_eq!(moving(&with), 0, "{:?}", with.last());
    // up to the first end the two matches are one
    let same = without.iter().zip(&with).take_while(|(a, b)| a == b).count();
    assert!(same > 100, "an order ended after {same} ticks");
    assert!(with.last().unwrap()[1].iter().all(|far| *far <= 96), "{:?}", with.last());
    let patient = play("patient", &["--mod-set", &mods, "--mod-setting", "1:patience=900"]);
    assert_eq!(patient, without, "nothing has stood for 900 ticks yet");
}

/// Says at each tick how much energy RED has and where its first two carts are, and sends the first away once it has been moved.
const TRAVEL: &str = "local first
Client.on('frame', function()
  local units, energy = View.units({'id', 'type', 'own', 'x', 'z'}), View.players({'energy'}).energy[1]
  local carts, line = {}, {Client.tick(), energy // 1}
  for i = 1, units.n do
    if units.own[i] and UnitDefs[units.type[i]].unitname == 'REDCART' then
      carts[#carts + 1] = units.id[i]
      line[#line + 1] = units.x[i] // 1
      line[#line + 1] = units.z[i] // 1
    end
  end
  if Client.tick() == 70 then Order.give({carts[1]}, 2, 1750, 0, 1433) end
  Client.log(table.concat(line, ' '))
end)";

#[test]
#[ignore = "needs a storage capacity for a slot that is not remote: the kit lists player<N>.energy_storage for a remote slot only"]
fn the_pads_move_a_unit_for_its_owners_energy() {
    let dir = Dir::new("pads");
    let (mods, probe) = (dir.add("pads"), dir.probe(TRAVEL));
    // the made map is 2048 by 2048, so the pads are at 512, 614 and 1536, 1433
    let scenario = "player0.energy 4000\nplayer0.energy_storage 5000\nspawn 5 0 REDCART 512 614\nspawn 65 0 REDCART 512 614\n";
    let play = |run: &str, price: &str| -> Vec<Vec<i32>> {
        let (said, _) = dir.play(run, scenario, "", &["--mod-set", &mods, "--mod-setting", price, "--mod-setting", "1:rest=5", "--client-mod", &probe]);
        assert!(!said.contains("Pads"), "{said}");
        said.lines().filter_map(|l| l.strip_prefix("Probe: ")).map(|l| l.split(' ').map(|n| n.parse().unwrap()).collect()).collect()
    };
    // the ticks at which a cart is at the second pad and was at the first one the tick before
    let trips = |ticks: &[Vec<i32>], cart: usize| -> Vec<i32> {
        let at = |t: &Vec<i32>| t.get(2 + 2 * cart..4 + 2 * cart).map(|p| (p[0], p[1]));
        ticks.windows(2).filter(|w| at(&w[0]) == Some((512, 614)) && at(&w[1]) == Some((1536, 1433))).map(|w| w[1][0]).collect()
    };
    let ticks = play("run", "1:price=700");
    assert_eq!(trips(&ticks, 0), [60], "a second after the first look");
    assert_eq!(trips(&ticks, 1), [210], "when the pads have rested");
    let paid: Vec<i32> = ticks.windows(2).filter(|w| w[0][1] - w[1][1] > 300).map(|w| w[1][0]).collect();
    assert_eq!(paid.len(), 2, "each trip is paid once: {paid:?}");
    let dear = play("dear", "1:price=100000");
    assert!(trips(&dear, 0).is_empty() && trips(&dear, 1).is_empty(), "nobody can pay that");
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

/// What the guide has the reader write is the starter mod, but for the digest, which a mod in a folder doesn't need.
#[test]
fn the_walkthrough_ends_in_the_match_starter() {
    let guide = text("docs/modding.md");
    let manifest = text("mods/starters/match/mod.json");
    let at = manifest.find(", \"digest\": \"").unwrap();
    let end = at + manifest[at..].find('}').unwrap();
    for file in [text("mods/starters/match/main.lua"), format!("{}{}", &manifest[..at], &manifest[end..])] {
        assert!(guide.contains(&file), "docs/modding.md doesn't have this:\n{file}");
    }
}
