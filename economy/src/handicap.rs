use crate::account::Ledger;
use crate::hooks;
use crate::world::{self, PlayerInfo};

/// The factor on a player's income, when there is one.
#[derive(Clone, Copy)]
pub struct Handicap(Option<f64>);

impl Handicap {
    pub fn of(player: i32, asked: &mut hooks::Asked) -> Self {
        let info = PlayerInfo::of(player);
        let engine = if info.is_computer() {
            match world::difficulty() {
                0 => Some(0.5),
                1 => Some(0.7),
                _ => None,
            }
        } else {
            None
        };
        if info.active.is_set() {
            Handicap(hooks::income(player, info.controller, engine, asked))
        } else {
            Handicap(engine)
        }
    }

    /// Adds an income to a ledger. `amount` is exact: a float, or the product of two.
    pub fn earn(self, ledger: Ledger, amount: f64) {
        let make = ledger.make();
        let amount = match self.0 {
            Some(factor) => amount * factor,
            None => amount,
        };
        make.set((make.get() as f64 + amount) as f32);
    }
}
