//! A tick of a unit's weapon slots: their aim, and the shots of the four kinds of weapon.
use crate::block::{
    follow, game, is_network_game, known, minus, reference, reference_or_null, slot_flags, ticks, unit_flags, unit_has, unit_number,
    weapon_flags, Vec3,
};
use crate::hooks;
use crate::import::{
    aim_position, announce_aim, announce_shot, pay_for_shot, query_piece, random_int, start_script, target_position, target_unit, Effect,
    Script, SimEvent,
};
use crate::math::{against, cosine, distance, elevation, elevation_at, ground_length, heading, launch_angle, quotient, sine, truncate};
use crate::projectile::{allocate, muzzle, set_direction, start};
use crate::reach::{reaches_position, targetable_projectile};
use btm_abi::{BlockRef, Projectile, Unit, WeaponDef, WeaponSlot};

/// A slot of a unit, with its weapon.
#[derive(Clone, Copy)]
pub struct Gun {
    pub unit: Unit,
    pub index: u32,
    pub slot: WeaponSlot,
    pub weapon: WeaponDef,
}

/// The angles at which a turret hits a target, from the unit's heading, and where it aims from.
struct Aim {
    from: Vec3,
    heading: i32,
    pitch: i32,
}

pub fn has_flag(slot: WeaponSlot, flag: u8) -> bool {
    slot.flags().get() & flag != 0
}

pub fn set_flag(slot: WeaponSlot, flag: u8) {
    slot.flags().update(|flags| flags | flag);
}

pub fn clear_flag(slot: WeaponSlot, flag: u8) {
    slot.flags().update(|flags| flags & !flag);
}

pub fn update_slots(unit: Unit) {
    for index in 0..3 {
        update_slot(unit, index);
    }
}

fn update_slot(unit: Unit, index: u32) {
    let slot = unit.weapon(index);
    if !has_flag(slot, slot_flags::HAS_WEAPON) {
        return;
    }
    slot.reload().update(|ticks| ticks.saturating_sub(1));
    let Some(target_pos) = target_position(unit, index) else {
        clear_flag(slot, slot_flags::AIMING);
        return;
    };
    let Some(weapon) = follow(slot.weapon().get()) else { return };
    let gun = Gun { unit, index, slot, weapon };
    if weapon.fire().get() == 0 || !hooks::may_act(gun, &target_pos) {
        return;
    }
    let is_stockpiled = gun.has(weapon_flags::STOCKPILE);
    if gun.has(weapon_flags::TURRET) {
        if !has_flag(slot, slot_flags::AIMING) {
            if let Some(aim) = gun.aim(target_pos) {
                slot.fire_pitch().set(aim.pitch as i16);
                slot.fire_heading().set(aim.heading as i16);
                gun.start_aiming(aim.heading, aim.pitch);
            }
        }
    } else if gun.has(weapon_flags::VERTICAL_LAUNCH)
        && (!is_stockpiled || slot.stockpile().get() != 0)
        && !has_flag(slot, slot_flags::AIMING)
    {
        gun.start_aiming(0, 0);
    }
    if slot.reload().get() > 0 {
        return;
    }
    if !reaches_position(unit, unit.pos().get(), target_pos, index) {
        Effect::OutOfReach(unit).publish();
        return;
    }
    if !gun.is_affordable() {
        return;
    }
    let target = target_unit(unit, index);
    let has_fired = if gun.has(weapon_flags::TURRET) {
        gun.fire_turret(target, &target_pos)
    } else if gun.has(weapon_flags::VERTICAL_LAUNCH) {
        gun.launch(target, &target_pos)
    } else if gun.has(weapon_flags::LINE_OF_SIGHT | weapon_flags::SELF_PROPELLED) {
        gun.fire_ahead(target, &target_pos)
    } else {
        gun.has(weapon_flags::DROPPED) && gun.drop(target, &target_pos)
    };
    if !has_fired {
        return;
    }
    hooks::fired(gun, target);
    if is_stockpiled {
        slot.stockpile().update(|stockpile| stockpile.wrapping_sub(1));
        SimEvent::BuildMenuUpdate { unit: unit_number(Some(unit)) }.record();
    } else {
        slot.reload().set(gun.reload_time());
    }
    if gun.has(weapon_flags::COMMAND_FIRE) {
        Effect::CommandShotFired(unit).publish();
    } else {
        Effect::ShotFired(unit).publish();
    }
    if !is_stockpiled {
        pay_for_shot(unit, weapon);
    }
}

