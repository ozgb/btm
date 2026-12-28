//! A match between two machines in which mods play computer players, and its record played again. It is the only test of its file: the
//! replay is told what to do by the environment of the process.
#![cfg(all(feature = "mods", feature = "jit"))]
mod script_match;
use script_match::{lines_of, Dir};

/// Moves the commander about, by numbers of the match's own.
const AI: &str = r#"
Mod.on("ComputerTurn", function(player, index)
  local t = Game.tick()
  if t % 50 ~= player then return end
  for _, u in ipairs(Unit.all(player)) do
    local x, y, z = Unit.position(u)
    Mod.change("ORDERS_COMMAND", {unit = u, type = 26, queue = false, pos = {x + math.random(-200, 200), y, z + math.random(-200, 200)}})
  end
  if t > 500 then
    local x, y, z = Unit.position(Unit.all(player)[1])
    say(player, index, x, z)
  end
end)
"#;
const AIS: &str = r#""computers": [{"name": "calm", "title": "Calm"}, {"name": "wild", "title": "Wild"}],"#;

#[test]
fn two_machines_and_the_record_agree_on_what_mods_play() {
    let dir = Dir::with("computer-pair", |files| {
        let map = files.iter_mut().find(|f| f.0 == format!("maps/{}.ota", btm_made_data::MAP)).unwrap();
        let text = String::from_utf8(map.1.clone()).unwrap();
        let place = |n: u32, z: u32| format!("[special{n}]\n{{\nspecialwhat=StartPos{};\nXPos=1024;\nZPos={z};\n}}\n", n + 1);
        map.1 = text.replacen("[special0]", &format!("{}{}[special0]", place(2, 500), place(3, 1500)), 1).into_bytes();
    });
    let set = ["One", "Two"].map(|name| dir.named_mod(name, &["ComputerTurn"], AI, AIS)).join(",");
    let seats = "player2.controller ai\nplayer2.side RED\nplayer2.computer 2 wild\nplayer3.controller ai\nplayer3.side BLUE\nplayer3.computer 1 calm\n";
    let ends = dir.pair_of(seats, "", &set, [900, 900]);
    for (said, end) in &ends {
        let (one, two) = (lines_of(said, "One"), lines_of(said, "Two"));
        assert!(one.len() > 1 && one.iter().all(|l| l.starts_with("3 0 ")), "{said}");
        assert!(two.len() > 1 && two.iter().all(|l| l.starts_with("2 1 ")), "{said}");
        assert!(!end.contains("desync"), "{end}");
    }
    assert_eq!(lines_of(&ends[0].0, "One")[0], lines_of(&ends[1].0, "One")[0]);
    assert_eq!(lines_of(&ends[0].0, "Two")[0], lines_of(&ends[1].0, "Two")[0]);

    let record = std::fs::read_to_string(dir.at("host/record.txt")).unwrap();
    let record = record.trim();
    let match_ = engine_core::play::lockstep_hook::read_record(record).unwrap();
    assert!(match_.scenario.contains("\nplayer2.computer 2 wild\n") && match_.scenario.contains("\nplayer3.computer 1 calm\n"), "{}", match_.scenario);
    let play = |scenario: &str, out: &str| {
        std::fs::write(dir.at("replay.txt"), scenario).unwrap();
        std::env::set_var("CORE_NOPRES", "1");
        std::env::set_var("CORE_LOCKSTEP", format!("replay:{record}"));
        let args = ["--game", &dir.at("game"), &dir.at("replay.txt"), "--out", &dir.at(out), "--mod-store", &dir.at("store")].map(String::from);
        std::thread::Builder::new().stack_size(64 << 20).spawn(move || engine_core::play::run(&args)).unwrap().join().unwrap();
        std::fs::read_to_string(dir.at(&format!("{out}/lockstep.txt"))).unwrap()
    };
    let end = play(&match_.scenario, "replay");
    assert!(end.contains("sync hashes equal to the record's"), "{end}");
}
