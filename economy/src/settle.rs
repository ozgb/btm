//! `UpdatePlayerEconomy`: the settlement of a player's accounts.
use crate::account::{player_record, Account, Ledger, Purse, Resource};
use crate::float::{at_most, ftol};
use crate::handicap::Handicap;
use crate::world::{self, Cloak, PlayerInfo, TypeInfo, UnitInfo, UnitRef};
use btm_abi::PlayerId;

#[derive(Clone, Copy, Default)]
struct Each<T> {
    energy: T,
    metal: T,
}

/// The sums of one resource over the accounts.
#[derive(Clone, Copy, Default)]
struct Sums {
    make: f32,
    used: f32,
    paid: f32,
    stall: f32,
}

impl Sums {
    fn plus(self, ledger: Ledger) -> Self {
        Sums {
            make: self.make + ledger.make().get(),
            used: self.used + ledger.used().get(),
            paid: self.paid + ledger.paid().get(),
            stall: self.stall + ledger.stall().get(),
        }
    }
}

/// The part of what is owed that the stock could pay.
#[derive(Clone, Copy)]
struct Ratios {
    stall: f32,
    paid: f32,
}

/// The slot after `unit` in a player's walk. A slot that doesn't rise ends the walk, which could otherwise go on for ever.
fn next_unit(unit: UnitRef) -> Option<UnitRef> {
    let next = world::next_unit(unit);
    (next.offset() > unit.offset()).then_some(next)
}

/// Runs `visit` on each unit slot of a player, up to `last`.
fn for_each_unit(player: PlayerId, last: UnitRef, mut visit: impl FnMut(UnitRef)) {
    let mut next = Some(world::first_unit(player.get()));
    while let Some(unit) = next.filter(|unit| unit.offset() <= last.offset()) {
        visit(unit);
        next = next_unit(unit);
    }
}

/// Charges a unit's energy use, or earns it when it is below 0. Returns whether the unit is funded.
fn charge(account: Account, energy_use: f32, handicap: Handicap) -> bool {
    let energy = account.energy();
    if energy_use >= 0.0 {
        energy.used().add(energy_use);
        let funded = energy.allows();
        if funded {
            energy.paid().add(energy_use);
        }
        funded
    } else {
        handicap.earn(energy, -energy_use as f64);
        false
    }
}

fn produce(account: Account, unit: &UnitInfo, kind: &TypeInfo, funded: bool, handicap: Handicap) {
    if kind.extracts_metal > 0.0 {
        if funded {
            handicap.earn(account.metal(), unit.extraction as f64);
        }
    } else if kind.makes_metal != 0 {
        if funded {
            handicap.earn(account.metal(), kind.makes_metal as f32 as f64);
        }
    } else if kind.wind_generator > 0.0 {
        handicap.earn(account.energy(), world::wind() as f64 * kind.wind_generator as f64);
    } else if kind.tidal_generator > 0.0 {
        handicap.earn(account.energy(), world::tide() as f64 * kind.tidal_generator as f64);
    }
}

/// Pays for a unit's cloak from its own player's stock. Returns whether it stays cloaked.
fn pay_cloak(account: Account, unit: &UnitInfo, kind: &TypeInfo) -> bool {
    if !unit.cloak_on.is_set() || unit.cloak_blocked.is_set() || unit.work_time > world::tick() {
        return false;
    }
    let cost = ftol(if unit.moving.is_set() { kind.cloak_cost_moving } else { kind.cloak_cost }) as f32;
    let Some(owner) = PlayerId::new(unit.player) else { return false };
    let stock = player_record(owner).energy();
    let payable = at_most(cost, stock.get());
    if payable {
        stock.sub(cost);
        account.energy().used().add(cost);
    }
    payable
}

