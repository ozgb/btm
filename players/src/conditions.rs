//! The victory and defeat conditions of a campaign mission.
use crate::block::{conditions, follow, game, pool_unit, reference, units};
use crate::import::{self, clamp_to_terrain, unit_type_named, units_in_range, SimEvent};
use crate::seat;
use btm_abi::{
    AllOfTypeKilled, AnyUnitPasses, BlockRef, DefeatAllUnitsKilled, Field, MissionCondition, MissionConditions, Name, Player, PlayerId, Record,
    TimerRunsOut, Unit, UnitDef, UnitTypeKilled, UnitTypePasses, VictoryBuildUnitType, VictoryCaptureUnitType, VictoryKillAllMobileUnits,
    VictoryMoveUnitToRadius,
};

/// The entries of the class word table.
#[derive(Clone, Copy)]
enum Class {
    DefeatAllUnitsKilled = 6,
    DefeatAllUnitsKilledOfType = 8,
    DefeatAnyUnitPassesX = 10,
    DefeatAnyUnitPassesZ = 12,
    DefeatCommanderKilled = 14,
    DefeatDeathTimerRunsOut = 15,
    DefeatUnitTypeKilled = 16,
    VictoryBuildUnitType = 31,
    VictoryCaptureUnitType = 33,
    VictoryDestroyAllUnits = 34,
    VictoryKillAllMobileUnits = 35,
    VictoryKillAllOfType = 37,
    VictoryKillEnemyCommander = 39,
    VictoryKillUnitType = 40,
    VictoryMoveUnitToRadius = 41,
    VictoryTimerRunsOut = 43,
    VictoryUnitTypePassesX = 44,
    VictoryUnitTypePassesZ = 46,
}

/// The entry of `DefeatAllUnitsKilled` as a `UnitScanVisitor`.
const DEFEAT_ALL_UNITS_KILLED_VISITOR: u32 = 7;

pub fn class_word(entry: u32) -> u32 {
    const CLASS_WORDS: u32 = 0x1010_0000;
    // SAFETY: the table starts the load region, and the entry is in it.
    unsafe { Field::at(CLASS_WORDS + 4 * entry) }.get()
}

impl Class {
    const ALL: [Class; 18] = [
        Class::VictoryKillEnemyCommander,
        Class::VictoryDestroyAllUnits,
        Class::VictoryKillAllMobileUnits,
        Class::VictoryBuildUnitType,
        Class::VictoryCaptureUnitType,
        Class::VictoryKillAllOfType,
        Class::VictoryKillUnitType,
        Class::VictoryMoveUnitToRadius,
        Class::VictoryUnitTypePassesX,
        Class::VictoryUnitTypePassesZ,
        Class::VictoryTimerRunsOut,
        Class::DefeatCommanderKilled,
        Class::DefeatAllUnitsKilled,
        Class::DefeatAllUnitsKilledOfType,
        Class::DefeatUnitTypeKilled,
        Class::DefeatDeathTimerRunsOut,
        Class::DefeatAnyUnitPassesX,
        Class::DefeatAnyUnitPassesZ,
    ];

    fn word(self) -> u32 {
        class_word(self as u32)
    }

    fn of(condition: MissionCondition) -> Option<Self> {
        let word = condition.class_word().get();
        Self::ALL.iter().copied().find(|class| class.word() == word)
    }
}

/// The part of a unit's `cell` that a line crosses.
#[derive(Clone, Copy)]
enum Axis {
    X,
    Z,
}

/// A condition as the record of its class.
enum Goal {
    KillEnemyCommander,
    DestroyAllUnits,
    KillAllMobile(VictoryKillAllMobileUnits),
    Build(VictoryBuildUnitType),
    Capture(VictoryCaptureUnitType),
    KillAllOfType(AllOfTypeKilled),
    KillType(UnitTypeKilled),
    MoveToRadius(VictoryMoveUnitToRadius),
    TypePasses(UnitTypePasses, Axis),
    TimerRunsOut(TimerRunsOut),
    LoseCommander,
    LoseAll,
    LoseAllOfType(AllOfTypeKilled),
    LoseType(UnitTypeKilled),
    EnemyPasses(AnyUnitPasses, Axis),
}

