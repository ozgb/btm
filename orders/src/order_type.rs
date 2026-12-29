//! `GetOrderType`: the kind of order that a click or a command gives a unit (`specs/orders.md`, section 4).
use crate::block::{
    def, def_can, def_has, flag, follow, game, has, holds_ally, is_aircraft, is_built, is_mobile, mode, off_the_water, owner, record_at, record_of, slot,
    trait1, trait2, unit_has, weapon, is_repaired,
};
use crate::hooks;
use crate::import::{can_load, can_repair, map_cell_at, Place};
use crate::otable::Kind;
use btm_abi::{Cell, Feature, Record, Unit, UnitDef};

/// What is asked of a unit.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// What the unit would do by itself with what is under the pointer.
    Default = 1,
    Move = 2,
    Attack = 3,
    DGun = 4,
    Unload = 5,
    Load = 6,
    Guard = 7,
    Repair = 8,
    Patrol = 9,
    Stop = 10,
    Teleport = 11,
    Reclaim = 12,
    Capture = 13,
    Build = 14,
}

impl Mode {
    /// The mode of the low byte of a slot's argument.
    pub fn of(argument: u32) -> Option<Self> {
        Some(match argument & 0xff {
            1 => Mode::Default,
            2 => Mode::Move,
            3 => Mode::Attack,
            4 => Mode::DGun,
            5 => Mode::Unload,
            6 => Mode::Load,
            7 => Mode::Guard,
            8 => Mode::Repair,
            9 => Mode::Patrol,
            10 => Mode::Stop,
            11 => Mode::Teleport,
            12 => Mode::Reclaim,
            13 => Mode::Capture,
            14 => Mode::Build,
            _ => return None,
        })
    }
}

/// The number of the kind of order that a unit gets for a target and a place, 0 for none.
pub fn order_type(mode: Mode, unit: Unit, target: Option<Unit>, pos: Place) -> u8 {
    Click::new(unit, target, pos).kind(mode).map_or(0, Kind::number)
}

/// The numbers that a cell has for a feature: below these that of its kind, or one of these.
pub const FEATURE_LIMIT: u16 = 0xfffb;
/// The cell is of a feature whose first cell is another.
const PART_OF_FEATURE: u16 = 0xfffe;

/// The record of the feature kind of a number.
pub fn feature_kind(number: u16) -> Feature {
    let first = record_of(game().features().get());
    // SAFETY: the number is of a kind of the table.
    unsafe { Feature::at(first.addr().wrapping_add(Feature::SIZE.wrapping_mul(number as u32))) }
}

/// Whether a unit can take in the feature, or what it was.
pub fn is_reclaimable(feature: Feature) -> bool {
    feature.flags().get() & 0x80 != 0
}

fn feature_at(pos: Place) -> Option<Feature> {
    let cell = map_cell_at(pos)?;
    let number = cell.feature().get();
    if number < FEATURE_LIMIT {
        return ((number as i32) < game().feature_count().get()).then(|| feature_kind(number));
    }
    if number != PART_OF_FEATURE {
        return None;
    }
    let back = (cell.offset_y().get() as i32).wrapping_mul(game().width().get()).wrapping_add(cell.offset_x().get() as i32);
    // SAFETY: the offsets lead from the cell to the feature's first.
    let first = unsafe { Cell::at(cell.addr().wrapping_sub(Cell::SIZE.wrapping_mul(back as u32))) };
    let number = first.feature().get();
    (number < FEATURE_LIMIT).then(|| feature_kind(number))
}

/// Whether the viewed player sees a place of the map. The unit's player has the map's size in squares.
fn is_visible(unit: Unit, pos: Place) -> bool {
    let [x, y, z] = pos.get().map(|at| at >> 16);
    let (column, row) = (x >> 5, z.wrapping_sub(y >> 1) >> 5);
    let player = owner(unit);
    let (columns, rows) = (player.explored_width().get(), player.explored_height().get());
    if column as u32 >= columns as u32 || row as u32 >= rows as u32 {
        return false;
    }
    let square = column.wrapping_add(row.wrapping_mul(columns)) as u32;
    let game = game();
    let masks = game.visibility_mask().get();
    let base = if masks.is_null() { 0 } else { crate::block::g_blockBase.get() };
    // SAFETY: the masks have a word for each square of the map.
    let seen_by = unsafe { masks.get(base) }.nth(square).get() as u32;
    // Nobody, whose number is 10, has a bit too.
    seen_by >> (game.viewed_player().get() & 31) & 1 != 0
}

