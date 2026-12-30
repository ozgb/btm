//! The mission module (`specs/mission.md`): the slots of its manifest entry, which only read the mission's record.
#![no_std]

use btm_abi::{address_or_null, record, BlockRef, Game, Mission, MissionRule, Record, Word};

mod imp;
mod load;
mod mem;
mod rec;
mod setup;
mod tdf;

#[no_mangle]
pub static g_game: Word = Word::new(0);
#[no_mangle]
pub static g_simGlobals: Word = Word::new(0);
#[no_mangle]
pub static g_extTdf: Word = Word::new(0);
#[no_mangle]
pub static g_blockBase: Word = Word::new(0);

// The linker imports the table only for a module that has a function pointer, and the loader asks for a data segment.
#[used]
static TABLE_IMPORT: extern "C" fn() -> i32 = GetGameType;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

record! {
    /// A `Vec3`.
    pub struct Position: 12 {
        xyz: [i32; 3] = 0,
    }

    pub struct MissionParams: 124 {
        figures: [u32; 31] = 0,
    }

    /// A `MissionUnit` with addresses in place of its references.
    pub struct MissionUnitInfo: 36 {
        texts: [u32; 3] = 0,
        placement: [u8; 24] = 12,
    }

    pub struct MissionFeatureInfo: 12 {
        name: u32 = 0,
        x: i32 = 4,
        y: i32 = 8,
    }
}

/// The address of the `Game` record.
pub(crate) fn game() -> u32 {
    g_game.get()
}

/// The address of the state block.
pub(crate) fn base() -> u32 {
    g_blockBase.get()
}

fn mission() -> Mission {
    // SAFETY: the engine sets `g_game` to the game record, and calls the slots only while `Game.net` refers to a mission.
    unsafe {
        let game = Game::at(g_game.get());
        Mission::at(g_blockBase.get().wrapping_add(game.net().get().offset()))
    }
}

/// The record a field of the block refers to, or `None` for null.
fn follow<R: Record>(reference: BlockRef<R>) -> Option<R> {
    // SAFETY: the engine keeps the block's references null or good.
    unsafe { reference.get(g_blockBase.get()) }
}

/// The entry `index` of a table of `count`.
fn entry<R: Record>(table: BlockRef<R>, count: i32, index: i32) -> Option<R> {
    if !(0..count).contains(&index) {
        return None;
    }
    let first = follow(table)?;
    // SAFETY: the table has `count` entries.
    Some(unsafe { R::at(first.addr().wrapping_add(R::SIZE.wrapping_mul(index as u32))) })
}

/// The rules that are start positions, in the table's order.
fn start_positions() -> impl Iterator<Item = MissionRule> {
    const START_POSITION: i32 = 1;
    let mission = mission();
    let (first, count) = follow(mission.rules().get()).map_or((0, 0), |first| (first.addr(), mission.rule_count().get()));
    (0..count)
        // SAFETY: the table has `count` entries.
        .map(move |index| unsafe { MissionRule::at(first.wrapping_add(MissionRule::SIZE.wrapping_mul(index as u32))) })
        .filter(|rule| rule.kind().get() == START_POSITION)
}

#[no_mangle]
pub extern "C" fn GetGameType() -> i32 {
    mission().game_type().get()
}

#[no_mangle]
pub extern "C" fn GetNameSlot(index: u32) -> u32 {
    address_or_null(mission().file_name(index).filter(|name| !name.is_empty()))
}

#[no_mangle]
pub extern "C" fn GetMissionIndex() -> i32 {
    mission().mission_index().get()
}

#[no_mangle]
pub extern "C" fn GetMissionName() -> u32 {
    mission().mission_name().addr()
}

#[no_mangle]
pub extern "C" fn HasMissionName() -> i32 {
    !mission().mission_name().is_empty() as i32
}

#[no_mangle]
pub extern "C" fn CountStartPositions() -> i32 {
    start_positions().count() as i32
}

#[no_mangle]
pub extern "C" fn GetStartPosition(out: Position, id: i32) -> i32 {
    let rule = start_positions().find(|rule| rule.id().get() == id);
    if let Some(rule) = rule {
        out.xyz().set([fixed(rule.x().get()), 0, fixed(rule.z().get())]);
    }
    rule.is_some() as i32
}

/// A whole number of world units in 16.16 fixed point.
fn fixed(whole: i16) -> i32 {
    (whole as i32) << 16
}

#[no_mangle]
pub extern "C" fn GetMissionParams(out: MissionParams) {
    out.figures().set(mission().figures().get());
}

#[no_mangle]
pub extern "C" fn CountMissionUnits() -> i32 {
    mission().unit_count().get()
}

#[no_mangle]
pub extern "C" fn GetMissionUnit(index: i32, out: MissionUnitInfo) -> i32 {
    let mission = mission();
    let unit = entry(mission.units().get(), mission.unit_count().get(), index);
    if let Some(unit) = unit {
        out.texts().set(unit.texts().get().map(|text| address_or_null(follow(text))));
        out.placement().set(unit.placement().get());
    }
    unit.is_some() as i32
}

#[no_mangle]
pub extern "C" fn CountMissionFeatures() -> i32 {
    mission().feature_count().get()
}

#[no_mangle]
pub extern "C" fn GetMissionFeature(index: i32, out: MissionFeatureInfo) -> i32 {
    let mission = mission();
    let feature = entry(mission.features().get(), mission.feature_count().get(), index);
    if let Some(feature) = feature {
        out.name().set(feature.name().addr());
        out.x().set(feature.x().get());
        out.y().set(feature.y().get());
    }
    feature.is_some() as i32
}

#[no_mangle]
pub extern "C" fn SetMissionType(ty: i32) {
    setup::set_mission_type(ty)
}

#[no_mangle]
pub extern "C" fn LoadCampaign(file: u32) {
    setup::load_campaign(file)
}

#[no_mangle]
pub extern "C" fn LoadMissionByName(name: u32) -> i32 {
    setup::load_mission_by_name(name)
}

#[no_mangle]
pub extern "C" fn SelectMission(index: i32) -> i32 {
    setup::select_mission(index)
}

#[no_mangle]
pub extern "C" fn RefreshMapList(multiplayer: i32) {
    setup::refresh_map_list(multiplayer)
}

/// A file the caller parsed has records that are handles, and the module has no call that reads a key of one (K5): the one result it
/// gives is 1, and it writes nothing.
#[no_mangle]
pub extern "C" fn SelectSchema(_ty: i32, _parser: u32, _schema: u32) -> i32 {
    1
}

#[no_mangle]
pub extern "C" fn SetMissionUnitPosition(index: i32, pos: u32) {
    setup::set_unit_position(index, pos)
}
