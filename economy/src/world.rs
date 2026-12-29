//! The imports of the manifest entry, and the buffers and payloads they take (`specs/economy.md`, "Arguments outside the block").
use btm_abi::{BlockRef, Unit};
use core::ffi::c_void;

pub type UnitRef = BlockRef<Unit>;

/// An `int` that is true when it isn't 0.
#[derive(Clone, Copy, Default)]
#[repr(transparent)]
pub struct Flag(i32);

impl Flag {
    pub fn is_set(self) -> bool {
        self.0 != 0
    }
}

/// A unit type, as the world view numbers them.
#[derive(Clone, Copy, Default)]
#[repr(transparent)]
pub struct TypeId(i32);

#[derive(Default)]
#[repr(C)]
pub struct PlayerInfo {
    pub active: Flag,
    pub controller: i32,
    pub index: i32,
    pub human: Flag,
    pub share_metal: Flag,
    pub share_energy: Flag,
    pub share_mapping: Flag,
    pub in_game: Flag,
    pub storage: Flag,
}

/// `PlayerInfo::index` of a player with no place in the game.
pub const NO_INDEX: i32 = 10;

impl PlayerInfo {
    pub fn of(player: i32) -> Self {
        let mut info = Self::default();
        import::player_info(player, &mut info);
        info
    }

    pub fn is_computer(&self) -> bool {
        self.active.is_set() && self.controller == 2
    }

    pub fn is_remote(&self) -> bool {
        self.active.is_set() && self.controller == 3
    }
}

#[derive(Default)]
#[repr(C)]
pub struct UnitInfo {
    pub player: i32,
    pub unit_type: TypeId,
    pub structure: Flag,
    pub active: Flag,
    pub cloak_on: Flag,
    pub cloak_blocked: Flag,
    pub moving: Flag,
    pub work_time: u32,
    pub build_left: f32,
    pub extraction: f32,
    pub cell_x: i32,
    pub cell_y: i32,
    pub footprint_x: i32,
    pub footprint_y: i32,
    pub has_script: Flag,
}

impl UnitInfo {
    /// The unit's info, and whether it is in play.
    pub fn of(unit: UnitRef) -> (Self, bool) {
        let mut info = Self::default();
        let in_play = import::unit_info(unit, &mut info);
        (info, in_play.is_set())
    }
}

#[derive(Default)]
#[repr(C)]
pub struct TypeInfo {
    pub energy_make: f32,
    pub energy_use: f32,
    pub metal_make: f32,
    pub extracts_metal: f32,
    pub wind_generator: f32,
    pub tidal_generator: f32,
    pub cloak_cost: f32,
    pub cloak_cost_moving: f32,
    pub energy_storage: f32,
    pub metal_storage: f32,
    pub makes_metal: i32,
}

impl TypeInfo {
    pub fn of(unit_type: TypeId) -> Self {
        let mut info = Self::default();
        import::type_info(unit_type, &mut info);
        info
    }
}

/// An effect of the module, which `Emit` takes with its size.
pub trait Effect {}

#[repr(C)]
pub struct Header {
    kind: i32,
    player: i32,
    unit: UnitRef,
}

#[repr(C)]
pub struct Cloak {
    header: Header,
    keep: i32,
}

impl Cloak {
    pub fn new(player: i32, unit: UnitRef, keep: bool) -> Self {
        Cloak { header: Header { kind: 16, player, unit }, keep: keep as i32 }
    }
}

#[repr(C)]
pub struct Extractor {
    header: Header,
    metal: i32,
}

impl Extractor {
    pub fn new(player: i32, unit: UnitRef, metal: i16) -> Self {
        Extractor { header: Header { kind: 17, player, unit }, metal: metal as i32 }
    }
}

#[repr(C)]
pub struct Share {
    header: Header,
    resources: u32,
    energy: f32,
    metal: f32,
    to: i32,
}

impl Share {
    fn new(player: i32, resources: u32, energy: f32, metal: f32, to: i32) -> Self {
        Share { header: Header { kind: 18, player, unit: UnitRef::new(0) }, resources, energy, metal, to }
    }

    pub fn energy(player: i32, amount: f32, to: i32) -> Self {
        Self::new(player, 1, amount, 0.0, to)
    }

    pub fn metal(player: i32, amount: f32, to: i32) -> Self {
        Self::new(player, 2, 0.0, amount, to)
    }
}

impl Effect for Cloak {}
impl Effect for Extractor {}
impl Effect for Share {}

pub fn emit<E: Effect>(effect: &E) {
    // SAFETY: the payload is `size_of::<E>()` initialized bytes, which the engine reads within the call.
    unsafe { import::emit((&raw const *effect).cast(), size_of::<E>() as i32) }
}

pub use import::{allied, cell_metal, difficulty, first_unit, last_unit, next_unit, send_share_map_info, sharing_enabled, tick, tide, unit_slot, wind};

mod import {
    use super::*;

    // A `safe fn` takes only values and buffers that the engine fills within the call.
    #[link(wasm_import_module = "econworld")]
    unsafe extern "C" {
        #[link_name = "Tick"]
        pub safe fn tick() -> u32;
        #[link_name = "Difficulty"]
        pub safe fn difficulty() -> i32;
        #[link_name = "SharingEnabled"]
        pub safe fn sharing_enabled() -> Flag;
        #[link_name = "Wind"]
        pub safe fn wind() -> f32;
        #[link_name = "Tide"]
        pub safe fn tide() -> f32;
        #[link_name = "PlayerInfo"]
        pub safe fn player_info(player: i32, out: &mut PlayerInfo);
        #[link_name = "Allied"]
        pub safe fn allied(player: i32, other: i32) -> Flag;
        #[link_name = "FirstUnit"]
        pub safe fn first_unit(player: i32) -> UnitRef;
        #[link_name = "LastUnit"]
        pub safe fn last_unit(player: i32) -> UnitRef;
        #[link_name = "NextUnit"]
        pub safe fn next_unit(unit: UnitRef) -> UnitRef;
        #[link_name = "UnitSlot"]
        pub safe fn unit_slot(unit: UnitRef) -> i32;
        #[link_name = "UnitInfo"]
        pub safe fn unit_info(unit: UnitRef, out: &mut UnitInfo) -> Flag;
        #[link_name = "TypeInfo"]
        pub safe fn type_info(unit_type: TypeId, out: &mut TypeInfo);
        #[link_name = "CellMetal"]
        pub safe fn cell_metal(x: i32, y: i32) -> i32;
        #[link_name = "Emit"]
        pub fn emit(payload: *const c_void, size: i32);
    }

    #[link(wasm_import_module = "network")]
    unsafe extern "C" {
        #[link_name = "SendShareMapInfo"]
        pub safe fn send_share_map_info(from: i32, to: i32);
    }

    #[link(wasm_import_module = "services")]
    unsafe extern "C" {
        #[link_name = "RecordSimEvent"]
        fn record_sim_event(kind: i32, phase: i32, args: *const i32, count: i32);
    }

    // No slot calls it: the manifest entry lists it, so the module must import it.
    #[used]
    static RECORD_SIM_EVENT: unsafe extern "C" fn(i32, i32, *const i32, i32) = record_sim_event;
}
