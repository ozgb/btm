//! The damage rule, and what a weapon does to one unit.
use crate::block::{
    def_flags, follow, game, is_armoured, is_living, known, minus, scaled_by_options, weapon_flags,
    weapon_has, Vec3,
};
use crate::hooks;
use crate::import::{announce_damage, start_script, Effect, Script, SimEvent};
use crate::math::{cosine, heading, quotient, scaled, sine};
use btm_abi::{Array, DamageEntry, Player, Record, Unit, WeaponDef};
use core::cmp::Ordering;

/// The kinds of damage that the rule tells apart.
mod kind {
    pub const WEAPON: i32 = 1;
    pub const PARALYZE: i32 = 2;
    /// Gives health.
    pub const REPAIR: i32 = 10;
    /// No attack: the unit isn't told, nor are the other machines.
    pub const SILENT: i32 = 11;
}

/// The values of `Player.controller`.
mod controller {
    pub const PERSON: u8 = 1;
    pub const COMPUTER: u8 = 2;
    /// Another machine's player.
    pub const REMOTE: u8 = 3;
}

/// A damage from here on is a death that the engine orders, which no armour weakens.
pub const FATAL: i32 = 30000;

/// Whether a player's units take no damage here, since the machine of the player deals it.
pub fn is_remote(player: Player) -> bool {
    player.active().get() != 0 && player.controller().get() == controller::REMOTE
}

fn is_played_here(unit: Unit) -> bool {
    let player = known(unit.player().get());
    player.active().get() != 0 && matches!(player.controller().get(), controller::PERSON | controller::COMPUTER)
}

/// The byte of a direction that the rule keeps.
pub fn heading_byte(direction: i32) -> i32 {
    direction >> 8 & 0xff
}

/// The damage rule: the unit's armour, the application and the announcement.
pub fn damage(unit: Unit, attacker: Option<Unit>, amount: i32, kind: i32, direction: i32) {
    let mut taken = amount;
    if kind != kind::REPAIR {
        if is_armoured(unit) && taken < FATAL {
            let modifier = known(unit.def().get()).damage_modifier().get();
            taken = ((modifier as i64 * taken as i64) >> 16) as i32;
        }
        let level = hooks::armour_level(unit, amount);
        taken = (25 - level).wrapping_mul(taken).wrapping_mul(4) / 100;
        taken = hooks::damage_amount(unit, attacker, amount, taken, kind);
    }
    let heading = heading_byte(direction);
    apply(unit, attacker, taken as u16, kind, heading);
    if kind != kind::SILENT && is_remote(known(unit.player().get())) {
        announce_damage(attacker, unit, taken, kind, heading);
    }
}

/// The rule's application, of the amount after the armour.
pub fn apply(unit: Unit, attacker: Option<Unit>, amount: u16, kind: i32, heading: i32) {
    if !is_living(unit) {
        return;
    }
    let amount = amount as i32;
    let def = known(unit.def().get());
    let max_health = def.max_health().get();
    if kind == kind::REPAIR {
        let health = (unit.health().get() as i32 + amount) as u32;
        Effect::Health { unit, health: health.min(max_health) as i32, dying: false }.publish();
        return;
    }
    hooks::damaged(unit, attacker, amount, kind);
    Effect::MarkDamaged(unit).publish();
    if kind != kind::SILENT {
        Effect::Attacked { unit, attacker, amount }.publish();
    }
    Effect::DamageRecord { unit, kind, attacker }.publish();
    if let Some(attacker) = attacker {
        let here = game().local_player().get();
        let (attacker, victim) = (attacker.player_index().get(), unit.player_index().get());
        if attacker == here || victim == here {
            SimEvent::CdActivity { attacker, victim }.record();
        }
    }
    if kind == kind::PARALYZE {
        if is_living(unit) && is_played_here(unit) && def.flags1().get() & def_flags::NOT_PARALYZED == 0 {
            Effect::Paralyze { unit, amount }.publish();
        }
        return;
    }
    let mut health = (unit.health().get() as i32 - amount) as i16 as i32;
    if health <= 0 {
        if is_played_here(unit) {
            Effect::Health { unit, health, dying: true }.publish();
            return;
        }
        health = 0;
    }
    Effect::Health { unit, health, dying: false }.publish();
    if kind == kind::WEAPON {
        const PUSH: i32 = 400;
        let angle = heading << 8;
        start_script(unit, Script::HitByWeapon, None, &[cosine(angle, PUSH), sine(angle, PUSH)]);
        let percent = quotient((health as u32).wrapping_mul(100), max_health).min(100);
        start_script(unit, Script::TakeDamage, None, &[percent as i32]);
    }
}

/// A weapon's damage to one unit, of which `scale` is the share its distance leaves. Gives the amount before the unit's armour.
pub fn damage_by_weapon(weapon: WeaponDef, pos: &Vec3, attacker: Option<Unit>, unit: Unit, scale: f32) -> i32 {
    let base = damage_to_type(weapon, unit).unwrap_or(weapon.damage().get() as i32);
    let mut amount = scaled(base, scale);
    if let Some(attacker) = attacker {
        let level = hooks::damage_level(attacker, amount);
        amount = (level * 6 + 100).wrapping_mul(amount) / 100;
    }
    amount = scaled_by_options(amount);
    let kind = if weapon_has(weapon, weapon_flags::PARALYZER) { kind::PARALYZE } else { kind::WEAPON };
    let gap = minus(*pos, unit.pos().get());
    let direction = heading(gap[0], gap[2]).wrapping_sub(unit.heading().get() as i32);
    damage(unit, attacker, amount, kind, direction);
    amount
}

/// What the weapon's damage table has for units of this one's type.
fn damage_to_type(weapon: WeaponDef, unit: Unit) -> Option<i32> {
    /// More than this is no table.
    const MOST: u32 = 65536;
    let table = follow(weapon.table().get())?;
    let first = table.first().get();
    let count = table.last().get().offset().wrapping_sub(first.offset()) / DamageEntry::SIZE;
    if count > MOST {
        return None;
    }
    let name = known(unit.def().get()).unit_name().addr();
    let entries = crate::block::table(first);
    (0..count)
        .map(|index| entries.nth(index))
        .map(|entry| (entry, compare_texts(entry.name().get().addr(), name)))
        .find(|(_, order)| order.is_ge())
        .and_then(|(entry, order)| order.is_eq().then(|| entry.value().get()))
}

/// Compares two texts that a NUL ends, without regard to case.
fn compare_texts(a: u32, b: u32) -> Ordering {
    /// Longer texts are the same.
    const LONGEST: u32 = 4096;
    // SAFETY: the texts are in the linear memory up to their ends, where the walk stops.
    let (a, b) = unsafe { (Array::<u8>::at(a), Array::<u8>::at(b)) };
    for index in 0..LONGEST {
        let (x, y) = (a.nth(index).get().to_ascii_lowercase(), b.nth(index).get().to_ascii_lowercase());
        if x != y {
            return x.cmp(&y);
        }
        if x == 0 {
            break;
        }
    }
    Ordering::Equal
}
