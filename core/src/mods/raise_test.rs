//! The hooks raised by the base modules' mods builds, answered by Lua handlers (`specs/hooks.md`, section 4.9).
use super::hooks_test::{machine, store_bytes, units};
use super::lua_test::{lua_mod, set_of};
use super::machine_test::ONE_AT_A_TIME;
use super::store::TestStore;
use crate::play::layout_gen as L;
use crate::play::machine::{call_i, call_void, invoke, Machine};
use crate::play::routes::Module;
use crate::wasm::{val_f32, Val};

const WATER: u32 = 1 << 16;

/// Unit 0's slot 0 gets weapon 5, a water weapon of range 500; the sea is at 50 and unit 1 stands at height *y*.
fn torpedo(m: &mut Machine, y: u32) -> Vec<u32> {
    let us = units(m);
    let h = m.store.data_mut();
    let wd = h.game + L::Game::weapons + 5 * L::WeaponDef::SIZE;
    h.mem.w32(wd + L::WeaponDef::flags, WATER);
    h.mem.w32(wd + L::WeaponDef::range, 500);
    h.mem.w32(us[0] + L::Unit::weapons + 12, h.off(wd));
    h.mem.w8(us[0] + L::Unit::weapons + 27, 0x12);
    h.mem.w8(h.game + L::Game::seaLevel, 50);
    h.mem.w32(us[1] + L::Unit::pos + 4, y << 16);
    us
}

fn reaches(m: &mut Machine, u: u32, t: u32) -> i32 {
    call_i(&mut m.store, Module::Weapons, "WeaponCanReachUnit", &[u as i32, t as i32, 0]).unwrap()
}

#[test]
fn a_yes_lets_a_water_weapon_reach_out_of_the_water_and_no_farther() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("raise-water");
    let yes = r#"Mod.on("CanReachOutOfWater", function(u, slot, weapon, t) return u == 0 and slot == 0 and weapon == 5 and t == 1 end, {subjects = {5}})"#;
    let mut m = machine(&set_of(&ts, &[lua_mod(&ts, "Yes", yes, &["CanReachOutOfWater"])]));
    let us = torpedo(&mut m, 80);
    assert_eq!(reaches(&mut m, us[0], us[1]), 1);
    m.store.data().mem.w32(us[1] + L::Unit::pos, 600 << 16);
    assert_eq!(reaches(&mut m, us[0], us[1]), 0, "the range still holds");

    let other = yes.replace("{5}", "{6}");
    let mut m = machine(&set_of(&ts, &[lua_mod(&ts, "Other", &other, &["CanReachOutOfWater"])]));
    let us = torpedo(&mut m, 80);
    assert_eq!(reaches(&mut m, us[0], us[1]), 0, "the engine's refusal stands for a weapon no handler hears");
    m.store.data().mem.w32(us[1] + L::Unit::pos + 4, 40 << 16);
    assert_eq!(reaches(&mut m, us[0], us[1]), 1, "a target in the water needs no handler");
}

#[test]
fn damage_amount_is_asked_only_for_a_unit_that_takes_the_damage() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("raise-damage");
    let count = r#"local n = 0
Mod.on("DamageAmount", function() n = n + 1 Store.write(0, string.pack("<I4", n)) end)"#;
    let mut m = machine(&set_of(&ts, &[lua_mod(&ts, "Count", count, &["DamageAmount"])]));
    let us = units(&mut m);
    const ALIVE: u32 = 1 << 28;
    const DYING: u32 = 0x4000;
    let ev = crate::play::machine::sim_alloc(&mut m.store, 24).unwrap();
    for (flags, asked) in [(0, 0), (ALIVE | DYING, 0), (ALIVE, 1)] {
        let h = m.store.data();
        h.mem.w32(us[1] + L::Unit::flags, flags);
        for (i, w) in [256, h.off(us[1]), 0, 10, 11, 0].into_iter().enumerate() {
            h.mem.w32(ev + 4 * i as u32, w);
        }
        assert_eq!(call_i(&mut m.store, Module::Weapons, "Apply", &[ev as i32, 24]).unwrap(), 1);
        assert_eq!(store_bytes(&m, 0, 4), u32::to_le_bytes(asked), "flags {flags:#x}");
    }
}

