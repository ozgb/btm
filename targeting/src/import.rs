//! The imports of the manifest entry.
use btm_abi::{BlockRef, Unit};

pub type Vec3 = [i32; 3];

#[link(wasm_import_module = "map")]
unsafe extern "C" {
    #[link_name = "GetGroundHeight"]
    pub safe fn ground_height(pos: &Vec3) -> i32;
}

#[link(wasm_import_module = "scripts")]
unsafe extern "C" {
    #[link_name = "GetSweetSpot"]
    pub safe fn sweet_spot(unit: Unit, out: &mut Vec3);
}

#[link(wasm_import_module = "weapons")]
unsafe extern "C" {
    #[link_name = "GetWeaponRange"]
    pub safe fn weapon_range(unit: Unit, weapon: i32) -> i32;
    #[link_name = "WeaponCanReachUnit"]
    pub safe fn weapon_can_reach(unit: Unit, target: Unit, weapon: i32) -> i32;
}

#[link(wasm_import_module = "los_radar")]
unsafe extern "C" {
    #[link_name = "GetVisibleEnemiesInRadius"]
    fn get_visible_enemies(player: i32, pos: u32, radius: i32, flags: i32, out: *mut BlockRef<Unit>, capacity: i32) -> i32;
}

#[link(wasm_import_module = "services")]
unsafe extern "C" {
    #[link_name = "RandomInt"]
    pub safe fn random_int(range: i32) -> i32;
    #[link_name = "Emit"]
    fn emit(effect: *const Cleared, size: i32);
}

/// Fills `out` with the enemies a unit's player sees within `radius` of it, and returns those that fit.
pub fn visible_enemies(unit: Unit, radius: i32, out: &mut [BlockRef<Unit>]) -> &mut [BlockRef<Unit>] {
    let player = unit.player_index().get() as i32;
    // SAFETY: the import writes at most the capacity it is given.
    let count = unsafe { get_visible_enemies(player, unit.pos().addr(), radius, 0, out.as_mut_ptr(), out.len() as i32) };
    let count = (count.max(0) as usize).min(out.len());
    &mut out[..count]
}

/// The effect CLEARED.
#[repr(C)]
struct Cleared {
    kind: i32,
    unit: BlockRef<Unit>,
    weapon: u32,
}

pub fn emit_cleared(unit: BlockRef<Unit>, weapon: u32) {
    let effect = Cleared { kind: 112, unit, weapon };
    // SAFETY: the engine reads the payload within the call.
    unsafe { emit(&effect, size_of::<Cleared>() as i32) }
}
