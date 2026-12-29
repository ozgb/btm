//! The hooks that weapons raises (`specs/hooks.md`, section 4.9; `specs/weapons.md`, "The hooks"). Without the feature `mods` nothing here
//! asks or tells anything, and the engine's own answers stand.
use crate::block::{
    follow, game, is_living, known, minus, move_by, reference_or_null, slot_flags, ticks, unit_at, unit_flags, unit_has, unit_number,
    weapon_flags, weapon_has, weapon_number, whole, Vec3,
};
use crate::damage::FATAL;
use crate::detonate::detonate;
use crate::event::Header;
use crate::fire::{clear_flag, has_flag, Gun};
use crate::import::{target_unit, Effect};
use crate::math::{distance, heading, length, truncate, veteran_level};
use crate::projectile::{self, compact, copy_entry, entries, fires_burst, is_dead, NO_OWNER};
use crate::reach::reaches_position;
use btm_abi::{record, BlockRef, Projectile, Unit, UnitDef, WeaponDef};
use words::{wants_unit_type, wants_weapon};

/// What makes a projectile go off.
#[derive(Clone, Copy)]
pub enum Cause {
    Unit(Unit),
    Ground,
    Feature,
    Sea,
    /// The end of its time.
    Time,
    /// A turn that was too far.
    Turn,
    /// The projectile it intercepts.
    Shot,
}

impl Cause {
    fn number(self) -> i32 {
        match self {
            Cause::Unit(_) => 0,
            Cause::Ground => 1,
            Cause::Feature => 2,
            Cause::Sea => 3,
            Cause::Time => 4,
            Cause::Turn => 5,
            Cause::Shot => 6,
        }
    }

    fn unit(self) -> Option<Unit> {
        match self {
            Cause::Unit(unit) => Some(unit),
            _ => None,
        }
    }
}

mod hook {
    pub const CAN_TARGET: u32 = 1;
    pub const CAN_FIRE: u32 = 6;
    pub const CAN_REACH_OUT_OF_WATER: u32 = 7;
    pub const PROJECTILE_LEAVES_WATER: u32 = 8;
    pub const VETERANCY_LEVEL: u32 = 9;
    pub const UNIT_DAMAGED: u32 = 15;
    pub const DAMAGE_AMOUNT: u32 = 16;
    pub const WEAPON_FIRED: u32 = 17;
    pub const PROJECTILE_HIT: u32 = 25;
    pub const PROJECTILE_CREATED: u32 = 30;
}

// The arguments of the hooks. A unit is its number, or -1 for none.

/// Of `CanTarget`, `CanFire`, `CanReachOutOfWater` and `WeaponFired`.
#[repr(C)]
struct SlotArgs {
    unit: i32,
    slot: i32,
    weapon: i32,
    target: i32,
}

#[repr(C)]
struct LeavesWaterArgs {
    attacker: i32,
    weapon: i32,
    target: i32,
}

#[repr(C)]
struct VeterancyArgs {
    unit: i32,
    usage: i32,
    unit_type: i32,
}

#[repr(C)]
struct DamagedArgs {
    unit: i32,
    unit_type: i32,
    amount: i32,
    attacker: i32,
    kind: i32,
}

#[repr(C)]
struct DamageAmountArgs {
    unit: i32,
    unit_type: i32,
    attacker: i32,
    kind: i32,
}

#[repr(C)]
struct HitArgs {
    attacker: i32,
    weapon: i32,
    hit: i32,
    cause: i32,
    pos: Vec3,
    owner: i32,
    number: i32,
}

#[repr(C)]
struct CreatedArgs {
    attacker: i32,
    weapon: i32,
    target: i32,
    number: i32,
    pos: Vec3,
    owner: i32,
}

// The plain build has no call of it, so its module doesn't import it.
#[link(wasm_import_module = "hooks")]
unsafe extern "C" {
    #[link_name = "Raise"]
    fn hooks_raise(hook: u32, args: *const core::ffi::c_void, count: i32, answers: *mut i32) -> i32;
}

/// Raises a hook of one item, and gives its answer. `engine` is the engine's own, which stands when no mod has another.
fn ask<T>(hook: u32, args: &T, engine: i32) -> i32 {
    let mut answer = engine;
    // SAFETY: the engine reads the arguments of one item, and writes its one answer, within the call.
    unsafe { hooks_raise(hook, (&raw const *args).cast(), 1, &mut answer) };
    answer
}