struct Click<'a> {
    unit: Unit,
    def: UnitDef,
    target: Option<Unit>,
    friendly: bool,
    pos: Place<'a>,
}

impl<'a> Click<'a> {
    fn new(unit: Unit, target: Option<Unit>, pos: Place<'a>) -> Self {
        let friendly = target.is_some_and(|target| holds_ally(unit, target));
        Click { unit, def: def(unit), target, friendly, pos }
    }

    fn friend(&self) -> Option<Unit> {
        self.target.filter(|_| self.friendly)
    }

    fn enemy(&self) -> Option<Unit> {
        self.target.filter(|_| !self.friendly)
    }

    /// The kind for an aircraft, or the one for the ground.
    fn pick(&self, air: Kind, ground: Kind) -> Option<Kind> {
        Some(if is_aircraft(self.def) { air } else { ground })
    }

    fn can(&self, bits: u32) -> bool {
        def_can(self.def, bits)
    }

    fn sees_reclaimable(&self) -> bool {
        !self.pos.is_nowhere() && is_visible(self.unit, self.pos) && feature_at(self.pos).is_some_and(is_reclaimable)
    }

    /// The order for the feature at the place, when there is one and the unit has a use for it.
    fn feature_order(&self) -> Option<Kind> {
        if self.can(trait2::CAN_RESURRECT) && self.sees_reclaimable() {
            return Some(Kind::Resurrect);
        }
        if self.can(trait2::CAN_RECLAIM) && self.sees_reclaimable() {
            return self.pick(Kind::VtolReclaim, Kind::Reclaim);
        }
        None
    }

    fn move_order(&self) -> Option<Kind> {
        if !self.can(trait2::CAN_MOVE) || !is_mobile(self.unit) {
            return None;
        }
        self.pick(Kind::VtolMove, Kind::MoveGround)
    }

    fn kind(&self, mode: Mode) -> Option<Kind> {
        if self.target.is_some_and(|target| !unit_has(target, flag::ALIVE)) {
            return None;
        }
        match mode {
            Mode::Default if game().interface_type().get() == 1 => self.default_with_one_button(),
            Mode::Default => self.default(),
            Mode::Move => self.move_or_more(),
            Mode::Attack => self.attack(),
            Mode::DGun => self.can(trait2::CAN_DGUN).then_some(Kind::AttackSpecial),
            Mode::Unload => self.unload(),
            Mode::Load => {
                self.target.filter(|_| can_load(self.unit, self.target))?;
                self.pick(Kind::VtolPickup, Kind::GroundPickup)
            }
            Mode::Guard => {
                self.friend().filter(|_| self.can(trait2::CAN_GUARD))?;
                self.pick(Kind::VtolFollow, Kind::FollowGround)
            }
            Mode::Repair => self.repair(),
            Mode::Patrol => self.patrol(),
            Mode::Stop => Some(Kind::Stop),
            Mode::Teleport => Some(Kind::Teleport),
            Mode::Reclaim => self.reclaim(),
            Mode::Capture => {
                let target = self.target.filter(|_| self.can(trait2::CAN_CAPTURE))?;
                (target.player().get().offset() != self.unit.player().get().offset()).then_some(Kind::Capture)
            }
            Mode::Build => {
                if self.def.build_ids().get() == 0 || !is_mobile(self.unit) {
                    return None;
                }
                self.pick(Kind::VtolMobileBuild, Kind::MobileBuild)
            }
        }
    }