impl Goal {
    fn of(condition: MissionCondition) -> Option<Self> {
        let class = Class::of(condition)?;
        let at = condition.addr();
        // SAFETY: a condition's class word is the one of its record.
        Some(unsafe {
            match class {
                Class::VictoryKillEnemyCommander => Goal::KillEnemyCommander,
                Class::VictoryDestroyAllUnits => Goal::DestroyAllUnits,
                Class::VictoryKillAllMobileUnits => Goal::KillAllMobile(Record::at(at)),
                Class::VictoryBuildUnitType => Goal::Build(Record::at(at)),
                Class::VictoryCaptureUnitType => Goal::Capture(Record::at(at)),
                Class::VictoryKillAllOfType => Goal::KillAllOfType(Record::at(at)),
                Class::VictoryKillUnitType => Goal::KillType(Record::at(at)),
                Class::VictoryMoveUnitToRadius => Goal::MoveToRadius(Record::at(at)),
                Class::VictoryUnitTypePassesX => Goal::TypePasses(Record::at(at), Axis::X),
                Class::VictoryUnitTypePassesZ => Goal::TypePasses(Record::at(at), Axis::Z),
                Class::VictoryTimerRunsOut | Class::DefeatDeathTimerRunsOut => Goal::TimerRunsOut(Record::at(at)),
                Class::DefeatCommanderKilled => Goal::LoseCommander,
                Class::DefeatAllUnitsKilled => Goal::LoseAll,
                Class::DefeatAllUnitsKilledOfType => Goal::LoseAllOfType(Record::at(at)),
                Class::DefeatUnitTypeKilled => Goal::LoseType(Record::at(at)),
                Class::DefeatAnyUnitPassesX => Goal::EnemyPasses(Record::at(at), Axis::X),
                Class::DefeatAnyUnitPassesZ => Goal::EnemyPasses(Record::at(at), Axis::Z),
            }
        })
    }
}

/// The person who plays a mission.
fn hero() -> Player {
    game().player(PlayerId::FIRST)
}

/// The mission's enemy.
fn enemy() -> Player {
    game().player(PlayerId::SECOND)
}

fn is_satisfied(condition: MissionCondition) -> bool {
    condition.satisfied().get() != 0
}

fn satisfy(condition: MissionCondition) {
    condition.satisfied().set(1);
}

fn satisfy_if(condition: MissionCondition, met: bool) {
    if met {
        satisfy(condition);
    }
}

fn win_if(condition: MissionCondition, met: bool) {
    if met {
        win(condition);
    }
}

/// Satisfies a victory condition, with a sound the first time.
fn win(condition: MissionCondition) {
    satisfy(condition);
    celebrate(condition);
}

fn celebrate(condition: MissionCondition) {
    if condition.celebrated().get() == 0 {
        import::record(SimEvent::ConditionSound);
        condition.celebrated().set(1);
    }
}

/// Whether two names are the same but for the case of `A` to `Z`.
fn same_name(a: Name, b: Name) -> bool {
    for (a, b) in a.iter().zip(&b) {
        if !a.eq_ignore_ascii_case(b) {
            return false;
        }
        if *a == 0 {
            break;
        }
    }
    true
}

fn type_name(unit: Unit) -> Option<Name> {
    follow(unit.def().get()).map(|def: UnitDef| def.unit_name().get())
}

/// Whether a unit is of the type `name`.
fn is_a(unit: Unit, name: Name) -> bool {
    type_name(unit).is_some_and(|unit_name| same_name(name, unit_name))
}

/// Whether a unit is of the type `name`, or `name` is empty, for any.
fn is_a_or_any(unit: Unit, name: Name) -> bool {
    name[0] == 0 || is_a(unit, name)
}

/// Whether a unit is of the type of its side's commander.
fn is_commander(unit: Unit) -> bool {
    let side = follow(unit.player().get()).and_then(seat::info).and_then(|info| game().side(info.side().get()));
    side.is_some_and(|side| is_a(unit, side.commander().get()))
}

fn is_mobile(unit: &Unit) -> bool {
    !unit.motion().get().is_null()
}

fn is_finished(unit: Unit) -> bool {
    unit.build_left().get() == 0.0
}