/// Raises a hook that has no answer.
fn tell<T>(hook: u32, args: &T) {
    // SAFETY: as in `ask`, without the answer.
    unsafe { hooks_raise(hook, (&raw const *args).cast(), 1, core::ptr::null_mut()) };
}

#[cfg(feature = "mods")]
mod words {
    use crate::block::weapon_number;
    use btm_abi::{hook_wanted, Unit, WeaponDef, Word};

    #[no_mangle]
    pub static g_modRegion: Word = Word::new(0);
    #[no_mangle]
    pub static g_hookWords: Word = Word::new(0);

    pub fn wants_weapon(hook: u32, weapon: WeaponDef) -> bool {
        // SAFETY: the engine sets `g_hookWords` to the hook words.
        unsafe { hook_wanted(&g_hookWords, hook, weapon_number(weapon), 256) }
    }

    pub fn wants_unit_type(hook: u32, unit: Unit) -> bool {
        // SAFETY: as in `wants_weapon`.
        unsafe { hook_wanted(&g_hookWords, hook, unit.def_index().get() as i32, 65536) }
    }
}

#[cfg(not(feature = "mods"))]
mod words {
    use btm_abi::{Unit, WeaponDef};

    #[inline(always)]
    pub fn wants_weapon(_hook: u32, _weapon: WeaponDef) -> bool {
        false
    }

    #[inline(always)]
    pub fn wants_unit_type(_hook: u32, _unit: Unit) -> bool {
        false
    }
}

#[cfg(feature = "mods")]
pub use words::g_modRegion;

fn slot_args(gun: Gun, target: Option<Unit>) -> SlotArgs {
    SlotArgs { unit: unit_number(Some(gun.unit)), slot: gun.index as i32, weapon: weapon_number(gun.weapon), target: unit_number(target) }
}

/// Whether a slot that is ready to fire keeps its target (`CanTarget`, unless a player's order gave it) and may act (`CanFire`).
pub fn may_act(gun: Gun, target_pos: &Vec3) -> bool {
    let Gun { unit, index, slot, weapon } = gun;
    if slot.reload().get() != 0 {
        return true;
    }
    let is_released = has_flag(slot, slot_flags::RELEASED);
    let (asks_target, asks_fire) = (wants_weapon(hook::CAN_TARGET, weapon), wants_weapon(hook::CAN_FIRE, weapon));
    if !asks_target && !asks_fire {
        return true;
    }
    let target = target_unit(unit, index);
    let args = slot_args(gun, target);
    let is_free = is_released && !order_aims(unit, index, target);
    if asks_target && args.target >= 0 && (is_free || is_own_attack(unit, target)) && ask(hook::CAN_TARGET, &args, 1) == 0 {
        clear_flag(slot, slot_flags::AIMING);
        // the target an order gave stays until orders ends that order, later in the unit's update
        if is_free {
            Effect::ClearTarget { unit, weapon: index }.publish();
        }
        return false;
    }
    if asks_fire && ask(hook::CAN_FIRE, &args, 1) == 0 {
        clear_flag(slot, slot_flags::AIMING);
        // an attack order waits for this to follow its target
        if !reaches_position(unit, unit.pos().get(), *target_pos, index) {
            Effect::OutOfReach(unit).publish();
        }
        return false;
    }
    true
}

/// Whether the unit's current order aims slot `index` at the target: `Attack_Chase` leaves slot 1 released even when it is the one it aims.
fn order_aims(unit: Unit, index: u32, target: Option<Unit>) -> bool {
    const ATTACK_CHASE: u8 = 6;
    follow(unit.list().get()).is_some_and(|order| {
        order.kind().get() == ATTACK_CHASE
            && order.ticks().get() == index as i32
            && order.target().get().offset() == reference_or_null(target).offset()
    })
}

/// Whether the unit gave itself the order that names the target, the first in its list that does: a landing may be in front of it.
fn is_own_attack(unit: Unit, target: Option<Unit>) -> bool {
    /// The mark that orders sets in `flags_42` on an attack order the unit gave itself.
    const OWN_ATTACK: u32 = 0x200_0000;
    let target = reference_or_null(target).offset();
    let mut next = follow(unit.list().get());
    while let Some(order) = next {
        if order.target().get().offset() == target {
            return order.flags_42().get() & OWN_ATTACK != 0;
        }
        next = follow(order.next().get());
    }
    false
}

