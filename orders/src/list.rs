//! Making orders, and the two lists of a unit's orders (`specs/orders.md`, section 4, "Orders").
use crate::block::{first_order, follow, has, is_mobile, mark, on, orders_from, record_of, reference, same, target, ticks, Vec3};
use crate::effect;
use crate::import::{allocate_order, find_script, free_order, link_new, send_script_call, set_target, unit_target};
use crate::kind::table_flags;
use crate::otable::Kind;
use crate::run::{run_kind, Run};
use btm_abi::{BlockRef, Field, Order, OrderFx, Unit};

pub const NEVER: u32 = 0xffff_ffff;

/// What an order is made with. The three words mean something else to each kind.
#[derive(Clone, Copy)]
pub struct Making {
    kind: u8,
    target: Option<Unit>,
    pos: Option<Vec3>,
    ticks: i32,
    radius: i32,
    progress: i32,
}

impl Making {
    /// An order of the kind numbered `kind`.
    pub fn numbered(kind: u8) -> Self {
        Making { kind, target: None, pos: None, ticks: 0, radius: 0, progress: 0 }
    }

    pub fn new(kind: Kind) -> Self {
        Self::numbered(kind.number())
    }

    pub fn on(self, target: impl Into<Option<Unit>>) -> Self {
        Making { target: target.into(), ..self }
    }

    pub fn at(self, pos: impl Into<Option<Vec3>>) -> Self {
        Making { pos: pos.into(), ..self }
    }

    pub fn ticks(self, ticks: i32) -> Self {
        Making { ticks, ..self }
    }

    pub fn radius(self, radius: i32) -> Self {
        Making { radius, ..self }
    }

    /// How far the order may take the unit from its place, 0 for any distance.
    pub fn leash(self, progress: i32) -> Self {
        Making { progress, ..self }
    }

    pub fn make(self) -> Order {
        let mut flags = table_flags(self.kind);
        if self.target.is_none() {
            flags &= !mark::TARGET;
        }
        if self.pos.is_none() {
            flags &= !mark::POSITION;
        }
        let order = allocate_order();
        link_new(order, self.target);
        if !has(flags, mark::TARGET) {
            set_target(order, None);
        }
        order.kind().set(self.kind);
        order.state().set(0);
        order.flags().set(0);
        order.sub_flags().set(0);
        order.wake_frame().set(NEVER);
        order.pos().set(self.pos.unwrap_or_default());
        order.start().set([0; 2]);
        order.cached().set(0);
        order.ticks().set(self.ticks);
        order.radius().set(self.radius);
        order.progress().set(self.progress);
        order.created().set(ticks());
        order.unit().set(BlockRef::new(0));
        order.next().set(BlockRef::new(0));
        order.attached().set(BlockRef::new(0));
        order.flags_42().set(flags);
        order
    }

    /// The order of a unit's list that this one, queued, takes out in place of going in: one of the kind, with the target and near the
    /// place.
    pub fn taken_out(self, first: Option<Order>) -> Option<Order> {
        const NEAR: u32 = 0x10_0000;
        let is_near = |a: i32, b: i32| (a.wrapping_sub(b) as u32).wrapping_add(NEAR) <= 2 * NEAR;
        orders_from(first).find(|order| {
            order.kind().get() == self.kind
                && self.target.is_none_or(|goal| target(*order).is_some_and(|target| same(target, goal)))
                && self.pos.is_none_or(|pos| {
                    let [x, _, z] = order.pos().get();
                    is_near(pos[0], x) && is_near(pos[2], z)
                })
        })
    }
}

pub fn marks(order: Order) -> u32 {
    order.flags_42().get()
}

pub fn is_marked(order: Order, bits: u32) -> bool {
    has(marks(order), bits)
}

pub fn add_marks(order: Order, bits: u32) {
    order.flags_42().update(|marks| marks | bits);
}

pub fn remove_marks(order: Order, bits: u32) {
    order.flags_42().update(|marks| marks & !bits);
}

/// Makes an order one of another kind, with the target and the position it has.
pub fn change_kind(order: Order, kind: u8) {
    const KEPT: u32 = mark::TARGET | mark::POSITION;
    order.kind().set(kind);
    order.flags_42().set(table_flags(kind) & !KEPT | marks(order) & KEPT);
}

/// A field that names an order of a list: the unit's, or the order's before it.
type Link = Field<BlockRef<Order>>;

/// The start of the list that holds the orders with these marks.
pub fn list_of(unit: Unit, marks: u32) -> Link {
    if has(marks, mark::SECOND_LIST) {
        unit.second_list()
    } else {
        unit.list()
    }
}

/// The links from one on, up to the end's, which names no order.
fn links_from(start: Link) -> impl Iterator<Item = Link> {
    core::iter::successors(Some(start), |link| follow(link.get()).map(Order::next))
}

/// The link that ends the list.
fn end_of(start: Link) -> Link {
    links_from(start).last().unwrap_or(start)
}

/// Puts an order before all others of its list. One that goes before a command is one too.
pub fn insert_front(unit: Unit, order: Order) {
    let start = list_of(unit, marks(order));
    let first = start.get();
    order.unit().set(reference(unit));
    order.next().set(first);
    if let Some(first) = follow(first) {
        add_marks(order, marks(first) & mark::COMMAND);
    }
    start.set(reference(order));
}

