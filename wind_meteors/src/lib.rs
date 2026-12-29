//! The wind_meteors module (`specs/wind_meteors.md`): the slots of its manifest entry.
#![no_std]

mod angle;
mod block;
mod import;
mod meteors;
mod params;
mod wind;

use block::game;
use btm_abi::record;
use import::{Bank, Stream};
use params::MeteorShowerParams;

// The linker imports the table only for a module that has a function pointer.
#[used]
static TABLE_IMPORT: extern "C" fn() = EmptyShutdownPreCleanup;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

record! {
    /// An event of the inbox. The fields from 4 on are there for the kinds that have them.
    pub struct Event: 52 {
        kind: i32 = 0,
        min: i32 = 4,
        max: i32 = 8,
        weapon: [u8; 32] = 4,
        radius: i32 = 36,
        density: f32 = 40,
        duration: f32 = 44,
        interval: f32 = 48,
    }
}

#[derive(Clone, Copy)]
enum EventKind {
    Enable,
    Disable,
    Params,
    Start,
    Limits,
    Reset,
}

impl EventKind {
    /// The kind of an event whose payload is long enough for it.
    fn of(event: Event, size: u32) -> Option<Self> {
        const HEADER: u32 = 4;
        if size < HEADER {
            return None;
        }
        let (kind, needed) = match event.kind().get() {
            64 => (EventKind::Enable, HEADER),
            65 => (EventKind::Disable, HEADER),
            66 => (EventKind::Params, 52),
            67 => (EventKind::Start, HEADER),
            68 => (EventKind::Limits, 12),
            69 => (EventKind::Reset, HEADER),
            _ => return None,
        };
        (size >= needed).then_some(kind)
    }
}

#[no_mangle]
pub extern "C" fn UpdateWind(stream: Stream) {
    wind::update(stream);
}

#[no_mangle]
pub extern "C" fn UpdateMeteors() {
    meteors::update();
}

#[no_mangle]
pub extern "C" fn Apply(event: Event, size: u32) {
    let Some(kind) = EventKind::of(event, size) else { return };
    match kind {
        EventKind::Enable => block::sim().meteors_enabled().set(1),
        EventKind::Disable => block::sim().meteors_enabled().set(0),
        EventKind::Params => params::set(event),
        EventKind::Start => meteors::start_shower(),
        EventKind::Limits => {
            game().wind_speed_min().set(event.min().get());
            game().wind_speed_max().set(event.max().get());
        }
        EventKind::Reset => {
            game().wind_speed_denominator().set(5000);
            game().wind_counter().set(0);
        }
    }
}

#[no_mangle]
pub extern "C" fn InitMeteors() {
    meteors::init();
}

#[no_mangle]
pub extern "C" fn EmptyShutdownPreCleanup() {}

#[no_mangle]
pub extern "C" fn LoadMeteorDefaults(params: MeteorShowerParams) {
    params::load_defaults(params);
}

#[no_mangle]
pub extern "C" fn SaveMeteors(bank: Bank) {
    meteors::save(bank);
}

#[no_mangle]
pub extern "C" fn LoadMeteors(bank: Bank) {
    meteors::load(bank);
}
