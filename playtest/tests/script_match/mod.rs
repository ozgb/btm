//! Matches of 600 ticks on made game data (`made-data`), with a match mod's script, and a client mod that gives a player's orders.
#![allow(dead_code)] // each test file uses a part of it
use engine_core::mods::{hex, sha256};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

/// A folder of its own with the made game and a mod store.
pub struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Before each match script: `say` shows a line, one in each tick, as the text of a failed handler, which changes nothing; `at_end` has a
/// function called at tick 550, and `each_tick` one called with every tick; `tell` says how many of each type player 0 has.
const MATCH: &str = r#"
local said, last, each = {}, nil, nil
local function say(...)
  local words = {...}
  for i, w in ipairs(words) do words[i] = tostring(w) end
  said[#said + 1] = table.concat(words, " ")
end
local function at_end(f) last = f end
local function each_tick(f) each = f end
Mod.on("GameFrame", function(tick)
  if each then each(tick) end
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
        Dir::with(name, |_| ())
    }

    /// As `new`, with keys of unit files set: the unit, the key and its value.
    pub fn changed(name: &str, units: &[(&str, &str, &str)]) -> Dir {
        Dir::with(name, |files| {
            for (unit, key, to) in units {
                let file = files.iter_mut().find(|f| f.0 == format!("units/{unit}.fbi")).unwrap();
                let text = String::from_utf8(file.1.clone()).unwrap();
                let at = text.find(&format!("{key}=")).unwrap_or_else(|| text.find('{').unwrap() + 1);
                let end = if text[at..].starts_with(key) { at + text[at..].find(';').unwrap() + 1 } else { at };
                file.1 = format!("{}\n\t{key}={to};{}", &text[..at], &text[end..]).into_bytes();
            }
        })
    }

    /// As `new`, with the made game's files changed by `change`.
    pub fn with(name: &str, change: impl FnOnce(&mut Vec<(String, Vec<u8>)>)) -> Dir {
        let dir = Dir(std::env::temp_dir().join(format!("btm-match-{name}-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&dir.0);
        // what the interface offers to build, which the made data has no menu pages for
        let offered = [("REDBOSS", "REDPIT"), ("REDSHOP", "REDCART"), ("REDSHOP", "REDHAND"), ("REDHAND", "REDPIT"), ("REDHAND", "REDGEN")];
        let entry = |(i, (unit, name)): (usize, &(&str, &str))| format!("[MENUENTRY{i}]\n\t{{\n\tUNITMENU={unit};\n\tMENU=0;\n\tBUTTON={};\n\tUNITNAME={name};\n\t}}\n", offered[..i].iter().filter(|o| o.0 == *unit).count());
        let menu: String = offered.iter().enumerate().map(entry).collect();
        let mut files = btm_made_data::files();
        files.push(("download/menu.tdf".into(), menu.into_bytes()));
        // the cart has a key of the mod's own
        let cart = files.iter_mut().find(|f| f.0 == "units/REDCART.fbi").unwrap();
        cart.1 = String::from_utf8(cart.1.clone()).unwrap().replacen('{', "{\n\tlimited=1;", 1).into_bytes();
        change(&mut files);
        btm_made_data::write_files(&dir.0.join("game"), &files).unwrap();
        dir
    }

    pub fn put(&self, bytes: &[u8]) -> String {
        let digest = hex(&sha256(bytes));
        let at = self.0.join("store/blobs").join(&digest[..2]);
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(at.join(&digest), bytes).unwrap();
        digest
    }

    /// Plays 600 ticks of `scenario` with a match mod whose script has handlers on `hooks`, and player 0 giving `orders`: what the script said.
    pub fn play(&self, scenario: &str, orders: &str, hooks: &[&str], script: &str) -> Vec<String> {
        self.watch(scenario, orders, hooks, script).0
    }

    /// As `play`, with the tick that the match ended at. The script may set off explosions, destroy a player's units and set alliances.
    pub fn watch(&self, scenario: &str, orders: &str, hooks: &[&str], script: &str) -> (Vec<String>, Option<u32>) {
        let said = self.run(scenario, orders, &self.match_mod(hooks, script), "", None);
        let over = said.split_once("the match is over after tick ").and_then(|s| s.1.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok());
        (lines(&said), over)
    }

    /// As `play`, with further keys of the match mod's manifest and the input of a headless script, whose screenshots go to `shots`: all
    /// that the run wrote.
    pub fn input(&self, scenario: &str, orders: &str, hooks: &[&str], script: &str, (keys, input, shots): (&str, &str, Option<&str>)) -> String {
        self.run(scenario, orders, &self.match_mod_with(hooks, script, keys), input, shots)
    }

    /// Plays 600 ticks of `scenario` with the mods of `set`, as `--mod-set` takes them: all that the run wrote.
    pub fn with_set(&self, scenario: &str, set: &str) -> String {
        self.run(scenario, "", set, "", None)
    }

    /// Plays 600 ticks of `scenario` with this match script and the input of a headless script, `more` adding to the command: all that the
    /// run wrote.
    pub fn input_with(&self, scenario: &str, script: &str, input: &str, more: impl FnOnce(&mut Command)) -> String {
        self.run_with(scenario, "", &self.match_mod(&[], script), input, None, more)
    }

    /// As `input_with`, with no client mod, so that nothing but `more` can ask for the client side.
    pub fn bare(&self, scenario: &str, script: &str, input: &str, shots: &str, more: impl FnOnce(&mut Command)) -> String {
        let set = self.match_mod(&[], script);
        self.play_with(scenario, &["--mod-set", &set], input, Some(shots), more)
    }

    /// Plays 600 ticks of `scenario` with player 0 giving `orders` and no match mod: all that the run wrote.
    pub fn no_match_mod(&self, scenario: &str, orders: &str) -> String {
        let client = self.client_mod(orders);
        self.play_with(scenario, &["--client-mod", &client], "", None, |_| ())
    }

    fn run(&self, scenario: &str, orders: &str, set: &str, input: &str, shots: Option<&str>) -> String {
        self.run_with(scenario, orders, set, input, shots, |_| ())
    }

    fn run_with(&self, scenario: &str, orders: &str, set: &str, input: &str, shots: Option<&str>, more: impl FnOnce(&mut Command)) -> String {
        let client = self.client_mod(orders);
        self.play_with(scenario, &["--mod-set", set, "--client-mod", &client], input, shots, more)
    }

    fn play_with(&self, scenario: &str, mods: &[&str], input: &str, shots: Option<&str>, more: impl FnOnce(&mut Command)) -> String {
        self.scenario(scenario);
        std::fs::write(self.at("script.txt"), input).unwrap();
        let mut c = self.command("1", 602);
        c.args(["--scenario", &self.at("scenario.txt")]).args(mods);
        // without one, a script's screenshots would land in the folder the tests run in
        c.args(["--shots", shots.map_or(self.at("shots"), str::to_string).as_str()]);
        more(&mut c);
        let done = c.output().unwrap();
        let said = String::from_utf8_lossy(&done.stdout).into_owned() + &String::from_utf8_lossy(&done.stderr);
        // `say` is a failed handler's text, and a run without a window in which a script failed exits with 1
        let ran = done.status.success() || said.contains("mods: a script raised an error");
        assert!(ran && !said.contains("Orders: main"), "{said}");
        said
    }

    pub fn at(&self, file: &str) -> String {
        self.0.join(file).to_str().unwrap().to_string()
    }

    fn client_mod(&self, orders: &str) -> String {
        let part = self.put(format!("{CLIENT}{orders}\nend)").as_bytes());
        self.put(format!(r#"{{"format": 1, "name": "Orders", "version": "1", "requires": {{"client_lua": 1}}, "parts": [{{"kind": "lua", "name": "main.lua", "digest": "{part}", "synced": false}}]}}"#).as_bytes())
    }

    /// The set of one match mod with this script, which has handlers on `hooks` and `GameFrame`.
    fn match_mod(&self, hooks: &[&str], script: &str) -> String {
        self.match_mod_with(hooks, script, "")
    }

    /// As `match_mod`, with further keys of the manifest, each with a comma after it.
    fn match_mod_with(&self, hooks: &[&str], script: &str, keys: &str) -> String {
        // a mod that hears of its computer players has them
        let computers = if hooks.contains(&"ComputerTurn") { r#""computers": [{"name": "first", "title": "First"}, {"name": "second", "title": "Second"}],"# } else { "" };
        self.named_mod("Rules", hooks, script, &format!("{computers}{keys}"))
    }

    /// As `match_mod_with`, with the name of the mod, for a set of several.
    pub fn named_mod(&self, name: &str, hooks: &[&str], script: &str, keys: &str) -> String {
        let part = self.put(format!("{MATCH}{script}").as_bytes());
        let hooks: Vec<String> = hooks.iter().chain(&["GameFrame"]).map(|h| format!(r#"{{"hook": "{h}", "part": "main.lua"}}"#)).collect();
        let hooks = hooks.join(", ");
        self.put(format!(r#"{{"format": 1, "name": "{name}", "version": "1", {keys} "requires": {{"hooks": 1, "lua": 1}}, "parts": [{{"kind": "lua", "name": "main.lua", "digest": "{part}"}}], "hooks": [{hooks}], "sends": [193, 197, 256, 265, 295, 65536, 65537, 65538, 65539, 65540], "data_keys": {{"unit": ["limited"]}}}}"#).as_bytes())
    }

    fn scenario(&self, scenario: &str) {
        let [(red, _), (blue, _)] = btm_made_data::SIDES;
        let head = format!("map {}\ngame_seed 7\nticks 100000\nstart_positions fixed\nplayer0.side {red}\nplayer1.side {blue}\n", btm_made_data::MAP);
        std::fs::write(self.at("scenario.txt"), head + scenario).unwrap();
        std::fs::write(self.at("script.txt"), "").unwrap();
    }

    pub fn command(&self, tick_ms: &str, frames: u32) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_btm-playtest"));
        c.args(["--headless", "--game", &self.at("game"), "--script", &self.at("script.txt"), "--tick-ms", tick_ms, "--frames", &frames.to_string()]);
        c.args(["--mod-store", &self.at("store")]);
        c
    }

    /// Plays a match between two copies of btm on this machine, for at most `frames` frames of each, `orders` being each player's: what the
    /// script said on each, and how the match ended there.
    pub fn pair(&self, scenario: &str, orders: &str, hooks: &[&str], script: &str, frames: [u32; 2]) -> [(Vec<String>, String); 2] {
        self.pair_of(scenario, orders, &self.match_mod(hooks, script), frames).map(|(text, end)| (lines(&text), end))
    }

    /// As `pair`, with the mods of `set`: all that each copy wrote.
    pub fn pair_of(&self, scenario: &str, orders: &str, set: &str, frames: [u32; 2]) -> [(String, String); 2] {
        self.pair_run(scenario, orders, set, "", frames, |_, _| ())
    }

    /// As `pair_of`, with this match script and the input of a headless script on both, `more` adding to the command of the host (true) and
    /// of the guest.
    pub fn pair_with(&self, scenario: &str, script: &str, input: &str, frames: [u32; 2], more: impl Fn(&mut Command, bool)) -> [(String, String); 2] {
        self.pair_run(scenario, "", &self.match_mod(&[], script), input, frames, more)
    }

    fn pair_run(&self, scenario: &str, orders: &str, set: &str, input: &str, frames: [u32; 2], more: impl Fn(&mut Command, bool)) -> [(String, String); 2] {
        let client = self.client_mod(orders);
        self.scenario(&(PEOPLE.to_string() + scenario));
        std::fs::write(self.at("script.txt"), input).unwrap();
        let start = |frames: u32, out: &str, args: &[&str]| {
            let mut c = self.command("8", frames);
            c.args(["--mod-set", set, "--client-mod", &client, "--no-stun", "--net-out", &self.at(out)]).args(args);
            more(&mut c, out == "host");
            Running(Some(c.stdout(Stdio::null()).stderr(std::fs::File::create(self.at(&format!("{out}.txt"))).unwrap()).spawn().unwrap()))
        };
        // no seat is held: a copy that has played its frames is a player who left
        let args = ["--host", "--scenario", &self.at("scenario.txt"), "--advertise", "127.0.0.1", "--auto-start", "--rejoin-secs", "0"];
        let host = start(frames[0], "host", &args);
        let read = |file: &str| std::fs::read_to_string(self.at(file)).unwrap_or_default();
        let code = (0..600).find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(100));
            Some(read("host/invite.txt")).filter(|t| t.ends_with('\n'))
        });
        let code = code.unwrap_or_else(|| panic!("no invite: {}", read("host.txt")));
        let guest = start(frames[1], "guest", &["--join", code.trim()]);
        guest.wait();
        host.wait();
        ["host", "guest"].map(|who| (read(&format!("{who}.txt")), read(&format!("{who}/lockstep.txt"))))
    }
}

/// A copy of btm, which doesn't outlive a test that fails.
struct Running(Option<Child>);

impl Running {
    fn wait(mut self) {
        self.0.take().unwrap().wait().unwrap();
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(c) = &mut self.0 {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// What the match script said.
pub fn lines(text: &str) -> Vec<String> {
    lines_of(text, "Rules")
}

/// What the script of the mod with this name said.
pub fn lines_of(text: &str, name: &str) -> Vec<String> {
    let mark = format!("mods: {name}: ");
    text.lines().filter_map(|l| l.split_once(mark.as_str())).map(|l| l.1.trim_start_matches("say: ").to_string()).collect()
}

pub const PEOPLE: &str = "player0.controller human\nplayer1.controller human\n";
