//! Making a unit, and the capture of one, which makes another.
use crate::activation::change;
use crate::block::{
    activation_flags, bits, block_base, clear_flags, damage_kind, follow, game, is_used, layer, owner, player, reference, reference_or_null,
    set_flags, slice, table, type_flags, unit_flags, units_from, with_bits, Vec3, FATAL, NO_PLAYER,
};
use crate::construction::become_feature;
use crate::event::Capture;
use crate::ground::set_height;
use crate::hooks::{self, number_delay};
use crate::import::{
    new_model_state, new_unit_script, random_int, send_builder_link, send_new_unit, set_up_script, start_now, update_metal_extraction,
    Effect, UnitEffect,
};
use crate::place::{cell_of, set_layer, NO_PIECE};
use crate::types;
use btm_abi::{BlockRef, LoadRef, ModelNode, Player, PlayerId, Record, Unit, UnitDef};

pub struct NewUnit {
    pub player: u8,
    pub unit_type: u16,
    pub pos: Vec3,
    pub is_finished: bool,
    pub layer: u32,
    /// The number of the unit, or 0 for a free one.
    pub id: u16,
}

/// Makes a unit, unless its player has no room for it or has all the units of the type that it may.
pub fn create(new: NewUnit) -> Option<Unit> {
    if new.player > NO_PLAYER || new.unit_type as u32 >= types::count() || new.unit_type == 0 {
        return None;
    }
    let unit_type = types::definition(new.unit_type as u32);
    if unit_type.flags1().get() & type_flags::KEPT == 0 {
        return None;
    }
    let player = player(new.player);
    let unit = find_record(player, unit_type, &new)?;
    let traits = Traits::of(new.unit_type, unit_type);
    set_up(unit, unit_type, &new, &traits);
    enter_match(unit, &new, &traits);
    UnitEffect::RevealUnit.publish(unit);
    player.unit_count().update(|count| count.wrapping_add(1));
    player.units_created().update(|count| count.wrapping_add(1));
    UnitEffect::Created.publish(unit);
    Some(unit)
}

/// What the steps read of a type before the first of them, whose imports can bring other events.
struct Traits {
    flags: u32,
    mobile: u8,
    build_angle: u16,
    has_script: bool,
    /// Null for a type without one.
    model: LoadRef<ModelNode>,
}

impl Traits {
    fn of(number: u16, unit_type: UnitDef) -> Self {
        // SAFETY: the table has a word for each unit type.
        let models = unsafe { game().models().get().get(block_base()) };
        Traits {
            flags: unit_type.flags1().get(),
            mobile: unit_type.mobile().get(),
            build_angle: unit_type.build_angle().get(),
            has_script: unit_type.script_data().get() != 0,
            model: models.nth(number as u32).get(),
        }
    }
}

fn find_record(player: Player, unit_type: UnitDef, new: &NewUnit) -> Option<Unit> {
    let (first, last) = slice(player)?;
    let most = unit_type.max_this_unit().get();
    if most != -1 {
        let count = units_from(first, last).filter(|unit| unit.def_index().get() == new.unit_type).count();
        if count as i32 >= most {
            return None;
        }
    }
    if new.id == 0 {
        return free_record(first, last);
    }
    let unit = table(game().units().get()).nth(new.id as u32);
    ((first.addr()..=last.addr()).contains(&unit.addr()) && !is_used(unit)).then_some(unit)
}

/// The first record that holds no unit and whose number is not held back (`specs/units.md`, "The unit number delay"). A dead unit's
/// `workTime` is the tick its number is free from. When every free record is held, the one free from the earliest tick.
fn free_record(first: Unit, last: Unit) -> Option<Unit> {
    if number_delay() == 0 {
        return units_from(first, last).find(|&unit| !is_used(unit));
    }
    let now = game().ticks().get();
    let mut earliest: Option<Unit> = None;
    for unit in units_from(first, last).filter(|&unit| !is_used(unit)) {
        let free_from = unit.work_time().get();
        if free_from <= now {
            return Some(unit);
        }
        if free_from < earliest.map_or(u32::MAX, |unit| unit.work_time().get()) {
            earliest = Some(unit);
        }
    }
    earliest
}