pub fn add_tail(unit: Unit, order: Order) {
    end_of(list_of(unit, marks(order))).set(reference(order));
    order.unit().set(reference(unit));
    order.next().set(BlockRef::new(0));
}

/// Puts an order after the one that was queued last, or at the end of the first list.
fn insert_queued(unit: Unit, order: Order) {
    order.unit().set(reference(unit));
    add_marks(order, mark::LAST_QUEUED);
    let mut link = unit.list();
    while let Some(before) = follow(link.get()) {
        link = before.next();
        if is_marked(before, mark::LAST_QUEUED) {
            remove_marks(before, mark::LAST_QUEUED);
            break;
        }
    }
    order.next().set(link.get());
    link.set(reference(order));
}

pub fn insert_command(unit: Unit, kind: u8) {
    let order = Making::numbered(kind).make();
    add_marks(order, mark::COMMAND);
    insert_front(unit, order);
}

pub fn move_to_back(unit: Unit, order: Order) {
    let link = links_from(unit.list()).find(|link| link.get().offset() == reference(order).offset());
    link.unwrap_or_else(|| end_of(unit.list())).set(order.next().get());
    end_of(unit.list()).set(reference(order));
    order.next().set(BlockRef::new(0));
}

/// Marks an order that ends behind the unit's first, and ends it. It is out of its list.
fn end_behind(order: Order, first: Option<Order>) {
    if !first.is_some_and(|first| same(first, order)) {
        add_marks(order, mark::KEEPS_WEAPONS);
    }
    end(order);
}

/// Takes an order out of its list and ends it. `first` is the one that has the unit's weapons.
pub fn remove(unit: Unit, order: Order, first: Option<Order>) {
    let mut link = list_of(unit, marks(order));
    while let Some(other) = follow(link.get()) {
        if same(other, order) {
            link.set(order.next().get());
            end_behind(order, first);
            return;
        }
        link = other.next();
    }
}

pub fn delete(unit: Unit, order: Order) {
    remove(unit, order, first_order(unit));
}

/// Ends the orders of the first list, but for those that stay unless it is `all`.
fn clear_first_list(unit: Unit, all: bool) {
    let first = first_order(unit);
    let mut link = unit.list();
    while let Some(order) = follow(link.get()) {
        if !all && is_marked(order, mark::STAYS) {
            link = order.next();
            continue;
        }
        link.set(order.next().get());
        end_behind(order, first);
    }
}

/// Ends the unit's orders, but for those that stay unless it is `all`.
pub fn delete_orders(unit: Unit, all: bool) {
    clear_first_list(unit, all);
    if !all {
        return;
    }
    while let Some(order) = follow(unit.second_list().get()) {
        let first = first_order(unit);
        unit.second_list().set(order.next().get());
        end_behind(order, first);
    }
}

/// Gives a unit an order, after the others or, without the queue, in place of them.
pub fn add_order(unit: Unit, making: Making, queued: bool) {
    let order = making.make();
    if !queued && !is_marked(order, mark::KEEPS_OTHERS) {
        clear_first_list(unit, false);
    }
    if !is_marked(order, mark::SECOND_LIST) {
        while let Some(first) = first_order(unit).filter(|first| is_marked(*first, mark::COMMAND)) {
            remove(unit, first, Some(first));
        }
    }
    add_marks(order, if queued { mark::GIVEN } else { mark::GIVEN | mark::ANNOUNCE });
    if is_marked(order, mark::SECOND_LIST | mark::IN_FRONT) {
        insert_front(unit, order);
    } else {
        insert_queued(unit, order);
    }
}

/// Ends an order, which is in no list any more.
fn end(order: Order) {
    let unit = record_of(order.unit().get());
    if has(order.flags().get(), on::DELETED) {
        run_kind(&Run::new(unit, order, on::DELETED));
    }
    stop_building_script(unit, order);
    if is_mobile(unit) {
        let current = unit_target(unit);
        let attached = order.attached().get();
        if !attached.is_null() {
            if current.offset() == attached.offset() {
                effect::set_target(unit, NO_TARGET);
            }
            effect::destroy_target(unit, attached);
        }
        order.attached().set(NO_TARGET);
    }
    if !is_marked(order, mark::KEEPS_WEAPONS) {
        effect::release(unit);
    }
    effect::unlink(order);
    free_order(order);
}

/// No target of movement's.
pub const NO_TARGET: BlockRef<OrderFx> = BlockRef::new(0);

pub fn start_building_script(unit: Unit, order: Order, heading: u16) {
    let script = find_script(unit, c"StartBuilding");
    effect::start_script(unit, script, Some(heading as u32));
    send_script_call(unit, script, Some(heading as i32));
    add_marks(order, mark::SCRIPT_STARTED);
}

pub fn stop_building_script(unit: Unit, order: Order) {
    if is_marked(order, mark::SCRIPT_STARTED) {
        let script = find_script(unit, c"StopBuilding");
        effect::start_script(unit, script, None);
        send_script_call(unit, script, None);
        remove_marks(order, mark::SCRIPT_STARTED);
    }
}
