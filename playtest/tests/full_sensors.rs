//! The change `LOS_RADAR_SET_FULL_SENSORS` (`specs/los_radar.md`, "The mods build") in matches between people on made game data.
#![cfg(all(feature = "mods", feature = "jit"))]
mod script_match;
use script_match::{Dir, PEOPLE};

/// `sensors(player, on)` sends the change, and `destroy(player)` destroys the player's units.
const CHANGES: &str = r#"
local function sensors(player, on) return Mod.send(string.pack("<I4I4I4I4", 65539, 0, player, on)) end
local function destroy(player) assert(Mod.send(string.pack("<I4I4I4", 193, 0, player)) > 0) end
"#;

/// Player 0 has a cart at the lake, without radar or sonar. Of player 1's buildings three are in the cart's sight on the lake's bed, with
/// their tops under water: one alone, and one beside a jammer. The fourth is on land, far from all that player 0 has.
const LAKE: &str = "line_of_sight 1\nmapping 1\nspawn 5 0 REDCART 800 1024\nspawn 5 1 BLUGEN 960 928\nspawn 5 1 BLUGEN 960 1088\nspawn 5 1 BLUPOST 992 1152\nspawn 5 1 BLUGEN 1500 400\n";

/// What player 0's view has of those buildings in the ticks 90, 190, 290 and so on: whether each is drawn, or what it is known by.
const TELL: &str = r#"
if t % 100 == 90 and View.player() == 0 then
  local of = {}
  local function put(x, z, how)
    local place = x > 1200 and (z < 700 and "far") or x <= 1200 and (z < 1024 and "alone" or z < 1120 and "jammed" or "jammer")
    if place then of[#of + 1] = place .. " " .. how end
  end
  local all, contacts = View.units({"owner", "x", "z"}), View.contacts({"owner", "x", "z", "sonar"})
  for i = 1, all.n do if all.owner[i] == 1 then put(all.x[i], all.z[i], "drawn") end end
  for i = 1, contacts.n do if contacts.owner[i] == 1 then put(contacts.x[i], contacts.z[i], contacts.sonar[i] and "by sonar" or "by radar") end end
  table.sort(of)
  Client.log("seen: " .. table.concat(of, ", "))
end
"#;

/// What is seen with full sensors from tick 100 to tick 300, the cart having a sonar of this range.
fn seen(name: &str, sonar: &str) -> Vec<String> {
    // sonar and jammers work only when switched on
    let on = "ActivateWhenBuilt";
    let keys = [("BLUPOST", "sonardistancejam", "120"), ("BLUPOST", on, "1"), ("REDCART", "sonardistance", sonar), ("REDCART", on, "1")];
    let script = format!("{CHANGES}each_tick(function(t) if t == 100 then sensors(0, 1) elseif t == 300 then sensors(0, 0) end end)");
    let said = Dir::changed(name, &keys).input(&(PEOPLE.to_string() + LAKE), TELL, &[], &script, ("", "", None));
    said.lines().filter_map(|l| l.split_once("seen: ")).map(|l| l.1.to_string()).collect()
}

#[test]
fn a_player_with_full_sensors_sees_units_under_water_and_past_jammers() {
    let full = "alone drawn, far by radar, jammed drawn, jammer drawn";
    // what is in sight is a contact, and a unit under water is drawn only by sonar
    let without = "alone by radar, jammed by radar, jammer by radar";
    assert_eq!(seen("sensors-none", "0"), [without, full, full, without, without, without]);
    // with sonar of its own the player sees the one that no jammer hides
    let without = "alone drawn, jammed by radar, jammer by radar";
    assert_eq!(seen("sensors-sonar", "600"), [without, full, full, without, without, without]);
}

#[test]
fn full_sensors_change_nothing_of_who_wins() {
    let watch = |name: &str, script: &str| Dir::new(name).watch(PEOPLE, "", &[], &format!("{CHANGES}{script}"));
    // a player in watch mode would be left out, and the other would win
    assert_eq!(watch("sensors-open", "each_tick(function(t) if t == 100 then sensors(1, 1) end end)"), (vec![], None));
    let decided = "each_tick(function(t) if t == 90 then sensors(0, 1) sensors(1, 1) elseif t == 100 then destroy(1) end end)";
    assert_eq!(watch("sensors-decided", decided).1, Some(270));
}

#[test]
fn a_change_that_names_no_player_or_no_flag_is_refused() {
    let script = "local sent each_tick(function(t)
  if t == 100 then sent = {sensors(1, 1), sensors(9, 0), sensors(10, 1), sensors(0, 2), sensors(-1 & 0xffffffff, 1)} end
  if t == 101 then for i, s in ipairs(sent) do sent[i] = Mod.outcome(s) end say(table.unpack(sent)) end
end)";
    assert_eq!(Dir::new("sensors-refused").play(PEOPLE, "", &[], &format!("{CHANGES}{script}")), ["1 1 0 0 0"]);
}
