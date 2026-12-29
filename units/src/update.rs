//! The units' pass of a tick, and the steps of a unit's turn that are the module's.
use crate::block::{
    clear_flags, damage_kind, definition, follow, game, has, is_built, is_simulated, is_simulated_player, is_used, player, plays,
    sea_level, slice, ticks, type_flags, unit_flags, units_from, whole_height,
};
use crate::construction::repair;
use crate::death::kill;
use crate::ground::set_height;
use crate::hooks;
use crate::import::{
    deliver, run_orders, run_scripts, run_secondary_orders, send_unit_states, start_with, update_motion, update_unit_weapons, water_damage,
    Effect, Pass,
};
use btm_abi::{PlayerId, Unit};

const SECOND: u32 = 30;

pub fn update_all() {
    /// Bit 0 of `Game.netGameFlags`.
    const NETWORK_GAME: u8 = 1;
    hooks::tick();
    let game = game();
    game.unit_heads().set(0);
    for number in 0..PlayerId::COUNT {
        let player = player(number);
        if !plays(player) {
            continue;
        }
        if let Some((first, last)) = slice(player) {
            for unit in units_from(first, last) {
                if is_used(unit) {
                    take_turn(unit);
                }
            }
        }
        if game.net_game_flags().get() & NETWORK_GAME != 0 && is_simulated_player(player) {
            player.sync_tick().set(ticks());
            send_unit_states(player);
        }
    }
}

#[inline(always)]
fn take_turn(unit: Unit) {
    deliver(Pass::Units);
    start_turn(unit);
    if is_simulated(unit) {
        deliver(Pass::Weapons);
        update_unit_weapons(unit);
    }
    deliver(Pass::Units);
    if let Some(script) = follow(unit.script().get()) {
        deliver(Pass::Scripts);
        run_scripts(script, 1);
    }
    deliver(Pass::Units);
    let mut moved = false;
    if update(unit) {
        deliver(Pass::Orders);
        run_orders(unit);
        deliver(Pass::Orders);
        run_secondary_orders(unit);
        if !unit.motion().get().is_null() {
            deliver(Pass::Movement);
            update_motion(unit);
            moved = true;
        }
    }
    deliver(Pass::Units);
    end_turn(unit, moved);
}

/// The head of the turn, which tells a wind generator of the wind.
pub fn start_turn(unit: Unit) {
    let game = game();
    game.unit_heads().update(|count| count.wrapping_add(1));
    if definition(unit).wind_generator().get() > 0.0 && game.wind_enabled().get() != 0 {
        start_with(unit, c"SetDirection", game.wind_direction().get() as i32);
        start_with(unit, c"SetSpeed", game.wind_speed().get() << 4);
    }
}

/// The body of the turn. Whether the unit is simulated here.
#[inline(always)]
pub fn update(unit: Unit) -> bool {
    let unit_type = definition(unit);
    unit.recently_damaged().update(|ticks| ticks.saturating_sub(1));
    let holdoff = unit.post_transfer_holdoff().get();
    if holdoff != 0 {
        unit.post_transfer_holdoff().set(holdoff.wrapping_sub(1));
    }
    if has(unit, unit_flags::SELECTED) && !can_be_selected(unit) {
        clear_flags(unit, unit_flags::SELECTED);
    }
    let tick = ticks();
    let max_health = unit_type.max_health().get();
    if tick.is_multiple_of(SECOND) {
        unit.previous_health_percent().set(unit.health_percent().get());
        let percent = (unit.health().get() as i32).wrapping_mul(100) as u32;
        unit.health_percent().set(percent.checked_div(max_health).map_or(0, |percent| (percent as i32).clamp(0, 100)) as u8);
    }
    if !is_simulated(unit) {
        return false;
    }
    if let Some(amount) = water_damage() {
        let is_in_water = whole_height(unit).get() as i32 <= sea_level() && unit_type.flags1().get() & type_flags::CAN_HOVER == 0;
        if tick.is_multiple_of(SECOND) && is_in_water {
            Effect::Damage { source: None, unit, amount, kind: damage_kind::WATER }.publish();
        }
    }
    let heal_time = unit_type.heal_time().get() as u32;
    if heal_time != 0 && (unit.health().get() as u32) < max_health && tick.is_multiple_of(8) {
        repair(Some(unit), unit, (heal_time * 8 / SECOND) as f32);
    }
    true
}

fn can_be_selected(unit: Unit) -> bool {
    has(unit, unit_flags::SELECTABLE)
        && is_built(unit)
        && unit.post_transfer_holdoff().get() == 0
        && follow(unit.carrier().get()).is_none_or(|carrier| has(carrier, unit_flags::CARGO_SELECTABLE))
}

/// The tail of the turn, in which a unit whose death was ordered dies.
pub fn end_turn(unit: Unit, moved: bool) {
    if moved {
        set_height(unit);
    }
    if has(unit, unit_flags::KILL_PENDING) {
        kill(unit, unit.last_damage_kind().get() as i32);
    }
}
