//! A map's shower parameters: as an event sets them, and as the default data file has them.
use crate::block::sim;
use crate::import::{fatal_error, TdfFile, TdfRecord};
use crate::Event;
use btm_abi::{record, Word};

/// The data files' extension.
#[no_mangle]
pub static g_extTdf: Word = Word::new(0);

record! {
    pub struct MeteorShowerParams: 48 {
        weapon: [u8; 32] = 0,
        radius: i32 = 32,
        density: f32 = 36,
        duration: f32 = 40,
        interval: f32 = 44,
    }
}

pub fn set(event: Event) {
    const TICKS_PER_SECOND: f64 = 30.0;
    let sim = sim();
    let given = event.weapon().get();
    let length = given.iter().position(|&byte| byte == 0).map_or(given.len(), |nul| nul + 1);
    // The bytes after the NUL keep their values.
    let mut name = sim.meteor_weapon_name().get();
    name[..length].copy_from_slice(&given[..length]);
    sim.meteor_weapon_name().set(name);

    sim.meteor_spawn_magnitude().set(event.radius().get());
    sim.meteor_spawn_interval().set(low_int(TICKS_PER_SECOND / event.density().get() as f64));
    sim.meteor_shower_duration().set(low_int(event.duration().get() as f64 * TICKS_PER_SECOND));
    sim.meteor_schedule_gap().set(low_int(event.interval().get() as f64 * TICKS_PER_SECOND));
}

/// The low 32 bits of `x` as a 64-bit integer, or 0 when it is out of that range or a NaN.
fn low_int(x: f64) -> i32 {
    const TOO_BIG: f64 = 9223372036854775808.0;
    if x.abs() < TOO_BIG {
        x as i64 as i32
    } else {
        0
    }
}

pub fn load_defaults(params: MeteorShowerParams) {
    let mut file = TdfFile::default();
    file.open();
    let record = if file.load(c"gamedata", c"meteor", &g_extTdf) { file.select(c"Default") } else { None };
    if record.is_none_or(|record| read(record, params)) {
        file.close();
    } else {
        fatal_error(c"Hey, hoser!  The default meteor shower data was bogus!");
    }
}

/// Fills `params` from the record. False when the record lacks a field or has 0 in one.
fn read(record: TdfRecord, params: MeteorShowerParams) -> bool {
    if !record.text(c"MeteorWeapon", params.weapon()) {
        return false;
    }
    let radius = record.int(c"MeteorRadius");
    let density = record.float(c"MeteorDensity");
    let duration = record.float(c"MeteorDuration");
    let interval = record.float(c"MeteorInterval");
    params.radius().set(radius);
    params.density().set(density);
    params.duration().set(duration);
    params.interval().set(interval);
    radius != 0 && density != 0.0 && duration != 0.0 && interval != 0.0
}
