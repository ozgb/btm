//! The events of the inbox (`specs/weapons.md`, "Apply").
use crate::block::{follow, game, is_network_game, known, place_in_pool, pool_unit, slot_flags, unit_at, unit_flags, unit_has, Vec3};
use crate::damage::{apply as apply_damage, damage, heading_byte};
use crate::debris::explode_piece;
use crate::detonate::{damage_area, detonate_weapon, Blast};
use crate::fire::{clear_flag, has_flag, set_flag, set_up_slots};
use crate::hooks;
use crate::import::{send_weapon_fire_at, Effect};
use crate::projectile::{allocate, compact, count, end, entry, fires_burst, start};
use btm_abi::{record, BlockRef, Field, Record, Unit, WeaponDef, WeaponSlot};

record! {
    pub struct Header: 4 {
        kind: i32 = 0,
    }

    /// Any event of a unit.
    struct OfUnit: 8 {
        unit: BlockRef<Unit> = 4,
    }

    struct Damage: 24 {
        unit: BlockRef<Unit> = 4,
        source: BlockRef<Unit> = 8,
        amount: i32 = 12,
        kind: i32 = 16,
        direction: i32 = 20,
    }

    struct Detonate: 12 {
        unit: BlockRef<Unit> = 4,
        /// 0 for the weapon of a death, 1 for that of a self-destruction. The hooks have more.
        selection: i32 = 8,
    }

    struct OfSlot: 12 {
        unit: BlockRef<Unit> = 4,
        weapon: i32 = 8,
    }

    struct AimDone: 16 {
        /// The offset of a slot's `aim_callback`.
        callback: u32 = 8,
        result: i32 = 12,
    }

    struct ExplodePiece: 16 {
        unit: BlockRef<Unit> = 4,
        piece: i32 = 8,
        flags: u32 = 12,
    }

    struct AreaDamage: 24 {
        weapon: i32 = 8,
        pos: Vec3 = 12,
    }

    struct Spawn: 40 {
        weapon: i32 = 8,
        pos: Vec3 = 12,
        velocity: Vec3 = 24,
        announce: i32 = 36,
    }

    struct Stockpiles: 20 {
        unit: BlockRef<Unit> = 4,
        stockpiles: [i32; 3] = 8,
    }
}

impl Header {
    /// The event as the record of its kind, when it is long enough.
    pub fn payload<R: Record>(self, size: i32) -> Option<R> {
        // SAFETY: the engine gives an event of `size` bytes, and the record's are among them.
        (size >= R::SIZE as i32).then(|| unsafe { R::at(self.addr()) })
    }
}

/// The word of the aim callback's class, in the table of class words that the load region starts with.
fn aim_callback_class() -> u32 {
    const CLASS_WORDS: u32 = 0x1010_0000;
    const AIM_CALLBACK: u32 = 48;
    // SAFETY: the engine fills the table before it calls a slot.
    unsafe { Field::at(CLASS_WORDS + 4 * AIM_CALLBACK) }.get()
}

fn weapon_numbered(number: i32) -> Option<WeaponDef> {
    u8::try_from(number).ok().map(|number| game().weapon(number))
}

/// Applies an event. Its outcome is false for one that is unknown, malformed or without effect.
#[inline(always)]
pub fn apply(event: Header, size: i32) -> bool {
    apply_known(event, size).unwrap_or(false)
}