impl Gun {
    fn has(self, flags: u32) -> bool {
        self.weapon.flags().get() & flags != 0
    }

    fn is_affordable(self) -> bool {
        if self.has(weapon_flags::STOCKPILE) {
            return self.slot.stockpile().get() != 0;
        }
        let player = known(self.unit.player().get());
        player.energy().get() >= self.weapon.energy_per_shot().get() && player.metal().get() >= self.weapon.metal_per_shot().get()
    }

    /// The ticks to the next shot: fewer for a veteran, more for a damaged unit.
    fn reload_time(self) -> u16 {
        let max_health = known(self.unit.def().get()).max_health().get();
        let share = quotient((self.unit.health().get() as u32).wrapping_mul(20), max_health) as i32;
        let percent = 100 - hooks::reload_level(self.unit) * 6;
        let time = percent.wrapping_mul(self.weapon.reload_time().get() as i32) / 100;
        (time.wrapping_mul(120 - share) / 100) as u16
    }

    /// How a turret aims at a position, or `None` when it can't.
    fn aim(self, target: Vec3) -> Option<Aim> {
        if !self.has(weapon_flags::BALLISTIC | weapon_flags::LINE_OF_SIGHT) {
            return None;
        }
        let from = aim_position(self.unit, self.index);
        let gap = minus(from, target);
        let heading = heading(gap[0], gap[2]).wrapping_sub(self.unit.heading().get() as i32);
        let pitch = if self.has(weapon_flags::BALLISTIC) {
            launch_angle(gap, self.weapon.speed().get(), self.weapon.pitch().get())?
        } else {
            elevation(gap)
        };
        Some(Aim { from, heading, pitch })
    }

    /// Starts the aim script, which sets the slot's `aim_done` when the weapon points there.
    fn start_aiming(self, heading: i32, pitch: i32) {
        let (heading, pitch) = (heading & 0xffff, pitch & 0xffff);
        self.slot.aim_done().set(0);
        start_script(self.unit, Script::Aim(self.index), Some(self.slot), &[heading, pitch]);
        announce_aim(self.unit, self.index, heading, pitch);
        set_flag(self.slot, slot_flags::AIMING);
    }

    /// The end of an aim, with a shot.
    fn finish_aiming(self) {
        self.slot.aim_done().set(0);
        clear_flag(self.slot, slot_flags::AIMING);
    }

    /// Whether the slot's angles are near enough to these ones.
    fn is_aimed(self, heading: i32, pitch: i32) -> bool {
        let (heading_tolerance, pitch_tolerance) = match (self.weapon.tolerance().get(), self.weapon.pitch_tolerance().get()) {
            (0, _) if unit_has(self.unit, unit_flags::LOOSE_AIM) => (2000, 2000),
            (0, _) => (150, 150),
            (tolerance, 0) => (tolerance, tolerance),
            tolerances => tolerances,
        };
        let is_near = |angle: i16, wanted: i32, tolerance: u16| angle.wrapping_sub(wanted as i16).unsigned_abs() <= tolerance;
        is_near(self.slot.fire_heading().get(), heading, heading_tolerance) && is_near(self.slot.fire_pitch().get(), pitch, pitch_tolerance)
    }

    /// Points the slot from its muzzle at a position.
    fn point_at(self, muzzle: Vec3, target: Vec3) {
        let gap = minus(muzzle, target);
        self.slot.fire_heading().set(heading(gap[0], gap[2]) as i16);
        self.slot.fire_pitch().set(elevation(gap) as i16);
    }

    fn muzzle(self) -> Vec3 {
        muzzle(self.unit, query_piece(self.unit, self.index))
    }

    fn announce(self, target: Option<Unit>, from: &Vec3, to: &Vec3) {
        if is_network_game() {
            announce_shot(self.unit, self.slot, target, from, to);
        }
    }

