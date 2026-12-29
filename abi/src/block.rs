//! The records of the state block, at the offsets of `kit:layout.json`. A record has the fields that a module here uses.
use crate::{record, BlockRef, Record};

const PLAYERS: u32 = 7011;
const WEAPONS: u32 = 11507;
const WEAPON_COUNT: u32 = 256;
const UNIT_WEAPONS: u32 = 4;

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
    pub struct Game: 234062 {
        sea_level: u8 = 82559,
        pool_count: u16 = 82769,
        /// The unit pool, `pool_count` of `Unit`.
        units: BlockRef<Unit> = 82775,
        ui_option_flags: u16 = 229167,
    }

    pub struct Player: 331 {
        active: i32 = 0,
        controller: u8 = 115,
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
        motion: BlockRef<UnitMotion> = 0,
        /// The metal an extractor makes, which the layout types as an `int`.
        extraction: f32 = 88,
        pos: [i32; 3] = 106,
        def: BlockRef<UnitDef> = 146,
        player: BlockRef<Player> = 150,
        def_index: u16 = 166,
        id: u16 = 168,
        kill_count: u16 = 184,
        net_dirty_flags: u16 = 186,
        player_index: u8 = 255,
        activate_flags: u8 = 270,
        flags: u32 = 272,
    }

    /// A `UnitWeaponSlot`.
    pub struct WeaponSlot: 28 {
        /// The id of the target unit, or the x of a target on the ground.
        target_x: i16 = 0,
        /// The z of a target on the ground, or -32768.
        target_z: i16 = 2,
        weapon: BlockRef<WeaponDef> = 12,
        flags: u8 = 27,
    }

    pub struct UnitMotion: 47 {
        velocity: [i32; 3] = 8,
    }

    pub struct UnitDef: 585 {
        range: i16 = 514,
        weapon_categories: [BlockRef<UnitTypeSet>; 3] = 561,
        categories: BlockRef<UnitTypeSet> = 573,
        flags1: u32 = 577,
    }

    pub struct UnitTypeSet: 64 {
        bits: [u8; 64] = 0,
    }

    pub struct WeaponDef: 277 {
        speed: i32 = 104,
        flags: u32 = 273,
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

    /// The number of a weapon of the game's table, or `None` for a definition elsewhere.
    #[inline]
    pub fn weapon_id(self, weapon: WeaponDef) -> Option<u32> {
        let offset = weapon.addr().wrapping_sub(self.addr().wrapping_add(WEAPONS));
        (offset < WEAPON_COUNT * WeaponDef::SIZE).then_some(offset / WeaponDef::SIZE)
    }
}

impl BlockRef<Unit> {
    /// The unit `index` places after this one in the pool.
    #[inline]
    pub fn nth(self, index: u32) -> Self {
        Self::new(self.offset().wrapping_add(Unit::SIZE.wrapping_mul(index)))
    }

    /// The place in the pool that starts at `pool` of a unit in it.
    #[inline]
    pub fn number(self, pool: Self) -> i32 {
        self.offset().wrapping_sub(pool.offset()) as i32 / Unit::SIZE as i32
    }
}

impl Unit {
    /// The weapon slot `weapon`, 0 to 2.
    #[inline]
    pub fn weapon(self, weapon: u32) -> WeaponSlot {
        // SAFETY: the three slots lie in the record.
        unsafe { WeaponSlot::at(self.addr().wrapping_add(UNIT_WEAPONS + WeaponSlot::SIZE.wrapping_mul(weapon))) }
    }
}

impl Player {
    #[inline]
    pub fn is_computer(self) -> bool {
        self.active().get() != 0 && self.controller().get() == 2
    }
}

impl UnitTypeSet {
    #[inline]
    pub fn contains(self, unit_type: u16) -> bool {
        // SAFETY: the byte is in the set, which has a bit for each of 512 types.
        unit_type < 512 && unsafe { crate::Field::<u8>::at(self.addr() + unit_type as u32 / 8) }.get() >> (unit_type % 8) & 1 != 0
    }
}
