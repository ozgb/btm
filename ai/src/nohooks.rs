//! The hooks of `hooks.rs` in the build without the feature `mods`: the engine's own answers.
use btm_abi::{Player, Unit};

pub fn build_rating(_player: Player, _unit: Unit, _unit_type: u16, engine: i32) -> i32 {
    engine
}

pub fn takes_turn(_player: Player) -> bool {
    true
}

pub fn plays(_player: Player) -> bool {
    true
}

pub fn builder_limit(_player: Player, _builders: i32) -> i32 {
    5
}

pub fn stockpile(_player: Player, _unit: Unit) {}