    /// A turret's shot, once its aim script is done.
    fn fire_turret(self, target: Option<Unit>, target_pos: &Vec3) -> bool {
        let (unit, slot) = (self.unit, self.slot);
        if !has_flag(slot, slot_flags::AIMING) || slot.aim_done().get() == 0 {
            return false;
        }
        let Some(aim) = self.aim(*target_pos) else {
            clear_flag(slot, slot_flags::AIMING);
            Effect::OutOfReach(unit).publish();
            return false;
        };
        if !self.is_aimed(aim.heading, aim.pitch) {
            clear_flag(slot, slot_flags::AIMING);
            return false;
        }
        let muzzle = self.muzzle();
        slot.fire_heading().update(|heading| heading.wrapping_add(unit.heading().get()));
        let range = self.inaccuracy();
        if range != 0 {
            let miss = || (random_int(range) - (range >> 1)) as i16;
            slot.fire_heading().update(|heading| heading.wrapping_add(miss()));
            slot.fire_pitch().update(|pitch| pitch.wrapping_add(miss()));
        }
        let made = if self.has(weapon_flags::LINE_OF_SIGHT | weapon_flags::SELF_PROPELLED) {
            self.make_straight(&muzzle, target_pos, target)
        } else {
            self.has(weapon_flags::BALLISTIC) && self.make_ballistic(&muzzle, aim.from, target)
        };
        if made {
            self.finish_aiming();
            self.announce(target, &muzzle, target_pos);
        }
        made
    }

    /// The range of the angles that a shot of a turret can be off by: more for a damaged unit, less for a veteran.
    fn inaccuracy(self) -> i32 {
        let max_health = known(self.unit.def().get()).max_health().get();
        let health = quotient((self.unit.health().get() as u32) << 11, max_health) as i32;
        let range = (self.weapon.accuracy().get() as i32).wrapping_sub(health).wrapping_add(0x800) as u16 as i32;
        match hooks::accuracy_level(self.unit) {
            level if level > 1 => range / level,
            _ => range,
        }
    }

    /// A vertical launch, once the aim script is done.
    fn launch(self, target: Option<Unit>, target_pos: &Vec3) -> bool {
        if self.slot.aim_done().get() == 0 {
            return false;
        }
        let muzzle = self.muzzle();
        self.point_at(muzzle, *target_pos);
        let mut intercepted = None;
        if self.has(weapon_flags::INTERCEPTOR) {
            intercepted = targetable_projectile(self.unit, self.index);
            if intercepted.is_none() {
                return false;
            }
        }
        let has_launched = self.make_vertical(&muzzle, target_pos, target, reference_or_null(intercepted));
        if has_launched {
            self.announce(target, &muzzle, target_pos);
            self.finish_aiming();
        }
        has_launched
    }

    /// A shot of a weapon that points where its unit does.
    fn fire_ahead(self, target: Option<Unit>, target_pos: &Vec3) -> bool {
        let muzzle = self.muzzle();
        self.point_at(muzzle, *target_pos);
        let (heading, pitch) = (self.unit.heading().get() as i32, self.unit.pitch().get() as i32);
        let has_fired = self.is_aimed(heading, pitch) && self.make_straight(&muzzle, target_pos, target);
        if has_fired {
            self.announce(target, &self.unit.pos().get(), target_pos);
        }
        has_fired
    }

    /// Drops a bomb, with the speed of its unit.
    fn drop(self, target: Option<Unit>, target_pos: &Vec3) -> bool {
        let muzzle = self.muzzle();
        let Some(shot) = allocate() else { return false };
        start(shot, self.weapon, &muzzle, None, Some(self.unit));
        let heading = self.unit.heading().get();
        shot.heading().set(heading as u16);
        shot.speed().set(0);
        let speed = follow(self.unit.motion().get()).map_or(0, |motion| motion.speed().get());
        let (x, z) = against(heading as i32, speed);
        shot.direction().set([x, 0, z]);
        self.announce(target, &muzzle, target_pos);
        hooks::created(shot);
        true
    }

    /// The projectile that flies straight from the muzzle, or with an engine.
    fn make_straight(self, muzzle: &Vec3, target_pos: &Vec3, target: Option<Unit>) -> bool {
        let Some(shot) = allocate() else { return false };
        start(shot, self.weapon, muzzle, Some(target_pos), Some(self.unit));
        let gap = minus(*muzzle, *target_pos);
        let length = ground_length(gap);
        shot.range().set(length);
        shot.heading().set(heading(gap[0], gap[2]) as u16);
        shot.pitch().set(elevation_at(gap[1], length) as i16);
        shot.speed().set(self.first_speed());
        set_direction(shot, self.first_speed());
        shot.time().set(self.end_time());
        self.finish_shot(shot, muzzle, target);
        true
    }

    /// The projectile that rises from its launcher.
    fn make_vertical(self, muzzle: &Vec3, target_pos: &Vec3, target: Option<Unit>, intercepted: BlockRef<Projectile>) -> bool {
        const UP: i16 = 0x4000;
        let Some(shot) = allocate() else { return false };
        start(shot, self.weapon, muzzle, Some(target_pos), Some(self.unit));
        shot.heading().set(0);
        shot.pitch().set(UP);
        self.slot.aim_done().set(0);
        shot.speed().set(self.first_speed());
        shot.direction().set([0; 3]);
        shot.time().set(self.end_time());
        shot.intercepted().set(intercepted);
        self.finish_shot(shot, muzzle, target);
        true
    }

