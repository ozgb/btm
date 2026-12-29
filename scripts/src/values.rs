//! The unit values of the two value sets (specs/scripts.md, section 4, "The value sets"), read only in a build with
//! the `mods` feature.
use crate::block::{follow, game, values};
use crate::math::percent_left;
use btm_abi::{record, BlockRef, Player, PlayerId, Record, Unit, Word};

/// The address of the mod region, or 0 with the base set.
#[no_mangle]
pub static g_modRegion: Word = Word::new(0);

record! {
    /// The start of the mod region, to the options that this module reads (`specs/mods.md`, "The options record").
    struct ModRegion: 76 {
        value_set_1: i32 = 68,
        value_set_2: i32 = 72,
    }
}

#[repr(C)]
#[derive(Default)]
struct MissionParams {
    unread: [i32; 5],
    lava_world: i32,
    unread_too: [i32; 25],
}

#[link(wasm_import_module = "mission")]
unsafe extern "C" {
    #[link_name = "GetMissionParams"]
    safe fn get_mission_params(out: &mut MissionParams);
}

/// Whether a number belongs to a value set that is on.
fn answered(number: i32) -> bool {
    let first = matches!(number, 32 | 69..=75);
    if !first && !matches!(number, 81..=83 | 90 | 92 | 93 | 110 | 270 | 271 | 370..=372) {
        return false;
    }
    let region = g_modRegion.get();
    if region == 0 {
        return false;
    }
    // SAFETY: the word is the region's address.
    let region = unsafe { ModRegion::at(region) };
    let set = if first { region.value_set_1() } else { region.value_set_2() };
    set.get() != 0
}

/// The unit of number `number`, or `None` for one that no unit has.
fn unit_of(number: i32) -> Option<Unit> {
    if number < 1 || number > game().pool_count().get() as i32 - 1 {
        return None;
    }
    follow(game().units().get().nth(number as u32)).filter(|unit| unit.def_index().get() != 0)
}

/// The number of the unit referred to, 0 for none.
fn number_of(unit: BlockRef<Unit>) -> i32 {
    follow(unit).map_or(0, |unit| unit.id().get() as i32)
}

/// The low half of a packed position: its low 16 bits, signed.
pub fn low_half(a: i32) -> i32 {
    a as i16 as i32
}

/// The high half, which a negative low half borrows from.
pub fn high_half(a: i32) -> i32 {
    a.wrapping_sub(low_half(a)) >> 16
}

pub fn join_halves(hi: i32, lo: i32) -> i32 {
    hi.wrapping_shl(16).wrapping_add(lo)
}

/// Unit value `number` of `unit` when `number` is in a value set that is on, else `None`. A value of a unit or a player that there
/// is none of is 0.
pub fn value(unit: Option<Unit>, number: i32, a: i32, b: i32) -> Option<i32> {
    if !answered(number) {
        return None;
    }
    // The unit that `a` names, 0 being the script's own.
    let named = || if a == 0 { unit } else { unit_of(a) };
    let player = || PlayerId::new(a).map(|player| game().player(player));
    let value = match number {
        32 => unit.map(|unit| unit.kill_count().get() as i32 * 100),
        69 => Some(1),
        70 => Some(game().units_per_player().get() as i32 * 10),
        71 => unit.map(|unit| unit.id().get() as i32),
        72 => unit_of(a).map(|unit| unit.player_index().get() as i32),
        73 => named().map(|unit| percent_left(unit.build_left().get())),
        74 => unit_of(a).zip(unit.and_then(|unit| follow(unit.player().get()))).map(|(other, player)| allied(player, other)),
        75 => named().map(|_| 1),
        81 => named().map(|unit| number_of(unit.cargo_next().get())),
        82 => named().map(|unit| number_of(unit.carrier().get())),
        83 => named().map(|unit| number_of(unit.cargo().get())),
        90 => player().map(|player| (player.active().get() != 0) as i32),
        92 => player().and_then(|player| follow(player.info().get())).map(|info| info.side().get() as i32),
        93 => player().map(|player| player.kills().get() as i16 as i32),
        110 => named().map(|unit| (unit.activate_flags().get() >> 2 & 1) as i32),
        270 => Some((game().sea_level().get() as i32) << 16),
        271 => Some(lava_world()),
        370 => Some(low_half(a)),
        371 => Some(high_half(a)),
        _ => Some(join_halves(a, b)),
    };
    Some(value.unwrap_or(0))
}

/// Whether `player` holds the player of a unit an ally.
fn allied(player: Player, unit: Unit) -> i32 {
    (values(player.allied()).nth(unit.player_index().get() as u32).get() != 0) as i32
}

fn lava_world() -> i32 {
    let mut params = MissionParams::default();
    get_mission_params(&mut params);
    (params.lava_world != 0) as i32
}
