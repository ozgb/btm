//! The records of the state block, at the offsets of `kit:layout.json`. A record has the fields that a module here uses.
use crate::conditions::MissionConditions;
use crate::{record, BlockRef, Record};

const PLAYERS: u32 = 7011;
const WEAPONS: u32 = 11507;
const WEAPON_COUNT: u32 = 256;
const UNIT_WEAPONS: u32 = 4;
const MISSION_NAMES: u32 = 260;
const MISSION_NAME: u32 = 2580;
const SIDES: u32 = 229181;
const SIDE_COUNT: u32 = 5;

/// A name of up to 32 characters, which a NUL ends when it is shorter.
pub type Name = [u8; 32];

/// The number of a player, 0 to 9.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PlayerId(u8);

impl PlayerId {
    pub const COUNT: u8 = 10;
    pub const FIRST: Self = PlayerId(0);
    pub const SECOND: Self = PlayerId(1);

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

    /// The player's place in an array by player.
    #[inline]
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

record! {
    pub struct Game: 234062 {
        player_count: u16 = 10812,
        local_player: u8 = 10818,
        /// The player whose view is shown.
        viewed_player: u8 = 10819,
        base_x: i32 = 82467,
        base_y: i32 = 82471,
        width: i32 = 82483,
        height: i32 = 82487,
        wind_speed_min: i32 = 82523,
        wind_speed_max: i32 = 82527,
        sea_level: u8 = 82559,
        map_flags: u16 = 82561,
        pool_count: u16 = 82769,
        /// The unit pool, `pool_count` of `Unit`.
        units: BlockRef<Unit> = 82775,
        /// The last unit of the pool.
        units_end: BlockRef<Unit> = 82779,
        unit_defs: BlockRef<UnitDef> = 82843,
        wind_counter: u32 = 229060,
        wind_speed_denominator: i32 = 229064,
        wind_x: i32 = 229068,
        wind_z: i32 = 229076,
        wind_direction: u16 = 229080,
        wind_speed: i32 = 229082,
        wind_strength: f32 = 229086,
        wind_enabled: i32 = 229090,
        commander_death: i32 = 229110,
        ui_option_flags: u16 = 229167,
        ticks: u32 = 232007,
        net: BlockRef<Mission> = 233961,
        conditions: BlockRef<MissionConditions> = 233965,
        end_flags: u16 = 234043,
        end_victory: u8 = 234061,
    }

    pub struct SimGlobals: 49248 {
        meteor_next_strike_time: u32 = 564,
        meteor_weapon_name: [u8; 32] = 572,
        meteor_spawn_magnitude: i32 = 604,
        meteor_spawn_interval: i32 = 608,
        meteor_active: i32 = 612,
        meteor_strike_end_time: u32 = 616,
        meteor_origin_x: i16 = 620,
        meteor_origin_z: i16 = 622,
        meteor_shower_duration: i32 = 624,
        meteor_weapon: BlockRef<WeaponDef> = 628,
        meteors_enabled: i32 = 632,
        meteor_next_hit_time: u32 = 636,
        meteor_target_x: i16 = 640,
        meteor_target_z: i16 = 642,
        meteor_schedule_gap: i32 = 644,
        economy_packet_tick: u32 = 48140,
        /// The quirk `rankCompactionPerTick`.
        rank_compaction: u32 = 49240,
    }

    pub struct SideDef: 562 {
        commander: Name = 34,
    }

    pub struct Player: 331 {
        active: i32 = 0,
        reject_reason: u8 = 34,
        info: BlockRef<PlayerInfo> = 39,
        units_begin: BlockRef<Unit> = 103,
        /// The last unit of the player's slice of the pool.
        units_end: BlockRef<Unit> = 107,
        controller: u8 = 115,
        /// The offset in the block of `explored_size` bytes.
        explored: u32 = 124,
        explored_width: i32 = 128,
        explored_height: i32 = 132,
        explored_size: i32 = 136,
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
        display_timer: u32 = 248,
        kills: u16 = 252,
        losses: u16 = 254,
        unused_100: u16 = 256,
        unused_102: u16 = 258,
        commander_kills: u16 = 260,
        commander_losses: u16 = 262,
        /// By player: whether this one holds it an ally.
        allied: [u8; 11] = 264,
        /// By player: whether it holds this one an ally.
        allied_by: [u8; 11] = 275,
        units_created: i32 = 320,
        unit_count: u16 = 324,
        index: u8 = 326,
        rank: u8 = 328,
        flags: u16 = 329,
    }

