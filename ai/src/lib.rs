//! The ai module (`specs/ai.md`): the slots of its manifest entry.
#![no_std]

mod aim;
mod assign;
mod block;
mod build;
mod effect;
mod event;
mod heap;
#[cfg(feature = "mods")]
mod hooks;
#[cfg(not(feature = "mods"))]
#[path = "nohooks.rs"]
mod hooks;
mod import;
mod math;
mod place;
mod profile;
mod setup;
mod sine;
mod squad;
mod tables;
mod timer;
mod vector;
mod work;

use block::{ai_of, follow, game};
use btm_abi::{Player, PlayerId};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

#[no_mangle]
pub extern "C" fn Apply(event: event::Header, size: i32) -> i32 {
    event::apply(event, size).is_some() as i32
}

#[no_mangle]
pub extern "C" fn CreatePlayerAI(player: i32) {
    import::keep_unused();
    if let Some(player) = PlayerId::new(player) {
        setup::create_ai(player);
    }
}

#[no_mangle]
pub extern "C" fn DestroyPlayerAI(player: i32) {
    if let Some(player) = PlayerId::new(player) {
        setup::destroy_ai(player);
    }
}

#[no_mangle]
pub extern "C" fn UpdatePlayerAI(player: i32) {
    let Some(id) = PlayerId::new(player) else { return };
    if let Some(ai) = ai_of(id) {
        tables::update(ai, game().player(id));
    }
}

#[no_mangle]
pub extern "C" fn RebuildFeatureCells(player: i32) {
    if let Some(ai) = PlayerId::new(player).and_then(ai_of) {
        setup::find_metal_cells(ai);
    }
}

#[no_mangle]
pub extern "C" fn ParseDownloadableAiWeightScripts(player: i32) {
    profile::parse_downloadable(player);
}

#[no_mangle]
pub extern "C" fn ReparseAiWeightScriptsIfLimitNotSticky(player: i32) {
    profile::reparse_if_not_sticky(player);
}

#[no_mangle]
pub extern "C" fn CreateSquads(player: Player) {
    setup::create_squads(player);
}

#[no_mangle]
pub extern "C" fn FreeSquads(player: Player) {
    setup::free_squads(player);
}

#[no_mangle]
pub extern "C" fn UpdateSquads(player: i32) {
    let Some(id) = PlayerId::new(player) else { return };
    let player = game().player(id);
    let Some(manager) = follow(player.ai().get()) else { return };
    let is_played = player.is_computer() && hooks::takes_turn(player);
    if is_played {
        let countdown = manager.countdown().get().wrapping_sub(1);
        manager.countdown().set(countdown);
        if countdown <= 0 {
            manager.countdown().set(30);
            assign::run(player);
        }
        timer::run_due(manager, player, ai_of(id));
    }
    aim::run(manager, player, is_played);
}

#[no_mangle]
pub extern "C" fn CreateSquadManager(player: Player) {
    setup::create_manager(player);
}

#[no_mangle]
pub extern "C" fn FreeSquadManager(player: Player) {
    setup::free_manager(player);
}

#[no_mangle]
pub extern "C" fn LoadProfiles() {
    profile::load();
}
