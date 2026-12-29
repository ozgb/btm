//! The resource accounts, of the units in the region and of the players in the block.
use crate::float::at_most;
use crate::world::{self, UnitRef};
use btm_abi::{record, Field, Game, Player, PlayerId, Record, Unit, Word};

#[no_mangle]
pub static g_game: Word = Word::new(0);
#[no_mangle]
pub static g_blockBase: Word = Word::new(0);
#[no_mangle]
pub static g_region: Word = Word::new(0);

/// `map.unitSlots`, which `Init` sets for the match.
pub static UNIT_SLOTS: Word = Word::new(0);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Resource {
    Energy,
    Metal,
}

impl Resource {
    pub const ALL: [Resource; 2] = [Resource::Energy, Resource::Metal];

    /// The resources that the word `resources` of a request or a spend names: metal when it names none.
    pub fn named(resources: u32) -> &'static [Resource] {
        match resources & 3 {
            3 => &Self::ALL,
            1 => &[Resource::Energy],
            _ => &[Resource::Metal],
        }
    }
}

record! {
    /// One resource's half of an account.
    pub struct Ledger: 24 {
        make: f32 = 0,
        used: f32 = 4,
        paid: f32 = 8,
        stall: f32 = 12,
        make_prev: f32 = 16,
        used_prev: f32 = 20,
    }

    /// An `EconAccount`: the energy ledger, then the metal one.
    pub struct Account: 48 {
        words: [u32; 12] = 0,
    }
}

impl Ledger {
    /// Whether the stall lets a request through.
    pub fn allows(self) -> bool {
        at_most(self.stall().get(), 0.0)
    }
}

impl Account {
    pub fn ledger(self, resource: Resource) -> Ledger {
        // SAFETY: both ledgers lie in the account.
        unsafe { Ledger::at(self.addr() + Ledger::SIZE * resource as u32) }
    }

    pub fn energy(self) -> Ledger {
        self.ledger(Resource::Energy)
    }

    pub fn metal(self) -> Ledger {
        self.ledger(Resource::Metal)
    }

    pub fn of_player(player: PlayerId) -> Option<Self> {
        // SAFETY: the engine keeps `Player.econ` null or a reference to the player's `UnitResources`, which begins with an account.
        unsafe { player_record(player).econ().get().get(g_blockBase.get()).map(|econ| Account::at(econ.addr())) }
    }

    /// The account of a unit's slot, or `None` for a slot outside the region.
    pub fn of_unit(unit: UnitRef) -> Option<Self> {
        let slot = world::unit_slot(unit);
        let in_region = slot >= 0 && slot < UNIT_SLOTS.get() as i32;
        // SAFETY: the region is `UNIT_SLOTS` accounts.
        in_region.then(|| unsafe { Account::at(g_region.get().wrapping_add(slot as u32 * Account::SIZE)) })
    }

    /// An account of the call's own, in place of one that is missing.
    ///
    /// # Safety
    /// `words` outlives the account and is not used while it is.
    pub unsafe fn scratch(words: &mut [u32; 12]) -> Self {
        Account::at(words.as_mut_ptr() as u32)
    }
}

pub fn game() -> Game {
    // SAFETY: the engine sets `g_game` to the game record before it calls a slot.
    unsafe { Game::at(g_game.get()) }
}

pub fn player_record(player: PlayerId) -> Player {
    game().player(player)
}

/// The record at a unit's offset, 0 included: `UpdateMetalExtraction` writes whatever it was given (Q11).
pub fn unit_record(unit: UnitRef) -> Unit {
    // SAFETY: the engine passes the offset of a unit's record.
    unsafe { Unit::at(g_blockBase.get().wrapping_add(unit.offset())) }
}

/// A player's fields for one resource.
pub struct Purse {
    pub stock: Field<f32>,
    pub income: Field<f32>,
    pub usage: Field<f32>,
    pub capacity: Field<f32>,
    pub produced: Field<f64>,
    pub consumed: Field<f64>,
    pub wasted: Field<f64>,
    pub storage_bonus: Field<f32>,
    /// What a sharing player keeps back.
    pub share_above: Field<f32>,
}

impl Purse {
    pub fn of(player: PlayerId, resource: Resource) -> Self {
        let p = player_record(player);
        match resource {
            Resource::Energy => Purse {
                stock: p.energy(),
                income: p.energy_income(),
                usage: p.energy_usage(),
                capacity: p.energy_capacity(),
                produced: p.total_energy_produced(),
                consumed: p.total_energy_consumed(),
                wasted: p.energy_wasted(),
                storage_bonus: p.energy_storage_bonus(),
                share_above: p.share_energy(),
            },
            Resource::Metal => Purse {
                stock: p.metal(),
                income: p.metal_income(),
                usage: p.metal_usage(),
                capacity: p.metal_capacity(),
                produced: p.total_metal_produced(),
                consumed: p.total_metal_consumed(),
                wasted: p.metal_wasted(),
                storage_bonus: p.metal_storage_bonus(),
                share_above: p.share_metal(),
            },
        }
    }
}