/// The damage a unit takes, of which `engine` is left after its armour. A fatal one, as for the armour's level, isn't asked about.
pub fn damage_amount(unit: Unit, attacker: Option<Unit>, amount: i32, engine: i32, kind: i32) -> i32 {
    if amount >= FATAL || !is_living(unit) || !wants_unit_type(hook::DAMAGE_AMOUNT, unit) {
        return engine;
    }
    let args = DamageAmountArgs {
        unit: unit_number(Some(unit)),
        unit_type: unit.def_index().get() as i32,
        attacker: unit_number(attacker),
        kind,
    };
    let answer = ask(hook::DAMAGE_AMOUNT, &args, engine);
    if answer == engine { engine } else { answer.clamp(0, FATAL - 1) }
}

pub fn damaged(unit: Unit, attacker: Option<Unit>, amount: i32, kind: i32) {
    if wants_unit_type(hook::UNIT_DAMAGED, unit) {
        let args = DamagedArgs {
            unit: unit_number(Some(unit)),
            unit_type: unit.def_index().get() as i32,
            amount,
            attacker: unit_number(attacker),
            kind,
        };
        tell(hook::UNIT_DAMAGED, &args);
    }
}

pub fn fired(gun: Gun, target: Option<Unit>) {
    if wants_weapon(hook::WEAPON_FIRED, gun.weapon) {
        tell(hook::WEAPON_FIRED, &slot_args(gun, target));
    }
}

/// Whether a water weapon reaches a target above the water, which the engine refuses.
pub fn reaches_out_of_water(unit: Unit, index: u32, weapon: WeaponDef, target: Unit) -> bool {
    wants_weapon(hook::CAN_REACH_OUT_OF_WATER, weapon)
        && ask(hook::CAN_REACH_OUT_OF_WATER, &slot_args(Gun { unit, index, slot: unit.weapon(index), weapon }, Some(target)), 2) != 0
}

/// Whether a water weapon's projectile keeps its engine above the water, where it falls without a mod.
pub fn leaves_water(shot: Projectile, weapon: WeaponDef) -> bool {
    if !wants_weapon(hook::PROJECTILE_LEAVES_WATER, weapon) {
        return false;
    }
    let args = LeavesWaterArgs {
        attacker: unit_number(follow(shot.attacker().get())),
        weapon: weapon_number(weapon),
        target: unit_number(follow(shot.target_unit().get())),
    };
    ask(hook::PROJECTILE_LEAVES_WATER, &args, 2) != 0
}

/// Whether a projectile goes off (`ProjectileHit`).
pub fn goes_off(shot: Projectile, cause: Cause) -> bool {
    let weapon = known(shot.weapon().get());
    if !wants_weapon(hook::PROJECTILE_HIT, weapon) {
        return true;
    }
    let args = HitArgs {
        attacker: unit_number(follow(shot.attacker().get())),
        weapon: weapon_number(weapon),
        hit: unit_number(cause.unit()),
        cause: cause.number(),
        pos: shot.pos().get().map(whole),
        owner: shot.owner().get() as i32,
        number: numbers::of(shot),
    };
    ask(hook::PROJECTILE_HIT, &args, 1) != 0
}

/// Ends a projectile at the ground or its time: it goes off, or is gone without that. One that outlives its detonation stays.
pub fn end(shot: Projectile, cause: Cause) {
    if goes_off(shot, cause) {
        detonate(shot, None);
    } else if !weapon_has(known(shot.weapon().get()), weapon_flags::NO_EXPLODE) {
        projectile::end(shot);
    }
}

/// The numbers by which mods know projectiles.
#[cfg(feature = "mods")]
mod numbers {
    use crate::projectile::{index_of, CAPACITY};
    use btm_abi::{Projectile, Static};

    struct Numbers {
        last: i32,
        /// By the entries of the projectile table.
        given: [i32; CAPACITY as usize],
    }

    static NUMBERS: Static<Numbers> = Static::new(Numbers { last: 0, given: [0; CAPACITY as usize] });

    fn with_numbers<T>(access: impl FnOnce(&mut Numbers) -> T) -> T {
        // SAFETY: the reference ends with `access`, which starts no other and calls no import.
        access(unsafe { NUMBERS.borrow() })
    }

    pub fn of(shot: Projectile) -> i32 {
        let index = index_of(shot) as usize;
        with_numbers(|numbers| numbers.given[index])
    }

    pub fn set(shot: Projectile, number: i32) {
        let index = index_of(shot) as usize;
        with_numbers(|numbers| numbers.given[index] = number);
    }

