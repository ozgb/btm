//! `AllowCommand` for the commands that the engine's own code gives (`specs/hooks.md`, section 4.9).
use super::command::{give, words};
use super::hooks_test::{machine, store_bytes, units};
use super::lua_test::{lua_mod, set_of};
use super::machine_test::ONE_AT_A_TIME;
use super::store::TestStore;
use crate::play::layout_gen as L;
use crate::play::machine::{call_i, call_void, sim_alloc, Machine};
use crate::play::routes::{field, kind as K, Module};

fn payload(kind: u32, size: usize, fields: &[(&str, u32)]) -> Vec<u8> {
    let mut b = vec![0; size];
    b[..4].copy_from_slice(&kind.to_le_bytes());
    for (name, v) in fields {
        let at = field(kind, name).unwrap().0;
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    b
}

/// A script that keeps how many commands had the words of `expected`, in this order, and answers `answer` to each.
fn hears(expected: &[&str], answer: &str) -> String {
    format!(
        r#"local expected, n = {{"{}"}}, 0
Mod.on("AllowCommand", function(player, command, x, z, target, what, amount, queued, units, answers)
  assert(#units == 1 and #answers == 1 and answers[1] == 1)
  local words = table.concat({{player, command, x, z, target, what, amount, queued, units[1][1], units[1][2]}}, " ")
  if words == expected[n + 1] then n = n + 1 else n = -100 end
  Store.write(0, string.pack("<i4", n))
  return {answer}
end)"#,
        expected.join("\", \"")
    )
}

/// Player 0's metal after it gave player 1 `amount` of its 100.
fn metal_after(m: &mut Machine, amount: f32) -> f32 {
    let account = sim_alloc(&mut m.store, 48).unwrap();
    let h = m.store.data();
    let player = h.game + L::Game::players;
    h.mem.fill(account, 48, 0);
    h.mem.w32(player + L::Player::econ, h.off(account));
    h.mem.w32(player + L::Player::metal, 100f32.to_bits());
    let gift = payload(K::PLAYERS_TRANSFER, 28, &[("from", 0), ("to", 1), ("resource", 1), ("amount", amount.to_bits()), ("announce", 1)]);
    give(&mut m.store, &gift).unwrap();
    f32::from_bits(m.store.data().mem.r32(player + L::Player::metal))
}

#[test]
fn a_refused_command_does_nothing_and_an_allowed_one_is_carried_out() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("command-give");
    let gift_words = "0 6 -1 -1 1 1 30 0 -1 0";
    for (answer, left) in [("{false}", 100.0), ("{true}", 69.5), ("nil", 69.5), ("{7}", 69.5)] {
        let mut m = machine(&set_of(&ts, &[lua_mod(&ts, "Rules", &hears(&[gift_words], answer), &["AllowCommand"])]));
        assert_eq!(metal_after(&mut m, 30.5), left, "{answer}");
        assert_eq!(store_bytes(&m, 0, 4), 1i32.to_le_bytes(), "{answer}");
    }
}

#[test]
fn each_command_has_its_words() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("command-words");
    let expected = ["2 3 -1 -1 -1 -1 -5 0 1 13", "2 4 -1 -1 -1 -1 0 0 1 25", "2 5 -1 -1 3 -1 0 0 1 0", "0 7 -1 -1 1 -1 0 0 -1 0"];
    let mut m = machine(&set_of(&ts, &[lua_mod(&ts, "Rules", &hears(&expected, "{false}"), &["AllowCommand"])]));
    let us = units(&mut m);
    m.store.data().mem.w8(us[1] + L::Unit::playerIndex, 2);
    let u = m.store.data().off(us[1]);
    let queue = |name: &[u8], unit: u32| {
        let mut b = payload(K::ORDERS_QUEUE_BUILD, 44, &[("unit", unit), ("count", -5i32 as u32)]);
        b[12..12 + name.len()].copy_from_slice(name);
        b
    };
    give(&mut m.store, &queue(b"MAKENUKE", u)).unwrap();
    give(&mut m.store, &payload(K::ORDERS_CANCEL, 12, &[("unit", u), ("type", 25)])).unwrap();
    give(&mut m.store, &payload(K::PLAYERS_GIVE_UNIT, 12, &[("unit", u), ("player", 3)])).unwrap();
    give(&mut m.store, &payload(K::LOS_RADAR_SHARE_MAP, 12, &[("from", 0), ("to", 1)])).unwrap();
    assert_eq!(store_bytes(&m, 0, 4), 4i32.to_le_bytes());

    // no unit type of that name, a place between two units and an empty slot: nobody is asked
    m.store.data().mem.w16(us[2] + L::Unit::unitDefIndex, 0);
    let empty = m.store.data().off(us[2]);
    give(&mut m.store, &queue(b"NOTYPE", u)).unwrap();
    for at in [u + 1, empty, 0, u32::MAX] {
        assert!(words(&mut m.store, &queue(b"MAKENUKE", at)).unwrap().is_none(), "{at:#x}");
    }
    assert_eq!(store_bytes(&m, 0, 4), 4i32.to_le_bytes());
}

#[test]
fn a_command_no_handler_wants_is_not_asked() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("command-filter");
    let script = hears(&["none"], "{false}").replace("\nend)", "\nend, {subjects = {5}})");
    let mut m = machine(&set_of(&ts, &[lua_mod(&ts, "Rules", &script, &["AllowCommand"])]));
    assert_eq!(metal_after(&mut m, 30.0), 70.0);
    assert_eq!(store_bytes(&m, 0, 4), [0; 4]);
}

#[test]
fn a_unit_that_is_gone_is_no_item_of_a_group_order() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("command-gone");
    // stance orders, of the kind 43, to units 0 to 2, of which 1 is gone
    let script = r#"Mod.on("AllowCommand", function(player, command, x, z, target, what, amount, queued, units, answers)
  assert(command == 1 and x == -1 and z == -1 and target == -1 and what == 0 and amount == 2 and queued == 0)
  assert(#units == 2 and units[1][1] == 0 and units[2][1] == 2 and units[1][2] == 43 and units[2][2] == 43)
  Store.write(0, string.pack("<i4", 1))
  return {false}
end)"#;
    let mut m = machine(&set_of(&ts, &[lua_mod(&ts, "Rules", script, &["AllowCommand"])]));
    call_void(&mut m.store, Module::Orders, "RegisterAllOrderTypes", &[]).unwrap();
    let us = units(&mut m);
    let cmd = sim_alloc(&mut m.store, 112).unwrap();
    let h = m.store.data();
    h.mem.w16(us[1] + L::Unit::unitDefIndex, 0);
    h.mem.w32(h.game + L::Game::defs, h.mem.r32(us[0] + L::Unit::def));
    // every unit takes a fire stance
    let def = h.game - h.off(h.game) + h.mem.r32(us[0] + L::Unit::def);
    h.mem.w8(def + L::UnitDef::flags2, 3);
    h.mem.fill(cmd, 112, 0);
    for (at, v) in [(0, K::ORDERS_GROUP_COMMAND), (4, h.off(us[0])), (12, 43), (40, 2), (48, 0b111)] {
        h.mem.w32(cmd + at, v);
    }
    assert_eq!(call_i(&mut m.store, Module::Orders, "ExpandGroupCommand", &[cmd as i32, 112]).unwrap(), 2);
    assert_eq!(store_bytes(&m, 0, 4), 1i32.to_le_bytes());
    let has_order = |i: usize| m.store.data().mem.r32(us[i] + L::Unit::list) != 0;
    assert_eq!([0, 1, 2].map(has_order), [false, true, true]);
}