/// Gives the record what a new unit starts with.
fn set_up(unit: Unit, unit_type: UnitDef, new: &NewUnit, traits: &Traits) {
    let type_flags = traits.flags;
    unit.def_index().set(new.unit_type);
    unit.def().set(reference(unit_type));
    let footprint = unit_type.footprint().get();
    unit.footprint().set(footprint);
    unit.pos().set(new.pos);
    unit.cell().set(cell_of(new.pos, footprint));
    if new.is_finished {
        unit.build_left().set(0.0);
        unit.health().set(unit_type.max_health().get() as i16);
    } else {
        unit.build_left().set(1.0);
        unit.health().set(0);
        unit.unfinished_init_zero().set(0);
    }
    unit.health_percent().set(0);
    unit.previous_health_percent().set(0);
    unit.activate_flags().set(0);
    unit.work_time().set(0);
    unit.pitch().set(0);
    unit.cob_state_flags().update(|flags| flags & 0xf0);
    unit.z_buffer_flag().update(|flag| with_bits(flag, 1, bits(type_flags, type_flags::Z_BUFFER)));
    {
        use unit_flags::*;
        const CLEARED: u32 =
            UNKNOWN_2 | SELECTED | UNKNOWN_10 | CLOAK_ON | KILL_PENDING | CARRIED_AT_NO_PIECE | IMMOBILE | CARGO_SELECTABLE | ARMED | LAYER;
        let mut flags = unit.flags().get() & !CLEARED | ON_GROUND | SELECTABLE | MOVED | ALIVE;
        flags = with_bits(flags, IMMOBILE, (traits.mobile == 0) as u32);
        flags = with_bits(flags, ARMED, bits(type_flags, type_flags::ARMED));
        flags = with_bits(flags, CARGO_SELECTABLE, bits(type_flags, type_flags::AIR_BASE));
        unit.flags().set(flags);
    }
    let turned = random_int(traits.build_angle as i32) as u16;
    unit.heading().set(turned.wrapping_add(0x8000).wrapping_sub(traits.build_angle / 2) as i16);
    unit.bank().set(0);
    UnitEffect::ResetSight.publish(unit);
    unit.recently_damaged().set(0);
    unit.post_transfer_holdoff().set(0);
    clear_flags(unit, unit_flags::OWNER_IS_VIEWED | unit_flags::UNKNOWN_8);
    if owner(unit).index().get() == game().viewed_player().get() {
        set_flags(unit, unit_flags::OWNER_IS_VIEWED);
    }
    for weapon in 0..3 {
        Effect::ResetTarget { unit, weapon }.publish();
        Effect::ReleaseWeapon { unit, weapon }.publish();
    }
    unit.net_dirty_flags().set(0);
    unit.kill_count().set(0);
    unit.attacker().set(BlockRef::new(0));
    unit.last_attacker_player().set(NO_PLAYER);
    unit.flags().update(|flags| {
        use unit_flags::*;
        let has_pages = unit_type.build_menu_page_count().get() > 1;
        let flags = with_bits(flags, MOVE_ORDER, bits(type_flags, type_flags::MOVE_ORDER));
        let flags = with_bits(flags, FIRE_ORDER, bits(type_flags, type_flags::FIRE_ORDER));
        let flags = with_bits(flags, CLOAK_ON, bits(type_flags, type_flags::INIT_CLOAKED));
        with_bits(flags & !(MENU_24 | MENU_26), MENU_22, if has_pages { 3 } else { 0 })
    });
    unit.owner().set(game().player_ref(unit.player_index().get(), block_base()));
    Effect::ResetEconomy(unit).publish();
    unit.transport_piece().set(NO_PIECE);
    unit.hover_bob_phase().set(random_int(65536) as u16);
    Effect::SetSquad { unit, squad: 0 }.publish();
    set_up_model(unit, unit_type, traits);
}

fn set_up_model(unit: Unit, unit_type: UnitDef, traits: &Traits) {
    if traits.has_script {
        new_unit_script(unit);
        set_up_script(follow(unit.script().get()), traits.model, unit_type, unit);
        start_now(unit, c"Create");
    } else {
        unit.script().set(BlockRef::new(0));
        let state = new_model_state(traits.model);
        unit.state().set(reference_or_null(state));
        if let Some(state) = state {
            state.owner().set(reference(unit));
        }
    }
    if let Some(state) = follow(unit.state().get()) {
        state.bitmap().set(0);
    }
}

/// Puts the unit on the map, and tells the others of it.
fn enter_match(unit: Unit, new: &NewUnit, traits: &Traits) {
    UnitEffect::SetUpWeapons.publish(unit);
    update_metal_extraction(reference(unit));
    if traits.mobile == 1 {
        UnitEffect::NewMotion.publish(unit);
        unit.heading().set(traits.build_angle as i16);
    }
    set_layer(unit, new.layer);
    set_height(unit);
    UnitEffect::AddToMap.publish(unit);
    send_new_unit(unit);
    if new.is_finished {
        if traits.mobile == 0 {
            send_builder_link(unit, unit);
        }
        if traits.flags & type_flags::ACTIVATE_WHEN_BUILT != 0 {
            change(unit, activation_flags::ON, true);
        }
        if traits.flags & type_flags::IS_FEATURE != 0 {
            become_feature(unit);
        }
    }
}

/// Makes a unit like `unit` for another player, which has the state that the event brings when it brings one. The old unit dies when the
/// event has none.
pub fn capture(unit: Unit, event: Capture) -> Option<()> {
    let player = PlayerId::new(event.player().get())?;
    let new = create(NewUnit {
        player: game().player(player).index().get(),
        unit_type: unit.def_index().get(),
        pos: unit.pos().get(),
        is_finished: true,
        layer: layer(unit),
        id: 0,
    })?;
    clear_flags(new, unit_flags::MOVE_ORDER | unit_flags::FIRE_ORDER);
    if event.present().get() != 0 {
        new.health().set(event.hit_points().get() as i16);
        new.build_left().set(event.build_percent().get() as f32);
        let [bank, heading, pitch] = event.angles().get();
        new.angles().set([bank as u16, heading as u16, pitch as u16]);
        Effect::SetStockpiles { unit: new, stockpiles: event.stockpiles().get().map(|count| count as u8) }.publish();
    } else {
        new.health().set(unit.health().get());
        new.build_left().set(unit.build_left().get());
        new.angles().set(unit.angles().get());
        Effect::SetStockpiles { unit: new, stockpiles: [0, 1, 2].map(|weapon| unit.weapon(weapon).stockpile().get()) }.publish();
        Effect::Damage { source: None, unit, amount: FATAL, kind: damage_kind::OWNER_CHANGE }.publish();
    }
    let active = unit.activate_flags().get();
    change(new, active, true);
    change(new, !active, false);
    hooks::transferred(new, unit);
    Some(())
}

/// Whether the record holds no unit and its `workTime` is its number's hold.
pub fn holds_number(unit: Unit) -> bool {
    !is_used(unit) && number_delay() != 0
}
