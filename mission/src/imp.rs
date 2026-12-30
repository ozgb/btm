//! The imports of the manifest entry.
use crate::mem::addr_of;

#[link(wasm_import_module = "files")]
unsafe extern "C" {
    #[link_name = "LengthByName"]
    fn length_by_name(path: u32) -> i32;
    #[link_name = "ReadAt"]
    fn read_at(path: u32, buffer: u32, pos: i32, size: i32) -> u32;
    #[link_name = "FindFirst"]
    fn find_first(path: u32, record: u32, state: i32, recursive: i32) -> i32;
    #[link_name = "FindNext"]
    fn find_next(handle: i32, record: u32) -> i32;
    #[link_name = "FindClose"]
    fn find_close(handle: i32) -> i32;
}

#[link(wasm_import_module = "players")]
unsafe extern "C" {
    #[link_name = "RegisterConditions"]
    fn register_conditions(conditions: u32, file: u32);
    #[link_name = "DeleteConditions"]
    fn delete_conditions(conditions: u32);
    #[link_name = "NewConditions"]
    fn new_conditions() -> u32;
}

#[link(wasm_import_module = "wind_meteors")]
unsafe extern "C" {
    #[link_name = "LoadMeteorDefaults"]
    fn load_meteor_defaults(params: u32);
}

#[link(wasm_import_module = "services")]
unsafe extern "C" {
    #[link_name = "FatalError"]
    fn fatal_error(text: u32);
    #[link_name = "TdfFile_Construct"]
    fn tdf_construct(file: u32);
    #[link_name = "TdfFile_Destruct"]
    fn tdf_destruct(file: u32);
    #[link_name = "TdfFile_LoadFile"]
    fn tdf_load_file(file: u32, path: u32) -> i32;
    #[link_name = "TdfFile_SelectRecord"]
    fn tdf_select_record(file: u32, name: u32) -> i32;
    #[link_name = "TdfFile_SelectRecordAt"]
    fn tdf_select_record_at(file: u32, index: i32) -> i32;
    #[link_name = "TdfRecord_GetFieldString"]
    fn tdf_record_get_field_string(record: u32, destination: u32, key: u32, size: i32, default: u32) -> i32;
    #[link_name = "SimAlloc"]
    fn sim_alloc(size: i32) -> u32;
    #[link_name = "SimFree"]
    fn sim_free(address: u32);
    #[link_name = "Emit"]
    fn emit(event: u32, size: i32);
}

// SAFETY (all of them): the host checks each address against the module's memory, and the callers pass buffers they hold.

/// The size of a file, 0 for a missing or an empty one.
pub fn file_length(path: u32) -> i32 {
    unsafe { length_by_name(path) }
}

pub fn file_read(path: u32, buffer: u32, size: i32) -> bool {
    unsafe { read_at(path, buffer, 0, size) != 0 }
}

/// The handle of the first entry of a search over the disk and the archives, or -1.
pub fn search_first(path: u32, record: u32) -> i32 {
    unsafe { find_first(path, record, -1, 1) }
}

pub fn search_next(handle: i32, record: u32) -> bool {
    unsafe { find_next(handle, record) != -1 }
}

pub fn search_close(handle: i32) {
    unsafe { find_close(handle) };
}

pub fn conditions_register(conditions: u32, file: u32) {
    unsafe { register_conditions(conditions, file) }
}

pub fn conditions_delete(conditions: u32) {
    unsafe { delete_conditions(conditions) }
}

pub fn conditions_new() -> u32 {
    unsafe { new_conditions() }
}

pub fn meteor_defaults(params: u32) {
    unsafe { load_meteor_defaults(params) }
}

/// Ends the game with the text.
pub fn fatal(text: &'static [u8]) {
    unsafe { fatal_error(addr_of(text)) }
}

pub fn tdf_open(file: u32) {
    unsafe { tdf_construct(file) }
}

pub fn tdf_close(file: u32) {
    unsafe { tdf_destruct(file) }
}

pub fn tdf_load(file: u32, path: u32) -> bool {
    unsafe { tdf_load_file(file, path) != 0 }
}

pub fn tdf_select(file: u32, name: &'static [u8]) -> bool {
    unsafe { tdf_select_record(file, addr_of(name)) != 0 }
}

/// Selects the first child of the file's current record (of its root when none is current) named by the NUL-ended text at `name`.
pub fn tdf_select_text(file: u32, name: u32) -> bool {
    unsafe { tdf_select_record(file, name) != 0 }
}

/// Selects the child `index` of the file's current record (of its root when none is current).
pub fn tdf_select_at(file: u32, index: i32) -> bool {
    unsafe { tdf_select_record_at(file, index) != 0 }
}

/// Copies the text of the key (NUL-ended, `key`) of the record `handle` into `size` bytes at `destination`, or the NUL-ended `default` (0 for
/// none). Whether the key is present.
pub fn tdf_string(handle: u32, destination: u32, key: &'static [u8], size: u32, default: u32) -> bool {
    unsafe { tdf_record_get_field_string(handle, destination, addr_of(key), size as i32, default) != 0 }
}

/// A zeroed allocation of the block.
pub fn alloc(size: u32) -> u32 {
    unsafe { sim_alloc(size as i32) }
}

pub fn free(address: u32) {
    unsafe { sim_free(address) }
}

pub fn publish(event: u32, size: u32) {
    unsafe { emit(event, size as i32) }
}
