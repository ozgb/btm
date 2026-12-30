//! The players module (`specs/players.md`): the slots of its manifest entry.
#![cfg_attr(not(test), no_std)]

mod block;
mod conditions;
mod ending;
mod event;
mod hooks;
mod import;
mod register;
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

#[cfg(not(test))]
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

#[no_mangle]
pub extern "C" fn SetupPlayerSlot(player: i32, kind: i32) {
    setup::setup_slot(player, kind);
}

#[no_mangle]
pub extern "C" fn InitPlayerResources() {
    setup::init_resources();
}

#[no_mangle]
pub extern "C" fn RebuildAIFeatureCells() {
    setup::rebuild_feature_cells();
}

#[no_mangle]
pub extern "C" fn NewConditions() -> u32 {
    register::new_conditions()
}

/// `mission` is the address of a `TdfFile`. A null object is passed over.
#[no_mangle]
pub extern "C" fn RegisterConditions(conditions: u32, mission: u32) {
    if conditions != 0 && mission != 0 {
        // SAFETY: the caller passes the object `NewConditions` made.
        register::register_conditions(unsafe { MissionConditions::at(conditions) }, mission);
    }
}

#[no_mangle]
pub extern "C" fn FreeConditions(conditions: u32) {
    if conditions != 0 {
        // SAFETY: the caller passes a conditions object.
        register::free_conditions(unsafe { MissionConditions::at(conditions) });
    }
}

#[no_mangle]
pub extern "C" fn DeleteConditions(conditions: u32) {
    register::delete_conditions(conditions);
}
