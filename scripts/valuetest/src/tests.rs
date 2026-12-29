use crate::block::{follow, game, reference};
use crate::math::cob_div;
use crate::memory::{Memory, BLOCK, START};
use crate::values::{g_modRegion, high_half, join_halves, low_half, value};
use btm_abi::{BlockRef, Field, Player, PlayerId, Record, Unit};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

const UNITS: u32 = START + 0x40000;
const INFO: u32 = START + 0x50000;
const REGION: u32 = START + 0x60000;
const POOL: u16 = 6;
const EMPTY: i32 = 5;

static LAVA: AtomicU32 = AtomicU32::new(0);
static MISSION_CALLS: AtomicU32 = AtomicU32::new(0);

/// The import of the mission module: `lavaWorld` is the word at 5.
#[no_mangle]
extern "C" fn GetMissionParams(out: &mut [u32; 31]) {
    MISSION_CALLS.fetch_add(1, Relaxed);
    *out = [0xdead; 31];
    out[5] = LAVA.load(Relaxed);
}

/// Turns the two value sets on or off.
fn sets(one: bool, two: bool) {
    g_modRegion.set(REGION);
    // SAFETY: the options lie in the memory.
    let option = |offset: u32| unsafe { Field::<u32>::at(REGION + offset) };
    option(64).set(1);
    option(68).set(one as u32);
    option(72).set(two as u32);
}

fn unit(id: i32) -> Unit {
    // SAFETY: the pool lies in the memory.
    unsafe { Unit::at(UNITS + Unit::SIZE * id as u32) }
}

fn player(p: i32) -> Player {
    game().player(PlayerId::new(p).unwrap())
}

/// Unit 1's value `number`.
fn ask(number: i32, a: i32, b: i32) -> Option<i32> {
    value(Some(unit(1)), number, a, b)
}

/// Units 1 to 4 in a pool of 6, unit 5 an empty slot; unit 1 is the script's own. Player 0 is allied with player 2 only.
fn world() -> Memory {
    let memory = Memory::new();
    g_modRegion.set(0);
    LAVA.store(1, Relaxed);
    MISSION_CALLS.store(0, Relaxed);
    game().pool_count().set(POOL);
    game().units_per_player().set(25);
    game().sea_level().set(3);
    game().units().set(reference(unit(0)));
    for id in 1..=4 {
        let u = unit(id);
        u.def_index().set(10 + id as u16);
        u.id().set(id as u16);
        u.player_index().set((id as u8 - 1) % 3);
        u.player().set(reference(player((id - 1) % 3)));
    }
    unit(1).kill_count().set(7);
    unit(1).build_left().set(0.5);
    unit(2).build_left().set(-0.0);
    unit(3).build_left().set(0.25);
    unit(1).activate_flags().set(0b100);
    unit(3).activate_flags().set(0b011);
    unit(1).cargo().set(reference(unit(3)));
    unit(3).carrier().set(reference(unit(1)));
    unit(3).cargo_next().set(reference(unit(4)));
    unit(4).carrier().set(reference(unit(1)));
    player(0).allied().item(2).set(1);
    player(0).active().set(1);
    player(1).active().set(0);
    player(2).active().set(0x100);
    player(0).kills().set(12);
    player(1).kills().set(-3i16 as u16);
    player(1).info().set(BlockRef::new(INFO - BLOCK));
    follow(player(1).info().get()).unwrap().side().set(2);
    memory
}

const SET1: [i32; 8] = [32, 69, 70, 71, 72, 73, 74, 75];
const SET2: [i32; 12] = [81, 82, 83, 90, 92, 93, 110, 270, 271, 370, 371, 372];
const UNIT_ROWS: [i32; 8] = [72, 73, 74, 75, 81, 82, 83, 110];
const PLAYER_ROWS: [i32; 3] = [90, 92, 93];

