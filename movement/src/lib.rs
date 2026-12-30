//! The movement module (`specs/movement.md`): the slots of its manifest entry, but for those of `build.rs`.
#![no_std]

mod block;
mod build;
mod effect;
mod event;
mod goal;
mod import;
mod math;
mod steer;
mod tables;
mod target;
mod traffic;
mod travel;

use block::follow;
use btm_abi::{BlockRef, OrderFx, Unit, Word};
use event::{Event, PathEvent};
use goal::Goal;
use target::Target;

#[no_mangle]
pub static g_simGlobals: Word = Word::new(0);
#[no_mangle]
pub static g_extTdf: Word = Word::new(0);

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

#[no_mangle]
pub extern "C" fn Apply(event: Event, size: u32) -> i32 {
    event::apply(event, size).is_some() as i32
}

#[no_mangle]
pub extern "C" fn ApplyPathEvent(event: PathEvent, size: u32, waypoints: u32) {
    event::apply_path(event, size, waypoints);
}

#[no_mangle]
pub extern "C" fn UpdateMotion(unit: Unit) {
    let Some(motion) = follow(unit.motion().get()) else { return };
    let Some(def) = follow(unit.def().get()) else { return };
    if let Some(goal) = Goal::of_motion(motion) {
        goal.tick(motion);
        steer::steer(goal, unit, motion, def);
    }
    travel::travel(unit, motion, def);
    travel::update_rate(unit, motion, def);
    effect::sfx_occupy(unit);
}

#[no_mangle]
pub extern "C" fn HasNetState(unit: Unit) -> i32 {
    let has_state = |motion| Goal::of_motion(motion).is_some_and(|goal| goal::has_net_state(goal, motion));
    follow(unit.motion().get()).is_some_and(has_state) as i32
}

#[no_mangle]
pub extern "C" fn TargetType(target: BlockRef<OrderFx>) -> i32 {
    follow(target).and_then(Target::of).map_or(0, Target::kind)
}

#[no_mangle]
pub extern "C" fn UnitTarget(unit: Unit) -> BlockRef<OrderFx> {
    let goal = follow(unit.motion().get()).and_then(|motion| follow(motion.obj().get()));
    goal.map_or(BlockRef::new(0), |goal| goal.target().get())
}
