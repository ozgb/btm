//! What the computer players have, made at the match set-up and freed at its end.
use crate::block::{ai_of, follow, game, reference, sim};
use crate::import::{free, map_row, new_record, new_record_of, new_tagged, random, sim_free};
use crate::math::ftol;
use crate::squad;
use crate::timer::{self, ASSAULT, BUILD, COMMANDER, ESCORT, PLAIN, SCOUT, SEA_ASSAULT, SEA_ESCORT, SPATIAL};
use crate::vector::{self, MetalCell};
use crate::{block, tables};
use btm_abi::{
    AssaultTimer, BlockRef, EscortTimer, Field, Player, PlayerAi, PlayerId, Record, SpatialTimer, Squad, SquadManager, SquadTimer,
};

pub fn create_ai(id: PlayerId) {
    let player = game().player(id);
    let ai = new_record::<PlayerAi>();
    sim().player_ai().item(id.index()).set(reference(ai));
    ai.owner().set(reference(player));
    ai.index().set(id.get() as u8);
    ai.map_centre().set([game().width().get(), game().height().get()].map(|size| (size / 2) as i16));
    ai.land_margin().set(3);
    let (spacing, offset) = placement_grid(10, 11);
    ai.land_spacing().set(spacing);
    ai.land_offset().set(offset);
    ai.water_margin().set(6);
    let (spacing, offset) = placement_grid(20, 14);
    ai.water_spacing().set(spacing);
    ai.water_offset().set(offset);
    let count = game().unit_def_count().get() as u32;
    vector::weights(ai).allocate(count);
    vector::counts(ai).allocate(count);
    vector::build_weights(ai).allocate(count);
    vector::scales(ai).allocate(count);
    vector::scales_fixed(ai).allocate(count);
    vector::limits(ai).allocate(count);
    vector::limits_fixed(ai).allocate(count);
    tables::reset(ai);
    tables::weigh(ai, player);
}

/// Draws the spacing of a placement grid, from `least` up and in x over `range` values, and where the grid starts.
fn placement_grid(range: i32, least: i32) -> ([i16; 2], [i16; 2]) {
    let spacing = [random(range) + least, random(3) + least];
    let offset = spacing.map(|spacing| random(spacing) - spacing / 2);
    (spacing.map(|spacing| spacing as i16), offset.map(|offset| offset as i16))
}

pub fn destroy_ai(id: PlayerId) {
    let Some(ai) = ai_of(id) else { return };
    vector::limits_fixed(ai).free();
    vector::limits(ai).free();
    vector::scales_fixed(ai).free();
    vector::scales(ai).free();
    vector::weights(ai).free();
    vector::ratings(ai).free();
    vector::counts(ai).free();
    vector::build_weights(ai).free();
    vector::cells(ai).free();
    free(ai);
    sim().player_ai().item(id.index()).set(BlockRef::new(0));
}

/// Finds the cells of the map with a feature that has metal.
pub fn find_metal_cells(ai: PlayerAi) {
    /// The first of the values of `Cell.feature` that are no type's number.
    const NO_FEATURE: u16 = 0xfffb;
    const HAS_METAL: u16 = 0x200;
    let cells = vector::cells(ai);
    cells.clear();
    let width = game().width().get().max(0) as u32;
    let features = block::table(game().features().get());
    for y in 0..game().height().get() {
        let row = map_row(y);
        for x in 0..width {
            let number = row.nth(x).feature().get();
            if number >= NO_FEATURE {
                continue;
            }
            let feature = features.nth(number as u32);
            let metal = feature.metal().get();
            if metal != 0.0 && feature.flags().get() & HAS_METAL != 0 {
                cells.push(MetalCell { cell: [x as i16, y as i16], metal });
            }
        }
    }
}

pub fn create_squads(player: Player) {
    let squads = new_tagged::<Squad>(c"SQUADS", squad::COUNT);
    player.squads().set(reference(squads.nth(0)));
    for id in 0..squad::COUNT {
        squads.nth(id).owner().set(reference(player));
        squads.nth(id).id().set(id as i32);
    }
}

