//! The scenario reader of `Setup` (`specs/engine.md`, 4.11, parts P1 to P9): pure, with no import and no allocation, so that a native
//! test can run it. It reads a text into a `State` (the match keys it keeps and the few facts of the script lines the whole-file checks
//! need) and says which line a refusal names.

pub const MAX_ORDERS: usize = 256;
pub const MAX_SPAWNS: usize = 256;
pub const MAX_CONSOLES: usize = 256;
pub const MAX_INPUTS: usize = 1024;
const MAX_FRAMES: usize = 64;
const MAX_ROUNDTRIPS: u32 = 16;

/// A refusal: the number of the line it names, 0 for the whole file.
pub type Refused = u32;

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Slot {
    pub named: bool,
    pub human: bool,
    pub remote: bool,
    pub team: u8,
    pub color: u8,
    pub side_len: u8,
    pub share_mapping: u8,
    pub side: [u8; 64],
    pub metal: u32,
    pub energy: u32,
    pub metal_storage: u32,
    pub energy_storage: u32,
    pub share_metal: u32,
    pub share_energy: u32,
    // The last accepted line of each field that part P7 names, 0 for none.
    pub metal_line: u32,
    pub energy_line: u32,
    pub remote_line: u32,
    pub metal_storage_line: u32,
    pub energy_storage_line: u32,
    pub share_metal_line: u32,
    pub share_energy_line: u32,
    pub share_mapping_line: u32,
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Order {
    pub line: u32,
    pub tick: u32,
    pub slot: u8,
    /// The slot of a target that is a selector, 255 for none.
    pub target_slot: u8,
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Spawn {
    pub line: u32,
    pub tick: u32,
    pub slot: u8,
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Console {
    pub line: u32,
    pub tick: u32,
}

pub const MOVE: u8 = 0;
pub const LEFT_DOWN: u8 = 1;
pub const LEFT_UP: u8 = 2;
pub const RIGHT_DOWN: u8 = 3;
pub const RIGHT_UP: u8 = 4;
pub const KEY: u8 = 5;

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Input {
    pub line: u32,
    pub tick: u32,
    /// 0 for none.
    pub frame: u32,
    pub x: u32,
    pub y: u32,
    pub kind: u8,
}

impl Input {
    fn is_mouse(&self) -> bool {
        self.kind != KEY
    }
}

/// Everything `Setup` keeps. All fields are plain numbers, so a block of zeros is a valid state.
#[repr(C)]
pub struct State {
    /// 1 once `Setup` accepted a file.
    pub accepted: u32,
    pub game_seed: u32,
    pub crt_seed: u32,
    pub view_seed: u32,
    pub fpu_control_word: u32,
    pub ticks: u32,
    pub ticks_line: u32,
    pub steps_per_frame: u32,
    pub game_type: u32,
    pub game_type_line: u32,
    pub difficulty: u32,
    pub commander_death: u32,
    pub commander_death_line: u32,
    pub mapping: u32,
    pub mapping_line: u32,
    pub line_of_sight: u32,
    pub line_of_sight_line: u32,
    pub los_type: u32,
    pub los_type_line: u32,
    pub start_random: u32,
    pub start_positions_line: u32,
    pub player_slots: u32,
    pub player_slots_line: u32,
    pub local_player: u32,
    pub local_player_line: u32,
    pub frontend: u32,
    pub frontend_line: u32,
    pub after_end: u32,
    pub after_end_line: u32,
    pub screen_width: u32,
    pub screen_height: u32,
    pub screen_line: u32,
    pub frames_line: u32,
    pub frame_count: u32,
    pub frames: [u32; MAX_FRAMES],
    pub save: u32,
    pub save_line: u32,
    pub load_line: u32,
    pub debug_keys: u32,
    pub pathfinder_hpa: u32,
    pub pathfinder_line: u32,
    pub ai_idle: u32,
    pub ai_line: u32,
    pub block_bytes: u32,
    pub search_steps: u32,
    pub quirks_len: u32,
    pub quirks: [u8; 512],
    pub quirks_tamper: u32,
    pub quirks_tamper_line: u32,
    pub reach_tick: u32,
    pub reach_flag: u32,
    pub reach_line: u32,
    pub roundtrips: u32,
    pub roundtrip_max: u32,
    pub roundtrip_line: u32,
    pub record_named: u32,
    pub decided_line: u32,
    pub menu_line: u32,
    pub load_ahead: u32,
    pub map_len: u32,
    pub map: [u8; 256],
    pub campaign_len: u32,
    pub campaign_line: u32,
    pub campaign: [u8; 256],
    /// The local player `Setup` decided for the seat it was given.
    pub seat: u32,
    pub slots: [Slot; 10],
    pub order_count: u32,
    pub orders: [Order; MAX_ORDERS],
    pub spawn_count: u32,
    pub spawns: [Spawn; MAX_SPAWNS],
    pub console_count: u32,
    pub consoles: [Console; MAX_CONSOLES],
    pub input_count: u32,
    pub inputs: [Input; MAX_INPUTS],
    /// How far `Next` has gone (`plan.rs`).
    pub plan: crate::plan::Progress,
}

impl State {
    /// The facts a plan needs.
    pub fn named_slots(&self) -> u32 {
        self.slots.iter().filter(|slot| slot.named).count() as u32
    }

    /// Whether a plan follows an accepted file: no `frontend 1` and no `load` line.
    pub fn sets_up_match(&self) -> bool {
        self.frontend != 1 && self.load_line == 0
    }

    fn default_local(&self) -> u32 {
        (0..10).find(|&n| self.slots[n].named && self.slots[n].human && !self.slots[n].remote).unwrap_or(0) as u32
    }

    fn reset(&mut self) {
        // SAFETY: a state of plain numbers and booleans: zeros are a valid value of each field.
        unsafe { core::ptr::write_bytes(self as *mut State as *mut u8, 0, core::mem::size_of::<State>()) };
        self.game_seed = 1;
        self.crt_seed = 1;
        self.view_seed = 1;
        self.fpu_control_word = 0x9001F;
        self.steps_per_frame = 1;
        self.game_type = 2;
        self.difficulty = 1;
        self.commander_death = 1;
        self.mapping = 1;
        self.line_of_sight = 1;
        self.los_type = 1;
        self.screen_width = 640;
        self.screen_height = 480;
        let spec = b"3.1c";
        self.quirks[..spec.len()].copy_from_slice(spec);
        self.quirks_len = spec.len() as u32;
        for (n, slot) in self.slots.iter_mut().enumerate() {
            slot.team = 5;
            slot.color = n as u8;
            slot.metal = 1000;
            slot.energy = 1000;
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------------
// Lexical helpers

fn is_white(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

fn is_blank(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

/// The words of a text, split at blanks or at white space.
struct Words<'a> {
    rest: &'a [u8],
    white: bool,
}

impl<'a> Words<'a> {
    fn blanks(text: &'a [u8]) -> Self {
        Words { rest: text, white: false }
    }

    fn white(text: &'a [u8]) -> Self {
        Words { rest: text, white: true }
    }

    fn is_sep(&self, b: u8) -> bool {
        if self.white {
            is_white(b)
        } else {
            is_blank(b)
        }
    }

    fn next(&mut self) -> Option<&'a [u8]> {
        let start = self.rest.iter().position(|&b| !self.is_sep(b))?;
        let rest = &self.rest[start..];
        let end = rest.iter().position(|&b| self.is_sep(b)).unwrap_or(rest.len());
        self.rest = &rest[end..];
        Some(&rest[..end])
    }

    fn done(&mut self) -> bool {
        self.next().is_none()
    }
}

/// A number as C's integer conversion with base 0 reads it (part P2); the whole text must be used.
pub fn number(text: &[u8]) -> Option<u32> {
    let mut i = 0;
    while i < text.len() && is_white(text[i]) {
        i += 1;
    }
    let mut negative = false;
    if i < text.len() && (text[i] == b'+' || text[i] == b'-') {
        negative = text[i] == b'-';
        i += 1;
    }
    let digit = |b: u8, radix: u32| (b as char).to_digit(radix);
    let radix = if i + 2 < text.len() && text[i] == b'0' && (text[i + 1] | 0x20) == b'x' && digit(text[i + 2], 16).is_some() {
        i += 2;
        16
    } else if i < text.len() && text[i] == b'0' {
        8
    } else {
        10
    };
    let start = i;
    let mut value: u64 = 0;
    while i < text.len() {
        let Some(d) = digit(text[i], radix) else { break };
        value = (value * radix as u64 + d as u64).min(u32::MAX as u64 + 1);
        i += 1;
    }
    if i == start || i != text.len() {
        return None;
    }
    if value > u32::MAX as u64 {
        return Some(u32::MAX);
    }
    let value = value as u32;
    Some(if negative { value.wrapping_neg() } else { value })
}

/// The decimal reader (part P2): white space, a sign, decimal digits and nothing else. Beyond the 32-bit signed range it gives a value
/// above every maximum.
fn decimal(text: &[u8]) -> Option<i64> {
    let mut i = 0;
    while i < text.len() && is_white(text[i]) {
        i += 1;
    }
    let mut negative = false;
    if i < text.len() && (text[i] == b'+' || text[i] == b'-') {
        negative = text[i] == b'-';
        i += 1;
    }
    let start = i;
    let mut value: i64 = 0;
    while i < text.len() && text[i].is_ascii_digit() {
        value = (value * 10 + (text[i] - b'0') as i64).min(1 << 40);
        i += 1;
    }
    if i == start || i != text.len() {
        return None;
    }
    Some(if negative { -value } else { value })
}

fn in_range(value: Option<u32>, low: u32, high: u32) -> Option<u32> {
    value.filter(|v| (low..=high).contains(v))
}

fn decimal_in(text: &[u8], low: i64, high: i64) -> Option<u32> {
    decimal(text).filter(|v| (low..=high).contains(v)).map(|v| v as u32)
}

// ---------------------------------------------------------------------------------------------------------------------------
// The keys

const DECIDED: [&[u8]; 17] = [
    b"game_type",
    b"campaign",
    b"map",
    b"difficulty",
    b"commander_death",
    b"mapping",
    b"line_of_sight",
    b"los_type",
    b"start_positions",
    b"local_player",
    b"player_slots",
    b"block_bytes",
    b"search_steps",
    b"save",
    b"spawn",
    b"order",
    b"console",
];

/// `player<N>.<field>`: the slot and the field.
fn player_key(key: &[u8]) -> Option<(usize, &[u8])> {
    if key.len() > 8 && key.starts_with(b"player") && key[6].is_ascii_digit() && key[7] == b'.' {
        Some(((key[6] - b'0') as usize, &key[8..]))
    } else {
        None
    }
}

fn is_decided(key: &[u8]) -> bool {
    DECIDED.contains(&key) || player_key(key).is_some()
}

const QUIRK_FLAGS: [&[u8]; 9] = [
    b"units.ignore-null-death-record",
    b"ai.patrol-null-enemy-skip",
    b"units.skip-empty-yardmap",
    b"util.bound-language-copy",
    b"units.render-pose-reads",
    b"units.hover-bob-wall-clock",
    b"frontend.bound-logo-select",
    b"players.rank-compaction-per-tick",
    b"units.initial-order-missing-field-zero",
];

const REACH_FLAGS: [&[u8]; 3] = [QUIRK_FLAGS[0], QUIRK_FLAGS[1], QUIRK_FLAGS[2]];

const SUBSYSTEMS: [&[u8]; 17] = [
    b"wind_meteors",
    b"economy",
    b"features",
    b"ai",
    b"pathfinding",
    b"weapons",
    b"targeting",
    b"los_radar",
    b"orders",
    b"units",
    b"players",
    b"map",
    b"scripts",
    b"movement",
    b"mission",
    b"files",
    b"network",
];

const ORDER_KINDS: [&[u8]; 20] = [
    b"move",
    b"attack",
    b"build",
    b"patrol",
    b"guard",
    b"reclaim",
    b"dgun",
    b"unload",
    b"load",
    b"repair",
    b"teleport",
    b"capture",
    b"stop",
    b"cloak",
    b"activate",
    b"deactivate",
    b"movestate",
    b"firestate",
    b"selfdestruct",
    b"qbuild",
];

fn set_text<const N: usize>(into: &mut [u8; N], len: &mut u32, text: &[u8]) {
    into[..text.len()].copy_from_slice(text);
    *len = text.len() as u32;
}

fn one_word(value: &[u8], words: &[&[u8]]) -> Option<usize> {
    words.iter().position(|w| *w == value)
}

/// A selector (part P5): its slot, and whether it is `<d>:all`.
fn selector(word: &[u8]) -> Option<(u8, bool)> {
    if word.len() < 3 || !word[0].is_ascii_digit() || word[1] != b':' {
        return None;
    }
    let rest = &word[2..];
    if rest == b"all" {
        return Some((word[0] - b'0', true));
    }
    let colon = rest.iter().position(|&b| b == b':')?;
    let kind = &rest[..colon];
    if kind.is_empty() || kind.len() > 39 {
        return None;
    }
    decimal_in(&rest[colon + 1..], 1, 4000)?;
    Some((word[0] - b'0', false))
}

fn coordinate(word: &[u8]) -> Option<u32> {
    decimal_in(word, 0, 65535)
}

fn unit_type(word: Option<&[u8]>) -> Option<&[u8]> {
    word.filter(|w| w.len() <= 39)
}

impl State {
    fn read_line(&mut self, key: &[u8], value: &[u8], line: u32) -> Result<(), ()> {
        if is_decided(key) {
            if self.decided_line == 0 {
                self.decided_line = line;
            }
            if key != b"console" && self.menu_line == 0 {
                self.menu_line = line;
            }
            if self.load_ahead != 0 {
                return Ok(());
            }
        }
        if let Some((slot, field)) = player_key(key) {
            return self.player_line(slot, field, value, line);
        }
        match key {
            b"game_seed" => self.game_seed = number(value).ok_or(())?,
            b"crt_seed" => self.crt_seed = number(value).ok_or(())?,
            b"view_seed" => self.view_seed = number(value).ok_or(())?,
            b"fpu_control_word" => self.fpu_control_word = number(value).ok_or(())?,
            b"quirks_tamper" => {
                self.quirks_tamper = number(value).ok_or(())?;
                self.quirks_tamper_line = line;
            }
            b"ticks" => {
                self.ticks = in_range(number(value), 1, u32::MAX).ok_or(())?;
                self.ticks_line = line;
            }
            b"steps_per_frame" => self.steps_per_frame = in_range(number(value), 1, 8).ok_or(())?,
            b"game_type" => {
                if self.game_type_line != 0 {
                    return Err(());
                }
                self.game_type = in_range(number(value), 1, 3).ok_or(())?;
                self.game_type_line = line;
            }
            b"campaign" => {
                if value.len() > 255 {
                    return Err(());
                }
                let quoted = value.len() >= 2 && value[0] == b'"' && value[value.len() - 1] == b'"';
                if quoted && value.len() == 2 {
                    return Err(());
                }
                let text = if quoted { &value[1..value.len() - 1] } else { value };
                set_text(&mut self.campaign, &mut self.campaign_len, text);
                self.campaign_line = line;
            }
            b"map" => {
                if value.len() > 255 {
                    return Err(());
                }
                set_text(&mut self.map, &mut self.map_len, value);
            }
            b"difficulty" => self.difficulty = in_range(number(value), 0, 2).ok_or(())?,
            b"commander_death" => {
                self.commander_death_line = line;
                self.commander_death = in_range(number(value), 0, 2).ok_or(())?;
            }
            b"mapping" => {
                self.mapping_line = line;
                self.mapping = in_range(number(value), 0, 1).ok_or(())?;
            }
            b"line_of_sight" => {
                self.line_of_sight_line = line;
                self.line_of_sight = in_range(number(value), 0, 1).ok_or(())?;
            }
            b"los_type" => {
                self.los_type_line = line;
                self.los_type = in_range(number(value), 0, 1).ok_or(())?;
            }
            b"start_positions" => {
                self.start_positions_line = line;
                self.start_random = one_word(value, &[b"fixed", b"random"]).ok_or(())? as u32;
            }
            b"player_slots" => {
                if self.player_slots_line != 0 {
                    return Err(());
                }
                self.player_slots_line = line;
                self.player_slots = in_range(number(value), 2, 10).ok_or(())?;
            }
            b"local_player" => {
                self.local_player = in_range(number(value), 0, 9).ok_or(())?;
                self.local_player_line = line;
            }
            b"frontend" => {
                if self.frontend_line != 0 {
                    return Err(());
                }
                self.frontend = in_range(number(value), 0, 1).ok_or(())?;
                self.frontend_line = line;
            }
            b"after_end" => {
                if self.after_end_line != 0 {
                    return Err(());
                }
                self.after_end = in_range(number(value), 1, 1000).ok_or(())?;
                self.after_end_line = line;
            }
            b"save" => {
                if self.save_line != 0 {
                    return Err(());
                }
                self.save = in_range(number(value), 1, u32::MAX).ok_or(())?;
                self.save_line = line;
            }
            b"load" => {
                if self.load_line != 0 {
                    return Err(());
                }
                if value.is_empty() || value.len() > 63 || !value.iter().all(|&b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
                    return Err(());
                }
                self.load_line = line;
            }
            b"screen" => {
                if self.screen_line != 0 {
                    return Err(());
                }
                let mut words = Words::blanks(value);
                let (w, h) = (words.next().and_then(number).ok_or(())?, words.next().and_then(number).ok_or(())?);
                if !words.done() || ![(640, 480), (800, 600), (1024, 768), (1280, 1024), (1600, 1200)].contains(&(w, h)) {
                    return Err(());
                }
                self.screen_width = w;
                self.screen_height = h;
                self.screen_line = line;
            }
            b"frames" => {
                if self.frames_line != 0 {
                    return Err(());
                }
                let mut words = Words::blanks(value);
                let mut count = 0;
                let mut last = 0;
                while let Some(word) = words.next() {
                    let tick = in_range(number(word), 1, u32::MAX).ok_or(())?;
                    if count == MAX_FRAMES || tick <= last {
                        return Err(());
                    }
                    self.frames[count] = tick;
                    last = tick;
                    count += 1;
                }
                self.frame_count = count as u32;
                self.frames_line = line;
            }
            b"debug_keys" => self.debug_keys = in_range(number(value), 0, 1).ok_or(())?,
            b"pathfinder" => {
                if self.pathfinder_line != 0 {
                    return Err(());
                }
                self.pathfinder_hpa = one_word(value, &[b"default", b"hpa"]).ok_or(())? as u32;
                self.pathfinder_line = line;
            }
            b"ai" => {
                if self.ai_line != 0 {
                    return Err(());
                }
                self.ai_idle = one_word(value, &[b"default", b"idle"]).ok_or(())? as u32;
                self.ai_line = line;
            }
            b"block_bytes" => {
                let bytes = number(value).ok_or(())?;
                if bytes != 0 && !(bytes.is_multiple_of(65536) && (33_554_432..=268_435_456).contains(&bytes)) {
                    return Err(());
                }
                self.block_bytes = bytes;
            }
            b"search_steps" => self.search_steps = in_range(number(value), 0, 2_147_483_647).ok_or(())?,
            b"quirks" => self.quirks_line(value)?,
            b"quirks_reach" => self.reach_line(value, line)?,
            b"roundtrip" => {
                if self.roundtrips >= MAX_ROUNDTRIPS {
                    return Err(());
                }
                let tick = in_range(number(value), 1, u32::MAX).ok_or(())?;
                self.roundtrips += 1;
                self.roundtrip_max = self.roundtrip_max.max(tick);
                self.roundtrip_line = line;
            }
            b"record" => self.record_line(value)?,
            b"order" => self.order_line(value, line)?,
            b"spawn" => self.spawn_line(value, line)?,
            b"console" => self.console_line(value, line)?,
            b"input" => self.input_line(value, line)?,
            _ => return Err(()),
        }
        Ok(())
    }

    fn player_line(&mut self, n: usize, field: &[u8], value: &[u8], line: u32) -> Result<(), ()> {
        let slot = self.slots.get_mut(n).ok_or(())?;
        match field {
            b"controller" => slot.human = one_word(value, &[b"ai", b"human"]).ok_or(())? == 1,
            b"side" => {
                if value.len() > 63 {
                    return Err(());
                }
                slot.side[..value.len()].copy_from_slice(value);
                slot.side_len = value.len() as u8;
            }
            b"team" => slot.team = in_range(number(value), 0, 5).ok_or(())? as u8,
            b"color" => slot.color = in_range(number(value), 0, 9).ok_or(())? as u8,
            b"metal" => {
                slot.metal = number(value).ok_or(())?;
                slot.metal_line = line;
            }
            b"energy" => {
                slot.energy = number(value).ok_or(())?;
                slot.energy_line = line;
            }
            b"remote" => {
                slot.remote = in_range(number(value), 0, 1).ok_or(())? == 1;
                slot.remote_line = line;
            }
            b"metal_storage" => {
                slot.metal_storage = number(value).ok_or(())?;
                slot.metal_storage_line = line;
            }
            b"energy_storage" => {
                slot.energy_storage = number(value).ok_or(())?;
                slot.energy_storage_line = line;
            }
            b"share_metal" => {
                slot.share_metal = number(value).ok_or(())?;
                slot.share_metal_line = line;
            }
            b"share_energy" => {
                slot.share_energy = number(value).ok_or(())?;
                slot.share_energy_line = line;
            }
            b"share_mapping" => {
                slot.share_mapping = in_range(number(value), 0, 1).ok_or(())? as u8;
                slot.share_mapping_line = line;
            }
            _ => return Err(()),
        }
        slot.named = true;
        Ok(())
    }

    fn quirks_line(&mut self, value: &[u8]) -> Result<(), ()> {
        let mut words = Words::white(value);
        let mut spec = [0u8; 512];
        let mut len = 0;
        let mut first = true;
        while let Some(word) = words.next() {
            let word = &word[..word.len().min(95)];
            let good = if first {
                word == b"3.1c" || word == b"recommended"
            } else {
                matches!(word.first(), Some(b'+' | b'-')) && QUIRK_FLAGS.contains(&&word[1..])
            };
            if !good {
                return Err(());
            }
            let add = word.len() + !first as usize;
            if len + add > 511 {
                return Err(());
            }
            if !first {
                spec[len] = b' ';
                len += 1;
            }
            spec[len..len + word.len()].copy_from_slice(word);
            len += word.len();
            first = false;
        }
        if first {
            return Err(());
        }
        self.quirks = spec;
        self.quirks_len = len as u32;
        Ok(())
    }

    fn reach_line(&mut self, value: &[u8], line: u32) -> Result<(), ()> {
        let mut i = 0;
        let negative = value.first() == Some(&b'-');
        if matches!(value.first(), Some(b'+' | b'-')) {
            i = 1;
        }
        let start = i;
        let mut tick: u64 = 0;
        while i < value.len() && value[i].is_ascii_digit() {
            tick = (tick * 10 + (value[i] - b'0') as u64).min(u32::MAX as u64);
            i += 1;
        }
        if i == start {
            return Err(());
        }
        while i < value.len() && is_white(value[i]) {
            i += 1;
        }
        let rest = &value[i..];
        let end = rest.iter().position(|&b| is_white(b)).unwrap_or(rest.len()).min(63);
        let word = &rest[..end];
        if word.is_empty() {
            return Err(());
        }
        let tick = if negative { (tick as u32).wrapping_neg() } else { tick as u32 };
        if tick == 0 {
            return Err(());
        }
        match REACH_FLAGS.iter().position(|f| *f == word) {
            Some(flag) => {
                self.reach_tick = tick;
                self.reach_flag = flag as u32 + 1;
                self.reach_line = line;
                Ok(())
            }
            None if self.reach_line != 0 => Ok(()),
            None => Err(()),
        }
    }

    fn record_line(&mut self, value: &[u8]) -> Result<(), ()> {
        let mut words = Words::white(value);
        let name = words.next().ok_or(())?;
        let name = &name[..name.len().min(31)];
        let subsystem = SUBSYSTEMS.iter().position(|s| *s == name).ok_or(())?;
        if self.record_named & (1 << subsystem) != 0 {
            return Err(());
        }
        let mut word = words.next();
        if let Some(first) = word.filter(|w| *w != b"phase" && *w != b"load") {
            let first = decimal_u32(first).ok_or(())?;
            let last = decimal_u32(words.next().ok_or(())?).ok_or(())?;
            if last < first {
                return Err(());
            }
            word = words.next();
        }
        if word == Some(b"phase") {
            if !matches!(name, b"features" | b"units" | b"players") {
                return Err(());
            }
            word = words.next();
        }
        if word == Some(b"load") {
            word = words.next();
        }
        if word.is_some() {
            return Err(());
        }
        self.record_named |= 1 << subsystem;
        Ok(())
    }

    fn order_line(&mut self, value: &[u8], line: u32) -> Result<(), ()> {
        if self.order_count as usize >= MAX_ORDERS {
            return Err(());
        }
        let mut words = Words::blanks(value);
        let tick = in_range(words.next().and_then(number), 1, u32::MAX).ok_or(())?;
        let (slot, _) = words.next().and_then(selector).ok_or(())?;
        let kind = words.next().ok_or(())?;
        let kind = kind.strip_prefix(b"+").unwrap_or(kind);
        let kind = ORDER_KINDS.iter().position(|k| *k == kind).ok_or(())?;
        let mut target_slot = 255;
        match ORDER_KINDS[kind] {
            b"stop" | b"activate" | b"deactivate" | b"selfdestruct" => {}
            b"cloak" => {
                one_word(words.next().ok_or(())?, &[b"on", b"off"]).ok_or(())?;
            }
            b"movestate" | b"firestate" => {
                let word = words.next().ok_or(())?;
                if !(word.len() == 1 && matches!(word[0], b'0'..=b'2')) {
                    return Err(());
                }
            }
            b"qbuild" => {
                unit_type(words.next()).ok_or(())?;
                if let Some(count) = words.next() {
                    in_range(number(count), 1, 99).ok_or(())?;
                }
            }
            b"build" => {
                unit_type(words.next()).ok_or(())?;
                coordinate(words.next().ok_or(())?).ok_or(())?;
                coordinate(words.next().ok_or(())?).ok_or(())?;
            }
            _ => {
                let target = words.next().ok_or(())?;
                if target.contains(&b':') {
                    let (slot, all) = selector(target).ok_or(())?;
                    if all {
                        return Err(());
                    }
                    target_slot = slot;
                } else {
                    coordinate(target).ok_or(())?;
                    coordinate(words.next().ok_or(())?).ok_or(())?;
                }
            }
        }
        if !words.done() {
            return Err(());
        }
        self.orders[self.order_count as usize] = Order { line, tick, slot, target_slot };
        self.order_count += 1;
        Ok(())
    }

    fn spawn_line(&mut self, value: &[u8], line: u32) -> Result<(), ()> {
        if self.spawn_count as usize >= MAX_SPAWNS {
            return Err(());
        }
        let mut words = Words::blanks(value);
        let tick = in_range(words.next().and_then(number), 1, u32::MAX).ok_or(())?;
        let slot = words.next().filter(|w| w.len() == 1 && w[0].is_ascii_digit()).ok_or(())?[0] - b'0';
        unit_type(words.next()).ok_or(())?;
        coordinate(words.next().ok_or(())?).ok_or(())?;
        coordinate(words.next().ok_or(())?).ok_or(())?;
        if !words.done() {
            return Err(());
        }
        self.spawns[self.spawn_count as usize] = Spawn { line, tick, slot };
        self.spawn_count += 1;
        Ok(())
    }

    fn console_line(&mut self, value: &[u8], line: u32) -> Result<(), ()> {
        if self.console_count as usize >= MAX_CONSOLES {
            return Err(());
        }
        let mut words = Words::blanks(value);
        let word = words.next().ok_or(())?;
        let tick = in_range(number(word), 1, u32::MAX).ok_or(())?;
        let rest = &value[value.len() - words.rest.len()..];
        let start = rest.iter().position(|&b| !is_blank(b)).ok_or(())?;
        let rest = &rest[start..];
        if rest[0] != b'+' || rest.len() > 79 {
            return Err(());
        }
        let command = &rest[1..];
        let command = &command[command.iter().position(|&b| !is_blank(b)).unwrap_or(command.len())..];
        let end = command.iter().position(|&b| is_blank(b)).unwrap_or(command.len());
        if end == 0 || end > 39 {
            return Err(());
        }
        self.consoles[self.console_count as usize] = Console { line, tick };
        self.console_count += 1;
        Ok(())
    }

    fn input_line(&mut self, value: &[u8], line: u32) -> Result<(), ()> {
        if self.input_count as usize >= MAX_INPUTS {
            return Err(());
        }
        let mut words = Words::blanks(value);
        let when = words.next().ok_or(())?;
        let (tick, frame) = match when.iter().position(|&b| b == b'.') {
            Some(dot) => {
                let frame = &when[dot + 1..];
                if frame.contains(&b'.') {
                    return Err(());
                }
                (number(&when[..dot]).ok_or(())?, in_range(number(frame), 1, u32::MAX).ok_or(())?)
            }
            None => (in_range(number(when), 1, u32::MAX).ok_or(())?, 0),
        };
        let mut input = Input { line, tick, frame, x: 0, y: 0, kind: KEY };
        match words.next().ok_or(())? {
            b"key" => {
                one_word(words.next().ok_or(())?, &[b"down", b"up"]).ok_or(())?;
                let key = words.next().ok_or(())?;
                let fkey = key.len() <= 3
                    && key.len() >= 2
                    && key[0] == b'f'
                    && key[1..].iter().all(u8::is_ascii_digit)
                    && (1..=12).contains(&key[1..].iter().fold(0u32, |a, d| a * 10 + (d - b'0') as u32));
                let named = matches!(key, b"shift" | b"ctrl" | b"alt" | b"esc");
                let single = key.len() == 1 && key[0].is_ascii_alphanumeric();
                if !(fkey || named || single) {
                    in_range(number(key), 1, 255).ok_or(())?;
                }
            }
            b"char" => {
                let c = words.next().ok_or(())?;
                if c.len() != 1 {
                    in_range(number(c), 1, 255).ok_or(())?;
                }
            }
            b"mouse" => {
                let what = words.next().ok_or(())?;
                input.kind = match what {
                    b"move" => MOVE,
                    b"left" | b"right" => {
                        let down = match words.next().ok_or(())? {
                            b"down" => true,
                            b"up" => false,
                            _ => return Err(()),
                        };
                        match (what == b"left", down) {
                            (true, true) => LEFT_DOWN,
                            (true, false) => LEFT_UP,
                            (false, true) => RIGHT_DOWN,
                            (false, false) => RIGHT_UP,
                        }
                    }
                    _ => return Err(()),
                };
                input.x = in_range(number(words.next().ok_or(())?), 0, 2_147_483_647).ok_or(())?;
                input.y = in_range(number(words.next().ok_or(())?), 0, 2_147_483_647).ok_or(())?;
            }
            _ => return Err(()),
        }
        if !words.done() {
            return Err(());
        }
        self.inputs[self.input_count as usize] = input;
        self.input_count += 1;
        Ok(())
    }
}

/// Decimal digits with an optional sign, read as 32 bits unsigned, `-` negating (the windows of `record`).
fn decimal_u32(word: &[u8]) -> Option<u32> {
    let (negative, digits) = match word.first() {
        Some(b'-') => (true, &word[1..]),
        Some(b'+') => (false, &word[1..]),
        _ => (false, word),
    };
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let value = digits.iter().fold(0u64, |a, d| (a * 10 + (d - b'0') as u64).min(u32::MAX as u64)) as u32;
    Some(if negative { value.wrapping_neg() } else { value })
}

// ---------------------------------------------------------------------------------------------------------------------------
// The whole-file checks (part P7)

impl State {
    fn frames_check(&self) -> Result<(), Refused> {
        if self.frames_line != 0 && self.frames[self.frame_count as usize - 1] >= self.ticks {
            return Err(self.frames_line);
        }
        Ok(())
    }

    fn consoles_check(&self) -> Result<(), Refused> {
        match self.consoles[..self.console_count as usize].iter().find(|c| c.tick > self.ticks) {
            Some(c) => Err(c.line),
            None => Ok(()),
        }
    }

    fn inputs_check(&self) -> Result<(), Refused> {
        let inputs = &self.inputs[..self.input_count as usize];
        for (n, input) in inputs.iter().enumerate() {
            let refused = input.tick > self.ticks
                || (input.frame != 0 && input.tick == self.ticks && self.after_end_line == 0)
                || (input.tick == 0 && self.frontend != 1)
                || inputs[..n].iter().any(|e| e.tick == input.tick && e.frame == input.frame && e.is_mouse() == input.is_mouse());
            if refused {
                return Err(input.line);
            }
        }
        for release in inputs.iter().filter(|i| i.kind == LEFT_UP || i.kind == RIGHT_UP) {
            let down = if release.kind == LEFT_UP { LEFT_DOWN } else { RIGHT_DOWN };
            let mut press: Option<&Input> = None;
            for candidate in inputs.iter().filter(|i| i.kind == down && i.tick <= release.tick) {
                if press.is_none_or(|p| candidate.tick > p.tick) {
                    press = Some(candidate);
                }
            }
            let Some(press) = press else { continue };
            if release.tick - press.tick <= 1 {
                continue;
            }
            let dragged = inputs.iter().any(|m| {
                m.kind == MOVE && m.tick > press.tick && m.tick < release.tick && (m.x.abs_diff(press.x) >= 32 || m.y.abs_diff(press.y) >= 32)
            });
            if !dragged {
                return Err(release.line);
            }
        }
        if let Some(first) = inputs.first() {
            if self.steps_per_frame != 1 {
                return Err(first.line);
            }
        }
        Ok(())
    }

    fn check_whole(&self) -> Result<(), Refused> {
        if self.after_end_line != 0 && self.steps_per_frame != 1 {
            return Err(self.after_end_line);
        }
        if self.screen_line != 0 && (self.frontend == 1 || self.load_line != 0) {
            return Err(self.screen_line);
        }
        let inputs = &self.inputs[..self.input_count as usize];
        if let Some(i) = inputs.iter().find(|i| i.is_mouse() && (i.x >= self.screen_width || i.y >= self.screen_height)) {
            return Err(i.line);
        }
        if self.frontend == 1 {
            if self.load_line != 0 {
                return Err(self.load_line);
            }
            if self.menu_line != 0 {
                return Err(self.menu_line);
            }
            if self.ticks_line == 0 {
                return Err(0);
            }
            self.frames_check()?;
            self.inputs_check()?;
            self.consoles_check()?;
            if self.roundtrip_max > self.ticks {
                return Err(0);
            }
            return Ok(());
        }
        if self.load_line != 0 {
            if self.decided_line != 0 {
                return Err(self.decided_line);
            }
            if self.ticks_line == 0 {
                return Err(0);
            }
            return self.frames_check();
        }
        self.check_match()
    }

    fn check_match(&self) -> Result<(), Refused> {
        if self.named_slots() < 2 {
            return Err(0);
        }
        if self.player_slots_line != 0 && self.slots[self.player_slots as usize..].iter().any(|s| s.named) {
            return Err(self.player_slots_line);
        }
        if self.ticks_line == 0 || self.map_line_missing() {
            return Err(0);
        }
        self.frames_check()?;
        if self.game_type == 1 {
            if self.campaign_line == 0 {
                return Err(0);
            }
            for line in [
                self.commander_death_line,
                self.mapping_line,
                self.line_of_sight_line,
                self.los_type_line,
                self.start_positions_line,
                self.player_slots_line,
            ] {
                if line != 0 {
                    return Err(line);
                }
            }
            for slot in &self.slots {
                for line in [slot.metal_line, slot.energy_line] {
                    if line != 0 {
                        return Err(line);
                    }
                }
            }
        } else if self.campaign_line != 0 {
            return Err(self.campaign_line);
        }
        self.remote_check()?;
        for order in &self.orders[..self.order_count as usize] {
            let slot = &self.slots[order.slot as usize];
            if !slot.named
                || (order.target_slot != 255 && !self.slots[order.target_slot as usize].named)
                || !slot.human
                || slot.remote
                || order.tick > self.ticks
            {
                return Err(order.line);
            }
        }
        for spawn in &self.spawns[..self.spawn_count as usize] {
            let slot = &self.slots[spawn.slot as usize];
            if !slot.named || slot.remote || spawn.tick > self.ticks {
                return Err(spawn.line);
            }
        }
        self.consoles_check()?;
        self.inputs_check()?;
        if self.save_line != 0 && self.save > self.ticks {
            return Err(self.save_line);
        }
        if self.roundtrip_max > self.ticks {
            return Err(0);
        }
        if self.local_player_line != 0 && !self.slots[self.local_player as usize].named {
            return Err(self.local_player_line);
        }
        Ok(())
    }

    fn map_line_missing(&self) -> bool {
        // `map` keeps no line of its own: a line names it when the text is there or was written empty, which a value cannot be.
        self.map_len == 0
    }

    fn remote_check(&self) -> Result<(), Refused> {
        let mut any_remote = false;
        for (n, slot) in self.slots.iter().enumerate() {
            let lines = if !slot.remote {
                [slot.metal_storage_line, slot.energy_storage_line, 0, 0]
            } else {
                any_remote = true;
                let local = self.local_player_line != 0 && self.local_player as usize == n;
                if !slot.human || self.game_type != 3 || local {
                    [slot.remote_line, 0, 0, 0]
                } else {
                    [slot.share_metal_line, slot.share_energy_line, slot.share_mapping_line, 0]
                }
            };
            if let Some(line) = lines.into_iter().find(|&l| l != 0) {
                return Err(line);
            }
        }
        if !any_remote {
            for slot in &self.slots {
                if let Some(line) = [slot.share_metal_line, slot.share_energy_line, slot.share_mapping_line].into_iter().find(|&l| l != 0) {
                    return Err(line);
                }
            }
        } else if self.local_player_line == 0 && self.slots[self.default_local() as usize].remote {
            return Err(0);
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------------------------------------
// Reading

/// Reads the text. `Ok` for an accepted file, with the seat decided; `Err` with the line a refusal names.
pub fn read(text: &[u8], seat: i32, state: &mut State) -> Result<(), Refused> {
    state.reset();
    let end = text.iter().position(|&b| b == 0x1a).unwrap_or(text.len());
    let text = &text[..end];
    state.load_ahead = lines(text, |line| {
        let start = line.iter().position(|&b| !is_blank(b)).unwrap_or(line.len());
        let rest = &line[start..];
        rest.starts_with(b"load") && rest.get(4).is_none_or(|&b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
    }) as u32;
    let mut refused = None;
    let mut number_of_line = 0;
    lines(text, |line| {
        number_of_line += 1;
        if let Err(()) = read_one(state, line, number_of_line) {
            refused = Some(number_of_line);
            return true;
        }
        false
    });
    if let Some(line) = refused {
        return Err(line);
    }
    state.check_whole()?;
    state.seat = if (0..=7).contains(&seat) {
        seat as u32
    } else if state.local_player_line != 0 {
        state.local_player
    } else {
        state.default_local()
    };
    state.accepted = 1;
    Ok(())
}

fn read_one(state: &mut State, line: &[u8], number: u32) -> Result<(), ()> {
    let mut i = 0;
    while i < line.len() && is_blank(line[i]) {
        i += 1;
    }
    if i == line.len() || matches!(line[i], b'#' | b'\n' | b'\r') {
        return Ok(());
    }
    let key_start = i;
    while i < line.len() && !is_white(line[i]) {
        i += 1;
    }
    let key = &line[key_start..i];
    if i < line.len() {
        i += 1;
    }
    while i < line.len() && is_blank(line[i]) {
        i += 1;
    }
    let mut end = line.len();
    while end > i && is_white(line[end - 1]) {
        end -= 1;
    }
    let value = &line[i..end];
    if value.is_empty() {
        return Err(());
    }
    state.read_line(key, value, number)
}

/// Calls `f` with each line (part P1) until it answers true, and tells whether it did.
fn lines(text: &[u8], mut f: impl FnMut(&[u8]) -> bool) -> bool {
    let mut buffer = [0u8; 511];
    let mut at = 0;
    while at < text.len() {
        let mut n = 0;
        while at < text.len() && n < 511 {
            let b = text[at];
            at += 1;
            if b == b'\r' && text.get(at) == Some(&b'\n') {
                continue;
            }
            buffer[n] = b;
            n += 1;
            if b == b'\n' {
                break;
            }
        }
        let line = &buffer[..n];
        let line = &line[..line.iter().position(|&b| b == 0).unwrap_or(n)];
        if f(line) {
            return true;
        }
    }
    false
}
