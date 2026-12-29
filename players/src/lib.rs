//! The players module (`specs/players.md`): the slots of its manifest entry.
#![no_std]

mod block;
mod conditions;
mod ending;
mod event;
mod hooks;
mod import;
mod respawn;
mod seat;
mod setup;
mod turn;

use block::{game, Region};
use btm_abi::{record, MissionConditions, PlayerId, Record, Word};
use event::Header;

#[no_mangle]
pub static g_extTdf: Word = Word::new(0);

// The linker imports the table only for a module that has a function pointer.
#[used]
static TABLE_IMPORT: extern "C" fn() = UpdatePlayers;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

record! {
    pub struct MapInfo: 4 {
        player_count: i32 = 0,
    }
}

/// The player of a slot's argument, which counts by its low byte.
fn player(argument: i32) -> Option<PlayerId> {
    PlayerId::new(argument & 0xff)
}

#[no_mangle]
pub extern "C" fn RegionSize(_map: MapInfo) -> u32 {
    Region::SIZE
}

#[no_mangle]
pub extern "C" fn Init(_map: MapInfo, region: Region, _size: i32) {
    region.countdown().set(-1);
}

#[no_mangle]
pub extern "C" fn Shutdown() -> u32 {
    block::g_region.get()
}

#[no_mangle]
pub extern "C" fn InitPlayers() {
    PlayerId::all().for_each(setup::set_up);
    import::load_profiles();
}

#[no_mangle]
pub extern "C" fn Apply(event: Header, size: i32) -> i32 {
    event::apply(event, size).is_some() as i32
}

#[no_mangle]
pub extern "C" fn UpdatePlayerHead(index: i32) -> i32 {
    player(index).is_some_and(|player| seat::plays(game().player(player))) as i32
}

#[no_mangle]
pub extern "C" fn UpdatePlayerBody(index: i32, stream: i32) -> i32 {
    player(index).map_or(turn::Body::NotDue, |player| turn::body(player, stream != 0)) as i32
}

#[no_mangle]
pub extern "C" fn UpdatePlayerTail(index: i32) {
    turn::tail(index as u8);
}

#[no_mangle]
pub extern "C" fn UpdatePlayersFinish() {
    turn::finish();
}

#[no_mangle]
pub extern "C" fn UpdatePlayers() {
    turn::pass(false);
}

#[no_mangle]
pub extern "C" fn UpdatePlayersOnStream(stream: i32) {
    turn::pass(stream != 0);
}

/// A null object is passed over.
#[no_mangle]
pub extern "C" fn DeactivateConditions(conditions: MissionConditions) {
    if conditions.addr() != 0 {
        conditions.active().set(0);
    }
}