pub fn update(player: PlayerId) {
    let mut scratch = [0; 12];
    // SAFETY: `scratch` lives to the end of the call and is only used through the account.
    let own = Account::of_player(player).unwrap_or_else(|| unsafe { Account::scratch(&mut scratch) });
    let info = PlayerInfo::of(player.get());
    let last = world::last_unit(player.get());
    let purse = Each { energy: Purse::of(player, Resource::Energy), metal: Purse::of(player, Resource::Metal) };
    let mut sums = Each::<Sums>::default();
    let mut capacity = Each::<f32>::default();
    let mut asked = None;

    purse.energy.capacity.set(0.0);
    purse.metal.capacity.set(0.0);
    for_each_unit(player, last, |id| {
        let (unit, in_play) = UnitInfo::of(id);
        if !in_play {
            return;
        }
        let kind = TypeInfo::of(unit.unit_type);
        let mut scratch = [0; 12];
        // SAFETY: `scratch` lives to the end of the iteration and is only used through the account.
        let account = Account::of_unit(id).unwrap_or_else(|| unsafe { Account::scratch(&mut scratch) });
        let handicap = Handicap::of(unit.player, &mut asked);

        if unit.structure.is_set() {
            if unit.active.is_set() {
                let funded = charge(account, kind.energy_use, handicap);
                produce(account, &unit, &kind, funded, handicap);
            }
        } else if unit.active.is_set() || unit.moving.is_set() {
            charge(account, kind.energy_use, handicap);
        }

        let finished = unit.build_left == 0.0 || unit.build_left.is_nan();
        if finished {
            handicap.earn(account.energy(), kind.energy_make as f64);
            handicap.earn(account.metal(), kind.metal_make as f64);
            capacity.energy += kind.energy_storage;
            capacity.metal += kind.metal_storage;
            // Written as they grow: the subscriber of the CLOAK below reads them.
            purse.energy.capacity.set(capacity.energy);
            purse.metal.capacity.set(capacity.metal);
        }

        if !info.is_remote() {
            let keep = pay_cloak(account, &unit, &kind);
            world::emit(&Cloak::new(unit.player, id, keep));
        }

        sums.energy = sums.energy.plus(account.energy());
        sums.metal = sums.metal.plus(account.metal());
    });

    if info.storage.is_set() {
        capacity.energy += purse.energy.storage_bonus.get();
        capacity.metal += purse.metal.storage_bonus.get();
    }
    let ratios = Each {
        energy: settle_player(Resource::Energy, &purse.energy, own, sums.energy, capacity.energy),
        metal: settle_player(Resource::Metal, &purse.metal, own, sums.metal, capacity.metal),
    };

    for_each_unit(player, last, |id| {
        let (_, in_play) = UnitInfo::of(id);
        if in_play {
            if let Some(account) = Account::of_unit(id) {
                settle_account(account, ratios);
            }
        }
    });
    settle_account(own, ratios);
}

/// Adds the player's own account to the sums of its units, and pays what is owed from the stock: the stall first, then the paid use.
fn settle_player(resource: Resource, purse: &Purse, own: Account, units: Sums, capacity: f32) -> Ratios {
    let own = own.ledger(resource);
    let exact_make = units.make as f64 + own.make().get() as f64;
    let make = exact_make as f32;
    let Sums { used, paid, stall, .. } = units.plus(own);

    purse.capacity.set(capacity);
    purse.income.set(make);
    purse.usage.set(used);
    // Only energy keeps the 64-bit sum (Q1).
    purse.produced.add(match resource {
        Resource::Energy => exact_make,
        Resource::Metal => make as f64,
    });
    purse.consumed.add(used as f64);

    let available = (exact_make + purse.stock.get() as f64) as f32;
    let (stall_ratio, rest) = if at_most(stall, available) {
        (1.0, available as f64 - stall as f64)
    } else {
        (available / stall, 0.0)
    };
    let (paid_ratio, left) = if at_most(paid as f64, rest) {
        (1.0, (rest - paid as f64) as f32)
    } else {
        ((rest / paid as f64) as f32, 0.0)
    };
    if left > capacity {
        purse.stock.set(capacity);
        purse.wasted.add(left as f64 - capacity as f64);
    } else {
        purse.stock.set(left);
    }
    Ratios { stall: stall_ratio, paid: paid_ratio }
}

fn settle_account(account: Account, ratios: Each<Ratios>) {
    settle_ledger(account.energy(), ratios.energy);
    settle_ledger(account.metal(), ratios.metal);
}

/// Closes a ledger: what the ratios left unpaid is its new stall.
fn settle_ledger(ledger: Ledger, ratios: Ratios) {
    ledger.make_prev().set(ledger.make().get());
    ledger.used_prev().set(ledger.used().get());
    let stall = ledger.stall().get() as f64;
    let paid = ledger.paid().get() as f64;
    let unpaid = (stall - ratios.stall as f64 * stall) + (paid - ratios.paid as f64 * paid);
    ledger.stall().set(unpaid as f32);
    ledger.make().set(0.0);
    ledger.used().set(0.0);
    ledger.paid().set(0.0);
}
