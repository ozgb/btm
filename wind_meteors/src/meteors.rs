//! The showers: their schedule, their meteors, and their part of a saved game.
use crate::angle::{cosine, sine};
use crate::block::{follow, game, reference, sim};
use crate::import::{emit_spawn, find_weapon, Bank, Stream};
use btm_abi::Field;
use core::ffi::CStr;

pub fn init() {
    /// `WeaponDef.flags`: the weapon may be a meteor.
    const METEOR: u32 = 0x20;
    let sim = sim();
    sim.meteor_active().set(0);
    sim.meteor_next_strike_time().set(sim.meteor_spawn_interval().get() as u32);
    let weapon = find_weapon(sim.meteor_weapon_name()).filter(|weapon| weapon.flags().get() & METEOR != 0);
    sim.meteor_weapon().set(reference(weapon.unwrap_or(game().weapon(0))));
}

pub fn update() {
    let sim = sim();
    let now = game().ticks().get();
    if sim.meteor_next_strike_time().get() <= now {
        start_shower();
        if sim.meteors_enabled().get() == 0 {
            sim.meteor_active().set(0);
        }
    }
    if sim.meteor_active().get() == 0 {
        return;
    }
    if sim.meteor_next_hit_time().get() <= now {
        sim.meteor_next_hit_time().set(now.wrapping_add(sim.meteor_spawn_interval().get() as u32));
        drop_meteor();
    }
    if sim.meteor_strike_end_time().get() <= now {
        sim.meteor_active().set(0);
    }
}

pub fn start_shower() {
    let (game, sim) = (game(), sim());
    let now = game.ticks().get();
    let end = now.wrapping_add(sim.meteor_shower_duration().get() as u32);
    sim.meteor_active().set(1);
    sim.meteor_strike_end_time().set(end);
    sim.meteor_next_strike_time().set(end.wrapping_add(sim.meteor_schedule_gap().get() as u32));
    sim.meteor_next_hit_time().set(now);

    let target_z = Stream::MAIN.draw(game.height().get());
    let target_x = Stream::MAIN.draw(game.width().get());
    let offset_z = Stream::MAIN.draw(10) - 15;
    let offset_x = Stream::MAIN.draw(30) - 15;
    sim.meteor_target_x().set(target_x as i16);
    sim.meteor_target_z().set(target_z as i16);
    sim.meteor_origin_x().set(target_x.wrapping_add(offset_x) as i16);
    sim.meteor_origin_z().set(target_z.wrapping_add(offset_z) as i16);
}

fn drop_meteor() {
    const HEIGHT: i32 = 1350 << 16;
    const FALL: i32 = -(15 << 16);
    const FLIGHT_TICKS: i32 = 90;
    let sim = sim();
    let (origin_x, origin_z) = (sim.meteor_origin_x().get() as i32, sim.meteor_origin_z().get() as i32);
    let velocity = |target: Field<i16>, origin: i32| (target.get() as i32 - origin).wrapping_shl(20) / FLIGHT_TICKS;
    let velocity = [velocity(sim.meteor_target_x(), origin_x), FALL, velocity(sim.meteor_target_z(), origin_z)];

    let spread = Stream::MAIN.draw(sim.meteor_spawn_magnitude().get()).wrapping_shl(16);
    let angle = Stream::MAIN.draw_raw().wrapping_mul(2);
    let pos = [
        origin_x.wrapping_shl(20).wrapping_sub(sine(angle, spread)),
        HEIGHT,
        origin_z.wrapping_shl(20).wrapping_sub(cosine(angle, spread)),
    ];
    let weapon = follow(sim.meteor_weapon().get()).and_then(|weapon| game().weapon_id(weapon));
    emit_spawn(weapon, pos, velocity);
}

/// A field that a saved game keeps.
#[derive(Clone, Copy)]
enum Saved {
    Int(Field<i32>),
    Tick(Field<u32>),
    Coordinate(Field<i16>),
}

/// The account of the saved game's bank.
const ACCOUNT: &CStr = c"Meteor";

fn saved_items() -> [(&'static CStr, Saved); 9] {
    let sim = sim();
    [
        (c"Enabled", Saved::Int(sim.meteors_enabled())),
        (c"Active", Saved::Int(sim.meteor_active())),
        (c"Next Strike Time", Saved::Tick(sim.meteor_next_strike_time())),
        (c"Time Strike Ends", Saved::Tick(sim.meteor_strike_end_time())),
        (c"Next Hit Time", Saved::Tick(sim.meteor_next_hit_time())),
        (c"Origin X", Saved::Coordinate(sim.meteor_origin_x())),
        (c"Origin Z", Saved::Coordinate(sim.meteor_origin_z())),
        (c"Target X", Saved::Coordinate(sim.meteor_target_x())),
        (c"Target Z", Saved::Coordinate(sim.meteor_target_z())),
    ]
}

pub fn save(bank: Bank) {
    bank.open_account(ACCOUNT);
    for (item, field) in saved_items() {
        let value = match field {
            Saved::Int(field) => field.get(),
            Saved::Tick(field) => field.get() as i32,
            Saved::Coordinate(field) => field.get() as i32,
        };
        bank.set(item, value);
    }
}

pub fn load(bank: Bank) {
    bank.open_account(ACCOUNT);
    for (item, field) in saved_items() {
        let value = bank.get(item);
        match field {
            Saved::Int(field) => field.set(value),
            Saved::Tick(field) => field.set(value as u32),
            Saved::Coordinate(field) => field.set(value as i16),
        }
    }
}