    fn default_with_one_button(&self) -> Option<Kind> {
        if self.enemy().is_some() {
            if self.can(trait2::CAN_ATTACK) {
                return self.kind(Mode::Attack);
            }
            if self.can(trait2::CAN_RECLAIM) {
                return self.pick(Kind::VtolReclaimUnit, Kind::ReclaimUnit);
            }
        }
        if let Some(friend) = self.friend() {
            if can_repair(self.unit, self.target) && !is_built(friend) {
                return self.pick(Kind::VtolHelpBuild, Kind::HelpBuild);
            }
            if can_repair(self.unit, self.target) {
                return self.pick(Kind::VtolRepairUnit, Kind::RepairUnit);
            }
        }
        if let Some(order) = self.order_with_friend() {
            return Some(order);
        }
        self.feature_order().or_else(|| self.move_order())
    }

    /// Landing on a friend's pad, loading the target, or guarding a friend.
    fn order_with_friend(&self) -> Option<Kind> {
        let on_a_pad = is_aircraft(self.def) && self.friend().is_some_and(|friend| def_has(def(friend), trait1::AIR_BASE));
        if on_a_pad {
            return Some(Kind::VtolLanding);
        }
        if self.target.is_some() && can_load(self.unit, self.target) {
            return self.pick(Kind::VtolPickup, Kind::GroundPickup);
        }
        if self.can(trait2::CAN_GUARD) && self.friendly {
            return self.pick(Kind::VtolFollow, Kind::FollowGround);
        }
        None
    }

    fn default(&self) -> Option<Kind> {
        if self.enemy().is_some() {
            if self.can(trait2::CAN_ATTACK) {
                return self.kind(Mode::Attack);
            }
            if self.can(trait2::CAN_RECLAIM) {
                return self.kind(Mode::Reclaim);
            }
        }
        if let Some(target) = self.target {
            if can_repair(self.unit, self.target) && !is_built(target) {
                return self.kind(Mode::Repair);
            }
            if self.is_selectable(target) {
                return None;
            }
        }
        self.feature_order().or_else(|| self.move_order())
    }

    /// Whether a click on the unit selects it. With no local player nobody's units are.
    fn is_selectable(&self, target: Unit) -> bool {
        target.player_index().get() == game().local_player().get()
            && unit_has(target, flag::SELECTABLE)
            && is_built(target)
            && target.post_transfer_holdoff().get() == 0
            && follow(target.carrier().get()).is_none_or(|carrier| unit_has(carrier, flag::CARGO_SELECTABLE))
    }

    fn move_or_more(&self) -> Option<Kind> {
        if !self.can(trait2::CAN_MOVE) {
            return None;
        }
        if !is_mobile(self.unit) {
            return Some(Kind::QMove);
        }
        if self.enemy().is_some() {
            if self.can(trait2::CAN_CAPTURE) {
                return Some(Kind::Capture);
            }
            if self.can(trait2::CAN_RECLAIM) {
                return self.pick(Kind::VtolReclaimUnit, Kind::ReclaimUnit);
            }
        }
        if let Some(friend) = self.friend() {
            if can_repair(self.unit, self.target) && !is_built(friend) {
                return self.pick(Kind::VtolHelpBuild, Kind::HelpBuild);
            }
            if can_repair(self.unit, self.target) && !is_repaired(friend) {
                return self.pick(Kind::VtolRepairUnit, Kind::RepairUnit);
            }
        }
        self.order_with_friend().or_else(|| self.pick(Kind::VtolMove, Kind::MoveGround))
    }

    fn unload(&self) -> Option<Kind> {
        if !self.can(trait2::CAN_LOAD) {
            return None;
        }
        if is_aircraft(self.def) && self.target.is_some_and(|target| def_has(def(target), trait1::AIR_BASE)) {
            return Some(Kind::VtolLanding);
        }
        self.pick(Kind::VtolUnload, Kind::GroundUnload)
    }

    fn repair(&self) -> Option<Kind> {
        if !can_repair(self.unit, self.target) {
            return None;
        }
        if is_built(crate::block::or_block_start(self.target)) {
            self.pick(Kind::VtolRepairUnit, Kind::RepairUnit)
        } else {
            self.pick(Kind::VtolHelpBuild, Kind::HelpBuild)
        }
    }