    /// The shell, which flies at the slot's angles.
    fn make_ballistic(self, muzzle: &Vec3, aimed_from: Vec3, target: Option<Unit>) -> bool {
        let Some(shot) = allocate() else { return false };
        start(shot, self.weapon, muzzle, None, Some(self.unit));
        let (heading, pitch) = (self.slot.fire_heading().get(), self.slot.fire_pitch().get());
        shot.heading().set(heading as u16);
        shot.pitch().set(pitch);
        let speed = self.weapon.speed().get();
        // what the shell falls on its way from where the aim starts to the muzzle
        let ticks_to_muzzle = quotient(self.slot.muzzle_delta_z().get() as u32, speed as u32) as i32;
        let drop = ticks_to_muzzle.wrapping_mul(game().gravity().get());
        let ground_speed = cosine(pitch as i32, speed);
        let (x, z) = against(heading as i32, ground_speed);
        shot.direction().set([x, sine(pitch as i32, speed).wrapping_sub(drop), z]);
        let time = if self.has(weapon_flags::BURN_BLOW) {
            let gap = minus(*muzzle, aimed_from);
            truncate(distance(gap[0], gap[2]) / ground_speed as f64)
        } else {
            self.weapon.lifetime().get() as i32
        };
        shot.time().set(ticks().wrapping_add(time));
        self.finish_shot(shot, muzzle, target);
        true
    }

    /// The speed that a projectile starts with, 0 for one that only accelerates.
    fn first_speed(self) -> i32 {
        match self.weapon.start_speed().get() {
            0 if self.weapon.acceleration().get() == 0 => self.weapon.speed().get(),
            speed => speed,
        }
    }

    /// The tick at which a projectile has flown its weapon's range, or has lived its lifetime.
    fn end_time(self) -> i32 {
        let speed = self.weapon.speed().get();
        let time = if speed != 0 && !self.has(weapon_flags::NO_AUTO_RANGE) {
            quotient((self.weapon.range().get() as u32) << 16, speed as u32) as i32
        } else {
            self.weapon.lifetime().get() as i32
        };
        time.wrapping_add(ticks())
    }

    /// What each kind of shot ends with: its target and burst, the scripts that show it, and its smoke.
    fn finish_shot(self, shot: Projectile, muzzle: &Vec3, target: Option<Unit>) {
        const RECOIL: i32 = 800;
        shot.target_unit().set(reference_or_null(target));
        shot.active().set(self.weapon.burst().get() as i16);
        start_script(self.unit, Script::Fire(self.index), None, &[]);
        let angle = self.slot.fire_heading().get() as i32 - self.unit.heading().get() as i32;
        let (x, z) = against(angle, RECOIL);
        start_script(self.unit, Script::RockUnit, None, &[z, x]);
        if self.has(weapon_flags::START_SMOKE) {
            SimEvent::WeaponSmoke(*muzzle).record();
        }
        hooks::created(shot);
    }
}

/// Fills the unit's slots with its type's weapons.
pub fn set_up_slots(unit: Unit, aim_callback: u32) {
    let def = known(unit.def().get());
    let no_weapon = reference(game().weapon(0));
    let mut longest = 0;
    for index in 0..3 {
        let slot = unit.weapon(index);
        let weapon = def.weapons().item(index as usize).get();
        slot.reload().set(0);
        let has_weapon = !weapon.is_null() && weapon.offset() != no_weapon.offset();
        let kept = slot.flags().get() & slot_flags::OTHERS;
        let own = (index as u8) << slot_flags::INDEX_SHIFT | slot_flags::RELEASED;
        slot.flags().set(kept | own | if has_weapon { slot_flags::HAS_WEAPON } else { 0 });
        slot.weapon().set(weapon);
        slot.aim_callback().set(aim_callback);
        slot.stockpile().set(0);
        let muzzle = muzzle(unit, query_piece(unit, index));
        let aimed_from = aim_position(unit, index);
        slot.muzzle_delta_z().set(truncate(muzzle[2].wrapping_sub(aimed_from[2]) as f64 * 1.25));
        longest = longest.max(follow(weapon).map_or(0, |weapon| weapon.reload_time().get() as i32));
    }
    start_script(unit, Script::SetMaxReloadTime, None, &[longest * 1000 / 30]);
}
