//! `GetWeaponTargetPos`: where a weapon aims.
use crate::block::{clear_and_publish, fixed, follow, game, sub, unit_by_number, Target};
use crate::hooks;
use crate::import::{self, Vec3};
use crate::sqrt::trunc_sqrt;
use btm_abi::{Unit, WeaponSlot};

const HAS_WEAPON: u8 = 2;
const CRUISE: u32 = 0x0200_0000;

pub fn has_weapon(slot: WeaponSlot) -> bool {
    slot.flags().get() & HAS_WEAPON != 0
}

pub fn target_pos(unit: Unit, weapon: u32) -> Option<Vec3> {
    let slot = unit.weapon(weapon);
    match Target::of(slot)? {
        Target::Ground { x, z } => Some(ground_pos(x, z)),
        Target::Unit(number) => {
            let target = unit_by_number(number)?;
            if target.def_index().get() == 0 {
                clear_and_publish(unit, weapon);
                return None;
            }
            let mut spot = [0; 3];
            import::sweet_spot(target, &mut spot);
            if let Some(ahead) = lead(unit, slot, target, spot) {
                for (axis, ahead) in spot.iter_mut().zip(ahead) {
                    *axis = axis.wrapping_add(ahead);
                }
            }
            Some(spot)
        }
    }
}

fn ground_pos(x: i16, z: i16) -> Vec3 {
    let mut pos = [fixed(x), 0, fixed(z)];
    let sea = game().sea_level().get() as i32;
    let mut height = import::ground_height(&pos);
    if height > sea {
        // Asked for twice (Q2).
        height = import::ground_height(&pos);
    } else {
        height = sea;
    }
    pos[1] = height << 16;
    pos
}

/// How far ahead of `spot` a weapon aims at a target that moves, when it leads.
fn lead(unit: Unit, slot: WeaponSlot, target: Unit, spot: Vec3) -> Option<Vec3> {
    if !has_weapon(slot) {
        return None;
    }
    let motion = follow(target.motion().get())?;
    if !hooks::is_veteran(unit) {
        return None;
    }
    let weapon = follow(slot.weapon().get())?;
    let speed = weapon.speed().get();
    if weapon.flags().get() & CRUISE != 0 || speed == 0 {
        return None;
    }
    let [dx, dy, dz] = sub(unit.pos().get(), spot).map(|d| d as f64);
    let distance = trunc_sqrt((dx * dx + dy * dy) + dz * dz) as i32;
    let time = (distance as i64 * 65536 / speed as i64) as i32;
    let time = (time as i64 * 0xcccc) >> 16;
    Some(motion.velocity().get().map(|v| ((v as i64 * time) >> 16) as i32))
}
