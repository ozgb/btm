//! The hooks of `hooks.rs` in the build without the feature `mods`: the engine's own answers.
use crate::block::Cell2;
use crate::effect::{self, ALL_WEAPONS};
use crate::group::{GroupCommand, Item, Range};
use crate::run::Run;
use btm_abi::{Order, Unit};

pub enum Work {
    Repair,
    HelpBuild,
    Reclaim,
}

pub fn can_build(_unit: Unit, _order: Order, _unit_type: u16) -> bool {
    true
}

pub fn ask_command(_command: GroupCommand, _range: Range, _target: Option<Unit>, _item: impl Fn(i32, Unit) -> Option<Item>) -> bool {
    false
}

pub fn command_kind(_index: i32) -> u8 {
    0
}

pub fn can_target(_unit: Unit, _weapon: u32, _target: Unit) -> bool {
    true
}

pub fn can_attack(_unit: Unit, _target: Unit) -> bool {
    true
}

pub fn may_work(_unit: Unit, _work: Work) -> bool {
    true
}

pub fn guard_worked(_order: Order) {}

pub fn may_guard_move(_unit: Unit, _guarded: Unit, _order: Order) -> bool {
    true
}

pub fn clear_site(_builder: Unit, _unit_type: u16, _cell: Cell2, _size: Cell2, _tries: i32) {}

pub fn carry_mark(_order: Order, _from: Order) {}

pub fn mark_attack(_order: Order, _from: Option<Order>, _goal: Unit) {}

pub fn is_refused(_unit: Unit, _order: Order) -> bool {
    false
}

pub fn end_refused(_unit: Unit) {}

pub fn reaches_out_of_water(_unit: Unit, _weapon: u32, _target: Unit) -> bool {
    false
}

pub fn claim_for_work(run: &Run) {
    effect::claim(run.unit, ALL_WEAPONS);
}

pub fn capture_level(unit: Unit) -> i32 {
    unit.kill_count().get() as i32 / 5
}

pub fn reclaim_factor(unit: Unit) -> i32 {
    unit.kill_count().get() as i32 / 5 + 1
}
