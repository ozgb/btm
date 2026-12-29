//! `ExpandGroupCommand`: a command to a group of units as one order for each (`specs/orders.md`, section 4).
use crate::block::{
    def, def_can, def_has, first_order, has, is_aircraft, mark, reference_or_null, same, trait1, trait2, unit_after, valid_unit, valid_unit_or_null, Vec3,
};
use crate::effect::{self, Command};
use crate::hooks;
use crate::import::Place;
use crate::kind::{is_known, table_flags};
use crate::list::Making;
use crate::order_type::{order_type, Mode};
use crate::otable::Kind;
use crate::vector::{add, distance_squared, sub, whole};
use btm_abi::{record, BlockRef, Unit};

/// The most units that a command names, each by its place after the first.
pub const RANGE: i32 = 512;

record! {
    pub struct GroupCommand: 112 {
        kind: u32 = 0,
        first: BlockRef<Unit> = 4,
        /// 0 for the kind `order_kind`, else a mode of `GetOrderType`.
        mode: u32 = 8,
        order_kind: u32 = 12,
        queued: u32 = 16,
        target: BlockRef<Unit> = 20,
        has_pos: i32 = 24,
        pos: Vec3 = 28,
        ticks: i32 = 40,
        radius: i32 = 44,
        members: [u32; 16] = 48,
    }
}

/// The kinds of group command.
pub const ORDER: u32 = 297;
pub const BUILD: u32 = 298;

/// The units that the command may name.
#[derive(Clone, Copy)]
pub struct Range {
    pub first: Unit,
    pub count: i32,
}

impl Range {
    pub fn units(self) -> impl Iterator<Item = (i32, Unit)> {
        (0..self.count).map(move |index| (index, unit_after(self.first, index as u32)))
    }
}

/// What a unit of the group is to get: the number of a kind of order, and whether the order takes one like it out of the unit's list
/// instead of going in.
pub type Item = (u8, bool);

/// Gives each unit of the group its order, and returns how many there are.
pub fn expand(command: GroupCommand, size: u32) -> i32 {
    if size < <GroupCommand as btm_abi::Record>::SIZE {
        return 0;
    }
    let Some(first) = valid_unit(command.first().get()) else {
        return 0;
    };
    let units_after = crate::block::game().units_end().get().number(command.first().get());
    let range = Range { first, count: (units_after + 1).min(RANGE) };
    match command.kind().get() {
        ORDER => give_orders(command, range),
        BUILD => give_builds(command, range),
        _ => 0,
    }
}

impl GroupCommand {
    fn is_member(self, index: i32) -> bool {
        self.members().item(index as usize >> 5).get() >> (index & 31) & 1 != 0
    }

    fn place(self) -> Option<Vec3> {
        (self.has_pos().get() != 0).then(|| self.pos().get())
    }

    fn give(self, unit: Unit, kind: u8, target: Option<Unit>, pos: Option<Vec3>) {
        effect::command(
            unit,
            Command {
                kind: kind as u32,
                queue: self.queued().get(),
                target: reference_or_null(target),
                has_pos: pos.is_some() as i32,
                pos: pos.unwrap_or_default(),
                ticks: self.ticks().get(),
                radius: self.radius().get(),
            },
        );
    }

    fn takes_out(self, unit: Unit, making: impl FnOnce() -> Making) -> bool {
        self.queued().get() != 0 && making().taken_out(first_order(unit)).is_some()
    }
}

/// The builders of the group each get an order to build at the place.
fn give_builds(command: GroupCommand, range: Range) -> i32 {
    let kind_for = |unit: Unit| {
        let def = def(unit);
        let kind = if is_aircraft(def) { Kind::VtolMobileBuild } else { Kind::MobileBuild };
        def_has(def, trait1::BUILDER).then(|| kind.number())
    };
    let asked = hooks::ask_command(command, range, None, |index, unit| {
        let kind = command.is_member(index).then(|| kind_for(unit))??;
        Some((kind, command.takes_out(unit, || Making::numbered(kind).at(command.place()))))
    });
    let mut count = 0;
    for (index, unit) in range.units() {
        if !command.is_member(index) || !def_has(def(unit), trait1::BUILDER) || (asked && hooks::command_kind(index) == 0) {
            continue;
        }
        if let Some(kind) = kind_for(unit) {
            command.give(unit, kind, None, command.place());
            count += 1;
        }
    }
    count
}

