//! The computer players' records (`specs/ai.md`, section 3).
use crate::{record, BlockRef, BlockVector, Player, Record, Unit};

const CELLS: u32 = 77;
const BUILD_WEIGHTS: u32 = 101;
const COUNTS: u32 = 125;
const RATINGS: u32 = 141;
const WEIGHTS: u32 = 157;
const SCALES: u32 = 173;
const SCALES_FIXED: u32 = 189;
const LIMITS: u32 = 205;
const LIMITS_FIXED: u32 = 221;
const SQUAD_UNITS: u32 = 16;

record! {
    /// A computer player's picture of its units. Its vectors have an entry for each unit type, but for `cells`.
    pub struct PlayerAi: 269 {
        owner: BlockRef<Player> = 0,
        index: u8 = 4,
        /// The mean place of the player's units, by their weights.
        centre: [i32; 3] = 53,
        /// The middle of the map, in cells.
        map_centre: [i16; 2] = 93,
        /// The units that build.
        builders: i32 = 117,
        last_tick: u32 = 237,
        /// The grid on which the types of the land are placed, then the one for those of the water.
        land_spacing: [i16; 2] = 241,
        land_offset: [i16; 2] = 245,
        land_margin: i32 = 249,
        water_spacing: [i16; 2] = 253,
        water_offset: [i16; 2] = 257,
        water_margin: i32 = 261,
        search_radius: i32 = 265,
    }

    pub struct SquadManager: 61 {
        player: BlockRef<Player> = 0,
        index: u8 = 4,
        countdown: i32 = 5,
        /// The tick from which the commander builds again.
        next_action: u32 = 13,
        /// By the number of the squad.
        timers: [BlockRef<SquadTimer>; 10] = 17,
        cursor: BlockRef<Unit> = 57,
    }

    /// The layout's `Group`.
    pub struct Squad: 32 {
        owner: BlockRef<Player> = 0,
        id: i32 = 4,
    }

    /// What every timer starts with.
    pub struct SquadTimer: 20 {
        class: u32 = 0,
        owner: BlockRef<SquadManager> = 4,
        squad: BlockRef<Squad> = 8,
        next: u32 = 12,
        player: i32 = 16,
    }

    pub struct AssaultTimer: 40 {
        minimum: i32 = 20,
        maximum: i32 = 24,
        limit: i32 = 28,
        /// The number of the squad that this one trades units with.
        kind: u32 = 32,
        attacking: i32 = 36,
    }

    pub struct EscortTimer: 24 {
        /// The timer whose squad is escorted.
        other: u32 = 20,
    }

    pub struct SpatialTimer: 60 {
        best: [i32; 3] = 20,
        probe: [i32; 3] = 32,
        step: [i32; 3] = 44,
        best_rating: i32 = 56,
    }
}

macro_rules! vectors {
    ($record:ident { $($(#[$meta:meta])* $name:ident = $offset:ident),* $(,)? }) => {
        impl $record {
            $(
                $(#[$meta])*
                #[inline]
                pub fn $name(self) -> BlockVector {
                    // SAFETY: the vector lies in the record.
                    unsafe { BlockVector::at(self.addr().wrapping_add($offset)) }
                }
            )*
        }
    };
}

vectors!(PlayerAi {
    /// The cells of the map with metal: each its x and y, and the metal.
    cells = CELLS,
    /// The layout's `vec_65`: how much a type is worth, for itself, as metal and as energy.
    build_weights = BUILD_WEIGHTS,
    /// The player's units of the type.
    counts = COUNTS,
    /// The layout's `vec_8d`.
    ratings = RATINGS,
    /// What a unit of the type counts for in `centre`.
    weights = WEIGHTS,
    /// The layout's `vec_ad`: the percentage that a `weight` command sets.
    scales = SCALES,
    /// The layout's `vec_bd`: whether the scale stays as it is.
    scales_fixed = SCALES_FIXED,
    /// The layout's `values`: the most units of the type, or -1.
    limits = LIMITS,
    /// The layout's `locked`: whether the limit stays as it is.
    limits_fixed = LIMITS_FIXED,
});

vectors!(Squad {
    units = SQUAD_UNITS,
});
