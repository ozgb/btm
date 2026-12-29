//! The projectile table: its entries, their order and how one starts.
use crate::block::{
    copy_records, follow, game, known, move_by, plus, reference, reference_or_null, refers_to, table, ticks, unit_flags, unit_has, weapon_flags,
    Vec3,
};
use crate::hooks;
use crate::import::{piece_offset, play_sound, query_piece, random_int, Effect};
use crate::math::{against, cosine, quotient, sine};
use btm_abi::{BlockRef, Projectile, Record, Unit, WeaponDef};

/// The entries that the table has room for.
pub const CAPACITY: i32 = 300;
/// The `owner` of a projectile that no unit fired.
pub const NO_OWNER: u8 = 10;

/// The bits of `Projectile.flags`.
mod projectile_flags {
    /// A beam has its whole length: its start moves too.
    pub const FULL_LENGTH: u16 = 1;
    pub const DEAD: u16 = 1 << 1;
    /// The two bits of the phase of a `twoPhase` weapon.
    pub const PHASE_SHIFT: u16 = 4;
    pub const PHASE: u16 = 3 << PHASE_SHIFT;
}

/// The entries in use.
pub fn count() -> i32 {
    game().projectile_count().get().min(CAPACITY)
}

pub fn entry(index: i32) -> Projectile {
    table(game().projectiles().get()).nth(index as u32)
}

pub fn entries() -> impl Iterator<Item = Projectile> {
    let entries = table(game().projectiles().get());
    (0..count()).map(move |index| entries.nth(index as u32))
}

/// The place of an entry in the table.
pub fn index_of(shot: Projectile) -> u32 {
    shot.addr().wrapping_sub(entry(0).addr()) / Projectile::SIZE
}

pub fn is_dead(shot: Projectile) -> bool {
    shot.flags().get() & projectile_flags::DEAD != 0
}

/// Whether the entry fires a burst, and is no projectile itself.
pub fn fires_burst(shot: Projectile) -> bool {
    shot.active().get() != 0
}

pub fn has_full_length(shot: Projectile) -> bool {
    shot.flags().get() & projectile_flags::FULL_LENGTH != 0
}

pub fn set_full_length(shot: Projectile) {
    shot.flags().update(|flags| flags | projectile_flags::FULL_LENGTH);
}

pub fn phase(shot: Projectile) -> u16 {
    (shot.flags().get() & projectile_flags::PHASE) >> projectile_flags::PHASE_SHIFT
}

/// Goes from phase 0 to 1.
pub fn start_second_phase(shot: Projectile) {
    shot.flags().update(|flags| flags.wrapping_add(1 << projectile_flags::PHASE_SHIFT));
}

/// Ends an entry, which stays in the table until `compact`. The view keeps where a projectile it followed ended.
pub fn end(shot: Projectile) {
    if refers_to(game().tracked().get(), shot) {
        game().tracked_pos().set(shot.pos().get());
        game().tracked_hold_time().set(known(shot.weapon().get()).hold_time().get());
        game().tracked().set(BlockRef::new(0));
    }
    shot.flags().update(|flags| flags | projectile_flags::DEAD);
}

/// The next free entry, now in use, or `None` in a full table.
pub fn allocate() -> Option<Projectile> {
    let count = game().projectile_count().get();
    if count >= CAPACITY {
        return None;
    }
    let shot = entry(count);
    game().projectile_count().set(count + 1);
    shot.flags().update(|flags| flags & !projectile_flags::DEAD);
    shot.target_unit().set(BlockRef::new(0));
    hooks::numbered(shot);
    Some(shot)
}

/// Copies an entry whole.
pub fn copy_entry(from: Projectile, to: Projectile) {
    // SAFETY: both are entries of the table.
    unsafe { copy_records(from, to, 1) }
}

/// Moves the live entries down over the dead ones.
pub fn compact() {
    let count = count();
    for index in 0..count {
        entry(index).compact_index().set(index as i16);
    }
    let mut kept = 0;
    for index in 0..count {
        let shot = entry(index);
        if is_dead(shot) {
            continue;
        }
        if index != kept {
            let place = entry(kept);
            hooks::move_down(shot, place);
            if refers_to(game().tracked().get(), shot) {
                game().tracked().set(reference(place));
            }
        }
        kept += 1;
    }
    // Only an entry that moved, whose compactIndex is no longer its place, finds its target again.
    for index in 0..kept {
        let shot = entry(index);
        let Some(target) = follow(shot.intercepted().get()) else { continue };
        if shot.compact_index().get() as i32 == index {
            continue;
        }
        let old_index = index_of(target) as i32;
        if let Some(moved) = (0..kept).map(entry).find(|shot| shot.compact_index().get() as i32 == old_index) {
            shot.intercepted().set(reference(moved));
        }
    }
    game().projectile_count().set(kept);
}

