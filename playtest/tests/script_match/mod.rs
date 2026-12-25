//! Matches of 600 ticks on made game data (`made-data`), with a match mod's script, and a client mod that gives a player's orders.
use engine_core::mods::{hex, sha256};
use std::path::PathBuf;
use std::process::Command;

/// A folder of its own with the made game and a mod store.
pub struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Before each match script: `say` shows a line, one in each tick, as the text of a failed handler, which changes nothing; `at_end` has a
/// function called at tick 550; `tell` says how many of each type player 0 has.
const MATCH: &str = r#"
local said, last = {}, nil
local function say(...)
  local words = {...}
  for i, w in ipairs(words) do words[i] = tostring(w) end
  said[#said + 1] = table.concat(words, " ")
end
local function at_end(f) last = f end
Mod.on("GameFrame", function(tick)
  if tick == 550 and last then last() end
  if said[1] then error("say: " .. table.remove(said, 1), 0) end
end)
local function name(u) return Unit.typeName(Unit.type(u)) end
local function tell()
  local count, list = {}, {}
  for _, u in ipairs(Unit.all(0)) do count[name(u)] = (count[name(u)] or 0) + 1 end
  for n, c in pairs(count) do list[#list + 1] = n .. " " .. c end
  table.sort(list)
  say(table.concat(list, ", "))
end
"#;

/// Before the orders that player 0 gives in tick `t`, through a client mod: `units(name)` are the numbers of its units of a type, `kind(name)`
/// is the type's number.
const CLIENT: &str = r#"
local function units(name)
  local all, found = View.units({"id", "type", "own"}), {}
  for i = 1, all.n do if all.own[i] and UnitDefs[all.type[i]].unitname == name then found[#found + 1] = all.id[i] end end
  return found
end
local function kind(name) for t = 1, 100 do if UnitDefs[t] and UnitDefs[t].unitname == name then return t end end end
local last
Client.on("frame", function()
  local t = Client.tick()
  if t == last then return end
  last = t
"#;

impl Dir {
    pub fn new(name: &str) -> Dir {
        let dir = Dir(std::env::temp_dir().join(format!("btm-match-{name}-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&dir.0);
        // what the interface offers to build, which the made data has no menu pages for
        let offered = [("REDBOSS", "REDPIT"), ("REDSHOP", "REDCART"), ("REDSHOP", "REDHAND")];
        let entry = |(i, (unit, name)): (usize, &(&str, &str))| format!("[MENUENTRY{i}]\n\t{{\n\tUNITMENU={unit};\n\tMENU=0;\n\tBUTTON={i};\n\tUNITNAME={name};\n\t}}\n");
        let menu: String = offered.iter().enumerate().map(entry).collect();
        let mut files = btm_made_data::files();
        files.push(("download/menu.tdf".into(), menu.into_bytes()));
        // the cart has a key of the mod's own
        let cart = files.iter_mut().find(|f| f.0 == "units/REDCART.fbi").unwrap();
        cart.1 = String::from_utf8(cart.1.clone()).unwrap().replacen('{', "{\n\tlimited=1;", 1).into_bytes();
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

    /// Plays 600 ticks of `scenario` with a match mod whose script has handlers on `hooks` and may set off explosions, and player 0 giving `orders`: what the script said.
    pub fn play(&self, scenario: &str, orders: &str, hooks: &[&str], script: &str) -> Vec<String> {
        let part = self.put(format!("{CLIENT}{orders}\nend)").as_bytes());
        let client = self.put(format!(r#"{{"format": 1, "name": "Orders", "version": "1", "requires": {{"client_lua": 1}}, "parts": [{{"kind": "lua", "name": "main.lua", "digest": "{part}", "synced": false}}]}}"#).as_bytes());
        let part = self.put(format!("{MATCH}{script}").as_bytes());
        let hooks: Vec<String> = hooks.iter().chain(&["GameFrame"]).map(|h| format!(r#"{{"hook": "{h}", "part": "main.lua"}}"#)).collect();
        let hooks = hooks.join(", ");
        let set = self.put(format!(r#"{{"format": 1, "name": "Rules", "version": "1", "requires": {{"hooks": 1, "lua": 1}}, "parts": [{{"kind": "lua", "name": "main.lua", "digest": "{part}"}}], "hooks": [{hooks}], "sends": [265], "data_keys": {{"unit": ["limited"]}}}}"#).as_bytes());
        let [(red, _), (blue, _)] = btm_made_data::SIDES;
        let head = format!("map {}\ngame_seed 7\nticks 100000\nstart_positions fixed\nplayer0.side {red}\nplayer1.side {blue}\n", btm_made_data::MAP);
        let at = |file: &str| self.0.join(file).to_str().unwrap().to_string();
        std::fs::write(at("scenario.txt"), head + scenario).unwrap();
        std::fs::write(at("script.txt"), "").unwrap();
        let done = Command::new(env!("CARGO_BIN_EXE_btm-playtest"))
            .args(["--headless", "--game", &at("game"), "--scenario", &at("scenario.txt"), "--script", &at("script.txt"), "--tick-ms", "1", "--frames", "602"])
            .args(["--mod-store", &at("store"), "--mod-set", &set, "--client-mod", &client])
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&done.stdout).into_owned() + &String::from_utf8_lossy(&done.stderr);
        assert!(done.status.success() && !said.contains("Orders: main"), "{said}");
        said.lines().filter_map(|l| l.split_once("mods: Rules: ")).map(|l| l.1.trim_start_matches("say: ").to_string()).collect()
    }
}

pub const PEOPLE: &str = "player0.controller human\nplayer1.controller human\n";
