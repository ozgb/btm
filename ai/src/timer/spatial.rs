//! `SpatialTimer`: a squad that attacks where a probe over the map has seen the most.
use super::{squad_of, wait};
use crate::block::{def, g_blockBase, game, has, record_of, trait2, Vec3};
use crate::effect::{Command, Queue};
use crate::import::{first_weapon_reaches, is_visible, random, seen_units, Mode};
use crate::math::{direction, plus, whole};
use crate::squad;
use crate::vector::ratings;
use crate::work::List;
use btm_abi::{Array, BlockRef, Player, PlayerAi, SpatialTimer, SquadTimer, Unit};

/// 320 world units.
const STEP: i32 = 0x140_0000;
const RADIUS: i32 = 160;

pub fn run(player: Player, ai: PlayerAi, timer: SquadTimer, search: SpatialTimer) {
    let index = player.index().get();
    let time = random(150) as u32;
    wait(timer, time.wrapping_add(30));
    let squad = squad_of(timer);
    if squad::size(squad) == 0 {
        return;
    }
    if random(10) == 0 {
        search.probe().set(search.best().get());
        search.step().set(direction(random(0x10000), STEP));
    }
    let probe = plus(search.probe().get(), search.step().get());
    search.probe().set(probe);
    if sees(player, &probe) {
        let rating = seen_rating(index, ai, &probe);
        let drawn = random(rating);
        if drawn > random(search.best_rating().get()) {
            search.best_rating().set(rating);
            search.best().set(probe);
        }
    }
    let best = search.best().get();
    for unit in squad::members(squad) {
        if !has(def(unit).flags2().get(), trait2::CAN_ATTACK) {
            continue;
        }
        if !unit.motion().get().is_null() || first_weapon_reaches(unit, &best) {
            Command::at(Mode::Attack, Queue::Replace, best).give_if_any(unit);
        }
    }
}

/// Whether the player has explored the place, on a map where that is enough, or else sees it.
fn sees(player: Player, &pos: &Vec3) -> bool {
    const EXPLORED_IS_SEEN: u16 = 2;
    if game().map_flags().get() & EXPLORED_IS_SEEN == 0 {
        return is_visible(player, &pos);
    }
    let [x, y, z] = pos.map(whole);
    let (column, row) = (x / 32, z.wrapping_sub(y / 2) / 32);
    let (width, height) = (player.explored_width().get(), player.explored_height().get());
    let explored = player.explored().get();
    if column as u32 >= width as u32 || row as u32 >= height as u32 || explored.is_null() {
        return false;
    }
    // SAFETY: the map has a byte for each cell of its width and height.
    let cells = unsafe { explored.get(g_blockBase.get()) };
    cells.nth(row.wrapping_mul(width).wrapping_add(column) as u32).get() != 0
}

/// The ratings in range: what the enemies that the player sees around a place are worth.
fn seen_rating(player: u8, ai: PlayerAi, pos: &Vec3) -> i32 {
    const FEW: usize = 64;
    let mut few = [BlockRef::<Unit>::new(0); FEW];
    // SAFETY: the array has the values that are asked for, and is not used but through this.
    let seen = unsafe { Array::at((&raw mut few) as usize as u32) };
    let count = seen_units(player, pos, RADIUS, seen, FEW as u32);
    if count <= FEW as i32 {
        return sum_of_ratings(ai, seen, count);
    }
    let many = List::new(count as u32);
    let count = seen_units(player, pos, RADIUS, many.values(), many.room()).min(many.room() as i32);
    let sum = sum_of_ratings(ai, many.values(), count);
    many.end(count.max(0) as u32);
    sum
}

fn sum_of_ratings(ai: PlayerAi, seen: Array<BlockRef<Unit>>, count: i32) -> i32 {
    let ratings = ratings(ai).values();
    (0..count.max(0) as u32).fold(0, |sum: i32, place| {
        let unit = record_of(seen.nth(place).get());
        sum.wrapping_add(ratings.nth(unit.def_index().get() as u32).get() as i32)
    })
}
