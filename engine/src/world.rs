//! The world views of economy and pathfinding (`specs/engine.md`, 4.9). A slot writes only what its arguments point to.
use crate::block::{array, follow, g_blockBase, game, game_if_any, head, sim, table};
use crate::events::OutWord;
use crate::fail::is_test_mode;
use btm_abi::{record, BlockRef, Game, MovementClass, Player, PlayerId, Record, Unit};

record! {
    pub struct EconPlayerInfo: 36 {
        active: i32 = 0,
        controller: u32 = 4,
        index: u32 = 8,
        human: u32 = 12,
        share_metal: u32 = 16,
        share_energy: u32 = 20,
        share_mapping: u32 = 24,
        in_game: u32 = 28,
        storage: u32 = 32,
    }

    pub struct EconUnitInfo: 60 {
        player: u32 = 0,
        def_index: u32 = 4,
        structure: u32 = 8,
        active: u32 = 12,
        cloak_on: u32 = 16,
        cloak_blocked: u32 = 20,
        moving: u32 = 24,
        work_time: u32 = 28,
        build_left: f32 = 32,
        extraction: f32 = 36,
        cell: [i32; 2] = 40,
        footprint: [i32; 2] = 48,
        has_script: u32 = 56,
    }

    pub struct EconTypeInfo: 44 {
        /// The bits of the ten floats from `energymake` to `metalstorage`.
        economy: [u32; 10] = 0,
        makes_metal: u32 = 40,
    }

    pub struct PathUnitState: 24 {
        player: u32 = 0,
        cell: [i16; 2] = 4,
        heading: i16 = 8,
        class: BlockRef<MovementClass> = 12,
        footprint: [i32; 2] = 16,
    }
}

/// The bits of `Unit.flags`.
mod unit_flags {
    pub const MOVING: u32 = 0xc;
    pub const CLOAK_ON: u32 = 1 << 11;
    pub const CLOAK_BLOCKED: u32 = 1 << 12;
    pub const IN_PLAY: u32 = 1 << 28;
    pub const STRUCTURE: u32 = 1 << 29;
}

/// The bits of the byte `PlayerInfo.flags_97`.
mod share_flags {
    pub const METAL: u8 = 1 << 1;
    pub const ENERGY: u8 = 1 << 2;
    pub const MAPPING: u8 = 1 << 5;
}

const HUMAN: u8 = 1;
const REMOTE: u8 = 3;
/// The `Player.index` of a player that is not in the match.
const NO_INDEX: u8 = 10;
const CLASSES: u32 = 32;

fn unit(unit: BlockRef<Unit>) -> Unit {
    table(unit).nth(0)
}

fn player(number: u32) -> Player {
    let first = game().player(PlayerId::FIRST);
    // SAFETY: the slots take the numbers of the ten players.
    unsafe { Player::at(first.addr() + Player::SIZE * number) }
}

/// The columns and the rows of the visibility grid.
fn visibility_size(game: Game) -> [u32; 2] {
    [game.width().get() >> 1, game.height().get() >> 1].map(|size| size as u32)
}

#[no_mangle]
pub extern "C" fn Tick() -> u32 {
    game_if_any().map_or(0, |game| game.ticks().get())
}

#[no_mangle]
pub extern "C" fn Difficulty() -> i32 {
    game().difficulty().get()
}

#[no_mangle]
pub extern "C" fn SharingEnabled() -> u32 {
    let game = game();
    let is_net_game = game.net_game_flags().get() & 1 != 0;
    (is_net_game || (is_test_mode() && PlayerId::all().any(|player| game.player(player).controller().get() == REMOTE))) as u32
}

#[no_mangle]
pub extern "C" fn Wind() -> f32 {
    game().wind_strength().get()
}

#[no_mangle]
pub extern "C" fn Tide() -> f32 {
    game().tidal().get()
}

#[no_mangle]
pub extern "C" fn PlayerInfo(number: u32, out: EconPlayerInfo) {
    let player = player(number);
    let info = follow(player.info().get());
    let shares = info.map_or(0, |info| info.flags_97().get());
    let is_in_game = player.unit_count().get() != 0 || player.units_created().get() == 0;
    out.active().set(player.active().get());
    out.controller().set(player.controller().get() as u32);
    out.index().set(player.index().get() as u32);
    out.human().set(info.is_some_and(|info| info.kind().get() == HUMAN) as u32);
    out.share_metal().set((shares & share_flags::METAL != 0) as u32);
    out.share_energy().set((shares & share_flags::ENERGY != 0) as u32);
    out.share_mapping().set((shares & share_flags::MAPPING != 0) as u32);
    out.in_game().set(is_in_game as u32);
    out.storage().set((player.flags().get() & 1) as u32);
}

#[no_mangle]
pub extern "C" fn Allied(from: u32, to: u32) -> u32 {
    player(from).allied().get().get(to as usize).is_some_and(|&ally| ally != 0) as u32
}

#[no_mangle]
pub extern "C" fn FirstUnit(number: u32) -> BlockRef<Unit> {
    player(number).units_begin().get()
}