/// Every number of both sets with its arguments and the answer the world above gives.
fn cases() -> Vec<(i32, i32, i32, i32)> {
    vec![
        (32, 0, 0, 700),
        (69, 0, 0, 1),
        (70, 0, 0, 250),
        (71, 0, 0, 1),
        (72, 3, 0, 2),
        (72, 0, 0, 0),
        (73, 0, 0, 1 - (0.5f32 * -99.0) as i32),
        (73, 2, 0, 0),
        (73, 3, 0, 1 - (0.25f32 * -99.0) as i32),
        (73, 4, 0, 0),
        (74, 3, 0, 1),
        (74, 2, 0, 0),
        (74, 1, 0, 0),
        (74, 0, 0, 0),
        (75, 0, 0, 1),
        (75, 4, 0, 1),
        (81, 3, 0, 4),
        (81, 0, 0, 0),
        (82, 3, 0, 1),
        (82, 0, 0, 0),
        (83, 0, 0, 3),
        (83, 3, 0, 0),
        (90, 0, 0, 1),
        (90, 1, 0, 0),
        (90, 2, 0, 1),
        (92, 1, 0, 2),
        (92, 0, 0, 0),
        (93, 0, 0, 12),
        (93, 1, 0, -3),
        (110, 0, 0, 1),
        (110, 3, 0, 0),
        (270, 0, 0, 3 << 16),
        (271, 0, 0, 1),
        (370, 0x0010fff0, 0, -16),
        (371, 0x0010fff0, 0, 17),
        (372, 17, -16, 0x0010fff0),
    ]
}

fn set_of(num: i32) -> (bool, bool) {
    (SET1.contains(&num), SET2.contains(&num))
}

#[test]
fn every_number_answers_with_its_set_on() {
    for &n in SET1.iter().chain(&SET2) {
        assert!(cases().iter().any(|c| c.0 == n), "no case for {n}");
    }
    for (n, a, b, want) in cases() {
        let _world = world();
        let (one, two) = set_of(n);
        sets(one, two);
        assert_eq!(ask(n, a, b), Some(want), "value {n} of ({a}, {b})");
    }
}

#[test]
fn every_number_reads_as_any_other_with_its_set_off() {
    for (n, a, b, _) in cases() {
        let (one, two) = set_of(n);
        let _world = world();
        assert_eq!(ask(n, a, b), None, "value {n} with the base set");
        sets(!one, !two);
        assert_eq!(ask(n, a, b), None, "value {n} with only the other set on");
        assert_eq!(MISSION_CALLS.load(Relaxed), 0, "value {n} called GetMissionParams");
    }
}

#[test]
fn lava_world_follows_the_mission_params() {
    let _world = world();
    sets(false, true);
    LAVA.store(0, Relaxed);
    assert_eq!(ask(271, 0, 0), Some(0));
    assert_eq!(MISSION_CALLS.load(Relaxed), 1);
}

#[test]
fn an_empty_slot_or_an_id_out_of_range_gives_0() {
    for &n in &UNIT_ROWS {
        for id in [EMPTY, POOL as i32, POOL as i32 + 1, -1, 0x10001, i32::MIN] {
            let _world = world();
            sets(true, true);
            assert_eq!(ask(n, id, 0), Some(0), "value {n} of unit {id}");
        }
    }
    for &n in &PLAYER_ROWS {
        for p in [10, -1, i32::MAX] {
            let _world = world();
            sets(true, true);
            assert_eq!(ask(n, p, 0), Some(0), "value {n} of player {p}");
        }
    }
}

#[test]
fn the_values_of_no_set_stay_unanswered() {
    let other = [0, 1, 4, 17, 20, 29, 94, 100, 105, 107, 130, 136, 138, 178, 273, 280, 314, -1, 65536];
    for n in other {
        let _world = world();
        sets(true, true);
        assert_eq!(ask(n, 1, 1), None, "value {n}");
    }
}

#[test]
fn joining_the_halves_gives_the_value_back() {
    let mut x: u32 = 0x1234_5678;
    let mut values = vec![0, 1, -1, 0x7fff, 0x8000, 0xffff, 0x10000, -0x8000, -0x8001, i32::MIN, i32::MAX, 0x0010fff0];
    for _ in 0..100_000 {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        values.push(x as i32);
    }
    let _world = world();
    sets(false, true);
    for a in values {
        let lo = ask(370, a, 0).unwrap();
        let hi = ask(371, a, 0).unwrap();
        assert_eq!((lo, hi), (low_half(a), high_half(a)));
        assert!((-0x8000..0x8000).contains(&lo), "{a:#x}");
        assert_eq!(ask(372, hi, lo), Some(a), "{a:#x}");
        assert_eq!(join_halves(hi, lo), a);
    }
}

#[test]
fn division_by_zero_and_the_overflow_run_on() {
    assert_eq!(cob_div(5, 0), 0);
    assert_eq!(cob_div(i32::MIN, 0), 0);
    assert_eq!(cob_div(i32::MIN, -1), i32::MIN);
    assert_eq!(cob_div(7, -2), -3);
    assert_eq!(cob_div(-7, 2), -3);
    assert_eq!(cob_div(i32::MAX, 1), i32::MAX);
}
