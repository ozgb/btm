//! The records against core's table of the kit's layout.
use btm_abi::{
    Game, Mission, MissionFeature, MissionRule, MissionUnit, Player, PlayerId, Record, SimGlobals, Unit, UnitDef, UnitMotion, UnitResources,
    UnitTypeSet, WeaponDef, WeaponSlot,
};

#[path = "../../core/src/play/layout_gen.rs"]
mod layout;

macro_rules! same_layout {
    ($record:ident { $($field:ident = $name:ident),* $(,)? }) => {
        assert_eq!($record::SIZE, layout::$record::SIZE);
        // SAFETY: the handle's address is only read, never followed.
        let record = unsafe { $record::at(0) };
        $(assert_eq!(record.$field().addr(), layout::$record::$name, stringify!($name));)*
    };
}

#[test]
fn the_records_match_the_kits_layout() {
    assert_eq!(Game::SIZE, layout::Game::SIZE);
    // SAFETY: as in `same_layout`.
    let game = unsafe { Game::at(0) };
    for (i, player) in (0..).zip(PlayerId::all()) {
        assert_eq!(game.player(player).addr(), layout::Game::players + layout::Player::SIZE * i);
    }
    same_layout!(Game {
        width = width,
        height = height,
        wind_speed_min = windSpeedMin,
        wind_speed_max = windSpeedMax,
        sea_level = seaLevel,
        pool_count = poolCount,
        units = units,
        wind_counter = windCounter,
        wind_speed_denominator = windSpeedDenominator,
        wind_x = windX,
        wind_z = windZ,
        wind_direction = windDirection,
        wind_speed = windSpeed,
        wind_strength = windStrength,
        wind_enabled = windEnabled,
        ui_option_flags = uiOptionFlags,
        ticks = ticks,
        net = net,
    });
    same_layout!(SimGlobals {
        meteor_next_strike_time = g_meteorNextStrikeTime,
        meteor_weapon_name = g_meteorWeaponName,
        meteor_spawn_magnitude = g_meteorSpawnMagnitude,
        meteor_spawn_interval = g_meteorSpawnInterval,
        meteor_active = g_meteorActive,
        meteor_strike_end_time = g_meteorStrikeEndTime,
        meteor_origin_x = g_meteorOrigin,
        meteor_shower_duration = g_meteorShowerDuration,
        meteor_weapon = g_meteorWeapon,
        meteors_enabled = g_meteorsEnabled,
        meteor_next_hit_time = g_meteorNextHitTime,
        meteor_target_x = g_meteorTarget,
        meteor_schedule_gap = g_meteorScheduleGap,
    });
    same_layout!(Player {
        active = active,
        controller = type_,
        energy = energy,
        energy_income = energyIncome,
        energy_usage = energyUsage,
        metal = metal,
        metal_income = metalIncome,
        metal_usage = metalUsage,
        energy_capacity = energyCapacity,
        metal_capacity = metalCapacity,
        total_energy_produced = totalEnergyProduced,
        total_metal_produced = totalMetalProduced,
        total_energy_consumed = totalEnergyConsumed,
        total_metal_consumed = totalMetalConsumed,
        energy_wasted = energyWasted,
        metal_wasted = metalWasted,
        energy_storage_bonus = energyStorageBonus,
        metal_storage_bonus = metalStorageBonus,
        share_metal = shareMetal,
        share_energy = shareEnergy,
        econ = econ,
        index = index,
    });
    same_layout!(UnitResources { ledgers = energyMake, player = player });
    same_layout!(Unit {
        motion = motion,
        extraction = extraction,
        pos = pos,
        def = def,
        player = player,
        def_index = unitDefIndex,
        id = id,
        kill_count = killCount,
        net_dirty_flags = netDirtyFlags,
        player_index = playerIndex,
        activate_flags = activateFlags,
        flags = flags,
    });
    same_layout!(UnitMotion { velocity = velocity });
    same_layout!(UnitDef { range = range, weapon_categories = weaponCategories, categories = categories, flags1 = flags1 });
    same_layout!(UnitTypeSet { bits = bits });
    same_layout!(WeaponDef { speed = speed, flags = flags });
    assert_eq!(WeaponSlot::SIZE, layout::UnitWeaponSlot::SIZE);
    // SAFETY: as in `same_layout`.
    let (unit, weapon) = unsafe { (Unit::at(0), WeaponDef::at(layout::Game::weapons + 3 * WeaponDef::SIZE)) };
    assert_eq!(unit.weapon(2).addr(), layout::Unit::weapons + 2 * WeaponSlot::SIZE);
    assert_eq!(game.weapon_id(weapon), Some(3));
    assert_eq!(game.weapon(3).addr(), weapon.addr());
    same_layout!(Mission {
        game_type = type_,
        mission_index = missionIndex,
        figures = surfaceMetal,
        units = units,
        unit_count = unitCount,
        rules = rules,
        rule_count = ruleCount,
        features = features,
        feature_count = featureCount,
    });
    same_layout!(MissionRule { kind = type_, id = id, x = x, z = z });
    same_layout!(MissionUnit { texts = name, placement = x });
    same_layout!(MissionFeature { x = x, y = y });
    // SAFETY: as in `same_layout`.
    let (sim, mission, feature) = unsafe { (SimGlobals::at(0), Mission::at(0), MissionFeature::at(0)) };
    assert_eq!(sim.meteor_origin_z().addr(), layout::SimGlobals::g_meteorOrigin + layout::Point16::y);
    assert_eq!(sim.meteor_target_z().addr(), layout::SimGlobals::g_meteorTarget + layout::Point16::y);
    assert_eq!(mission.figures().addr() + 4 * 31, layout::Mission::units);
    assert_eq!(mission.file_name(8).map(Record::addr), Some(layout::Mission::names + 8 * 256));
    assert_eq!(mission.mission_name().addr(), layout::Mission::missionName);
    assert_eq!(feature.name().addr(), layout::MissionFeature::name);
}

#[test]
fn a_player_id_is_0_to_9() {
    assert_eq!([-1, 0, 9, 10, 256].map(|p| PlayerId::new(p).map(PlayerId::get)), [None, Some(0), Some(9), None, None]);
    assert!(PlayerId::all().map(PlayerId::get).eq(0..10));
}
