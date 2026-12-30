//! The option `pass_own_units` of a mod (`specs/movement.md`, "Units that get past each other"), which `mods/right-of-way` sets: in
//! matches on made game data.
#![cfg(all(feature = "mods", feature = "jit"))]
mod script_match;
use script_match::{Dir, PEOPLE};

const RULE: &str = r#""options": {"pass_own_units": 1},"#;
/// The kind of a move on the ground.
const MOVE: i32 = 26;

/// The made game with a ridge across the map, from the column 48 to 71, and a road through it that is as wide as one unit.
fn narrow_road(name: &str) -> Dir {
    narrow_road_and(name, |_| ())
}

/// As `narrow_road`, with the made game's other files changed by `change`.
fn narrow_road_and(name: &str, change: impl FnOnce(&mut Vec<(String, Vec<u8>)>)) -> Dir {
    Dir::with(name, |files| {
        change(files);
        let map = &mut files.iter_mut().find(|f| f.0.ends_with(".tnt")).unwrap().1;
        let word = |at: usize| u32::from_le_bytes(map[at..at + 4].try_into().unwrap()) as usize;
        let (width, height, cells) = (word(4), word(8), word(16));
        for (y, x) in (0..height).flat_map(|y| (0..width).map(move |x| (y, x))) {
            let is_ridge = (48..72).contains(&x) && !(30..=32).contains(&y);
            let cell = cells + 4 * (y * width + x);
            map[cell] = if is_ridge && (x + y) % 2 == 0 { 200 } else { 100 };
            map[cell + 1..cell + 3].copy_from_slice(&[0xff, 0xff]);
        }
    })
}

/// The middle of the road, in world units.
const ROAD: i32 = 31 * 16;

