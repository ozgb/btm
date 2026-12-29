//! The imports of the manifest entry, and the buffer that `UnitState` fills.
use crate::region::{Point, Pos};
use btm_abi::Pod;

/// A unit as the world view numbers them. 0 is none.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
#[repr(transparent)]
pub struct PathUnit(pub u32);

/// A movement class as the world view numbers them. 0 is none.
#[derive(Clone, Copy, Default)]
#[repr(transparent)]
pub struct PathClass(u32);

/// A number that the engine gives with a request, and gets back with its events.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
#[repr(transparent)]
pub struct PathHandle(pub u32);

// SAFETY: transparent `u32`s.
unsafe impl Pod for PathUnit {}
unsafe impl Pod for PathClass {}
unsafe impl Pod for PathHandle {}

#[derive(Default)]
#[repr(C)]
pub struct UnitState {
    player: i32,
    pub cell: Point,
    pub heading: u16,
    unused: u16,
    pub class: PathClass,
    pub footprint: Pos,
}

pub const PLAYERS: usize = 10;

// A `safe fn` takes only values and buffers that the engine fills within the call.
#[link(wasm_import_module = "pathworld")]
unsafe extern "C" {
    #[link_name = "Tick"]
    pub safe fn tick() -> u32;
    #[link_name = "SearchStepLimit"]
    safe fn search_step_limit() -> i32;
    #[link_name = "PlayerCount"]
    pub safe fn player_count() -> i32;
    #[link_name = "IsPlaying"]
    pub safe fn is_playing(player: i32) -> i32;
    #[link_name = "UnitsPerPlayer"]
    pub safe fn units_per_player() -> i32;
    #[link_name = "FirstUnit"]
    pub safe fn first_unit(player: i32) -> PathUnit;
    #[link_name = "LastUnit"]
    pub safe fn last_unit(player: i32) -> PathUnit;
    #[link_name = "NextUnit"]
    pub safe fn next_unit(unit: PathUnit) -> PathUnit;
    #[link_name = "UnitState"]
    pub safe fn unit_state(unit: PathUnit, out: &mut UnitState) -> i32;
    #[link_name = "InBounds"]
    pub safe fn in_bounds(class: PathClass, x: i32, y: i32) -> i32;
    #[link_name = "Pass"]
    pub safe fn pass(class: PathClass, x: i32, y: i32) -> u32;
    #[link_name = "SeenSize"]
    safe fn seen_size(width: &mut i32, height: &mut i32);
    #[link_name = "Seen"]
    pub safe fn seen(player: i32, x: i32, y: i32) -> i32;
    #[link_name = "BeginSearch"]
    pub safe fn begin_search(unit: PathUnit);
    #[link_name = "EndSearch"]
    pub safe fn end_search(unit: PathUnit);

    #[link_name = "MoveClass"]
    safe fn move_class(index: i32) -> PathClass;
    #[link_name = "LineOfSight"]
    safe fn line_of_sight(class: PathClass, x0: i32, y0: i32, x1: i32, y1: i32) -> i32;
    #[link_name = "TerrainPass"]
    safe fn terrain_pass(class: PathClass, x: i32, y: i32) -> i32;
}

// No slot calls these three: the manifest entry lists them, so the module must import them.
#[used]
static MOVE_CLASS: extern "C" fn(i32) -> PathClass = move_class;
#[used]
static LINE_OF_SIGHT: extern "C" fn(PathClass, i32, i32, i32, i32) -> i32 = line_of_sight;
#[used]
static TERRAIN_PASS: extern "C" fn(PathClass, i32, i32) -> i32 = terrain_pass;

/// The search steps of a tick.
pub fn steps_per_tick() -> i32 {
    const DEFAULT: i32 = 0x535;
    match search_step_limit() {
        0 => DEFAULT,
        limit => limit,
    }
}

/// The width and the height of the visibility grid.
pub fn visibility_size() -> (i32, i32) {
    let (mut width, mut height) = (0, 0);
    seen_size(&mut width, &mut height);
    (width, height)
}
