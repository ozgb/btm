//! A player's order to build something is held to the builder's menus (`specs/engine-play.md`, section 4.15), on made game data. A
//! hand-made record gives the orders as a changed program could send them, and each run plays it as one of the players.
#![cfg(feature = "jit")]
use std::path::PathBuf;
use std::process::Command;

const QUEUE_BUILD: u32 = 289;
const GROUP_COMMAND: u32 = 297;
const GROUP_BUILD: u32 = 298;
/// The slots of the units: each player's commander, then what the scenario puts beside RED's.
const BOSS: u32 = 1;
const HAND: u32 = 2;
const SHOP: u32 = 3;

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn words(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn unit(slot: u32) -> u32 {
    3_315_584 + 280 * slot
}

fn queue(slot: u32, count: i32, name: &str) -> Vec<u8> {
    let mut p = words(&[QUEUE_BUILD, unit(slot), count as u32]);
    p.extend(name.bytes());
    p.resize(44, 0);
    p
}

/// A group command to the units of the slots, to build the type numbered `ty`.
fn group(kind: u32, mode: u32, order: u32, slots: &[u32], ty: u32) -> Vec<u8> {
    let mut p = words(&[kind, unit(1), mode, order, 0, 0, 1, 1500 << 16, 0, 1100 << 16, ty, 0]);
    p.resize(112, 0);
    for slot in slots {
        p[48 + (*slot as usize - 1) / 8] |= 1 << ((slot - 1) % 8);
    }
    p
}

impl Dir {
    fn new(name: &str, more: &[(&str, &str)]) -> Dir {
        let dir = Dir(std::env::temp_dir().join(format!("btm-build-orders-{name}-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&dir.0);
        let mut files = btm_made_data::files();
        files.extend(more.iter().map(|(path, text)| (path.to_string(), text.as_bytes().to_vec())));
        btm_made_data::write_files(&dir.0.join("game"), &files).unwrap();
        dir
    }

    /// Plays 400 ticks with RED's orders as `player`: what the core says of refused orders, and the sync hash of every tick.
    fn play(&self, run: &str, player: u32, orders: &[Vec<u8>]) -> (Vec<String>, String) {
        let [(red, _), (blue, _)] = btm_made_data::SIDES;
        let shared = format!(
            "game_type 2\nmap {}\ngame_seed 7\ncrt_seed 9\nstart_positions fixed\nplayer0.side {red}\nplayer1.side {blue}\nplayer0.controller human\nplayer1.controller human\n\
             ticks 400\nspawn 2 0 REDHAND 1500 1000\nspawn 2 0 REDSHOP 1700 1000\n",
            btm_made_data::MAP
        );
        let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
        let mut record = format!("btmrec 1\nslot 0\ndelay 0\nhash_every 30\nscenario {}\n", hex(shared.as_bytes()));
        for (i, order) in orders.iter().enumerate() {
            record += &format!("c {} 0 00{:02x}{}\n", 10 + i, order.len(), hex(order));
        }
        record += "end 400\n";
        let path = |end: &str| self.0.join(format!("{run}-{player}.{end}"));
        std::fs::write(path("btmrec"), record).unwrap();
        std::fs::write(path("txt"), format!("{shared}local_player {player}\n")).unwrap();
        let done = Command::new(env!("CARGO_BIN_EXE_core"))
            .args(["play", "--game"])
            .arg(self.0.join("game"))
            .arg(path("txt"))
            .arg("--out")
            .arg(path("out"))
            .env("CORE_NOPRES", "1")
            .env("CORE_LOCKSTEP", format!("replay:{}", path("btmrec").display()))
            .env("CORE_SYNC", path("sync"))
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&done.stderr).into_owned();
        assert!(said.contains("lockstep: reached tick 400"), "{said}");
        let refused = said.lines().filter(|l| l.contains("is refused: ")).map(str::to_string).collect();
        (refused, std::fs::read_to_string(path("sync")).unwrap())
    }
}

/// The number of a type: its place among the unit files, which the archive has in the order of their names.
fn number(name: &str) -> u32 {
    let mut names: Vec<String> = btm_made_data::files().iter().filter_map(|(p, _)| Some(p.strip_prefix("units/")?.split_once('.')?.0.to_ascii_uppercase())).collect();
    names.sort();
    1 + names.iter().position(|n| n == name).unwrap() as u32
}

#[test]
fn a_unit_is_ordered_to_build_only_what_its_menus_have() {
    let dir = Dir::new("menus", &[]);
    let (gen, cart, post) = (number("REDGEN"), number("REDCART"), number("REDPOST"));
    let idle = dir.play("idle", 0, &[]);
    let refused = [
        queue(BOSS, 1, "REDCART"),
        queue(BOSS, 1, "BLUGEN"),
        queue(SHOP, 1, "REDPOST"),
        // the types of order that build, and the build mode, each in the general group command too
        group(GROUP_BUILD, 14, 0, &[BOSS], cart),
        group(GROUP_COMMAND, 14, 0, &[BOSS], cart),
        group(GROUP_COMMAND, 0, 25, &[BOSS], cart),
        group(GROUP_COMMAND, 0, 54, &[BOSS, HAND], cart),
        group(GROUP_COMMAND, 0, 12, &[SHOP], post),
        // the orders module reads two bytes of the type and one of the mode
        group(GROUP_COMMAND, 0x10e, 0, &[BOSS], cart | 0x10000),
        group(GROUP_BUILD, 14, 0, &[BOSS], 0),
        group(GROUP_BUILD, 14, 0, &[BOSS], 5000),
    ];
    for player in [0, 1] {
        let (why, sync) = dir.play("refused", player, &refused);
        assert_eq!(why.len(), refused.len(), "{why:?}");
        assert!(sync == idle.1, "a refused order changed the match of player {player}");
    }
    // what they do build, however the name is written; taking out of a queue is no order to build
    let allowed = [queue(SHOP, 2, "redcart"), queue(SHOP, -1, "REDCART"), queue(BOSS, -1, "REDCART"), group(GROUP_BUILD, 14, 0, &[BOSS, HAND], gen), group(GROUP_COMMAND, 0, 25, &[HAND], post)];
    for (i, order) in allowed.iter().enumerate() {
        let (why, sync) = dir.play(&format!("allowed{i}"), 0, std::slice::from_ref(order));
        assert_eq!((why, sync != idle.1), (Vec::new(), ![1, 2].contains(&i)), "order {i}");
    }
}

/// A mod gives a unit a button with no `CANBUILD` line, or an entry of a downloaded unit, and the interface offers it.
#[test]
fn a_button_and_a_download_entry_are_enough() {
    // no way to write a field ends the reading of a page
    let page = "[GADGET1]\n{\n[COMMON]\n{\nid=1; // a button\nname = redcart ;\n}\n}\nno field } }\n[GADGET2] { [COMMON] { name=RedShop/* odd */; } }\n";
    let entry = "[MENUENTRY1]\n{\nUNITMENU=redshop;\nMENU=3;\nBUTTON=2;\nUNITNAME=redgen;\n}\n";
    // the page after a gap is opened too, as the entry makes the menu three pages long
    let far = "[GADGET1]\n{\n[COMMON]\n{\nname=REDPOST;\n}\n}\n";
    let dir = Dir::new("buttons", &[("guis/REDHAND1.GUI", page), ("download/made.tdf", entry), ("guis/REDSHOP2.GUI", far)]);
    let cart = number("REDCART");
    let orders = [queue(HAND, 1, "REDCART"), queue(HAND, 1, "REDSHOP"), queue(SHOP, 1, "REDGEN"), queue(SHOP, 1, "REDPOST"), group(GROUP_BUILD, 14, 0, &[HAND], cart)];
    let (why, _) = dir.play("buttons", 1, &orders);
    assert_eq!(why, Vec::<String>::new());
    // of units given one order, those that build it get it and the others don't
    let mixed = dir.play("mixed", 0, &[group(GROUP_BUILD, 14, 0, &[BOSS, HAND], cart)]);
    assert!(mixed == dir.play("alone", 0, &[group(GROUP_BUILD, 14, 0, &[HAND], cart)]));
    assert!(mixed.1 != dir.play("none", 0, &[]).1);
}

/// Players with other loose menu files would judge an order differently, so the hash before the first tick tells them apart, but
/// only where a loose file adds a unit.
#[test]
fn loose_menus_that_add_a_unit_change_the_first_hash() {
    let page = |button: &str| format!("[GADGET1]\n{{\n[COMMON]\n{{\nname={button};\n}}\n}}\n");
    let dir = Dir::new("loose", &[("guis/REDBOSS1.GUI", &page("REDPREV"))]);
    let guis = dir.0.join("game").join("guis");
    std::fs::create_dir_all(&guis).unwrap();
    let hash = |name: &str, button: &str| {
        std::fs::write(guis.join(name), page(button)).unwrap();
        let (record, scenario) = (dir.0.join("h.btmrec"), dir.0.join("h.txt"));
        let [(red, _), (blue, _)] = btm_made_data::SIDES;
        std::fs::write(&scenario, format!("game_type 2\nmap {}\ngame_seed 7\ncrt_seed 9\nstart_positions fixed\nplayer0.side {red}\nplayer1.side {blue}\nticks 30\n", btm_made_data::MAP)).unwrap();
        let run = Command::new(env!("CARGO_BIN_EXE_core")).args(["play", "--game"]).arg(dir.0.join("game")).arg(&scenario).arg("--out").arg(dir.0.join("h")).env("CORE_NOPRES", "1").env("CORE_LOCKSTEP", format!("record:{}", record.display())).output();
        assert!(run.unwrap().status.success());
        let record = std::fs::read_to_string(record).unwrap();
        record.lines().filter(|l| l.starts_with("h ")).map(str::to_string).collect::<Vec<_>>()
    };
    // a picture's page, a button for what the commander builds anyway, then one for a unit it doesn't
    let plain = hash("OTHER.GUI", "REDPREV");
    assert!(plain.len() > 2 && plain[0].starts_with("h 0 "), "{plain:?}");
    assert_eq!(hash("REDBOSS1.GUI", "REDGEN"), plain);
    let more = hash("REDBOSS1.GUI", "REDCART");
    assert_ne!(more[0], plain[0]);
    assert_eq!(more[1..], plain[1..]);
}

/// A match mod's button is one of the builder's, a client can't add it alone, and what the mod's own code orders isn't held to any.
#[cfg(feature = "mods")]
#[test]
fn a_mods_button_and_its_own_orders_are_given() {
    let dir = Dir::new("mod", &[]);
    let of_mod = |name: &str, parts: &[(&str, &str)], manifest: &str| {
        let root = dir.0.join(name);
        for (path, text) in parts {
            let file = root.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        std::fs::write(root.join("mod.json"), manifest).unwrap();
        root
    };
    let page = "[GADGET0]\n{\n[COMMON]\n{\nid=0;\nname=X.GUI;\n}\n}\n[GADGET1]\n{\n[COMMON]\n{\nid=1;\nname=REDCART;\ncommonattribs=4;\n}\n}\n";
    let button = of_mod("button", &[("guis/REDHAND1.GUI", page)], r#"{"format": 1, "name": "Button", "version": "1", "parts": [{"kind": "data", "path": "guis/REDHAND1.GUI"}]}"#);
    let script = r#"Mod.on("GameFrame", function(tick)
      for _, unit in ipairs(Unit.all()) do
        local name = Unit.typeName(Read.unit(unit, "type"))
        if tick == 30 and name == "REDHAND" then
          local cart = 1
          while Unit.typeName(cart) ~= "REDCART" do cart = cart + 1 end
          Mod.change("ORDERS_COMMAND", {unit = unit, type = 25, queue = false, pos = {1560, Unit.height(unit), 1000}, params = {cart, 1}})
        end
        if tick == 300 and name == "REDCART" then Mod.log("there is a cart") end
      end
    end, {subjects = {0}})"#;
    let orders = of_mod(
        "orders",
        &[("main.lua", script)],
        r#"{"format": 1, "name": "Orders", "version": "1", "requires": {"hooks": 1, "lua": 1}, "parts": [{"kind": "lua", "name": "main.lua"}], "hooks": [{"hook": "GameFrame", "part": "main.lua"}], "sends": ["ORDERS_COMMAND"]}"#,
    );
    let play = |run: &str, order: &str, folder: Option<&PathBuf>| {
        let [(red, _), (blue, _)] = btm_made_data::SIDES;
        let (scenario, record) = (dir.0.join(format!("{run}.txt")), dir.0.join(format!("{run}.btmrec")));
        std::fs::write(&scenario, format!("game_type 2\nmap {}\ngame_seed 7\ncrt_seed 9\nstart_positions fixed\nplayer0.side {red}\nplayer1.side {blue}\nplayer0.controller human\nplayer1.controller human\nticks 300\nspawn 2 0 REDHAND 1500 1000\n{order}", btm_made_data::MAP)).unwrap();
        let mut core = Command::new(env!("CARGO_BIN_EXE_core"));
        core.args(["play", "--game"]).arg(dir.0.join("game")).arg(&scenario).arg("--out").arg(dir.0.join(run)).arg("--mod-store").arg(dir.0.join("store"));
        if let Some(folder) = folder {
            core.arg("--mod-dir").arg(folder);
        }
        let done = core.env("CORE_NOPRES", "1").env("CORE_LOCKSTEP", format!("record:{}", record.display())).output().unwrap();
        let said = String::from_utf8_lossy(&done.stderr).into_owned();
        assert!(said.contains("lockstep: reached tick 300"), "{said}");
        let record = std::fs::read_to_string(record).unwrap();
        let hashes = record.lines().filter(|l| l.starts_with("h ")).map(str::to_string).collect::<Vec<_>>();
        (said.matches("is refused: ").count(), hashes, said.contains("there is a cart"))
    };
    let order = "order 10 0:REDHAND:1 qbuild REDCART 1\n";
    let idle = play("idle", "", None);
    assert_eq!(play("without", order, None), (1, idle.1, false));
    // with a mod the hash has the mods' state in it, so each is compared with the same mod and no order
    let (refused, hashes, _) = play("with", order, Some(&button));
    assert_eq!(refused, 0);
    assert_ne!(hashes, play("with-idle", "", Some(&button)).1);
    let (refused, _, cart) = play("script", "", Some(&orders));
    assert_eq!((refused, cart), (0, true));
}
