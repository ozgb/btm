//! The pool of the units, and the players' slices of it (`specs/units.md`, "AllocateUnitMemory").
use super::import::allocate_table;
use crate::block::{block_base, game, offset_of, table};
use crate::import::{game_type, get_game_type};
use btm_abi::{BlockArray, BlockRef, HotRadarSlot, PlayerId, Record, Unit};

const PLAYERS: u32 = PlayerId::COUNT as u32;
const NO_GROUP: u32 = u32::MAX;

pub fn allocate_units() {
    /// The bit of `Game.autoFollowFlags` of a view that follows a unit.
    const FOLLOWS: u32 = 2;
    /// The hot units that a player has to each unit it may have.
    const HOT_SHARE: u32 = 10;
    /// The player of the pool's first unit.
    const NOBODY: u8 = 255;
    let game = game();
    let most = game.max_units_setting().get() as u32;
    game.focus_unit().set(0);
    game.auto_follow_flags().update(|flags| flags & !FOLLOWS);
    game.units_per_player().set(most as u16);
    let count = (most * PLAYERS + 1) as u16 as u32;
    game.pool_count().set(count as u16);
    let units = BlockRef::<Unit>::new(offset_of(allocate_table::<[u8; Unit::SIZE as usize]>(c"UNIT MEMORY", count)));
    game.units().set(units);
    game.hot_units().set(BlockArray::new(offset_of(allocate_table::<u16>(c"HOT UNITS", most * HOT_SHARE))));
    let radar = allocate_table::<[u8; HotRadarSlot::SIZE as usize]>(c"HOT RADAR UNITS", most * HOT_SHARE);
    game.hot_radar().set(BlockRef::new(offset_of(radar)));
    let unit_at = |number: u32| BlockRef::<Unit>::new(units.offset().wrapping_add(Unit::SIZE.wrapping_mul(number)));
    game.units_end().set(unit_at(count - 1));
    let units = table(units);
    for number in 0..count {
        units.nth(number).id().set(number as u16);
        units.nth(number).def().set(game.unit_defs().get());
    }
    units.nth(0).player_index().set(NOBODY);
    for (place, player) in players_in_order().into_iter().enumerate() {
        let first = most * place as u32 + 1;
        let end = first + most;
        let player = game.player(player);
        player.units_begin().set(unit_at(first));
        player.units_end().set(unit_at(end - 1));
        player.first_index().set(first as u16);
        player.last_index().set((end - 1) as u16);
        for unit in (first..end.min(count)).map(|number| units.nth(number)) {
            unit.player().set(BlockRef::to(player, block_base()));
            unit.player_index().set(player.index().get());
            unit.group().set(NO_GROUP);
        }
    }
}

/// The players in the order of their slices, which is that of their ids on all machines of a network game.
fn players_in_order() -> [PlayerId; PLAYERS as usize] {
    let game = game();
    let is_before = |a: PlayerId, b: PlayerId| {
        if get_game_type() == game_type::MULTIPLAYER {
            game.player(a).id().get() < game.player(b).id().get()
        } else {
            a.index() < b.index()
        }
    };
    let mut order = [PlayerId::FIRST; PLAYERS as usize];
    for (number, player) in PlayerId::all().enumerate() {
        order[number] = player;
    }
    // each comparison asks for the game type, so the sort makes those of the spec
    for number in 1..order.len() {
        let player = order[number];
        let mut place = number;
        if is_before(player, order[0]) {
            place = 0;
        } else {
            while place > 0 && is_before(player, order[place - 1]) {
                place -= 1;
            }
        }
        order.copy_within(place..number, place + 1);
        order[place] = player;
    }
    order
}
