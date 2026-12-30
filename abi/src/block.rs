//! The records of the state block, at the offsets of `kit:layout.json`. A record has the fields that a module here uses.
use crate::ai::{PlayerAi, Squad, SquadManager};
use crate::conditions::MissionConditions;
use crate::load::{Cursor, Face, Gaf, ModelNode, Sequence, Vertex};
use crate::{record, BlockArray, BlockRef, LoadRef, ModelPiece, ModelState, OrderFx, PathGoal, PathOrderAttach, Record, Table, UnitScript};

const PLAYERS: u32 = 7011;
const WEAPONS: u32 = 11507;
const WEAPON_COUNT: u32 = 256;
const UNIT_WEAPONS: u32 = 4;
const MISSION_NAMES: u32 = 260;
const MISSION_NAME: u32 = 2580;
const SIDES: u32 = 229181;
const SIDE_COUNT: u32 = 5;
const SPOT_ANIM: u32 = 4;
const SPOT_SHADOW: u32 = 16;
const FEATURE_ANIM: u32 = 204;
const FEATURE_SHADOW_ANIM: u32 = 216;
const SPOT_POOL: u32 = 82443;
const DEBRIS: u32 = 84255;
const DEBRIS_PIECES: u32 = 109471;
const DEBRIS_VERTICES: u32 = 125071;
const DEBRIS_FACES: u32 = 153871;
const DEBRIS_CACHE: u32 = 540;
const DEBRIS_ANIM: u32 = 4;
const DEBRIS_SECOND_ANIM: u32 = 16;
const ORDER_TABLE: u32 = 652;
const ORDER_LINK: u32 = 18;
const INDEX_FACTORIES: u32 = 8;
const MENU_ENTRIES: u32 = 4;
const MENU_ENTRY_COUNT: u32 = 5;
const MOVEMENT_CLASSES: u32 = 676;
const EVENT_RECORDS: u32 = 16;
const PASS_MAPS: u32 = 48188;
const PASS_MAP_COUNT: u32 = 32;
const LOS_TABLES: u32 = 48152;
const INDEX_VISIBLE: u32 = 12;
const INDEX_KNOWN: u32 = 28;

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
        /// The skirmish's options table, as a linear address (0 for null).
        options: u32 = 10656,
        player_count: u16 = 10812,
        local_player: u8 = 10818,
        /// The player whose view is shown.
        viewed_player: u8 = 10819,
        net_game_flags: u8 = 10820,
        projectile_count: i32 = 82419,
        projectiles: BlockRef<Projectile> = 82423,
        /// The offset of the pathfinding module's region, 0 while there is none.
        pathfinder: u32 = 82439,
        base_x: i32 = 82467,
        base_y: i32 = 82471,
        map_width: i32 = 82475,
        map_height: i32 = 82479,
        width: i32 = 82483,
        height: i32 = 82487,
        feature_count: i32 = 82515,
        /// The cell the features' scan visited last.
        scan_index: i32 = 82519,
        wind_speed_min: i32 = 82523,
        wind_speed_max: i32 = 82527,
        gravity: i32 = 82531,
        tidal: f32 = 82535,
        features: BlockRef<Feature> = 82543,
        visibility_mask: BlockArray<u16> = 82547,
        eye_count: i32 = 82551,
        /// The eyeballs, `eye_count` of the table's 20.
        eyes: BlockRef<Eye> = 82555,
        sea_level: u8 = 82559,
        map_flags: u16 = 82561,
        /// The cells of the map, row by row.
        cells: BlockRef<Cell> = 82567,
        /// The height grid, row by row: a cell for each two by two of the map.
        heights: BlockRef<HeightCell> = 82575,
        height_columns: u32 = 82579,
        height_rows: u32 = 82583,
        height_count: u32 = 82587,
        /// The grid of buckets, row by row.
        buckets: BlockRef<Bucket> = 82591,
        bucket_columns: u32 = 82595,
        bucket_rows: u32 = 82599,
        bucket_count: u32 = 82603,
        bucket_width_fixed: i32 = 82607,
        bucket_height_fixed: i32 = 82611,
        /// The bucket of the units off the map.
        overflow_bucket: BlockRef<Bucket> = 82615,
        view_dirty_flags: u16 = 82673,
        /// The unit whose shots the view follows.
        followed_unit: BlockRef<Unit> = 82675,
        /// The projectile that the view follows, and where the last one ended.
        tracked: BlockRef<Projectile> = 82679,
        tracked_pos: [i32; 3] = 82751,
        /// The weapon's `hold_time` of the last one.
        tracked_hold_time: u16 = 82763,
        units_per_player: u16 = 82767,
        pool_count: u16 = 82769,
        /// The units that the pass has reached in this tick.
        unit_heads: u32 = 82771,
        /// The unit pool, `pool_count` of `Unit`.
        units: BlockRef<Unit> = 82775,
        /// The last unit of the pool.
        units_end: BlockRef<Unit> = 82779,
        /// The hot units, which are 16-bit ids.
        hot_units: BlockArray<u16> = 82783,
        hot_radar: BlockRef<HotRadarSlot> = 82787,
        focus_unit: u16 = 82799,
        auto_follow_flags: u32 = 82803,
        /// The models of the unit types.
        models: BlockArray<LoadRef<ModelNode>> = 82807,
        /// The unit types, the first of which is none.
        unit_def_count: i32 = 82831,
        unit_def_count_bits: u32 = 82835,
        unit_defs_changed: i32 = 82839,
        unit_defs: BlockRef<UnitDef> = 82843,
        /// What a piece makes that falls in water, and in lava.
        water_splash: LoadRef<Sequence> = 83947,
        lava_splash: LoadRef<Sequence> = 83951,
        /// The layout's `sources`: the explosions of pieces.
        piece_explosions: [LoadRef<Sequence>; 6] = 83959,
        /// The linear address of the table of sight masks.
        sight_masks: u32 = 84059,
        debris_count: i32 = 84251,
        /// The layout's `lists`: the flashes of explosions.
        flashes: [LoadRef<Sequence>; 3] = 109455,
        orders_panel_flags: u16 = 229054,
        wind_counter: u32 = 229060,
        wind_speed_denominator: i32 = 229064,
        wind_x: i32 = 229068,
        wind: [i32; 3] = 229068,
        wind_z: i32 = 229076,
        wind_direction: u16 = 229080,
        wind_speed: i32 = 229082,
        wind_strength: f32 = 229086,
        wind_enabled: i32 = 229090,
        max_units_setting: u16 = 229094,
        difficulty: i32 = 229102,
        commander_death: i32 = 229110,
        /// The setting of the mouse, 0 or 1.
        interface_type: i32 = 229114,
        ui_option_flags: u16 = 229167,
        /// The high byte of `ui_option_flags`.
        match_flags: u8 = 229168,
        ticks: u32 = 232007,
        units_load_progress: u8 = 232817,
        /// The progress of the load, of 100.
        load_progress: u8 = 232819,
        shade: u8 = 232820,
        build_list_count: u32 = 233927,
        build_lists: BlockRef<BuildMenuPage> = 233931,
        net: BlockRef<Mission> = 233961,
        conditions: BlockRef<MissionConditions> = 233965,
        end_flags: u16 = 234043,
        end_victory: u8 = 234061,
    }

    pub struct SimGlobals: 49248 {
        ai_commands_enabled: i32 = 0,
        /// By player.
        player_ai: [BlockRef<PlayerAi>; 10] = 12,
        exploded_pieces: [BlockRef<ExplodedPiece>; 100] = 140,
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
        last_place_height: i32 = 48144,
        last_place_metal_sum: i32 = 48148,
        /// The word of the generator of `RandomInt`.
        random_seed: u32 = 48172,
        factory_index: BlockRef<FactoryIndex> = 48180,
        unit_index: BlockRef<UnitIndex> = 48184,
        /// The quirk `skipEmptyYardmap`.
        skip_empty_yardmap: i32 = 49220,
        /// The quirk `rankCompactionPerTick`.
        rank_compaction: u32 = 49240,
    }

    pub struct SideDef: 562 {
        commander: Name = 34,
    }

    pub struct Player: 331 {
        active: i32 = 0,
        id: u32 = 4,
        lobby_data_synced: i32 = 12,
        sync_tick: u32 = 24,
        reject_reason: u8 = 34,
        info: BlockRef<PlayerInfo> = 39,
        /// A text of up to 30 bytes.
        name: [u8; 30] = 43,
        full_name: [u8; 30] = 73,
        units_begin: BlockRef<Unit> = 103,
        /// The last unit of the player's slice of the pool.
        units_end: BlockRef<Unit> = 107,
        first_index: u16 = 111,
        last_index: u16 = 113,
        controller: u8 = 115,
        ai: BlockRef<SquadManager> = 116,
        /// The layout's `groups`: the ten squads.
        squads: BlockRef<Squad> = 120,
        /// `explored_size` bytes.
        explored: BlockArray<u8> = 124,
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
        /// By player: whether this one shares its sight with it.
        share_los: [u8; 11] = 286,
        share_vision: [u8; 11] = 297,
        share_mapping: [u8; 11] = 308,
        alliance: u8 = 319,
        units_created: i32 = 320,
        unit_count: u16 = 324,
        index: u8 = 326,
        start_pos: u8 = 327,
        rank: u8 = 328,
        flags: u16 = 329,
    }

    pub struct PlayerInfo: 185 {
        kind: u8 = 148,
        side: u8 = 149,
        color: u8 = 150,
        flags_97: u8 = 151,
        flags_97_wide: u16 = 151,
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
        /// The first of the unit's orders.
        list: BlockRef<Order> = 92,
        /// The first of the orders that run beside those of `list`.
        second_list: BlockRef<Order> = 96,
        /// The bank, the heading and the pitch.
        angles: [u16; 3] = 100,
        bank: i16 = 100,
        heading: i16 = 102,
        pitch: i16 = 104,
        pos: [i32; 3] = 106,
        /// The left top cell of the footprint, and its columns and rows.
        cell: [i16; 2] = 118,
        footprint: [i16; 2] = 126,
        bucket: BlockRef<Bucket> = 130,
        carrier: BlockRef<Unit> = 134,
        /// The first unit that this one carries.
        cargo: BlockRef<Unit> = 138,
        /// The next unit of the chain this one is in: its bucket's, or its carrier's cargo.
        cargo_next: BlockRef<Unit> = 142,
        def: BlockRef<UnitDef> = 146,
        player: BlockRef<Player> = 150,
        script: BlockRef<UnitScript> = 154,
        state: BlockRef<ModelState> = 158,
        /// The first of the references to the unit.
        references: BlockRef<PathOrderAttach> = 162,
        def_index: u16 = 166,
        id: u16 = 168,
        hover_bob_phase: u16 = 170,
        /// The number of the control group.
        group: u32 = 172,
        work_time: u32 = 176,
        kill_count: u16 = 184,
        net_dirty_flags: u16 = 186,
        owner: BlockRef<Player> = 236,
        attacker: BlockRef<Unit> = 240,
        /// The number of the player that hit the unit last, and the kind of that damage.
        last_attacker_player: u8 = 244,
        last_damage_kind: u8 = 245,
        health_percent: u8 = 246,
        previous_health_percent: u8 = 247,
        transport_piece: i8 = 249,
        recently_damaged: u8 = 250,
        post_transfer_holdoff: i32 = 251,
        player_index: u8 = 255,
        unfinished_init_zero: u32 = 256,
        build_left: f32 = 260,
        health: i16 = 264,
        /// The layout's `unknown_10a`: how the unit stands to the water, as its script last heard.
        sfx_occupy: u32 = 266,
        activate_flags: u8 = 270,
        cob_state_flags: u8 = 271,
        flags: u32 = 272,
        z_buffer_flag: u32 = 276,
    }

    /// A `UnitWeaponSlot`.
    pub struct WeaponSlot: 28 {
        /// The id of the target unit, or the x of a target on the ground.
        target_x: i16 = 0,
        /// The z of a target on the ground, or -32768.
        target_z: i16 = 2,
        /// The aim script's callback: the word of its class, and not 0 once the script has returned.
        aim_callback: u32 = 4,
        aim_done: i32 = 8,
        weapon: BlockRef<WeaponDef> = 12,
        muzzle_delta_z: i32 = 16,
        reload: u16 = 20,
        fire_heading: i16 = 22,
        fire_pitch: i16 = 24,
        stockpile: u8 = 26,
        flags: u8 = 27,
    }

    pub struct UnitMotion: 47 {
        obj: BlockRef<PathGoal> = 0,
        /// The offset of the unit type's movement class.
        movement_class: u32 = 4,
        velocity: [i32; 3] = 8,
        /// The smoothed acceleration that tilts an aircraft.
        p2: [i32; 3] = 20,
        speed: i32 = 32,
        turn: i16 = 36,
        /// The tick at which the unit last moved, as the pass maps know it.
        path_lock_stamp: u32 = 38,
        last_move_tick: u32 = 42,
        flags: u8 = 46,
    }

    pub struct UnitDef: 585 {
        name: Name = 0,
        unit_name: Name = 32,
        description: [u8; 64] = 64,
        object_name: Name = 128,
        side: [u8; 30] = 160,
        /// The text of the profile lines that a downloadable type adds.
        ai_weight: [u8; 64] = 190,
        /// The columns and rows of the footprint.
        footprint: [i16; 2] = 330,
        /// A byte for each cell of the footprint.
        yardmap: BlockArray<u8> = 334,
        /// The number of unit types that the type builds.
        build_count: i32 = 338,
        /// The offset of the list of what the type builds, 0 for none.
        build_ids: u32 = 342,
        /// The most units of the type that a player has, or -1.
        max_this_unit: i32 = 346,
        model_min_x: i32 = 350,
        /// The box of the model.
        model_min: [i32; 3] = 350,
        model_min_z: i32 = 358,
        model_max: [i32; 3] = 362,
        model_max_y: i32 = 366,
        model_max_y_high: i16 = 368,
        /// `modelSizeX`, `modelSizeY` and `modelSizeZ`.
        model_size: [i32; 3] = 374,
        model_height: i16 = 384,
        radius: i32 = 386,
        model_radius: i16 = 388,
        energy_cost: f32 = 390,
        metal_cost: f32 = 394,
        /// The address of what the scripts module keeps of the type's script, or 0.
        script_data: u32 = 398,
        max_velocity: i32 = 402,
        max_slope_velocity: i32 = 406,
        brake_rate: i32 = 410,
        acceleration: i32 = 414,
        bank_scale: i32 = 418,
        pitch_scale: i32 = 422,
        damage_modifier: i32 = 426,
        move_rate_1: i32 = 430,
        move_rate_2: i32 = 434,
        /// The offset of the movement class.
        movement_class: u32 = 438,
        turn_rate: u16 = 442,
        corpse: u16 = 444,
        max_water_depth: i16 = 446,
        min_water_depth: i16 = 448,
        /// The bits of the ten floats from `energymake` to `metalstorage`.
        economy: [u32; 10] = 450,
        energy_make: f32 = 450,
        energy_use: f32 = 454,
        metal_make: f32 = 458,
        extracts_metal: f32 = 462,
        wind_generator: f32 = 466,
        tidal_generator: f32 = 470,
        cloak_cost: f32 = 474,
        cloak_cost_moving: f32 = 478,
        energy_storage: f32 = 482,
        metal_storage: f32 = 486,
        build_time: i32 = 490,
        weapons: [BlockRef<WeaponDef>; 3] = 494,
        max_health: u32 = 506,
        build_rate: u16 = 510,
        heal_time: u16 = 512,
        range: i16 = 514,
        radar_distance: i16 = 516,
        sonar_distance: i16 = 518,
        min_cloak_distance: i16 = 520,
        radar_jam_distance: i16 = 522,
        sonar_jam_distance: i16 = 524,
        sound_category: u16 = 526,
        build_angle: u16 = 528,
        build_range: u16 = 530,
        leash_length: u16 = 532,
        attack_run_length: u16 = 534,
        kamikaze_distance: u16 = 536,
        sort_bias: u16 = 538,
        altitude: i16 = 540,
        id: u16 = 542,
        explode_as: BlockRef<WeaponDef> = 544,
        self_destruct_as: BlockRef<WeaponDef> = 548,
        max_slope: u8 = 552,
        max_water_slope: u8 = 553,
        /// The widest unit that this one carries, in cells.
        capacity: u8 = 554,
        transport_capacity: u8 = 555,
        draft: u8 = 556,
        makes_metal: u8 = 557,
        build_menu_page_count: u8 = 558,
        mobile: u8 = 559,
        /// The kind of the order a unit with no other has.
        default_order: u8 = 560,
        weapon_categories: [BlockRef<UnitTypeSet>; 3] = 561,
        categories: BlockRef<UnitTypeSet> = 573,
        flags1: u32 = 577,
        flags2: u32 = 581,
    }

    pub struct UnitTypeSet: 64 {
        bits: [u8; 64] = 0,
    }

    pub struct WeaponDef: 277 {
        name: Name = 0,
        description: [u8; 64] = 32,
        /// The number of the weapon's handler plus 1, or 0 for none.
        fire: u32 = 96,
        table: BlockRef<DamageTable> = 100,
        speed: i32 = 104,
        start_speed: i32 = 108,
        acceleration: i32 = 112,
        explosion: LoadRef<Sequence> = 120,
        splash: LoadRef<Sequence> = 124,
        energy_per_shot: f32 = 192,
        metal_per_shot: f32 = 196,
        pitch: f32 = 200,
        shake_magnitude: i32 = 204,
        shake_duration: i32 = 208,
        damage: u16 = 212,
        area_of_effect: u16 = 214,
        edge_damage: f32 = 216,
        range: i32 = 220,
        coverage: i32 = 224,
        reload_time: u16 = 228,
        lifetime: u16 = 230,
        turn_rate: u16 = 232,
        burst: u16 = 234,
        burst_rate: u16 = 236,
        spread: u16 = 238,
        duration: u16 = 240,
        life_rand: u16 = 242,
        sound: u16 = 244,
        sound_hit: u16 = 246,
        sound_water: u16 = 248,
        smoke_rate: u16 = 250,
        flight_time: u16 = 252,
        hold_time: u16 = 254,
        accuracy: i16 = 260,
        tolerance: u16 = 262,
        pitch_tolerance: u16 = 264,
        index: u8 = 266,
        /// Not 0 for a weapon that sets features on fire.
        fire_starter: u8 = 267,
        shot_kind: u8 = 268,
        colors: [u8; 2] = 269,
        flags: u32 = 273,
    }

    /// The damage a weapon does to units of certain names: the entries from `first` up to `last`, in the order of their names, with room
    /// up to `end`.
    pub struct DamageTable: 17 {
        first: BlockRef<DamageEntry> = 5,
        last: BlockRef<DamageEntry> = 9,
        end: BlockRef<DamageEntry> = 13,
    }

    pub struct DamageEntry: 8 {
        /// The unit's name, in the load region.
        name: LoadRef<Text> = 0,
        value: i32 = 4,
    }

    pub struct Projectile: 107 {
        weapon: BlockRef<WeaponDef> = 0,
        pos: [i32; 3] = 4,
        start: [i32; 3] = 16,
        direction: [i32; 3] = 28,
        target: [i32; 3] = 40,
        bank: i16 = 52,
        heading: u16 = 54,
        pitch: i16 = 56,
        speed: i32 = 58,
        range: i32 = 62,
        spawn_tick: i32 = 66,
        time: i32 = 70,
        next_smoke_tick: i32 = 74,
        target_unit: BlockRef<Unit> = 78,
        attacker: BlockRef<Unit> = 82,
        intercepted: BlockRef<Projectile> = 86,
        /// The cell of the feature it met last.
        cell: [i16; 2] = 90,
        /// The mean height of the ground under it.
        ground_height: i16 = 94,
        /// The shots left of a burst that the entry fires.
        active: i16 = 96,
        piece: u16 = 98,
        propeller_spin: i16 = 100,
        owner: u8 = 102,
        compact_index: i16 = 103,
        flags: u16 = 105,
    }

    /// An explosion, or a piece of one: a flying `DebrisPiece`.
    pub struct Debris: 84 {
        piece: BlockRef<DebrisPiece> = 0,
        pos: [i32; 3] = 28,
        /// The layout's `size`: a second velocity.
        drift: [i32; 3] = 40,
        velocity: [i32; 3] = 52,
        spin: [i32; 3] = 64,
        angles: [u16; 3] = 76,
        flags: u16 = 82,
    }

    pub struct DebrisPiece: 52 {
        /// -1 for a free one.
        state: i8 = 0,
        vertex_count: i32 = 4,
        face_count: i32 = 8,
        first_face: i32 = 12,
        name: LoadRef<Text> = 28,
        active: i32 = 32,
        vertices: BlockRef<Vertex> = 36,
        faces: BlockRef<Face> = 40,
    }

    /// A piece of a unit that flies off, in the debris cache.
    pub struct ExplodedPiece: 48 {
        unit: BlockRef<Unit> = 0,
        /// The number of the piece in the unit's model.
        index: i32 = 4,
        /// What turns the angles of the piece, in the order of the record.
        spin_z: i32 = 8,
        spin_x: i32 = 12,
        spin_y: i32 = 16,
        velocity: [i32; 3] = 20,
        ticks: i32 = 32,
        scale: i32 = 36,
        bits: u32 = 40,
        piece: BlockRef<ModelPiece> = 44,
    }

    /// The arena of the exploded pieces: `capacity` bytes from `base`, in chunks that each start with a `CacheChunk`.
    pub struct DebrisCache: 20 {
        capacity: i32 = 0,
        base: BlockRef<CacheChunk> = 4,
        /// Where the next allocation starts.
        cursor: BlockRef<CacheChunk> = 8,
    }

    pub struct CacheChunk: 8 {
        /// The offset of the reference to the body, or 0 for a free chunk.
        owner: u32 = 0,
        /// The bytes of the chunk, this record among them.
        size: i32 = 4,
    }

    /// An eyeball: a sight of a player that lasts until a tick.
    pub struct Eye: 36 {
        player: BlockRef<Player> = 0,
        /// The offset in the block of the eye's own `cell`.
        cell_ref: u32 = 4,
        sight_distance: i16 = 8,
        eye_height: u8 = 10,
        frame: u8 = 11,
        /// The offset in the block of the eye's own `frame`.
        frame_ref: u32 = 12,
        pos: [i32; 3] = 16,
        expires: u32 = 28,
        /// The cell at which the sight is on the map.
        cell: [i16; 2] = 32,
    }

    /// A `BlockVector`: the offsets of the first element, of the end of those in use and of the end of the room.
    pub struct BlockVector: 16 {
        first: u32 = 4,
        last: u32 = 8,
        end: u32 = 12,
    }

    pub struct LosStep: 4 {
        x: u16 = 0,
        y: u16 = 2,
    }

    /// The upper and the lower height that a cell of the height grid has.
    pub struct HeightCell: 2 {
        upper: u8 = 0,
        lower: u8 = 1,
    }

    /// The `LosUnitIndex`: an entry for each of the 10 players.
    pub struct UnitIndex: 440 {}

    /// The units of other players that a player sees or knows of.
    pub struct UnitIndexEntry: 44 {
        live: i32 = 0,
        last_tick: u32 = 4,
        has_special: i32 = 8,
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

    pub struct Cell: 13 {
        /// The id of the unit that holds the cell on the ground, and of the one that holds it in the air. 0 is none.
        unit: u16 = 0,
        unit2: u16 = 2,
        height: u8 = 4,
        high: u8 = 5,
        low: u8 = 6,
        metal: u8 = 7,
        /// The number of a feature, or one of the values from 0xfffb.
        feature: u16 = 8,
        /// Of a feature's first cell: the spot, or the damage taken by a feature without one.
        spot: u16 = 10,
        /// How far the cell is from the feature's first one, in rows and in columns. These are the bytes of `spot`.
        offset_y: u8 = 10,
        offset_x: u8 = 11,
        flags: u8 = 12,
    }

    pub struct Feature: 256 {
        name: [u8; 128] = 0,
        description: [u8; 20] = 128,
        /// The columns and rows of the footprint.
        footprint: [i16; 2] = 148,
        /// The model of a type that has one.
        object: LoadRef<ModelNode> = 152,
        /// The GAF of a sprite. These are the bytes of `object` and the 12 after it.
        filename: [u8; 16] = 152,
        anims: LoadRef<Gaf> = 168,
        /// `seq` to `seqreclamateshad`: a sequence and its shadow for each of standing, burning, dying and being reclaimed.
        sequences: [LoadRef<Sequence>; 8] = 172,
        burn_weapon: BlockRef<WeaponDef> = 228,
        burn_time: u16 = 232,
        damage: u16 = 234,
        energy: f32 = 236,
        metal: f32 = 240,
        dead: u16 = 244,
        burnt: u16 = 246,
        reclamate: u16 = 248,
        height: u8 = 250,
        spread_chance: u8 = 251,
        seed_chance: u8 = 252,
        seed_spread: u8 = 253,
        flags: u16 = 254,
    }

    /// A `Pool`: the features' spots, each on one of three lists.
    pub struct SpotPool: 20 {
        spots: BlockRef<Spot> = 0,
        feature_unit: BlockRef<FeatureUnit> = 4,
        /// The number of the first spot in use, at rest and free, or -1.
        heads: [i32; 3] = 8,
    }

    /// What a feature with a model, or one that burns or dies, has beside its cells.
    pub struct Spot: 48 {
        /// The next spot from the head of the list, or -1, and the one before it.
        prev: i16 = 0,
        next: i16 = 2,
        /// The offset in the block of a model's piece state.
        state: u32 = 4,
        pos: [i32; 3] = 8,
        velocity: [i32; 3] = 20,
        rotation: [i16; 3] = 32,
        damage: u16 = 38,
        cell: [i16; 2] = 40,
        feature: u16 = 44,
        timer: u8 = 46,
        flags: u8 = 47,
    }

    /// A `FeaturePseudoUnit`, which stands for the features where a unit is asked for.
    pub struct FeatureUnit: 280 {
        def: BlockRef<UnitDef> = 146,
        def_index: u16 = 166,
        flags: u32 = 272,
        flags_114: u32 = 276,
    }

    /// A `SpatialBucket`: the units on a square of 8 by 8 cells.
    pub struct Bucket: 10 {
        /// The highest cell of the bucket, or the sea level.
        highest: u8 = 0,
        /// The highest cell of the bucket and those around it.
        highest_near: u8 = 1,
        flags: u32 = 2,
        head: BlockRef<Unit> = 6,
    }

    /// Where the units of a movement class can stand.
    pub struct PassMap: 32 {
        /// The columns and rows of the footprint.
        footprint: [i16; 2] = 0,
        max_water_depth: i16 = 4,
        min_water_depth: i16 = 6,
        max_slope: u8 = 8,
        bad_slope: u8 = 9,
        max_water_slope: u8 = 10,
        bad_water_slope: u8 = 11,
        defined: i32 = 12,
        width: u32 = 16,
        height: u32 = 20,
        /// Two bits a cell: a word holds 16 rows of a column.
        words: BlockArray<u32> = 24,
        last_tick: u32 = 28,
    }

    pub struct MovementClass: 16 {
        /// 0 for a class that is not used.
        name: u32 = 0,
        /// The columns and rows of the footprint.
        footprint: [i16; 2] = 4,
        max_water_depth: i16 = 8,
        min_water_depth: i16 = 10,
        max_slope: u8 = 12,
        bad_slope: u8 = 13,
        max_water_slope: u8 = 14,
        bad_water_slope: u8 = 15,
    }

    pub struct HotRadarSlot: 10 {
        unit_id: u16 = 0,
        x: i32 = 2,
        y: i32 = 6,
    }

    /// The factories of each of the 10 players, for the search by radius.
    pub struct FactoryIndex: 240 {}

    pub struct FactoryIndexEntry: 24 {
        live: i32 = 0,
        last_tick: u32 = 4,
    }

    /// A list of a file of the download menus.
    pub struct BuildMenuPage: 189 {
        count: u32 = 0,
    }

    pub struct BuildMenuEntry: 37 {
        type_id: u16 = 0,
        page: u8 = 2,
        slot: u8 = 3,
        name: [u8; 33] = 4,
    }

    /// The queue of the sim events (`specs/engine.md`, section 3), with a ring of the kit's size. A match may have a larger ring.
    pub struct SimEventQueue: 131088 {
        head: u32 = 0,
        tail: u32 = 4,
        /// The events that found the queue full.
        dropped: u32 = 8,
    }

    pub struct SimEvent: 32 {
        kind: u16 = 0,
        flags: u16 = 2,
        tick: u32 = 4,
        args: [u32; 6] = 8,
    }

    pub struct Order: 86 {
        class: u32 = 0,
        kind: u8 = 4,
        /// The step the kind is at.
        state: u8 = 5,
        /// The conditions the order waits on, and those that have come about.
        flags: u32 = 6,
        wake_frame: u32 = 10,
        unit: BlockRef<Unit> = 14,
        target: BlockRef<Unit> = 22,
        pos: [i32; 3] = 34,
        /// The x and z, in whole world units, from which the leash is measured.
        start: [i16; 2] = 46,
        cached: u32 = 50,
        /// Three words with a meaning for each kind.
        ticks: i32 = 54,
        radius: i32 = 58,
        progress: i32 = 62,
        flags_42: u32 = 66,
        created: u32 = 70,
        next: BlockRef<Order> = 74,
        sub_flags: u32 = 78,
        /// The target the order has given to movement.
        attached: BlockRef<OrderFx> = 82,
    }

    /// An entry of the order type table, whose texts are addresses in the load region.
    pub struct OrderTableEntry: 25 {
        /// The text that says what the unit does.
        value: u32 = 0,
        notify: u32 = 4,
        draw_mask: u32 = 12,
        marker_anim: u8 = 16,
        /// The `flags_42` of a new order of the kind.
        flags: u32 = 17,
        name: u32 = 21,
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

    /// The number of a player of the game's table, or `None` for a record elsewhere.
    #[inline]
    pub fn player_id(self, player: Player) -> Option<PlayerId> {
        let offset = player.addr().wrapping_sub(self.player_addr(0));
        (offset < PlayerId::COUNT as u32 * Player::SIZE).then_some(PlayerId((offset / Player::SIZE) as u8))
    }

    /// The number of a weapon of the game's table, or `None` for a definition elsewhere.
    #[inline]
    pub fn weapon_id(self, weapon: WeaponDef) -> Option<u32> {
        let offset = weapon.addr().wrapping_sub(self.addr().wrapping_add(WEAPONS));
        (offset < WEAPON_COUNT * WeaponDef::SIZE).then_some(offset / WeaponDef::SIZE)
    }

    #[inline]
    pub fn spot_pool(self) -> SpotPool {
        // SAFETY: the pool lies in the record.
        unsafe { SpotPool::at(self.addr().wrapping_add(SPOT_POOL)) }
    }
}

impl SimGlobals {
    /// The 32 movement classes.
    #[inline]
    pub fn movement_classes(self) -> Table<MovementClass> {
        // SAFETY: the table lies in the record.
        unsafe { Table::at(self.addr().wrapping_add(MOVEMENT_CLASSES)) }
    }

    /// The pass map of a movement class, 0 to 31.
    #[inline]
    pub fn pass_map(self, class: u32) -> PassMap {
        // SAFETY: the table lies in the record.
        unsafe { PassMap::at(self.addr().wrapping_add(PASS_MAPS + PassMap::SIZE * (class % PASS_MAP_COUNT))) }
    }

    /// Each movement class and its pass map.
    pub fn pass_maps(self) -> impl Iterator<Item = (u32, PassMap)> {
        (0..PASS_MAP_COUNT).map(move |class| (class, self.pass_map(class)))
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

impl SimGlobals {
    /// The tables of the true line of sight: a vector of tables, which are vectors of lines, which are vectors of `LosStep`.
    #[inline]
    pub fn los_tables(self) -> BlockVector {
        // SAFETY: the vector lies in the record.
        unsafe { BlockVector::at(self.addr().wrapping_add(LOS_TABLES)) }
    }
}

impl UnitIndex {
    #[inline]
    pub fn entry(self, player: PlayerId) -> UnitIndexEntry {
        // SAFETY: the ten entries lie in the record.
        unsafe { UnitIndexEntry::at(self.addr().wrapping_add(UnitIndexEntry::SIZE * player.index() as u32)) }
    }
}

impl UnitIndexEntry {
    /// The units the player sees.
    #[inline]
    pub fn visible(self) -> BlockVector {
        // SAFETY: the vector lies in the record.
        unsafe { BlockVector::at(self.addr().wrapping_add(INDEX_VISIBLE)) }
    }

    /// The units on the player's radar.
    #[inline]
    pub fn known(self) -> BlockVector {
        // SAFETY: as in `visible`.
        unsafe { BlockVector::at(self.addr().wrapping_add(INDEX_KNOWN)) }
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

impl Feature {
    #[inline]
    pub fn anim(self) -> Cursor {
        // SAFETY: the cursor lies in the record.
        unsafe { Cursor::at(self.addr().wrapping_add(FEATURE_ANIM)) }
    }

    #[inline]
    pub fn shadow_anim(self) -> Cursor {
        // SAFETY: as in `anim`.
        unsafe { Cursor::at(self.addr().wrapping_add(FEATURE_SHADOW_ANIM)) }
    }
}

impl Spot {
    /// The cursor of a sprite, in the bytes of `state` and `pos`.
    #[inline]
    pub fn anim(self) -> Cursor {
        // SAFETY: the cursor lies in the record.
        unsafe { Cursor::at(self.addr().wrapping_add(SPOT_ANIM)) }
    }

    /// The cursor of a sprite's shadow, in the bytes of `pos` and `velocity`.
    #[inline]
    pub fn shadow(self) -> Cursor {
        // SAFETY: as in `anim`.
        unsafe { Cursor::at(self.addr().wrapping_add(SPOT_SHADOW)) }
    }
}

impl SimEventQueue {
    /// The ring.
    #[inline]
    pub fn records(self) -> Table<SimEvent> {
        // SAFETY: the ring follows the queue's words.
        unsafe { Table::at(self.addr().wrapping_add(EVENT_RECORDS)) }
    }
}

impl Game {
    /// The debris, `debris_count` of the table's 300.
    #[inline]
    pub fn debris(self) -> Table<Debris> {
        // SAFETY: the table lies in the record.
        unsafe { Table::at(self.addr().wrapping_add(DEBRIS)) }
    }

    /// The 300 pieces that debris can be.
    #[inline]
    pub fn debris_pieces(self) -> Table<DebrisPiece> {
        // SAFETY: as in `debris`.
        unsafe { Table::at(self.addr().wrapping_add(DEBRIS_PIECES)) }
    }

    /// The vertices of the debris pieces, eight for each.
    #[inline]
    pub fn debris_vertices(self) -> Table<Vertex> {
        // SAFETY: as in `debris`.
        unsafe { Table::at(self.addr().wrapping_add(DEBRIS_VERTICES)) }
    }

    /// The faces of the debris pieces, six for each.
    #[inline]
    pub fn debris_faces(self) -> Table<Face> {
        // SAFETY: as in `debris`.
        unsafe { Table::at(self.addr().wrapping_add(DEBRIS_FACES)) }
    }
}

impl SimGlobals {
    #[inline]
    pub fn debris_cache(self) -> DebrisCache {
        // SAFETY: the cache lies in the record.
        unsafe { DebrisCache::at(self.addr().wrapping_add(DEBRIS_CACHE)) }
    }
}

impl Debris {
    #[inline]
    pub fn anim(self) -> Cursor {
        // SAFETY: the cursor lies in the record.
        unsafe { Cursor::at(self.addr().wrapping_add(DEBRIS_ANIM)) }
    }

    #[inline]
    pub fn second_anim(self) -> Cursor {
        // SAFETY: as in `anim`.
        unsafe { Cursor::at(self.addr().wrapping_add(DEBRIS_SECOND_ANIM)) }
    }
}

impl SimGlobals {
    /// The vector of the order type table.
    #[inline]
    pub fn order_table(self) -> BlockVector {
        // SAFETY: the vector lies in the record.
        unsafe { BlockVector::at(self.addr().wrapping_add(ORDER_TABLE)) }
    }
}

impl Order {
    /// The reference to the target, as the units module keeps it.
    #[inline]
    pub fn link(self) -> PathOrderAttach {
        // SAFETY: the reference lies in the record.
        unsafe { PathOrderAttach::at(self.addr().wrapping_add(ORDER_LINK)) }
    }
}

impl FactoryIndex {
    #[inline]
    pub fn entry(self, player: PlayerId) -> FactoryIndexEntry {
        // SAFETY: the ten entries lie in the record.
        unsafe { FactoryIndexEntry::at(self.addr().wrapping_add(FactoryIndexEntry::SIZE * player.index() as u32)) }
    }
}

impl FactoryIndexEntry {
    /// The factories: a vector of `BlockRef<Unit>`.
    #[inline]
    pub fn factories(self) -> BlockVector {
        // SAFETY: the vector lies in the record.
        unsafe { BlockVector::at(self.addr().wrapping_add(INDEX_FACTORIES)) }
    }
}

impl BuildMenuPage {
    /// The entry `index`, or `None` past the five that the page has.
    #[inline]
    pub fn entry(self, index: u32) -> Option<BuildMenuEntry> {
        let offset = MENU_ENTRIES + BuildMenuEntry::SIZE.wrapping_mul(index);
        // SAFETY: the five entries lie in the record.
        (index < MENU_ENTRY_COUNT).then(|| unsafe { BuildMenuEntry::at(self.addr().wrapping_add(offset)) })
    }
}