#[inline(always)]
fn apply_known(event: Header, size: i32) -> Option<bool> {
    if size < Header::SIZE as i32 {
        return None;
    }
    match event.kind().get() {
        kind @ (256 | 257) => {
            let event: Damage = event.payload(size)?;
            let unit = pool_unit(event.unit().get())?;
            let source = event.source().get();
            let source = if source.is_null() { None } else { Some(pool_unit(source)?) };
            let (amount, damage_kind, direction) = (event.amount().get(), event.kind().get(), event.direction().get());
            if kind == 256 {
                damage(unit, source, amount, damage_kind, direction);
            } else {
                apply_damage(unit, source, amount as u16, damage_kind, heading_byte(direction));
            }
        }
        258 => {
            let event: Detonate = event.payload(size)?;
            let unit = pool_unit(event.unit().get())?;
            if let Some(weapon) = hooks::death_weapon(known(unit.def().get()), event.selection().get()) {
                detonate_weapon(Blast { weapon, centre: unit.pos().get(), owner: unit.player_index().get(), attacker: None });
            }
        }
        kind @ (259 | 260) => {
            let event: OfSlot = event.payload(size)?;
            set_released(pool_unit(event.unit().get())?, event.weapon().get(), kind == 259)?;
        }
        261 => {
            let event: OfUnit = event.payload(size)?;
            set_up_slots(pool_unit(event.unit().get())?, aim_callback_class());
        }
        262 => {
            let event: OfUnit = event.payload(size)?;
            end_bursts(pool_unit(event.unit().get())?);
        }
        263 => {
            let event: AimDone = event.payload(size)?;
            let slot = slot_called_back(event.callback().get())?;
            if event.result().get() != 0 {
                slot.aim_done().set(1);
            }
        }
        264 => {
            let event: ExplodePiece = event.payload(size)?;
            explode_piece(pool_unit(event.unit().get())?, event.piece().get(), event.flags().get());
        }
        265 => {
            let event: AreaDamage = event.payload(size)?;
            let weapon = weapon_numbered(event.weapon().get())?;
            damage_area(Blast { weapon, centre: event.pos().get(), owner: 0, attacker: None }, BlockRef::new(0));
        }
        266 => spawn(event.payload(size)?)?,
        267 => {
            let event: Stockpiles = event.payload(size)?;
            let unit = pool_unit(event.unit().get())?;
            for index in 0..3 {
                let slot = unit.weapon(index);
                if has_flag(slot, slot_flags::HAS_WEAPON) {
                    slot.stockpile().set(event.stockpiles().item(index as usize).get() as u8);
                }
            }
        }
        269 => {
            let event: OfSlot = event.payload(size)?;
            let unit = pool_unit(event.unit().get())?;
            let index = u32::try_from(event.weapon().get()).ok().filter(|&index| index < 3)?;
            unit.weapon(index).stockpile().update(|stockpile| stockpile.wrapping_add(1));
        }
        _ => return Some(hooks::apply(event, size)),
    }
    Some(true)
}

/// Releases a slot from its orders or gives it to them: the slot `weapon`, or all three for 3.
#[inline(always)]
fn set_released(unit: Unit, weapon: i32, released: bool) -> Option<()> {
    let slots = match u32::try_from(weapon).ok()? {
        3 => 0..3,
        weapon if weapon < 3 => weapon..weapon + 1,
        _ => return None,
    };
    for index in slots {
        let slot = unit.weapon(index);
        if !has_flag(slot, slot_flags::HAS_WEAPON) || has_flag(slot, slot_flags::RELEASED) == released {
            continue;
        }
        if released {
            set_flag(slot, slot_flags::RELEASED);
        } else {
            clear_flag(slot, slot_flags::RELEASED);
        }
        Effect::ClearTarget { unit, weapon: index }.publish();
    }
    Some(())
}

/// Ends the unit's bursts, each of which moves the entries after it down at once: the one that takes its place isn't looked at.
fn end_bursts(unit: Unit) {
    let mut index = 0;
    while index < count() {
        let shot = entry(index);
        if fires_burst(shot) && follow(shot.attacker().get()).is_some_and(|attacker| attacker.addr() == unit.addr()) {
            end(shot);
            compact();
        }
        index += 1;
    }
}

/// The slot of a living unit whose `aim_callback` is at this offset.
#[inline(always)]
fn slot_called_back(callback: u32) -> Option<WeaponSlot> {
    /// The offset of the first one in a unit.
    const FIRST: u32 = 8;
    let (index, offset) = place_in_pool(callback)?;
    let slot = offset.checked_sub(FIRST).filter(|distance| distance.is_multiple_of(WeaponSlot::SIZE))? / WeaponSlot::SIZE;
    let unit = unit_at(index);
    (callback != 0 && slot < 3 && unit_has(unit, unit_flags::ALIVE)).then(|| unit.weapon(slot))
}

/// Starts a projectile that no unit fired.
fn spawn(event: Spawn) -> Option<()> {
    let number = event.weapon().get();
    let weapon = weapon_numbered(number)?;
    let shot = allocate()?;
    start(shot, weapon, &event.pos().get(), None, None);
    shot.direction().set(event.velocity().get());
    if event.announce().get() != 0 && is_network_game() {
        send_weapon_fire_at(number, &shot.pos().get(), &shot.direction().get());
    }
    hooks::created(shot);
    Some(())
}
