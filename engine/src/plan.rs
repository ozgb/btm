//! The plan `Next` hands the host (`specs/engine.md`, 4.12): the records of the setup and the match load, batch by batch. Pure over an
//! `Env`, so that a native test can drive it.
use crate::scenario::State;

/// What the plan takes from the host and the block.
pub trait Env {
    /// A zeroed allocation of the block, as a block offset.
    fn alloc(&mut self, size: u32) -> u32;
    fn write(&mut self, offset: u32, bytes: &[u8]);
    /// `Game.width`, `Game.height` and `Game.poolCount`.
    fn map(&self) -> (u32, u32, u32);
}

/// How far the plan has gone and what the earlier batches left, all kept in the block with the match keys.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Progress {
    /// The records written so far.
    pub position: u32,
    pub class_count: u32,
    /// The `engine.MoveClass` results that were not 0.
    pub present: u32,
    /// The `RegionSize` results: pathfinding, economy, players, los_radar.
    pub sizes: [u32; 4],
    pub map_text: u32,
    pub campaign_text: u32,
    pub limits: u32,
    pub event: u32,
    pub infos: [u32; 4],
    pub regions: [u32; 4],
}

const INT: u32 = 0;
const BLOCK: u32 = 1;
const WIND_METEORS_RESET: u32 = 69;
const MATCH_LOAD: u32 = 1;

/// The entry and the slot of each row of the table of 4.12, N3 (the positions in `kit:wasm/modules.json`); row 22 is `engine.MoveClass`
/// for the class 0 to 31 (rows 22 to 53).
const ROWS: [(u32, u32); 68] = [
    (0, 0),
    (10, 4),
    (15, 2),
    (15, 6),
    (15, 7),
    (3, 1),
    (10, 7),
    (3, 3),
    (6, 9),
    (6, 10),
    (8, 12),
    (10, 5),
    (10, 6),
    (10, 3),
    (3, 4),
    (3, 2),
    (10, 33),
    (12, 5),
    (1, 2),
    (1, 0),
    (1, 3),
    (8, 13),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (0, 51),
    (5, 0),
    (2, 0),
    (11, 16),
    (8, 21),
    (2, 1),
    (8, 22),
    (11, 17),
    (11, 2),
    (5, 1),
    (6, 11),
    (11, 3),
    (11, 10),
    (11, 3),
    (11, 4),
];

/// The row of the `n`th record of a plan of this game type.
fn row_at(game_type: u32, n: u32) -> Option<u32> {
    (1..=67u32).filter(|&r| !(r == 3 && game_type != 1) && !(r == 64 && game_type != 2)).nth(n as usize)
}

/// The rows after which a batch ends: the results a later call takes, and `weapons.InitExplosions`.
fn ends_batch(row: u32) -> bool {
    matches!(row, 4 | 16 | 22..=57 | 63)
}

impl Progress {
    /// The result of the record before, which the host wrote to word 0 of the buffer.
    fn take_result(&mut self, game_type: u32, result: u32) {
        let Some(row) = self.position.checked_sub(1).and_then(|n| row_at(game_type, n)) else { return };
        match row {
            16 => self.class_count = result,
            22..=53 => self.present += (result != 0) as u32,
            54..=57 => self.sizes[row as usize - 54] = result,
            _ => {}
        }
    }
}

fn put(env: &mut impl Env, offset: u32, words: &[u32]) {
    for (n, w) in words.iter().enumerate() {
        env.write(offset + 4 * n as u32, &w.to_le_bytes());
    }
}

fn text(env: &mut impl Env, text: &[u8]) -> u32 {
    let at = env.alloc(text.len() as u32 + 1);
    env.write(at, text);
    env.write(at + text.len() as u32, &[0]);
    at
}