    /// The next number, from 1 on.
    pub fn next() -> i32 {
        with_numbers(|numbers| {
            numbers.last = numbers.last.wrapping_add(1).max(1);
            numbers.last
        })
    }

    pub fn restart() {
        with_numbers(|numbers| numbers.last = 0);
    }
}

#[cfg(not(feature = "mods"))]
mod numbers {
    use btm_abi::Projectile;

    #[inline(always)]
    pub fn of(_shot: Projectile) -> i32 {
        0
    }

    #[inline(always)]
    pub fn set(_shot: Projectile, _number: i32) {}

    #[inline(always)]
    pub fn next() -> i32 {
        0
    }

    #[inline(always)]
    pub fn restart() {}
}

/// Empties the projectile table, for a match that is being loaded: its first projectile has the number 1, whatever this module played
/// before.
pub fn no_projectiles() {
    game().projectile_count().set(0);
    numbers::restart();
}

/// Gives an entry, just allocated, the next number.
pub fn numbered(shot: Projectile) {
    numbers::set(shot, numbers::next());
}

/// Moves an entry down, with its number.
pub fn move_down(from: Projectile, to: Projectile) {
    copy_entry(from, to);
    numbers::set(to, numbers::of(from));
}

/// Tells of a projectile that has all it starts with (`ProjectileCreated`). An entry that only fires a burst isn't one.
pub fn created(shot: Projectile) {
    let weapon = known(shot.weapon().get());
    if fires_burst(shot) || !wants_weapon(hook::PROJECTILE_CREATED, weapon) {
        return;
    }
    let args = CreatedArgs {
        attacker: unit_number(follow(shot.attacker().get())),
        weapon: weapon_number(weapon),
        target: unit_number(follow(shot.target_unit().get())),
        number: numbers::of(shot),
        pos: shot.pos().get().map(whole),
        owner: shot.owner().get() as i32,
    };
    tell(hook::PROJECTILE_CREATED, &args);
}

/// The projectile with this number, or `None` for one that isn't in flight.
fn projectile(number: i32) -> Option<Projectile> {
    entries().find(|&shot| numbers::of(shot) == number && !is_dead(shot) && !fires_burst(shot))
}

/// The unit with this number, or `None` for one that isn't alive.
fn living(number: i32) -> Option<Unit> {
    if !(0..game().pool_count().get() as i32).contains(&number) {
        return None;
    }
    Some(unit_at(number as u32)).filter(|&unit| unit_has(unit, unit_flags::ALIVE))
}

record! {
    struct SetProjectile: 64 {
        number: i32 = 8,
        /// Which of the rest to set: the bits of `parts`.
        parts: u32 = 12,
        pos: Vec3 = 16,
        velocity: Vec3 = 28,
        target_unit: i32 = 40,
        target: Vec3 = 44,
        ticks_left: i32 = 56,
        owner: i32 = 60,
    }

    struct EndProjectile: 16 {
        number: i32 = 8,
        goes_off: i32 = 12,
    }
}

mod parts {
    pub const POS: u32 = 1;
    pub const VELOCITY: u32 = 1 << 1;
    pub const TARGET_UNIT: u32 = 1 << 2;
    pub const TARGET: u32 = 1 << 3;
    pub const TICKS_LEFT: u32 = 1 << 4;
    pub const OWNER: u32 = 1 << 5;
    pub const ALL: u32 = (1 << 6) - 1;
}

/// The events that only a build for mods takes: `WEAPONS_SET_PROJECTILE` and `WEAPONS_END_PROJECTILE`.
pub fn apply(event: Header, size: i32) -> bool {
    if !cfg!(feature = "mods") {
        return false;
    }
    let is_done = match event.kind().get() {
        65537 => event.payload(size).and_then(set_projectile),
        65538 => event.payload(size).and_then(end_projectile),
        _ => None,
    };
    is_done.is_some()
}

