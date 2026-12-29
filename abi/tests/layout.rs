//! The records against core's table of the kit's layout.
use btm_abi::{Game, Player, PlayerId, Record, Unit, UnitResources};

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
    same_layout!(Player {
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
    same_layout!(Unit { extraction = extraction });
}

#[test]
fn a_player_id_is_0_to_9() {
    assert_eq!([-1, 0, 9, 10, 256].map(|p| PlayerId::new(p).map(PlayerId::get)), [None, Some(0), Some(9), None, None]);
    assert!(PlayerId::all().map(PlayerId::get).eq(0..10));
}