fn can_be_counted(unit: Unit) -> bool {
    const COUNTED: u32 = 0x20;
    const CARRIES_COUNTED: u32 = 0x4000_0000;
    unit.flags().get() & COUNTED != 0
        && is_finished(unit)
        && unit.post_transfer_holdoff().get() == 0
        && follow(unit.carrier().get()).is_none_or(|carrier| carrier.flags().get() & CARRIES_COUNTED != 0)
}

fn is_at_line(unit: Unit, axis: Axis, line: i32) -> bool {
    let [x, z] = unit.cell().get();
    let cell = match axis {
        Axis::X => x,
        Axis::Z => z,
    };
    (-2..=2).contains(&(cell as i32).wrapping_sub(line))
}

/// Whether a condition is met, which the check of some classes makes it.
fn is_met(condition: MissionCondition) -> bool {
    match Goal::of(condition) {
        Some(Goal::DestroyAllUnits) => {
            let met = enemy().unit_count().get() == 0;
            if met {
                celebrate(condition);
            }
            return met;
        }
        Some(Goal::TimerRunsOut(timer)) => return game().ticks().get() >= timer.end_tick().get(),
        Some(Goal::LoseAll) => {
            let met = !units(hero()).any(can_be_counted);
            condition.satisfied().set(met as i32);
            return met;
        }
        Some(Goal::MoveToRadius(goal)) => visit_radius(condition, goal),
        Some(Goal::Build(goal)) if !is_satisfied(condition) => {
            if goal.id().get() == 0 {
                goal.id().set(unit_type_named(goal.name()));
            }
            let id = goal.id().get();
            if units(hero()).any(|unit| unit.def_index().get() == id && is_finished(unit)) {
                win(condition);
            }
        }
        Some(Goal::TypePasses(goal, axis)) if !is_satisfied(condition) => {
            let (name, line) = (goal.name().get(), goal.line().get());
            if units(hero()).any(|unit| is_at_line(unit, axis, line) && is_a_or_any(unit, name)) {
                win(condition);
            }
        }
        Some(Goal::EnemyPasses(goal, axis)) if !is_satisfied(condition) => {
            let line = goal.line().get();
            if units(enemy()).any(|unit| is_at_line(unit, axis, line)) {
                satisfy(condition);
            }
        }
        _ => {}
    }
    is_satisfied(condition)
}

/// Wins the condition when a unit of the goal's type is in its circle.
fn visit_radius(condition: MissionCondition, goal: VictoryMoveUnitToRadius) {
    /// The y of a centre that is not on the ground yet.
    const NOT_PLACED: i32 = 0x1234_5678;
    const PAGE: i32 = 256;
    let [x, y, z] = goal.pos().get();
    if y == NOT_PLACED {
        clamp_to_terrain(x, z, goal.pos());
    }
    let name = goal.name().get();
    let mut ids = [0; PAGE as usize];
    let mut skip = 0;
    loop {
        let count = units_in_range(goal.pos(), goal.radius().get(), skip, &mut ids);
        for &id in &ids[..count.clamp(0, PAGE) as usize] {
            let Some(unit) = pool_unit(game().units().get().nth(id as u32)) else { continue };
            if unit.player_index().get() == 0 && is_a_or_any(unit, name) && can_be_counted(unit) {
                win(condition);
            }
        }
        if count != PAGE {
            return;
        }
        skip += PAGE;
    }
}

type List = Field<[BlockRef<MissionCondition>; 16]>;

/// The entries of a list, each read when its turn comes.
fn entries(list: List, count: Field<i32>) -> impl Iterator<Item = Option<MissionCondition>> {
    (0..count.get().clamp(0, 16) as usize).map(move |index| follow(list.item(index).get()))
}

/// Gives an empty victory list the condition to destroy all units. False when nothing could be allocated.
pub fn add_default_victory(conditions: MissionConditions) -> bool {
    let Some(condition) = import::alloc::<MissionCondition>() else { return false };
    condition.class_word().set(Class::VictoryDestroyAllUnits.word());
    conditions.victory().item(0).set(reference(condition));
    conditions.victory_count().set(1);
    true
}