/// Sets the parts of a projectile that the event names, or nothing when one of them is wrong.
fn set_projectile(event: SetProjectile) -> Option<()> {
    /// The most ticks a projectile can be given.
    const MOST_TICKS: i32 = 1 << 20;
    /// The speed is an `int`.
    const TOO_FAST: f64 = 2147483648.0;
    let shot = projectile(event.number().get())?;
    let parts = event.parts().get();
    let sets = |part: u32| parts & part != 0;
    let (pos, velocity, ticks_left) = (event.pos().get(), event.velocity().get(), event.ticks_left().get());
    let speed = length(velocity);
    let (target, owner) = (living(event.target_unit().get()), living(event.owner().get()));
    let is_wrong = parts == 0
        || parts > parts::ALL
        || sets(parts::VELOCITY) && speed >= TOO_FAST
        || sets(parts::TARGET_UNIT) && target.is_none() && event.target_unit().get() != -1
        || sets(parts::TICKS_LEFT) && !(0..=MOST_TICKS).contains(&ticks_left)
        || sets(parts::OWNER) && owner.is_none() && event.owner().get() != -1;
    if is_wrong {
        return None;
    }
    if sets(parts::POS) {
        // a beam is drawn from its start, which comes along
        let moved = minus(pos, shot.pos().get());
        move_by(shot.start(), moved);
        shot.pos().set(pos);
    }
    if sets(parts::VELOCITY) {
        let [x, y, z] = velocity;
        shot.direction().set(velocity);
        shot.speed().set(truncate(speed));
        shot.pitch().set(heading(y, truncate(distance(x, z))) as i16);
        // straight up or down it keeps its heading
        if x != 0 || z != 0 {
            shot.heading().set(heading(x.wrapping_neg(), z.wrapping_neg()) as u16);
        }
    }
    if sets(parts::TARGET_UNIT) {
        shot.target_unit().set(reference_or_null(target));
        shot.intercepted().set(BlockRef::new(0));
    }
    if sets(parts::TARGET) {
        shot.target().set(event.target().get());
    }
    if sets(parts::TICKS_LEFT) {
        shot.time().set(ticks().wrapping_add(ticks_left));
    }
    if sets(parts::OWNER) {
        shot.attacker().set(reference_or_null(owner));
        shot.owner().set(owner.map_or(NO_OWNER, |unit| unit.player_index().get()));
    }
    Some(())
}

/// Ends a projectile, with what it does when it goes off or without.
fn end_projectile(event: EndProjectile) -> Option<()> {
    let shot = projectile(event.number().get())?;
    match event.goes_off().get() {
        0 => (),
        1 => detonate(shot, None),
        _ => return None,
    }
    if !is_dead(shot) {
        projectile::end(shot);
    }
    compact();
    Some(())
}

/// The weapon that a dying unit sets off. For a mod, `selection` from 2 on is a weapon's number plus 2.
pub fn death_weapon(def: UnitDef, selection: i32) -> Option<WeaponDef> {
    if cfg!(feature = "mods") {
        if let Some(number) = selection.checked_sub(2).and_then(|number| u8::try_from(number).ok()) {
            return Some(game().weapon(number));
        }
    }
    follow(if selection != 0 { def.self_destruct_as() } else { def.explode_as() }.get())
}

/// What a veteran level is used for.
#[derive(Clone, Copy)]
enum Usage {
    Damage,
    Armour,
    Reload,
    Accuracy,
}

/// The unit's veteran level for a use, 0 to `most`.
fn level(unit: Unit, usage: Usage, engine: i32, most: i32) -> i32 {
    if !wants_unit_type(hook::VETERANCY_LEVEL, unit) {
        return engine;
    }
    let args = VeterancyArgs { unit: unit_number(Some(unit)), usage: usage as i32, unit_type: unit.def_index().get() as i32 };
    ask(hook::VETERANCY_LEVEL, &args, engine).clamp(0, most)
}

/// The level is held to a damage that stays below 30000 when the game's option doubles it: a larger one skips the armour, and one past
/// 32767 wraps the health.
pub fn damage_level(unit: Unit, amount: i32) -> i32 {
    const MOST: i32 = 1000;
    let engine = veteran_level(unit.kill_count().get());
    if !cfg!(feature = "mods") {
        return engine;
    }
    let most = if amount > 0 { ((FATAL / 2 - 1) * 100 / amount - 100) / 6 } else { MOST };
    level(unit, Usage::Damage, engine, MOST).min(most.max(engine))
}

/// A fatal damage is a death the engine orders, which no level may weaken further.
pub fn armour_level(unit: Unit, amount: i32) -> i32 {
    let engine = veteran_level(unit.kill_count().get());
    if amount < FATAL { level(unit, Usage::Armour, engine, 25) } else { engine }
}

pub fn reload_level(unit: Unit) -> i32 {
    level(unit, Usage::Reload, veteran_level(unit.kill_count().get()), 16)
}

pub fn accuracy_level(unit: Unit) -> i32 {
    level(unit, Usage::Accuracy, unit.kill_count().get() as i32 / 12, 65535)
}