#[test]
fn a_feature_that_is_going_already_is_not_destroyed_again() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("raise-feature");
    let count = r#"local n = 0
Mod.on("FeatureDestroyed", function(kind, x, z, cause, weapon, unit)
  assert(kind == 0 and x == 1 and z == 1 and cause == 2 and weapon == -1 and unit == 1)
  n = n + 1
  Store.write(0, string.pack("<I4", n))
end)"#;
    // the origin's cell has no spot, a spot that burns, or one whose death animation runs: the last has been raised before
    for (flag, burns, raised) in [(0, 0, 1), (1, 1, 1), (1, 0, 0)] {
        let mut m = machine(&set_of(&ts, &[lua_mod(&ts, "Count", count, &["FeatureDestroyed"])]));
        let us = units(&mut m);
        let [cells, kind, spot, ev] = [16 * L::Cell::SIZE, L::Feature::SIZE, L::FeatureSpot::SIZE, 20].map(|n| crate::play::machine::sim_alloc(&mut m.store, n).unwrap());
        let h = m.store.data_mut();
        for (field, v) in [(L::Game::width, 4), (L::Game::height, 4), (L::Game::featureCount, 1), (L::Game::cells, h.off(cells)), (L::Game::features, h.off(kind))] {
            h.gw32(field, v);
        }
        // the pool: its one spot, and the heads of its three lists
        for (i, v) in [h.off(spot), 1, 0, u32::MAX, u32::MAX].into_iter().enumerate() {
            h.gw32(82443 + 4 * i as u32, v);
        }
        h.mem.fill(spot, 4, 0xff);
        h.mem.w16(spot + 40, 1);
        h.mem.w16(spot + 42, 1);
        h.mem.w8(spot + L::FeatureSpot::spotFlags, burns);
        // a sprite two cells wide that leaves nothing, with a death animation and none for a reclaim
        h.mem.w16(kind + L::Feature::footprintX, 2);
        h.mem.w16(kind + L::Feature::footprintZ, 1);
        h.mem.w32(kind + L::Feature::death, 64);
        h.mem.w16(kind + L::Feature::flags, 1);
        for f in [L::Feature::dead, L::Feature::burnt, L::Feature::reclamate] {
            h.mem.w16(kind + f, 0xffff);
        }
        for i in 0..16 {
            h.mem.w16(cells + i * L::Cell::SIZE + L::Cell::feature, 0xffff);
        }
        let (origin, covered) = (cells + 5 * L::Cell::SIZE, cells + 6 * L::Cell::SIZE);
        h.mem.w16(origin + L::Cell::feature, 0);
        h.mem.w8(origin + L::Cell::flags, flag);
        h.mem.w16(covered + L::Cell::feature, 0xfffe);
        h.mem.w8(covered + L::Cell::offsetX, 1);
        // unit 1 reclaims it by the covered cell
        for (i, w) in [35, h.off(us[1]), 2 << 20, 0, 1 << 20].into_iter().enumerate() {
            h.mem.w32(ev + 4 * i as u32, w);
        }
        assert_eq!(call_i(&mut m.store, Module::Features, "Apply", &[ev as i32, 20]).unwrap(), 1);
        assert_eq!(m.store.data().mem.r16(origin + L::Cell::feature), 0xffff, "it is gone");
        assert_eq!(store_bytes(&m, 0, 4), u32::to_le_bytes(raised), "flag {flag}, burns {burns}");
    }
}

/// The energy unit 0 has asked for in this second.
fn asked(m: &mut Machine, us: &[u32]) -> f32 {
    let account = crate::play::machine::sim_alloc(&mut m.store, 48).unwrap();
    let unit = m.store.data().off(us[0]) as i32;
    call_void(&mut m.store, Module::Economy, "UnitAccount", &[unit, account as i32]).unwrap();
    f32::from_bits(m.store.data().mem.r32(account + 4))
}