#[no_mangle]
pub extern "C" fn LastUnit(number: u32) -> BlockRef<Unit> {
    player(number).units_end().get()
}

#[no_mangle]
pub extern "C" fn NextUnit(unit: BlockRef<Unit>) -> BlockRef<Unit> {
    unit.nth(1)
}

/// -1 for the offset of no unit.
#[no_mangle]
pub extern "C" fn UnitSlot(unit: BlockRef<Unit>) -> i32 {
    let offset = unit.offset().wrapping_sub(game().units().get().offset()) as i32;
    let size = Unit::SIZE as i32;
    if offset % size == 0 {
        offset / size
    } else {
        -1
    }
}

#[no_mangle]
pub extern "C" fn UnitInfo(number: BlockRef<Unit>, out: EconUnitInfo) -> u32 {
    let unit = unit(number);
    let flags = unit.flags().get();
    let flag = |bits: u32| (flags & bits != 0) as u32;
    out.player().set(unit.player_index().get() as u32);
    out.def_index().set(unit.def_index().get() as u32);
    out.structure().set(flag(unit_flags::STRUCTURE));
    out.active().set((unit.activate_flags().get() & 1) as u32);
    out.cloak_on().set(flag(unit_flags::CLOAK_ON));
    out.cloak_blocked().set(flag(unit_flags::CLOAK_BLOCKED));
    out.moving().set(flag(unit_flags::MOVING));
    out.work_time().set(unit.work_time().get());
    out.build_left().set(unit.build_left().get());
    out.extraction().set(unit.extraction().get());
    out.cell().set(unit.cell().get().map(i32::from));
    out.footprint().set(unit.footprint().get().map(i32::from));
    out.has_script().set((!unit.script().get().is_null()) as u32);
    flag(unit_flags::IN_PLAY)
}

#[no_mangle]
pub extern "C" fn TypeInfo(number: u32, out: EconTypeInfo) {
    let def = table(game().unit_defs().get()).nth(number);
    out.economy().set(def.economy().get());
    out.makes_metal().set(def.makes_metal().get() as u32);
}

/// -1 for a cell off the map.
#[no_mangle]
pub extern "C" fn CellMetal(x: i32, y: i32) -> i32 {
    let game = game();
    let (width, height) = (game.width().get(), game.height().get());
    if x < 0 || y < 0 || x >= width || y >= height {
        return -1;
    }
    let index = y.wrapping_mul(width).wrapping_add(x);
    table(game.cells().get()).nth(index as u32).metal().get() as i32
}

#[no_mangle]
pub extern "C" fn SearchStepLimit() -> u32 {
    head().search_steps().get()
}

#[no_mangle]
pub extern "C" fn PlayerCount() -> u32 {
    game().player_count().get() as u32
}

#[no_mangle]
pub extern "C" fn IsPlaying(number: i32) -> u32 {
    PlayerId::new(number).is_some_and(|number| {
        let player = game().player(number);
        player.active().get() != 0 && matches!(player.controller().get(), 1..=3) && player.index().get() != NO_INDEX
    }) as u32
}

#[no_mangle]
pub extern "C" fn UnitsPerPlayer() -> u32 {
    game().units_per_player().get() as u32
}

/// 0, with nothing written, for a unit that has no movement class.
#[no_mangle]
pub extern "C" fn UnitState(number: BlockRef<Unit>, out: PathUnitState) -> u32 {
    let unit = unit(number);
    if unit.def_index().get() == 0 {
        return 0;
    }
    let Some(motion) = follow(unit.motion().get()) else { return 0 };
    let class_ref = BlockRef::<MovementClass>::new(motion.movement_class().get());
    let Some(class) = follow(class_ref) else { return 0 };
    let owner = follow(unit.player().get());
    let first = game().player(PlayerId::FIRST);
    out.player().set(owner.map_or(0, |owner| owner.addr().wrapping_sub(first.addr()) / Player::SIZE));
    out.cell().set(unit.cell().get());
    out.heading().set(unit.heading().get());
    out.class().set(class_ref);
    out.footprint().set(class.footprint().get().map(i32::from));
    1
}

/// 0 for a class that is not used.
#[no_mangle]
pub extern "C" fn MoveClass(index: i32) -> BlockRef<MovementClass> {
    let class = (0..CLASSES as i32).contains(&index).then(|| sim().movement_classes().nth(index as u32));
    match class {
        Some(class) if class.name().get() != 0 => BlockRef::to(class, g_blockBase.get()),
        _ => BlockRef::new(0),
    }
}

#[no_mangle]
pub extern "C" fn SeenSize(width: OutWord, height: OutWord) {
    let [columns, rows] = visibility_size(game());
    width.value().set(columns);
    height.value().set(rows);
}

#[no_mangle]
pub extern "C" fn Seen(player: u32, x: u32, y: u32) -> u32 {
    let [columns, _] = visibility_size(game());
    let seen_by = array(game().visibility_mask().get()).nth(y.wrapping_mul(columns).wrapping_add(x)).get();
    seen_by as u32 >> (player & 31) & 1
}