    fn patrol(&self) -> Option<Kind> {
        if !self.can(trait2::CAN_PATROL) {
            return None;
        }
        if !is_mobile(self.unit) {
            return Some(Kind::QPatrol);
        }
        if self.can(trait2::CAN_REPAIR_PATROL) {
            return self.pick(Kind::VtolRepairPatrol, Kind::RepairPatrol);
        }
        self.pick(Kind::VtolPatrol, Kind::Patrol)
    }

    fn reclaim(&self) -> Option<Kind> {
        if !self.can(trait2::CAN_RECLAIM) {
            return None;
        }
        // The cell is asked for also when there is no place.
        let feature = feature_at(self.pos);
        if !self.pos.is_nowhere() && is_visible(self.unit, self.pos) && feature.is_some_and(is_reclaimable) {
            return if self.can(trait2::CAN_RESURRECT) { Some(Kind::Resurrect) } else { self.pick(Kind::VtolReclaim, Kind::Reclaim) };
        }
        self.target?;
        self.pick(Kind::VtolReclaimUnit, Kind::ReclaimUnit)
    }

    fn attack(&self) -> Option<Kind> {
        let Click { unit, def, .. } = *self;
        if !self.can(trait2::CAN_ATTACK) {
            return None;
        }
        if unit_has(unit, flag::ARMED) {
            let first = record_at(unit.weapon(0).weapon().get()).flags().get();
            let Some(enemy) = self.enemy() else {
                return self.attack_place(first);
            };
            if mode(enemy) != flag::IN_AIR && has(first, weapon::BIT_17) {
                return None;
            }
            if !self.reaches(enemy, first) {
                return None;
            }
            if is_aircraft(def) {
                return self.air_attack(enemy);
            }
            if is_mobile(unit) {
                return Some(Kind::AttackChase);
            }
            if unit_has(unit, flag::IMMOBILE) {
                return Some(Kind::AttackNoMove);
            }
        }
        def_has(def, trait1::KAMIKAZE).then_some(Kind::AttackKamikaze)
    }

    /// Whether the type's first weapon falls on what the aircraft flies over.
    fn is_bomber(&self) -> bool {
        has(record_at(self.def.weapons().item(0).get()).flags().get(), weapon::DROPPED)
    }

    fn attack_place(&self, first_weapon: u32) -> Option<Kind> {
        if has(first_weapon, weapon::BIT_17) {
            None
        } else if !is_aircraft(self.def) {
            Some(Kind::Suppress)
        } else if self.is_bomber() {
            Some(Kind::AirStrike)
        } else {
            Some(Kind::AirToGround)
        }
    }

    /// Whether the first two weapons do for a target above or below the water.
    fn reaches(&self, enemy: Unit, first_weapon: u32) -> bool {
        let second = self.unit.weapon(1);
        let has_second = second.flags().get() & slot::HAS_WEAPON != 0;
        let is_first_of_water = has(first_weapon, weapon::WATER);
        let is_second_of_water = has_second && has(record_at(second.weapon().get()).flags().get(), weapon::WATER);
        if !off_the_water(enemy) {
            return is_first_of_water || is_second_of_water;
        }
        if !def_has(self.def, trait1::CAN_HOVER) {
            return true;
        }
        (!is_first_of_water || hooks::reaches_out_of_water(self.unit, 0, enemy))
            && (!is_second_of_water || hooks::reaches_out_of_water(self.unit, 1, enemy))
    }

    fn air_attack(&self, enemy: Unit) -> Option<Kind> {
        match (self.is_bomber(), is_aircraft(def(enemy))) {
            (true, true) => None,
            (true, false) => Some(Kind::AirStrike),
            (false, true) => Some(Kind::AirToAir),
            (false, false) if def_has(self.def, trait1::HOVER_ATTACK) => Some(Kind::AirToGroundHover),
            (false, false) => Some(Kind::AirToGround),
        }
    }
}
