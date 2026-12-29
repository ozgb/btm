//! The frame that runs orders (`specs/orders.md`, section 4): `RunOrders`, `RunSecondaryOrders`, and what a run has to work with.
use crate::block::{
    def, first_order, follow, has, is_aircraft, is_mobile, next, on, owner, target, ticks, Vec3, COMPUTER, HUMAN,
};
use crate::effect;
use crate::event::{speak, Text, Voice};
use crate::hooks;
use crate::import::{random_int, set_target};
use crate::kind::{named, Named};
use crate::kinds::*;
use crate::list::{add_marks, delete, delete_orders, insert_command, insert_front, is_marked, move_to_back, remove_marks, Making, NEVER};
use crate::otable::Kind;
use btm_abi::{Order, Unit, UnitDef};

/// What becomes of an order after a run. The numbers in brackets are the results of the spec.
#[derive(Clone, Copy)]
pub enum Outcome {
    /// It starts over (0).
    Restart,
    /// It goes on with the next state (1).
    Next,
    /// It waits in its state (2 and 4).
    Stay,
    /// It runs again after a second or so (3).
    Retry,
    /// It ends (5 and 8).
    End,
    /// It goes behind the others (6).
    ToBack,
    /// It can't be: all orders of the unit end (7).
    EndAll,
    /// It ends when there is another, else starts over after a second or so (9).
    Repeat,
}

/// A run of an order: the unit, its type, and the conditions that have come about.
#[derive(Clone, Copy)]
pub struct Run {
    pub unit: Unit,
    pub order: Order,
    pub code: u32,
    pub def: UnitDef,
}

impl Run {
    pub fn new(unit: Unit, order: Order, code: u32) -> Self {
        Run { unit, order, code, def: def(unit) }
    }

    /// Whether any of the conditions has come about.
    pub fn is_on(&self, conditions: u32) -> bool {
        has(self.code, conditions)
    }

    pub fn state(&self) -> u8 {
        self.order.state().get()
    }

    pub fn set_state(&self, state: u8) {
        self.order.state().set(state);
    }

    pub fn pos(&self) -> Vec3 {
        self.order.pos().get()
    }

    pub fn target(&self) -> Option<Unit> {
        target(self.order)
    }

    pub fn set_target(&self, target: Option<Unit>) {
        set_target(self.order, target);
    }

    pub fn ticks(&self) -> i32 {
        self.order.ticks().get()
    }

    pub fn set_ticks(&self, ticks: i32) {
        self.order.ticks().set(ticks);
    }

    pub fn radius(&self) -> i32 {
        self.order.radius().get()
    }

    pub fn set_radius(&self, radius: i32) {
        self.order.radius().set(radius);
    }

    /// Waits on these conditions only.
    pub fn wait_on(&self, conditions: u32) {
        self.order.flags().set(conditions);
    }

    /// Waits on these conditions too.
    pub fn also_on(&self, conditions: u32) {
        self.order.flags().update(|flags| flags | conditions);
    }

    /// Waits on nothing: the next frame runs the order.
    pub fn wait_on_nothing(&self) {
        self.order.flags().set(0);
    }

    /// Waits for a number of ticks too.
    pub fn wake_in(&self, delay: i32) {
        self.also_on(on::WAKE);
        self.order.wake_frame().set(ticks().wrapping_add(delay as u32));
    }

    pub fn is_last(&self) -> bool {
        self.order.next().get().is_null()
    }

    /// Whether the unit is an aircraft that can move.
    pub fn can_fly(&self) -> bool {
        is_mobile(self.unit) && is_aircraft(self.def)
    }

    pub fn speak(&self, voice: Voice, text: Text) {
        speak(self.unit, voice, text);
    }

    pub fn complain(&self, text: Text) {
        self.speak(Voice::Cant, text);
    }

    /// Says once what an order that a player gave does.
    pub fn announce(&self, text: Text) {
        use crate::block::mark::ANNOUNCE;
        if is_marked(self.order, ANNOUNCE) {
            remove_marks(self.order, ANNOUNCE);
            self.speak(Voice::Ok, text);
        }
    }

