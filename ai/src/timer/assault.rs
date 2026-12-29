//! `AssaultTimer`: a squad that gathers, and attacks once it is large enough.
use super::{squad_of, timer_of, wait, BUILD, COMMANDER, PLAIN};
use crate::block::{record_of, reference};
use crate::effect::{Command, Queue};
use crate::import::Mode;
use crate::math::{square_sum, whole};
use crate::squad;
use crate::work::List;
use btm_abi::{AssaultTimer, BlockRef, Player, Record, Squad, SquadManager, SquadTimer, Unit};

pub fn run(player: Player, manager: SquadManager, timer: SquadTimer, assault: AssaultTimer) {
    wait(timer, 300);
    let squad = squad_of(timer);
    let limit = assault.limit().get();
    if let Some(other) = timer_of(manager, assault.kind().get()).filter(|other| other.addr() != timer.addr()) {
        rebalance(squad, squad_of(other), limit);
    }
    let size = squad::size(squad) as i32;
    if size == 0 {
        return;
    }
    if size <= assault.minimum().get() || (assault.attacking().get() == 0 && size < assault.maximum().get()) {
        for slot in [PLAIN, BUILD, COMMANDER] {
            if let Some(pos) = timer_of(manager, slot).and_then(|other| squad::middle(squad_of(other))) {
                assault.attacking().set(0);
                let command = Command { params: [160, 0], ..Command::at(Mode::Move, Queue::Replace, pos) };
                squad::command(player, squad, &command);
                return;
            }
        }
    }
    assault.attacking().set(1);
    if let Some(enemy) = squad::middle(squad).and_then(|pos| squad::nearest_enemy(player, pos)) {
        let command = Command { mode: Mode::Attack, queue: Queue::Replace, target: Some(enemy), pos: None, params: [0; 2] };
        squad::command(player, squad, &command);
    }
}

/// A place on the ground, in whole world units.
#[derive(Clone, Copy)]
struct Ground {
    x: i32,
    z: i32,
}

impl Ground {
    fn of(unit: Unit) -> Self {
        Ground { x: whole(unit.pos().item(0).get()), z: whole(unit.pos().item(2).get()) }
    }

    fn plus(self, other: Self) -> Self {
        Ground { x: self.x.wrapping_add(other.x), z: self.z.wrapping_add(other.z) }
    }

    fn minus(self, other: Self) -> Self {
        Ground { x: self.x.wrapping_sub(other.x), z: self.z.wrapping_sub(other.z) }
    }

    fn part(self, count: i32) -> Self {
        Ground { x: self.x / count, z: self.z / count }
    }

    fn square_distance(self, other: Self) -> i32 {
        let gap = self.minus(other);
        square_sum(gap.x, gap.z)
    }
}

/// The assault rebalance: units far from the squad's middle go to the other squad, and those of the other near it come.
fn rebalance(squad: Squad, other: Squad, limit: i32) {
    let (id, other_id) = (squad.id().get(), other.id().get());
    if squad::size(squad) == 0 && squad::size(other) != 0 {
        squad::change(squad::unit(other, 0), id);
    }
    let mut count = squad::size(squad) as i32;
    if count == 0 {
        return;
    }
    let mut sum = squad::members(squad).fold(Ground { x: 0, z: 0 }, |sum, unit| sum.plus(Ground::of(unit)));
    let mut middle = sum.part(count);
    while count > 1 {
        let (place, distance) = farthest(squad, count as u32, middle);
        if distance < limit.wrapping_mul(count) {
            break;
        }
        squad::change(squad::unit(squad, place), other_id);
        // The unit that took the place is the one the sum loses, not the unit that left.
        sum = sum.minus(Ground::of(squad::unit(squad, place)));
        count = squad::size(squad) as i32;
        middle = sum.part(count);
    }
    let within = limit.wrapping_mul(count);
    let near = List::<BlockRef<Unit>>::new(squad::size(other));
    let mut found = 0;
    for unit in squad::members(other) {
        if Ground::of(unit).square_distance(middle) < within && found < near.room() {
            near.values().nth(found).set(reference(unit));
            found += 1;
        }
    }
    for place in 0..found {
        squad::change(record_of(near.values().nth(place).get()), id);
    }
    near.end(found);
}

/// The place in the squad's vector of the unit farthest from a place, and the square of its distance.
fn farthest(squad: Squad, count: u32, from: Ground) -> (u32, i32) {
    let mut farthest = (0, 0);
    for place in 0..count {
        let distance = Ground::of(squad::unit(squad, place)).square_distance(from);
        if place == 0 || distance > farthest.1 {
            farthest = (place, distance);
        }
    }
    farthest
}