/// What every new projectile starts with.
pub fn start(shot: Projectile, weapon: WeaponDef, pos: &Vec3, target: Option<&Vec3>, unit: Option<Unit>) {
    shot.weapon().set(reference(weapon));
    shot.pos().set(*pos);
    shot.start().set(*pos);
    if let Some(target) = target {
        shot.target().set(*target);
    }
    shot.spawn_tick().set(ticks());
    shot.flags().update(|flags| flags & !(projectile_flags::FULL_LENGTH | projectile_flags::PHASE));
    shot.active().set(0);
    shot.next_smoke_tick().set(ticks());
    shot.intercepted().set(BlockRef::new(0));
    shot.target_unit().set(BlockRef::new(0));
    shot.attacker().set(reference_or_null(unit));
    match unit {
        Some(unit) => {
            shot.owner().set(unit.player_index().get());
            if unit_has(unit, unit_flags::IMMOBILE) && refers_to(game().followed_unit().get(), unit) {
                game().tracked().set(reference(shot));
            }
            shot.piece().set(query_piece(unit, slot_with(unit, weapon)) as u16);
            const BUSY_TICKS: i32 = 600;
            Effect::Busy { unit, until: ticks().wrapping_add(BUSY_TICKS) }.publish();
        }
        None => shot.owner().set(NO_OWNER),
    }
    play_sound(weapon.sound().get(), pos);
}

/// The first of the unit's slots that has the weapon, or 3.
fn slot_with(unit: Unit, weapon: WeaponDef) -> u32 {
    (0..3).find(|&slot| refers_to(unit.weapon(slot).weapon().get(), weapon)).unwrap_or(3)
}

/// Where a piece of the unit is.
pub fn muzzle(unit: Unit, piece: i32) -> Vec3 {
    let offset = piece_offset(unit, piece);
    plus(unit.pos().get(), offset)
}

/// Points a projectile's direction along its angles, at this speed.
pub fn set_direction(shot: Projectile, speed: i32) {
    let pitch = shot.pitch().get() as i32;
    let (x, z) = against(shot.heading().get() as i32, cosine(pitch, speed));
    shot.direction().set([x, sine(pitch, speed), z]);
}

/// An entry that fires a burst: when a shot is due, a copy of it flies.
pub fn fire_burst(shot: Projectile, weapon: WeaponDef, tick: i32) {
    let rate = weapon.burst_rate().get() as i32;
    if tick < shot.spawn_tick().get().wrapping_add(rate) {
        return;
    }
    if rate >= 5 || shot.active().get() & 1 != 0 {
        let unit = known(shot.attacker().get());
        shot.pos().set(muzzle(unit, shot.piece().get() as i32));
    }
    shot.active().update(|shots| shots.wrapping_sub(1));
    shot.spawn_tick().update(|spawned| spawned.wrapping_add(rate));
    if let Some(fired) = allocate() {
        copy_entry(shot, fired);
        fired.spawn_tick().set(tick);
        fired.active().set(0);
        fired.time().set(tick.wrapping_add(burst_flight_time(shot, weapon)));
        if weapon.flags().get() & weapon_flags::SOUND_TRIGGER != 0 {
            play_sound(weapon.sound().get(), &shot.pos().get());
        }
        let spread = weapon.spread().get() as i32;
        if spread != 0 {
            // the entry keeps the spread direction, for the next shot
            let heading = random_int(spread) + shot.heading().get() as i32 - spread / 2;
            let (x, z) = against(heading, cosine(shot.pitch().get() as i32, shot.speed().get()));
            shot.direction().item(0).set(x);
            shot.direction().item(2).set(z);
        }
        hooks::created(fired);
    }
    if shot.active().get() == 0 {
        end(shot);
    }
}

fn burst_flight_time(shot: Projectile, weapon: WeaponDef) -> i32 {
    /// 16 world units past the target.
    const PAST_TARGET: u32 = 16 << 16;
    let time = match weapon.lifetime().get() {
        0 => quotient((shot.range().get() as u32).wrapping_add(PAST_TARGET), shot.speed().get() as u32) as i32,
        lifetime => lifetime as i32,
    };
    let random = weapon.life_rand().get() as i32;
    if random == 0 {
        return time;
    }
    time.wrapping_add(random_int(random) - (random >> 1))
}

pub fn fly(shot: Projectile) {
    move_by(shot.pos(), shot.direction().get());
}