    pub fn busy_for(&self, delay: u32) {
        effect::busy(self.unit, ticks().wrapping_add(delay));
    }

    /// Puts an order of another kind before this one.
    pub fn go_first(&self, making: Making) {
        insert_front(self.unit, making.make());
    }
}

/// Runs an order of its kind.
pub fn run_kind(run: &Run) -> Outcome {
    let kind = match named(run.order.kind().get()) {
        Named::Kind(kind) => kind,
        Named::Other => return Outcome::End,
        Named::Outside => return Outcome::EndAll,
    };
    match kind {
        Kind::Ready => Outcome::End,
        Kind::Activate => switch::activate(run),
        Kind::AirStrike => air_attack::air_strike(run),
        Kind::AirToAir => air_attack::air_to_air(run),
        Kind::AirToGround => air_attack::air_to_ground(run),
        Kind::AirToGroundHover => air_attack::air_to_ground_hover(run),
        Kind::AttackChase => attack::chase(run),
        Kind::AttackKamikaze => attack::kamikaze(run),
        Kind::AttackNoMove => attack::no_move(run),
        Kind::AttackSpecial => attack::special(run),
        Kind::AttackUType => attack::unit_type(run),
        Kind::BeCarried => transport::be_carried(run),
        Kind::BuildingBuild => build::building_build(run),
        Kind::BuildWeapon => build::build_weapon(run),
        Kind::Capture => capture::capture(run),
        Kind::CloakOff => switch::cloak_off(run),
        Kind::CloakOn => switch::cloak_on(run),
        Kind::Deactivate => switch::deactivate(run),
        Kind::FollowGround => guard::follow_ground(run),
        Kind::GetBuilt => build::get_built(run),
        Kind::GroundPickup => transport::ground_pickup(run),
        Kind::GroundUnload => transport::ground_unload(run),
        Kind::GuardNoMove => guard::guard_no_move(run),
        Kind::HelpBuild => build::help_build(run),
        Kind::MakeSelectable => switch::make_selectable(run),
        Kind::MobileBuild => build::mobile_build(run),
        Kind::MoveGround => ground_move::move_ground(run),
        Kind::Paralyze => switch::paralyze(run),
        Kind::Park => ground_move::park(run),
        Kind::Patrol => patrol::patrol(run),
        Kind::QMove | Kind::QPatrol => idle::queued_move(run),
        Kind::Reclaim => reclaim::reclaim(run),
        Kind::ReclaimUnit => reclaim::reclaim_unit(run),
        Kind::RepairPatrol => patrol::repair_patrol(run),
        Kind::RepairUnit => repair::repair_unit(run),
        Kind::RepairUnitNoMove => repair::repair_unit_no_move(run),
        Kind::Resurrect => resurrect::resurrect(run),
        Kind::SelfDestruct | Kind::SelfDestructFg => switch::self_destruct(run),
        Kind::SelfRepair => repair::self_repair(run),
        Kind::Standby => idle::standby(run),
        Kind::StandbyMine => idle::standby_mine(run),
        Kind::StandingFireOrder => switch::standing_fire_order(run),
        Kind::StandingMoveOrder => switch::standing_move_order(run),
        Kind::Stop => switch::stop(run),
        Kind::Suppress => attack::suppress(run),
        Kind::Teleport => transport::teleport(run),
        Kind::VtolEvade => air_attack::evade(run),
        Kind::VtolFollow => guard::vtol_follow(run),
        Kind::VtolGetRepaired => repair::vtol_get_repaired(run),
        Kind::VtolHelpBuild => build::vtol_help_build(run),
        Kind::VtolLandIfCan => landing::land_if_can(run),
        Kind::VtolLanding => landing::land_on_pad(run),
        Kind::VtolMobileBuild => build::vtol_mobile_build(run),
        Kind::VtolMove => ground_move::vtol_move(run),
        Kind::VtolPatrol => patrol::vtol_patrol(run),
        Kind::VtolPickup => transport::vtol_pickup(run),
        Kind::VtolReclaim => reclaim::vtol_reclaim(run),
        Kind::VtolReclaimUnit => reclaim::vtol_reclaim_unit(run),
        Kind::VtolRepairPatrol => patrol::vtol_repair_patrol(run),
        Kind::VtolRepairUnit => repair::vtol_repair_unit(run),
        Kind::VtolSeekAttack => air_attack::seek_attack(run),
        Kind::VtolSeekGuard => guard::seek_guard(run),
        Kind::VtolStandby => idle::vtol_standby(run),
        Kind::VtolUnload => transport::vtol_unload(run),
        Kind::Wait => idle::wait(run),
        Kind::WaitForAttack => idle::wait_for_attack(run),
    }
}