pub fn free_squads(player: Player) {
    let Some(squads) = squad::all_of(player) else { return };
    for id in 0..squad::COUNT {
        let units = squads.nth(id).units().first().get();
        if units != 0 {
            sim_free(block::address(units));
        }
    }
    free(squads.nth(0));
    player.squads().set(BlockRef::new(0));
}

/// The number of a timer's class in the table of the class words.
#[repr(u32)]
#[derive(Clone, Copy)]
enum Class {
    Assault = 3,
    Build = 4,
    Escort = 17,
    Plain = 25,
    Scout = 28,
    Spatial = 29,
    SquadScout = 30,
}

impl Class {
    fn word(self) -> u32 {
        const CLASS_WORDS: u32 = 0x1010_0000;
        // SAFETY: the table starts the `load_data` region, which the host fills before it calls a slot.
        unsafe { Field::<u32>::at(CLASS_WORDS + 4 * self as u32) }.get()
    }

    fn size(self) -> u32 {
        match self {
            Class::Assault => AssaultTimer::SIZE,
            Class::Escort => EscortTimer::SIZE,
            Class::Spatial => SpatialTimer::SIZE,
            Class::Build | Class::Plain | Class::Scout | Class::SquadScout => SquadTimer::SIZE,
        }
    }
}

/// The timers of a manager, in the order in which they are allocated.
const TIMERS: [(u32, Class); 9] = [
    (BUILD, Class::Build),
    (COMMANDER, Class::Scout),
    (PLAIN, Class::Plain),
    (ASSAULT, Class::Assault),
    (ESCORT, Class::Escort),
    (SEA_ASSAULT, Class::Assault),
    (SEA_ESCORT, Class::Escort),
    (SCOUT, Class::SquadScout),
    (SPATIAL, Class::Spatial),
];

pub fn create_manager(player: Player) {
    /// The bytes of a manager's allocation.
    const MANAGER_ROOM: u32 = 64;
    let index = player.index().get();
    let manager = new_record_of::<SquadManager>(MANAGER_ROOM);
    player.ai().set(reference(manager));
    manager.player().set(reference(player));
    manager.index().set(index);
    manager.countdown().set(30);
    let squads = squad::all_of(player);
    for (slot, class) in TIMERS {
        let timer = new_record_of::<SquadTimer>(class.size());
        manager.timers().item(slot as usize).set(reference(timer));
        timer.class().set(class.word());
        timer.owner().set(reference(manager));
        timer.squad().set(squads.map_or(BlockRef::new(0), |squads| reference(squads.nth(slot))));
        timer.player().set(index as i32);
        set_up_timer(slot, timer);
    }
}

fn set_up_timer(slot: u32, timer: SquadTimer) {
    // SAFETY: the slot's class in `TIMERS` has the fields that are asked for.
    unsafe {
        match slot {
            ASSAULT => set_up_assault(timer::fields(timer), 20000, ESCORT),
            SEA_ASSAULT => set_up_assault(timer::fields(timer), 50000, SEA_ESCORT),
            ESCORT => timer::fields::<EscortTimer>(timer).other().set(ASSAULT),
            SEA_ESCORT => timer::fields::<EscortTimer>(timer).other().set(SEA_ASSAULT),
            SPATIAL => set_up_spatial(timer::fields(timer)),
            _ => {}
        }
    }
}

fn set_up_assault(timer: AssaultTimer, limit: i32, kind: u32) {
    timer.minimum().set(3);
    timer.maximum().set(6);
    timer.limit().set(limit);
    timer.kind().set(kind);
}

/// Starts the search from the middle of the map.
fn set_up_spatial(timer: SpatialTimer) {
    let middle = |size: i32| ftol((size / 2) as f64 * 65536.0);
    let place = [middle(game().base_x().get()), 0, middle(game().base_y().get())];
    timer.best().set(place);
    timer.probe().set(place);
    timer.step().set(place);
}

pub fn free_manager(player: Player) {
    let Some(manager) = follow(player.ai().get()) else { return };
    for slot in 0..squad::COUNT {
        if let Some(timer) = follow(manager.timers().item(slot as usize).get()) {
            free(timer);
        }
    }
    free(manager);
    player.ai().set(BlockRef::new(0));
}
