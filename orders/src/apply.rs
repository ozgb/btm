//! The events of `Apply` (`specs/orders.md`, section 4).
use crate::block::{
    def, def_has, first_order, flag, follow, holds_ally, ignores, is_built, is_mobile, mark, owner, trait1, unit_has, valid_order, valid_unit,
    valid_unit_or_null, weapon_ignores, Vec3, COMPUTER, HUMAN,
};
use crate::hooks;
use crate::import::{find_unit_type, weapon_can_reach};
use crate::kind::{is_known, table_flags};
use crate::list::{add_order, delete, delete_orders, insert_front, is_marked, list_of, remove, Making};
use crate::otable::Kind;
use crate::own::{attack_order, turn_free_weapons};
use btm_abi::{record, BlockRef, Order, Unit};

record! {
    /// An event of the inbox. The fields from 8 on are there when the event's kind has them.
    pub struct Event: 44 {
        kind: u32 = 0,
        unit: BlockRef<Unit> = 4,
        /// The low byte is the number of a kind.
        order_kind: u32 = 8,
        count: i32 = 8,
        all: i32 = 8,
        order: BlockRef<Order> = 8,
        attacker: BlockRef<Unit> = 8,
        duration: i32 = 8,
        queued: i32 = 12,
        name: [u8; 32] = 12,
        conditions: u32 = 12,
        target: BlockRef<Unit> = 16,
        has_pos: i32 = 20,
        pos: Vec3 = 24,
        ticks: i32 = 36,
        radius: i32 = 40,
    }
}

impl Event {
    /// The order that the event gives, or `None` when its kind or its target is not one.
    fn making(self) -> Option<Making> {
        let kind = self.order_kind().get();
        if !is_known(kind) {
            return None;
        }
        let target = valid_unit_or_null(self.target().get())?;
        let pos = (self.has_pos().get() != 0).then(|| self.pos().get());
        Some(Making::numbered(kind as u8).on(target).at(pos).ticks(self.ticks().get()).radius(self.radius().get()))
    }
}

/// Applies an event, or returns `None` for one that changes nothing.
pub fn apply(event: Event, size: u32) -> Option<()> {
    const HEADER: u32 = 8;
    if size < HEADER {
        return None;
    }
    let kind = event.kind().get();
    let payload_size = match kind {
        288 | 289 | 295 => 44,
        290 | 293 | 294 | 296 => 12,
        291 => HEADER,
        292 => 16,
        _ => return None,
    };
    if size < payload_size {
        return None;
    }
    if kind == 292 {
        let order = valid_order(event.order().get())?;
        order.sub_flags().update(|flags| flags | event.conditions().get());
        return Some(());
    }
    let unit = valid_unit(event.unit().get())?;
    match kind {
        288 => add_order(unit, event.making()?, event.queued().get() != 0),
        289 => queue_build(unit, event.count().get(), event.name().get()),
        290 => delete_orders(unit, event.all().get() != 0),
        291 => be_carried(unit),
        293 => {
            if let Some(attacker) = valid_unit_or_null(event.attacker().get())? {
                attacked(unit, attacker);
            }
        }
        294 => paralyze(unit, event.duration().get()),
        295 => command(unit, event.making()?, event.queued().get() != 0),
        _ => return cancel(unit, event.order_kind().get()),
    }
    Some(())
}

fn be_carried(unit: Unit) {
    if let Some(carrier) = follow(unit.carrier().get()) {
        delete_orders(unit, false);
        insert_front(unit, Making::new(Kind::BeCarried).on(carrier).make());
    }
}

/// Adds to the time for which a unit is paralyzed.
fn paralyze(unit: Unit, duration: i32) {
    let paralyzed = Kind::Paralyze.number();
    match first_order(unit).filter(|first| first.kind().get() == paralyzed) {
        Some(first) => first.ticks().update(|ticks| ticks.wrapping_add(duration)),
        None => insert_front(unit, Making::numbered(paralyzed).ticks(duration).make()),
    }
}

/// Ends the first order of a kind, or returns `None` when the unit has none.
fn cancel(unit: Unit, kind: u32) -> Option<()> {
    if !is_known(kind) {
        return None;
    }
    let kind = kind as u8;
    let list = follow(list_of(unit, table_flags(kind)).get());
    let order = crate::block::orders_from(list).find(|order| order.kind().get() == kind)?;
    delete(unit, order);
    Some(())
}

/// Gives a unit a player's order, which when queued a second time goes again.
fn command(unit: Unit, making: Making, queued: bool) {
    if queued {
        let first = first_order(unit);
        if let Some(order) = making.taken_out(first) {
            remove(unit, order, first);
            return;
        }
    }
    add_order(unit, making, queued);
}

/// Queues so many units of a type at a factory, or with a negative count takes them out again.
fn queue_build(unit: Unit, count: i32, mut name: [u8; 32]) {
    name[31] = 0;
    let is_weapon = [b"MAKENUKE", b"MAKEANTI"].iter().any(|weapon| name.windows(weapon.len()).any(|part| part == *weapon));
    let (kind, built) = if is_weapon {
        (Kind::BuildWeapon, 0)
    } else {
        let Some(unit_type) = find_unit_type(&name) else {
            return;
        };
        (if is_mobile(unit) { Kind::MobileBuild } else { Kind::BuildingBuild }, unit_type as i32)
    };
    let kind = kind.number();
    let list = list_of(unit, table_flags(kind));
    let orders = || crate::block::orders_from(follow(list.get()));
    let is_same = |order: &Order| order.kind().get() == kind && order.ticks().get() == built;
    if count > 0 {
        match orders().last().filter(is_same) {
            Some(last) => last.radius().update(|left| left.wrapping_add(count)),
            None => add_order(unit, Making::numbered(kind).ticks(built).radius(count), true),
        }
        return;
    }
    let mut count = count;
    while let Some(last) = orders().filter(is_same).last() {
        let left = last.radius();
        if left.get() > count.wrapping_neg() {
            left.set(left.get().wrapping_add(count));
            break;
        }
        count = count.wrapping_add(left.get());
        delete(unit, last);
    }
}

/// Has a unit that is free go after its attacker, or at least turn its weapons on it.
fn attacked(unit: Unit, attacker: Unit) {
    const FIRST_WEAPON: u32 = 0;
    let def = def(unit);
    let player = owner(unit);
    if attacker.def_index().get() == 0 || player.active().get() == 0 || !matches!(player.controller().get(), HUMAN | COMPUTER) {
        return;
    }
    if !def_has(def, trait1::ARMED | trait1::KAMIKAZE) || !is_built(unit) || holds_ally(unit, attacker) {
        return;
    }
    let is_free = first_order(unit).is_none_or(|first| is_marked(first, mark::IDLE));
    let goes = is_free
        && !ignores(def, attacker)
        && !weapon_ignores(def, FIRST_WEAPON, attacker)
        && weapon_can_reach(unit, Some(attacker), FIRST_WEAPON as i32)
        && hooks::can_attack(unit, attacker)
        && attack_order(unit, None, attacker, false);
    if !goes && unit_has(unit, flag::FIRE_ORDER) {
        turn_free_weapons(unit, attacker, true);
    }
}
