//! The records of the state block, at the offsets of `kit:layout.json`. A record has the fields that a module here uses.
use crate::{record, BlockRef, Record};

const PLAYERS: u32 = 7011;

/// The number of a player, 0 to 9.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PlayerId(u8);

impl PlayerId {
    pub const COUNT: u8 = 10;

    #[inline]
    pub fn new(player: i32) -> Option<Self> {
        (0..Self::COUNT as i32).contains(&player).then_some(PlayerId(player as u8))
    }

    pub fn all() -> impl Iterator<Item = Self> {
        (0..Self::COUNT).map(PlayerId)
    }

    #[inline]
    pub fn get(self) -> i32 {
        self.0 as i32
    }
}

record! {
    pub struct Game: 234062 {}

    pub struct Player: 331 {
        energy: f32 = 140,
        energy_income: f32 = 144,
        energy_usage: f32 = 148,
        metal: f32 = 152,
        metal_income: f32 = 156,
        metal_usage: f32 = 160,
        energy_capacity: f32 = 164,
        metal_capacity: f32 = 168,
        total_energy_produced: f64 = 172,
        total_metal_produced: f64 = 180,
        total_energy_consumed: f64 = 188,
        total_metal_consumed: f64 = 196,
        energy_wasted: f64 = 204,
        metal_wasted: f64 = 212,
        energy_storage_bonus: f32 = 220,
        metal_storage_bonus: f32 = 224,
        share_metal: f32 = 228,
        share_energy: f32 = 232,
        econ: BlockRef<UnitResources> = 236,
        index: u8 = 326,
    }

    pub struct UnitResources: 52 {
        /// The six floats of the energy ledger, then the metal one's.
        ledgers: [u32; 12] = 0,
        player: BlockRef<Player> = 48,
    }

    pub struct Unit: 280 {
        /// The metal an extractor makes, which the layout types as an `int`.
        extraction: f32 = 88,
    }
}

impl Game {
    #[inline]
    pub fn player(self, player: PlayerId) -> Player {
        // SAFETY: a `PlayerId` is in the table, which lies in the record.
        unsafe { Player::at(self.player_addr(player.0)) }
    }

    /// The reference to the entry `index` of the player table, which may lie past its end: nothing is read.
    #[inline]
    pub fn player_ref(self, index: u8, block_base: u32) -> BlockRef<Player> {
        BlockRef::new(self.player_addr(index).wrapping_sub(block_base))
    }

    #[inline]
    fn player_addr(self, index: u8) -> u32 {
        self.addr().wrapping_add(PLAYERS + Player::SIZE * index as u32)
    }
}