/// Gives an empty defeat list the condition that all units are killed. False when nothing could be allocated.
pub fn add_default_defeat(conditions: MissionConditions) -> bool {
    let Some(condition) = import::alloc::<DefeatAllUnitsKilled>() else { return false };
    condition.class_word().set(Class::DefeatAllUnitsKilled.word());
    condition.visitor_class_word().set(class_word(DEFEAT_ALL_UNITS_KILLED_VISITOR));
    conditions.defeat().item(0).set(BlockRef::new(reference(condition).offset()));
    conditions.defeat_count().set(1);
    true
}

/// Whether every victory condition is met. An empty list gets the condition to destroy all units.
pub fn all_victories_met(conditions: MissionConditions) -> bool {
    if conditions.victory_count().get() == 0 && !add_default_victory(conditions) {
        return false;
    }
    entries(conditions.victory(), conditions.victory_count()).all(|condition| condition.is_some_and(is_met))
}

/// Whether a defeat condition is met. An empty list gets the condition that all units are killed.
pub fn any_defeat_met(conditions: MissionConditions) -> bool {
    if conditions.defeat_count().get() == 0 && !add_default_defeat(conditions) {
        return false;
    }
    entries(conditions.defeat(), conditions.defeat_count()).flatten().any(is_met)
}

/// What a unit's end is to the conditions.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    Died,
    Captured,
}

/// Tells every condition of a unit.
pub fn tell(notice: Notice, unit: Unit) {
    let Some(conditions) = conditions() else { return };
    let victories = entries(conditions.victory(), conditions.victory_count());
    let defeats = entries(conditions.defeat(), conditions.defeat_count());
    for condition in victories.chain(defeats).flatten() {
        match notice {
            Notice::Died => unit_died(condition, unit),
            Notice::Captured => unit_captured(condition, unit),
        }
    }
}

fn unit_captured(condition: MissionCondition, unit: Unit) {
    if let Some(Goal::Capture(goal)) = Goal::of(condition) {
        if unit.player_index().get() == 1 && is_a(unit, goal.name().get()) {
            win(condition);
        }
    }
}

fn unit_died(condition: MissionCondition, unit: Unit) {
    let Some(goal) = Goal::of(condition) else { return };
    let owner = unit.player_index().get();
    match goal {
        Goal::KillEnemyCommander if owner == 1 && is_commander(unit) => win(condition),
        Goal::KillAllMobile(goal) if owner == 1 && is_mobile(&unit) => win_if(condition, count_mobile(goal) <= 1),
        Goal::KillAllOfType(goal) if !is_satisfied(condition) && owner == 1 && is_a(unit, goal.name().get()) => {
            win_if(condition, count_type(goal, &[enemy()]) <= 1);
        }
        Goal::KillType(goal) if goal.num_left_to_kill().get() > 0 && owner == 1 && is_a(unit, goal.name().get()) => {
            win_if(condition, count_down(goal) <= 0);
        }
        Goal::LoseCommander if owner == 0 && is_commander(unit) => satisfy(condition),
        Goal::LoseType(goal) if is_a(unit, goal.name().get()) => satisfy_if(condition, count_down(goal) <= 0),
        Goal::LoseAllOfType(goal) if is_a(unit, goal.name().get()) => {
            satisfy_if(condition, count_type(goal, &[hero(), enemy()]) <= 1);
        }
        _ => {}
    }
}

/// Counts the enemy's units that move, no further than it takes to tell more than one.
fn count_mobile(goal: VictoryKillAllMobileUnits) -> i32 {
    let count = units(enemy()).filter(is_mobile).take(2).count() as i32;
    goal.num_units().set(count);
    count
}

fn count_down(goal: UnitTypeKilled) -> i32 {
    let left = goal.num_left_to_kill().get().wrapping_sub(1);
    goal.num_left_to_kill().set(left);
    left
}

/// Counts the units of the goal's type that the players have, no further than it takes to tell more than one.
fn count_type(goal: AllOfTypeKilled, players: &[Player]) -> i32 {
    let id = unit_type_named(goal.name());
    goal.id().set(id);
    let mut count = 0;
    for &player in players {
        for unit in units(player) {
            count += (unit.def_index().get() == id) as i32;
            // After the unit, not before: a second player's first unit counts even then (Q4).
            if count > 1 {
                break;
            }
        }
    }
    goal.count().set(count);
    count
}