    pub struct PlayerInfo: 185 {
        kind: u8 = 148,
        side: u8 = 149,
        flags_97: u8 = 151,
        flags_9b: u8 = 155,
        flags_9d: u8 = 157,
        energy: u16 = 161,
        metal: u16 = 163,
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
        cell: [i16; 2] = 118,
        carrier: BlockRef<Unit> = 134,
        def: BlockRef<UnitDef> = 146,
        player: BlockRef<Player> = 150,
        def_index: u16 = 166,
        id: u16 = 168,
        kill_count: u16 = 184,
        net_dirty_flags: u16 = 186,
        post_transfer_holdoff: i32 = 251,
        player_index: u8 = 255,
        build_left: f32 = 260,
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
        unit_name: Name = 32,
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

    pub struct Mission: 3780 {
        game_type: i32 = 0,
        mission_index: i32 = 3096,
        /// The map's figures, from `surfaceMetal` to the end of `startEnergy`.
        figures: [u32; 31] = 3376,
        units: BlockRef<MissionUnit> = 3500,
        unit_count: i32 = 3504,
        rules: BlockRef<MissionRule> = 3508,
        rule_count: i32 = 3512,
        features: BlockRef<MissionFeature> = 3516,
        feature_count: i32 = 3520,
    }

    pub struct MissionRule: 12 {
        kind: i32 = 0,
        id: i32 = 4,
        x: i16 = 8,
        z: i16 = 10,
    }

    pub struct MissionUnit: 36 {
        /// `name`, `ident` and `initialMission`.
        texts: [BlockRef<Text>; 3] = 0,
        /// The fields from `x` to `flags`.
        placement: [u8; 24] = 12,
    }

    pub struct MissionFeature: 136 {
        x: i32 = 128,
        y: i32 = 132,
    }

    /// A NUL-terminated text, of which this is the first byte.
    pub struct Text: 1 {
        first: u8 = 0,
    }
}

impl Game {
    #[inline]
    pub fn player(self, player: PlayerId) -> Player {
        // SAFETY: a `PlayerId` is in the table, which lies in the record.
        unsafe { Player::at(self.player_addr(player.0)) }
    }

    /// The record past the ten players, which stands for no player.
    #[inline]
    pub fn no_player(self) -> Player {
        // SAFETY: the record lies in this one.
        unsafe { Player::at(self.player_addr(PlayerId::COUNT)) }
    }

    #[inline]
    pub fn side(self, side: u8) -> Option<SideDef> {
        let offset = SIDES + SideDef::SIZE * side as u32;
        // SAFETY: the five sides lie in the record.
        ((side as u32) < SIDE_COUNT).then(|| unsafe { SideDef::at(self.addr().wrapping_add(offset)) })
    }

    /// The reference to the entry `index` of the player table, which may lie past its end: nothing is read.
    #[inline]
    pub fn player_ref(self, index: u8, block_base: u32) -> BlockRef<Player> {
        BlockRef::new(self.player_addr(index).wrapping_sub(block_base))
    }

    #[inline]
    pub fn weapon(self, id: u8) -> WeaponDef {
        // SAFETY: the table has an entry for each `u8`, and lies in the record.
        unsafe { WeaponDef::at(self.addr().wrapping_add(WEAPONS + WeaponDef::SIZE * id as u32)) }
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

impl BlockRef<UnitDef> {
    /// The definition `index` places after this one.
    #[inline]
    pub fn nth(self, index: u32) -> Self {
        Self::new(self.offset().wrapping_add(UnitDef::SIZE.wrapping_mul(index)))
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

impl Mission {
    pub const NAME_COUNT: u32 = 9;
    const TEXT_SIZE: u32 = 256;

    /// The file name in slot `index`, or `None` for one the record doesn't have.
    #[inline]
    pub fn file_name(self, index: u32) -> Option<Text> {
        // SAFETY: the nine names lie in the record.
        (index < Self::NAME_COUNT).then(|| unsafe { Text::at(self.addr().wrapping_add(MISSION_NAMES + Self::TEXT_SIZE * index)) })
    }

    #[inline]
    pub fn mission_name(self) -> Text {
        // SAFETY: the name lies in the record.
        unsafe { Text::at(self.addr().wrapping_add(MISSION_NAME)) }
    }
}

impl MissionFeature {
    #[inline]
    pub fn name(self) -> Text {
        // SAFETY: the name begins the record.
        unsafe { Text::at(self.addr()) }
    }
}

impl Text {
    #[inline]
    pub fn is_empty(self) -> bool {
        self.first().get() == 0
    }
}