/// Unit 0 makes a step of work, `AddBuildProgress` or `AddRepairProgress`, on unit 1: the result, and the energy it asked for.
fn work(m: &mut Machine, us: &[u32], slot: &str) -> (i32, f32) {
    let before = asked(m, us);
    let mut r = [Val::I32(0)];
    invoke(&mut m.store, Module::Units, slot, &[Val::I32(us[0] as i32), Val::I32(us[1] as i32), val_f32(1.0)], &mut r).unwrap();
    let Val::I32(r) = r[0] else { panic!("no result") };
    (r, asked(m, us) - before)
}

#[test]
fn work_is_paid_for_by_what_is_done() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("raise-work");
    // energy 75000 for a building time of 75000: a step of 1 costs 1
    let ready = |answer: i32, left: f32, health: u32| {
        let script = format!(r#"Mod.on("WorkAmount", function(unit, target, ty, work, amount) assert(unit == 0 and target == 1 and ty == 7 and amount == 1000) return {answer} end)"#);
        let mut m = machine(&set_of(&ts, &[lua_mod(&ts, "Work", &script, &["WorkAmount"])]));
        let us = units(&mut m);
        // the economy has an account for each of the four units
        let info = crate::play::machine::sim_alloc(&mut m.store, 64).unwrap();
        let accounts = crate::play::machine::sim_alloc(&mut m.store, 4 * 48).unwrap();
        m.store.data().mem.fill(accounts, 4 * 48, 0);
        m.store.data().mem.w32(info, 4);
        call_void(&mut m.store, Module::Economy, "Init", &[info as i32, 0, accounts as i32, 4 * 48]).unwrap();
        let h = m.store.data();
        let def = h.mem.r32(us[0] + L::Unit::def) + (us[0] - h.off(us[0]));
        h.mem.w32(def + L::UnitDef::maxHealth, 100);
        h.mem.w32(def + L::UnitDef::buildtime, 75000);
        h.mem.w32(def + L::UnitDef::energyCost, 75000f32.to_bits());
        for u in &us {
            h.mem.w32(u + L::Unit::flags, 1 << 28);
            h.mem.w16(u + L::Unit::health, health as u16);
        }
        h.mem.w32(us[1] + L::Unit::buildLeft, left.to_bits());
        (m, us)
    };
    let health = |m: &Machine, us: &[u32]| m.store.data().mem.r16(us[1] + L::Unit::health);
    // the last point costs what one point costs, however fast the work is
    for (answer, from, to, cost) in [(1000, 99, 100, 1.0), (1_000_000, 99, 100, 1.0), (4000, 50, 54, 4.0), (i32::MAX, 0, 100, 100.0)] {
        let (mut m, us) = ready(answer, 0.0, from);
        assert_eq!((work(&mut m, &us, "AddRepairProgress"), health(&m, &us)), ((1, cost), to), "{answer} from {from}");
    }
    // the slowest builder makes one step of a thousand, and none is lost to rounding
    let (mut m, us) = ready(1, 1.0, 1);
    let left = |m: &Machine| f32::from_bits(m.store.data().mem.r32(us[1] + L::Unit::buildLeft));
    let tick = m.store.data().game + L::Game::ticks;
    m.store.data().mem.w32(tick, 998);
    assert_eq!((work(&mut m, &us, "AddBuildProgress"), left(&m)), ((1, 0.0), 1.0), "it goes on, and nothing is paid");
    m.store.data().mem.w32(tick, 999);
    let (done, cost) = work(&mut m, &us, "AddBuildProgress");
    assert!(done == 1 && left(&m) < 1.0 && (cost - 1.0).abs() < 0.01, "{cost} for {}", left(&m));
    for answer in [0, -5] {
        let (mut m, us) = ready(answer, 1.0, 1);
        assert_eq!(work(&mut m, &us, "AddBuildProgress"), (0, 0.0), "it waits");
        assert_eq!(work(&mut m, &us, "AddRepairProgress"), (0, 0.0));
    }
}