/// Gives a unit with no order the one its type has for that.
fn add_default_order(unit: Unit) {
    let player = owner(unit);
    let kind = def(unit).default_order().get();
    if player.active().get() != 0 && matches!(player.controller().get(), HUMAN | COMPUTER) && kind != 0 {
        insert_command(unit, kind);
    }
}

/// The end of a second, and up to `range` ticks more.
fn wake_after_a_second(run: &Run, range: i32) {
    run.also_on(on::WAKE);
    let more = random_int(range) as u32;
    run.order.wake_frame().set(ticks().wrapping_add(30).wrapping_add(more));
}

fn next_state(run: &Run) {
    run.set_state(run.state().wrapping_add(1));
}

/// Runs the first order of a unit until it waits.
pub fn run_orders(unit: Unit) {
    use crate::block::mark::REPEATED;
    hooks::end_refused(unit);
    loop {
        let Some(order) = first_order(unit) else {
            add_default_order(unit);
            return;
        };
        if ticks() >= order.wake_frame().get() {
            order.wake_frame().set(NEVER);
            order.sub_flags().update(|flags| flags | on::WAKE);
        }
        let awaited = order.flags().get();
        let pending = (order.sub_flags().get() | unit.net_dirty_flags().get() as u32) & awaited;
        if awaited != 0 && pending == 0 {
            return;
        }
        effect::clear_net_dirty(unit, pending);
        if has(pending, on::TARGET_CLOAKED) {
            effect::clear_targets(unit);
        }
        order.sub_flags().update(|flags| flags & !pending);
        order.flags().set(0);
        let run = Run::new(unit, order, pending);
        match run_kind(&run) {
            Outcome::Restart => run.set_state(0),
            Outcome::Next => next_state(&run),
            Outcome::Stay => {}
            Outcome::Retry => wake_after_a_second(&run, 15),
            Outcome::End => delete(unit, order),
            Outcome::ToBack => move_to_back(unit, order),
            Outcome::Repeat => {
                add_marks(order, REPEATED);
                if run.is_last() {
                    run.set_state(0);
                    wake_after_a_second(&run, 30);
                } else {
                    delete(unit, order);
                }
            }
            Outcome::EndAll => {
                delete_orders(unit, true);
                return;
            }
        }
    }
}

/// Runs each order of the second list that is due.
pub fn run_secondary_orders(unit: Unit) {
    let mut order = follow(unit.second_list().get());
    while let Some(now) = order {
        if now.flags().get() != 0 && ticks() < now.wake_frame().get() {
            order = next(now);
            continue;
        }
        now.flags().set(0);
        let run = Run::new(unit, now, 0);
        match run_kind(&run) {
            Outcome::Restart => run.set_state(0),
            Outcome::Next => next_state(&run),
            Outcome::Stay => {}
            Outcome::Retry => wake_after_a_second(&run, 15),
            Outcome::ToBack | Outcome::EndAll => {
                delete(unit, now);
                return;
            }
            Outcome::End | Outcome::Repeat => delete(unit, now),
        }
        order = follow(unit.second_list().get());
    }
}
