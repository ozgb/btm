//! The conditions of a campaign mission. A condition starts with a class word, which tells the record it is. Where the layout has two
//! classes of the same fields, one record here is for both.
use crate::block::Name;
use crate::{record, BlockRef};

record! {
    pub struct MissionConditions: 140 {
        victory: [BlockRef<MissionCondition>; 16] = 0,
        victory_count: i32 = 64,
        defeat: [BlockRef<MissionCondition>; 16] = 68,
        defeat_count: i32 = 132,
        active: i32 = 136,
    }

    /// What every condition starts with.
    pub struct MissionCondition: 12 {
        class_word: u32 = 0,
        satisfied: i32 = 4,
        celebrated: i32 = 8,
    }

    pub struct DefeatAllUnitsKilled: 16 {
        class_word: u32 = 0,
        /// The word of the class as a `UnitScanVisitor`.
        visitor_class_word: u32 = 12,
    }

    pub struct VictoryKillAllMobileUnits: 20 {
        num_units: i32 = 16,
    }

    pub struct VictoryBuildUnitType: 50 {
        name: Name = 16,
        id: u16 = 48,
    }

    pub struct VictoryCaptureUnitType: 44 {
        name: Name = 12,
    }

    /// `VictoryKillAllOfType` and `DefeatAllUnitsKilledOfType`.
    pub struct AllOfTypeKilled: 54 {
        name: Name = 16,
        id: u16 = 48,
        count: i32 = 50,
    }

    /// `VictoryKillUnitType` and `DefeatUnitTypeKilled`.
    pub struct UnitTypeKilled: 48 {
        name: Name = 12,
        num_left_to_kill: i32 = 44,
    }

    pub struct VictoryMoveUnitToRadius: 64 {
        name: Name = 16,
        pos: [i32; 3] = 48,
        radius: i32 = 60,
    }

    /// `VictoryUnitTypePassesX` and `VictoryUnitTypePassesZ`.
    pub struct UnitTypePasses: 52 {
        name: Name = 16,
        line: i32 = 48,
    }

    /// `DefeatAnyUnitPassesX` and `DefeatAnyUnitPassesZ`.
    pub struct AnyUnitPasses: 20 {
        line: i32 = 16,
    }

    /// `VictoryTimerRunsOut` and `DefeatDeathTimerRunsOut`.
    pub struct TimerRunsOut: 16 {
        end_tick: u32 = 12,
    }
}
