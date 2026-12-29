//! The imports of the manifest entry.
use btm_abi::{Field, Record, WeaponDef, Word};
use core::ffi::{c_char, CStr};

pub type Vec3 = [i32; 3];

#[link(wasm_import_module = "weapons")]
unsafe extern "C" {
    #[link_name = "FindWeaponByName"]
    fn find_weapon_by_name(name: u32) -> u32;
}

#[link(wasm_import_module = "services")]
unsafe extern "C" {
    #[link_name = "GameRand"]
    safe fn game_rand(stream: i32) -> i32;
    #[link_name = "RandomInt"]
    pub safe fn random_int(range: i32) -> i32;
    #[link_name = "FatalError"]
    fn services_fatal_error(message: *const c_char);
    #[link_name = "BuildDataPath"]
    fn build_data_path(out: *mut PathBuffer, directory: *const c_char, name: *const c_char, extension: *const Word) -> u32;
    #[link_name = "TdfFile_Construct"]
    safe fn tdf_construct(file: &mut TdfFile);
    #[link_name = "TdfFile_Destruct"]
    safe fn tdf_destruct(file: &mut TdfFile);
    #[link_name = "TdfFile_LoadFile"]
    safe fn tdf_load_file(file: &mut TdfFile, path: &PathBuffer) -> i32;
    #[link_name = "TdfFile_SelectRecord"]
    fn tdf_select_record(file: *mut TdfFile, name: *const c_char) -> i32;
    #[link_name = "TdfRecord_GetFieldInt"]
    fn tdf_get_int(record: u32, key: *const c_char, default: i32) -> i32;
    #[link_name = "TdfRecord_GetFieldDouble"]
    fn tdf_get_double(record: u32, key: *const c_char, default: f64) -> f64;
    #[link_name = "TdfRecord_GetFieldString"]
    fn tdf_get_string(record: u32, out: u32, key: *const c_char, size: i32, default: *const c_char) -> i32;
    #[link_name = "HapiBank_OpenAccount"]
    fn bank_open_account(bank: Bank, name: *const c_char) -> i32;
    #[link_name = "HapiBank_SetIntegerItem"]
    fn bank_set_integer(bank: Bank, item: *const c_char, value: i32) -> i32;
    #[link_name = "HapiBank_GetIntegerItem"]
    fn bank_get_integer(bank: Bank, item: *const c_char, default: i32) -> i32;
    #[link_name = "Emit"]
    fn emit(effect: *const Spawn, size: i32);
}

/// The random streams of `GameRand`.
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct Stream(i32);

impl Stream {
    pub const MAIN: Self = Stream(0);

    /// Takes a draw and scales it from 0..32768 to 0..`range`, towards 0.
    pub fn draw(self, range: i32) -> i32 {
        (self.draw_raw() as i64 * range as i64 / 32768) as i32
    }

    /// A draw, 0 to 32767.
    pub fn draw_raw(self) -> i32 {
        game_rand(self.0)
    }
}

/// The weapon whose name is in `name`.
pub fn find_weapon(name: Field<[u8; 32]>) -> Option<WeaponDef> {
    // SAFETY: the field holds a NUL-terminated name, and the import returns null or a weapon's address.
    unsafe {
        let weapon = find_weapon_by_name(name.addr());
        (weapon != 0).then(|| WeaponDef::at(weapon))
    }
}

/// Ends the game with `message`. The engine's import doesn't return.
pub fn fatal_error(message: &CStr) {
    // SAFETY: a NUL-terminated text.
    unsafe { services_fatal_error(message.as_ptr()) }
}

/// Room for the path `BuildDataPath` writes, 20 bytes here.
#[repr(transparent)]
struct PathBuffer([u8; 32]);

/// A parsed data file (ABI 8.1). The engine knows it by its address, so it must not move between `open` and `close`.
#[derive(Default)]
#[repr(C)]
pub struct TdfFile {
    root: u32,
    current: u32,
    flags: u32,
}

impl TdfFile {
    pub fn open(&mut self) {
        tdf_construct(self);
    }

    /// Loads `directory/name`, with the extension `extension` holds. False when there is no such file.
    pub fn load(&mut self, directory: &CStr, name: &CStr, extension: &'static Word) -> bool {
        let mut path = PathBuffer([0; 32]);
        // SAFETY: the texts are NUL-terminated, as the engine leaves the extension, and the path fits.
        unsafe { build_data_path(&mut path, directory.as_ptr(), name.as_ptr(), extension) };
        tdf_load_file(self, &path) != 0
    }

    pub fn select(&mut self, record: &CStr) -> Option<TdfRecord> {
        // SAFETY: a file and a NUL-terminated text.
        let found = unsafe { tdf_select_record(self, record.as_ptr()) } != 0;
        found.then_some(TdfRecord(self.current))
    }

    /// Not a `Drop`: nothing may follow a fatal error.
    pub fn close(&mut self) {
        tdf_destruct(self);
    }
}

#[derive(Clone, Copy)]
pub struct TdfRecord(u32);

impl TdfRecord {
    pub fn int(self, key: &CStr) -> i32 {
        // SAFETY: a record of an open file, and a NUL-terminated text.
        unsafe { tdf_get_int(self.0, key.as_ptr(), 0) }
    }

    pub fn float(self, key: &CStr) -> f32 {
        // SAFETY: as in `int`.
        unsafe { tdf_get_double(self.0, key.as_ptr(), 0.0) as f32 }
    }

    /// Writes the text to `out`. False when the record has none.
    pub fn text(self, key: &CStr, out: Field<[u8; 32]>) -> bool {
        // SAFETY: as in `int`, and the import writes at most the size it is given.
        unsafe { tdf_get_string(self.0, out.addr(), key.as_ptr(), 32, c"".as_ptr()) != 0 }
    }
}

/// The handle of a saved game's bank.
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct Bank(u32);

impl Bank {
    pub fn open_account(self, name: &CStr) {
        // SAFETY: a NUL-terminated text.
        unsafe { bank_open_account(self, name.as_ptr()) };
    }

    pub fn set(self, item: &CStr, value: i32) {
        // SAFETY: as in `open_account`.
        unsafe { bank_set_integer(self, item.as_ptr(), value) };
    }

    /// The item's value, or 0 when the bank has none.
    pub fn get(self, item: &CStr) -> i32 {
        // SAFETY: as in `open_account`.
        unsafe { bank_get_integer(self, item.as_ptr(), 0) }
    }
}

/// The effect SPAWN.
#[repr(C)]
struct Spawn {
    kind: i32,
    weapon: i32,
    pos: Vec3,
    velocity: Vec3,
    announce: i32,
}

/// Publishes a meteor of the weapon with the number `weapon`.
pub fn emit_spawn(weapon: Option<u32>, pos: Vec3, velocity: Vec3) {
    let effect = Spawn { kind: 80, weapon: weapon.map_or(-1, |id| id as i32), pos, velocity, announce: 1 };
    // SAFETY: the engine reads the payload within the call.
    unsafe { emit(&effect, size_of::<Spawn>() as i32) }
}