/// The record of a row: the flags, the kinds and values of its arguments.
fn record(state: &mut State, env: &mut impl Env, row: u32) -> (u32, u32, [u32; 6]) {
    let players = state.named_slots();
    let game_type = state.game_type;
    let p = &mut state.plan;
    let none = (0, 0, [0; 6]);
    let args = |kinds: &[u32], values: &[u32]| {
        let mut w = [0; 6];
        w[..values.len()].copy_from_slice(values);
        let kinds = kinds.iter().enumerate().fold(kinds.len() as u32, |a, (n, k)| a | k << (4 + 2 * n));
        (0, kinds, w)
    };
    match row {
        2 => args(&[INT], &[game_type]),
        3 => {
            if p.campaign_text == 0 {
                p.campaign_text = text(env, &state.campaign[..state.campaign_len as usize]);
            }
            args(&[BLOCK], &[p.campaign_text])
        }
        4 => {
            if p.map_text == 0 {
                p.map_text = text(env, &state.map[..state.map_len as usize]);
            }
            args(&[BLOCK], &[p.map_text])
        }
        5 => (1 | MATCH_LOAD << 4, 0, [0; 6]),
        16 | 17 => {
            if p.limits == 0 {
                p.limits = env.alloc(512);
            }
            args(&[BLOCK, INT], &[p.limits, if row == 16 { 32 } else { p.class_count }])
        }
        18 => {
            if p.event == 0 {
                p.event = env.alloc(4);
                env.write(p.event, &WIND_METEORS_RESET.to_le_bytes());
            }
            args(&[BLOCK, INT], &[p.event, 4])
        }
        19 => args(&[INT], &[1]),
        22..=53 => args(&[INT], &[row - 22]),
        54..=57 => {
            let which = row as usize - 54;
            let (width, height, slots) = env.map();
            let words: &[u32] = match which {
                0 => &[width, height, slots, p.present],
                1 => &[slots, players],
                2 => &[players],
                _ => &[slots],
            };
            if p.infos[which] == 0 {
                p.infos[which] = env.alloc(4 * words.len() as u32);
                put(env, p.infos[which], words);
            }
            args(&[BLOCK], &[p.infos[which]])
        }
        58..=60 | 62 => {
            if p.regions[0] == 0 {
                // economy, los_radar, players, pathfinding
                for (n, size) in [p.sizes[1], p.sizes[3], p.sizes[2], p.sizes[0]].into_iter().enumerate() {
                    p.regions[n] = env.alloc(size);
                }
            }
            // The map info and the region of the entry, and its size.
            let (info, region, size) = match row {
                58 => (1, 0, p.sizes[1]),
                59 => (3, 1, p.sizes[3]),
                60 => (2, 2, p.sizes[2]),
                _ => (0, 3, p.sizes[0]),
            };
            args(&[BLOCK, BLOCK, INT], &[p.infos[info], p.regions[region], size])
        }
        65 => (2 | MATCH_LOAD << 4, 1, {
            let mut w = [0; 6];
            w[0] = 1;
            w
        }),
        _ => none,
    }
}

/// `Next(out, cap)`: writes a batch at the words of `out` (word 0 is the result word) and gives its record count.
pub fn next(state: &mut State, env: &mut impl Env, out: &mut [u32], cap: u32) -> u32 {
    if state.accepted == 0 || !state.sets_up_match() {
        return 0;
    }
    let game_type = state.game_type;
    let result = out[0];
    state.plan.take_result(game_type, result);
    let most = cap.saturating_sub(4) / 40;
    let mut count = 0;
    while count < most {
        let Some(row) = row_at(game_type, state.plan.position) else { break };
        let (flags, kinds, args) = record(state, env, row);
        let (entry, slot) = ROWS[row as usize];
        // Row 65's argument kind is int; its flags word is that of the table (17 and 18 are bit 0 or 1 and the kind in bits 4 and 5).
        let at = 1 + 10 * count as usize;
        out[at] = entry;
        out[at + 1] = slot;
        out[at + 2] = flags;
        out[at + 3] = if row == 65 { 1 } else if row == 5 { 0 } else { kinds };
        out[at + 4..at + 10].copy_from_slice(&args);
        state.plan.position += 1;
        count += 1;
        if ends_batch(row) {
            break;
        }
    }
    count
}
