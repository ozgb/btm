//! The imports of the manifest entry that only the load slots call.
use super::text::TextBuffer;
use crate::block::reference_or_null;
use btm_abi::{BlockRef, Record, UnitDef, WeaponDef};
use core::ffi::{c_char, CStr};

#[link(wasm_import_module = "services")]
unsafe extern "C" {
    #[link_name = "SimAllocTagged"]
    fn sim_alloc_tagged(tag: *const c_char, size: i32) -> u32;
    #[link_name = "LoadAlloc"]
    safe fn load_alloc(size: i32) -> u32;
}

/// The address of a new table of the block.
pub fn allocate_table<T>(tag: &CStr, count: u32) -> u32 {
    // SAFETY: the text ends with a NUL.
    unsafe { allocate_tagged(tag.as_ptr(), count.wrapping_mul(size_of::<T>() as u32)) }
}

/// # Safety
/// The tag is a text with a NUL after it.
pub unsafe fn allocate_tagged(tag: *const c_char, size: u32) -> u32 {
    sim_alloc_tagged(tag, size as i32)
}

/// Bytes in the load region, where new memory is all 0.
pub fn load_bytes(len: usize) -> &'static mut [u8] {
    let addr = load_alloc(len as i32);
    // SAFETY: the import returns an allocation of the size asked for that is nobody else's.
    unsafe { core::slice::from_raw_parts_mut(addr as usize as *mut u8, len) }
}

#[link(wasm_import_module = "orders")]
unsafe extern "C" {
    #[link_name = "MissionTypeFromName"]
    fn mission_type_from_name(name: *const c_char) -> i32;
}

#[link(wasm_import_module = "features")]
unsafe extern "C" {
    #[link_name = "FindOrLoadFeatureType"]
    fn find_or_load_feature_type(name: *const c_char) -> i32;
}

#[link(wasm_import_module = "weapons")]
unsafe extern "C" {
    #[link_name = "FindWeaponByName"]
    fn find_weapon_by_name(name: *const c_char) -> u32;
}

#[link(wasm_import_module = "scripts")]
unsafe extern "C" {
    #[link_name = "LoadScript"]
    fn scripts_load_script(unit_type: UnitDef, path: *const c_char) -> i32;
}

impl TextBuffer {
    /// The kind of the order with this name.
    pub fn mission_type(&mut self, name: &[u8]) -> i32 {
        // SAFETY: the copy ends with a NUL.
        unsafe { mission_type_from_name(self.copy(name)) }
    }

    pub fn feature_type(&mut self, name: &[u8]) -> i32 {
        // SAFETY: as in `mission_type`.
        unsafe { find_or_load_feature_type(self.copy(name)) }
    }

    pub fn weapon(&mut self, name: &[u8]) -> BlockRef<WeaponDef> {
        // SAFETY: as in `mission_type`, and the import returns null or the address of a weapon.
        reference_or_null(unsafe {
            let weapon = find_weapon_by_name(self.copy(name));
            (weapon != 0).then(|| WeaponDef::at(weapon))
        })
    }
}

/// `path` is a path of `Files`, which ends with a NUL.
pub fn load_script(unit_type: UnitDef, path: super::file::Path) {
    // SAFETY: the import reads the path.
    unsafe { scripts_load_script(unit_type, path.as_ptr()) };
}