/// A command with what all its orders have in common.
struct Orders {
    command: GroupCommand,
    mode: u32,
    /// The unit that the orders are about, which gets none itself.
    target: Option<Unit>,
    /// The middle of the units that get an order, and the square of how far from it one still keeps its place in the group.
    middle: Vec3,
    spread: i32,
}

impl Orders {
    fn is_for(&self, index: i32, unit: Unit) -> bool {
        self.command.is_member(index) && !self.target.is_some_and(|target| same(target, unit))
    }

    fn kind_for(&self, unit: Unit) -> u8 {
        if self.mode == 0 {
            return self.command.order_kind().get() as u8;
        }
        Mode::of(self.mode).map_or(0, |mode| order_type(mode, unit, self.target, Place::from(self.command.pos())))
    }

    /// Whether the unit has no use for an order of the kind.
    fn is_useless(&self, unit: Unit, kind: u8) -> bool {
        let def = def(unit);
        kind == 0
            || (kind == Kind::StandingFireOrder.number() && !def_can(def, trait2::FIRE_STAND_ORDERS))
            || (kind == Kind::StandingMoveOrder.number() && !def_can(def, trait2::MOBILE_STAND_ORDERS))
    }

    /// The command's place, or for a kind that keeps the group's shape the one beside it.
    fn place_for(&self, unit: Unit, kind: u8) -> Option<Vec3> {
        let pos = self.command.place()?;
        let at = unit.pos().get();
        if !has(table_flags(kind), mark::KEEPS_SHAPE) || distance_squared(at, self.middle) > self.spread {
            return Some(pos);
        }
        let beside = sub(add(pos, at), self.middle);
        Some([beside[0], pos[1], beside[2]])
    }

    fn item(&self, unit: Unit) -> Option<Item> {
        let kind = self.kind_for(unit);
        if self.is_useless(unit, kind) {
            return None;
        }
        let making = || Making::numbered(kind).on(self.target).at(self.place_for(unit, kind));
        Some((kind, self.command.takes_out(unit, making)))
    }
}

fn give_orders(command: GroupCommand, range: Range) -> i32 {
    let Some(target) = valid_unit_or_null(command.target().get()) else {
        return 0;
    };
    let mode = command.mode().get();
    let order_kind = command.order_kind().get();
    if mode == 0 && !is_known(order_kind) {
        return 0;
    }
    let is_about_target = if mode == 0 {
        has(table_flags(order_kind as u8), mark::TARGET)
    } else {
        !matches!(Mode::of(mode), Some(Mode::Unload | Mode::Stop | Mode::Build))
    };
    let target = target.filter(|_| is_about_target);
    let mut orders = Orders { command, mode, target, middle: [0; 3], spread: 0 };
    let (mut members, mut x, mut z) = (0i32, 0i32, 0i32);
    for (index, unit) in range.units() {
        if orders.is_for(index, unit) {
            let pos = unit.pos().get();
            members += 1;
            x = x.wrapping_add(whole(pos[0]));
            z = z.wrapping_add(whole(pos[2]));
        }
    }
    if members == 0 {
        return 0;
    }
    orders.middle = [(x / members).wrapping_mul(65536), 0, (z / members).wrapping_mul(65536)];
    orders.spread = members.wrapping_mul(3000);
    let asked = hooks::ask_command(command, range, target, |index, unit| orders.is_for(index, unit).then(|| orders.item(unit))?);
    let mut count = 0;
    for (index, unit) in range.units() {
        if !orders.is_for(index, unit) {
            continue;
        }
        let kind = if asked { hooks::command_kind(index) } else { orders.kind_for(unit) };
        if !orders.is_useless(unit, kind) {
            command.give(unit, kind, target, orders.place_for(unit, kind));
            count += 1;
        }
    }
    count
}