/// Says every 25 ticks the kind of the first order and the place of each unit of player 0 but its commander, after `orders` of tick 10,
/// which has these units in `mine`.
fn watch(orders: &str) -> String {
    format!(
        r#"
  local mine, all = {{}}, View.units({{"id", "type", "own", "x", "z", "order"}})
  for i = 1, all.n do
    if all.own[i] and UnitDefs[all.type[i]].unitname ~= "REDBOSS" then mine[#mine + 1] = {{all.id[i], all.order[i], all.x[i] // 1, all.z[i] // 1}} end
  end
  table.sort(mine, function(a, b) return a[1] < b[1] end)
  if t == 10 then {orders} end
  if t % 25 == 0 then
    local said = {{}}
    for i, u in ipairs(mine) do said[i] = table.concat({{u[2], u[3], u[4]}}, " ") end
    Client.log("at " .. table.concat(said, ","))
  end
"#
    )
}

/// What `watch` said: at each time, the order and the place of each unit.
fn seen(text: &str) -> Vec<Vec<[i32; 3]>> {
    let unit = |u: &str| <[i32; 3]>::try_from(u.split(' ').map(|n| n.parse().unwrap()).collect::<Vec<_>>()).unwrap();
    let seen: Vec<_> = text.lines().filter_map(|l| l.split_once("Orders: at ")).map(|l| l.1.trim().split(',').map(unit).collect()).collect();
    assert!(seen.len() > 20, "{text}");
    seen
}

fn play(dir: &Dir, scenario: &str, orders: &str, rule: &str) -> Vec<Vec<[i32; 3]>> {
    seen(&dir.input(&format!("{PEOPLE}{scenario}"), &watch(orders), &[], "", (rule, "", None)))
}

fn moving(units: &[[i32; 3]]) -> usize {
    units.iter().filter(|u| u[0] == MOVE).count()
}

/// Four carts at each end of the road.
fn columns() -> String {
    (0..4).map(|i| format!("spawn 5 0 REDCART {} {ROAD}\nspawn 5 0 REDCART {} {ROAD}\n", 720 - 48 * i, 1200 + 48 * i)).collect()
}

/// Sends the units that are west of the road to the east, and the others to the west.
fn cross() -> String {
    format!("for _, u in ipairs(mine) do Order.give({{u[1]}}, 2, u[3] < 960 and u[3] + 640 or u[3] - 640, 0, {ROAD}) end")
}

#[test]
fn columns_that_meet_in_a_narrow_road_get_through() {
    let dir = narrow_road("columns");
    // those that began on one side and are on the other
    let through = |seen: &[Vec<[i32; 3]>]| seen[0].iter().zip(seen.last().unwrap()).filter(|(a, b)| (a[1] < 960) != (b[1] < 960)).count();
    let without = play(&dir, &columns(), &cross(), "");
    assert!(through(&without) <= 4, "{:?}", without.last());
    let with = play(&dir, &columns(), &cross(), RULE);
    assert_eq!(through(&with), 8, "{:?}", with.last());
}

#[test]
fn a_move_to_a_taken_spot_ends_beside_it() {
    let dir = Dir::new("taken");
    let carts = "spawn 5 0 REDCART 420 1100\nspawn 5 0 REDCART 360 1100\nspawn 5 0 REDCART 420 1040\n";
    let orders = "for _, u in ipairs(mine) do Order.give({u[1]}, 2, 480, 0, 1100) end";
    let without = play(&dir, carts, orders, "");
    assert_eq!(moving(without.last().unwrap()), 2, "one cart has the spot, and the others go on trying: {:?}", without.last());
    let with = play(&dir, carts, orders, RULE);
    let last = with.last().unwrap();
    assert_eq!(moving(last), 0, "{last:?}");
    assert!(last.iter().all(|u| (u[1] - 480).abs().max((u[2] - 1100).abs()) <= 64), "{last:?}");
    // a cart takes two cells each way, and stands up to half a cell off the middle of its own
    let cell = |along: i32| (along - 8) / 16;
    let apart = |a: &[i32; 3], b: &[i32; 3]| (1..3).any(|i| (cell(a[i]) - cell(b[i])).abs() >= 2);
    assert!(apart(&last[0], &last[1]) && apart(&last[0], &last[2]) && apart(&last[1], &last[2]), "none stands in another: {last:?}");
}

#[test]
fn an_idle_unit_in_the_road_makes_room_unless_it_holds_its_position() {
    // one stands idle in the road, and the spot of the other is behind it
    let carts = format!("spawn 5 0 REDCART 864 {ROAD}\nspawn 5 0 REDCART 816 {ROAD}\n");
    let go = format!("Order.give({{mine[2][1]}}, 2, 960, 0, {ROAD})");
    let furthest = |dir: &Dir, rule: &str| play(dir, &carts, &go, rule).last().unwrap().iter().map(|u| u[1]).max().unwrap();
    let dir = narrow_road("idle");
    assert!(furthest(&dir, "") < 880);
    assert!(furthest(&dir, RULE) > 944, "one of the two has the spot");
    let holds = narrow_road_and("holds", |files| {
        let cart = &mut files.iter_mut().find(|f| f.0 == "units/REDCART.fbi").unwrap().1;
        let text = String::from_utf8(cart.clone()).unwrap();
        assert!(text.contains("StandingMoveOrder=1"));
        *cart = text.replace("StandingMoveOrder=1", "StandingMoveOrder=0").into_bytes();
    });
    assert!(furthest(&holds, RULE) < 880);
}

#[test]
fn a_unit_of_another_player_blocks_as_ever() {
    let dir = narrow_road("theirs");
    let units = format!("spawn 5 1 BLUHAND 960 {ROAD}\nspawn 5 0 REDHAND 720 {ROAD}\nspawn 5 0 REDHAND 672 {ROAD}\n");
    for rule in ["", RULE] {
        let seen = play(&dir, &units, &format!("for _, u in ipairs(mine) do Order.give({{u[1]}}, 2, 1200, 0, {ROAD}) end"), rule);
        let last = seen.last().unwrap();
        assert!(last.iter().all(|u| u[1] < 940), "{rule} {last:?}");
    }
}

#[test]
fn a_mod_without_the_option_changes_no_move() {
    let dir = narrow_road("same");
    let scenario = format!("{PEOPLE}{}", columns());
    let plain = seen(&dir.no_match_mod(&scenario, &watch(&cross())));
    assert_eq!(play(&dir, &columns(), &cross(), ""), plain);
    assert_eq!(play(&dir, &columns(), &cross(), r#""options": {"pass_own_units": 0},"#), plain);
}

#[test]
fn two_copies_play_the_same_match_with_the_option() {
    let dir = narrow_road("pair");
    let script = r#"
at_end(function()
  local list = {}
  for _, u in ipairs(Unit.all(0)) do
    local x, y, z = Unit.position(u)
    list[#list + 1] = x .. " " .. z
  end
  say(table.concat(list, ","))
end)"#;
    let set = dir.named_mod("Rules", &[], script, RULE);
    let [(host, a), (guest, b)] = dir.pair_of(&columns(), &watch(&cross()), &set, [1500, 1500]);
    let [host, guest] = [host, guest].map(|text| script_match::lines(&text));
    assert!(host.len() == 1 && host[0].split(',').count() == 9, "{host:?} {a}");
    assert_eq!((host, a.contains("desync"), b.contains("desync")), (guest, false, false));
}
