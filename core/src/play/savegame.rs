//! Saved games (specs/saved-games.md): what of a match a save holds, the file, and the import group `saves`, which only the multiplayer
//! build of the presentation module imports, as `netlobby`.
//!
//! A saved game is loaded by a machine of its own: it loads the same match again from the match's record, its seeds and the words the
//! session before it left, and then the save's memory takes the place of the match's. What the match load makes and no tick changes
//! (the load region) is not in the file, only its hash.
use super::host::*;
use super::layout_gen as L;
use super::machine::{ai32, au32, call_void, host, ret_i32, Native};
use super::routes::Module;
use super::present::{MatchPlayer, MatchRecord};
use crate::wasm::{AsContextMut, Caller};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

const MAGIC: &[u8; 8] = b"btmsave1";
const EXTENSION: &str = "btmsave";
/// The longest name (`GAMENAME`'s text), and a list's most rows.
const NAME_MAX: usize = 20;
const LIST_MAX: usize = 500;
const ROW: usize = 256;
const KEEP_MAX: usize = 1024;
const HEADER_MAX: usize = 1 << 20;
/// The most bytes a state unpacks to: the block, its extension and the mod region of the largest match.
const BODY_MAX: usize = 1 << 30;
/// The presentation module's window: its state is the player's side of the match, which a loaded game starts afresh.
pub(super) const PRES_WINDOW: (u32, u32) = (688_128, 32_768);
const PAGE: usize = 4096;

/// Why a call of the group did not do what it was asked: its code and the sentence for the player.
pub(super) type Refusal = (i32, String);

pub(super) const NOT_A_SAVE: i32 = 1;
pub(super) const OTHER_VERSION: i32 = 2;
pub(super) const OTHER_MODS: i32 = 3;
pub(super) const NOT_HERE: i32 = 4;
const NOT_WRITTEN: i32 = 5;
pub(super) const BAD_NAME: i32 = 6;

fn no<T>(code: i32, why: impl Into<String>) -> Result<T, Refusal> {
    Err((code, why.into()))
}

static FOLDER: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The folder of this process's saved games; with none there are no saved games.
pub fn use_folder(folder: Option<PathBuf>) {
    *FOLDER.lock().unwrap_or_else(|e| e.into_inner()) = folder;
}

fn folder() -> Result<PathBuf, Refusal> {
    match FOLDER.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        Some(f) => Ok(f),
        None => no(NOT_HERE, "This run of btm has no folder for saved games."),
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The match's memory.

fn fnv(h: u64, b: &[u8]) -> u64 {
    let (words, rest) = b.as_chunks::<8>();
    let h = words.iter().fold(h, |h, w| (h ^ u64::from_le_bytes(*w)).wrapping_mul(0x100_0000_01b3).rotate_left(29));
    rest.iter().fold(h ^ b.len() as u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3))
}

const FNV: u64 = 0xcbf2_9ce4_8422_2325;

/// The state of a match between two ticks: everything a later tick reads that the match load does not make again.
pub struct State {
    pub tick: u32,
    /// The hash of the load region, which is not in the state: the load that comes before it has to make the same.
    load: u64,
    /// The sync hash, for a check of the restored match.
    hash: u64,
    /// By module, its region in the block.
    regions: Vec<u32>,
    /// `Hooks::left`.
    left: u16,
    /// The bytes by address, without the pages that are all 0.
    runs: Vec<(u32, Vec<u8>)>,
}

/// The areas of the memory that are the match's, as (address, bytes). Not among them: the presentation module's memory, the arrays and
/// the scratch area that the host fills for each call, and the load region.
fn areas(h: &Host) -> Vec<(u32, u32)> {
    let after = PRES_WINDOW.0 + PRES_WINDOW.1;
    let mut v = vec![(0, PRES_WINDOW.0), (after, SCRATCH_BASE - after), (BLOCK_BASE, h.block_extent() - BLOCK_BASE)];
    if h.block_more.0 != 0 {
        v.push((h.block_more.0, h.block_more_used().min(h.block_more.1)));
    }
    // the event queue and the radar arena of a match above the default unit limit
    let limit = h.g16(L::Game::maxUnits) as u32;
    v.extend(super::view::tables::queue(limit).map(|(a, records)| (a, 16 + 32 * records)));
    v.extend(super::view::tables::arena(limit).map(|(a, n)| (a, 16 + n)));
    #[cfg(feature = "mods")]
    if let Some(r) = &h.mod_region {
        v.push((r.base, r.layout.size));
    }
    v.retain(|(a, n)| *n > 0 && h.mem.ok(*a, *n as usize));
    v
}

fn load_hash(h: &Host) -> u64 {
    fnv(FNV, &h.mem.read(LOAD_BASE, h.load_fill().min(LOAD_SIZE) as usize))
}

/// The state of the match that is loaded. Only between two ticks.
pub fn capture<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<State, String> {
    let hash = super::lockstep::sync_hash(c)?;
    let h = host(c);
    if h.in_tick || h.inbox.iter().any(|q| !q.is_empty()) {
        return Err("the match is in the middle of a tick".to_string());
    }
    let mut runs: Vec<(u32, Vec<u8>)> = Vec::new();
    for (a, n) in areas(h) {
        let mut open = false;
        for (i, page) in h.mem.all()[a as usize..(a + n) as usize].chunks(PAGE).enumerate() {
            let used = page.iter().any(|b| *b != 0);
            match runs.last_mut().filter(|_| open && used) {
                Some((_, bytes)) => bytes.extend(page),
                None if used => runs.push((a + (i * PAGE) as u32, page.to_vec())),
                None => {}
            }
            open = used;
        }
    }
    #[cfg(feature = "mods")]
    let left = h.hooks.as_deref().map_or(0, |k| k.left());
    #[cfg(not(feature = "mods"))]
    let left = 0;
    Ok(State { tick: h.tick, load: load_hash(h), hash, regions: h.mods.iter().map(|m| m.region).collect(), left, runs })
}

impl State {
    /// Puts the state in the place of that of the match just loaded, which has to be the same match.
    pub fn restore<C: AsContextMut<Data = Host>>(&self, c: &mut C) -> Result<(), String> {
        let h = host(c);
        if load_hash(h) != self.load || h.mods.len() != self.regions.len() {
            return Err("the game's own files have changed since it was saved".to_string());
        }
        for (a, n) in areas(h) {
            h.mem.fill(a, n as usize, 0);
        }
        for (a, bytes) in &self.runs {
            h.mem.write(*a, bytes);
        }
        for (m, r) in h.mods.iter_mut().zip(&self.regions) {
            m.region = *r;
        }
        #[cfg(feature = "mods")]
        if let Some(k) = h.hooks.as_deref_mut() {
            k.set_left(self.left);
        }
        h.sweet_memo.clear();
        h.pose_key.clear();
        // the load's events tell of the match's start
        h.collected.clear();
        for q in h.inbox.iter_mut() {
            q.clear();
        }
        h.set_game_tick(self.tick);
        // the state has to fit in the areas of this match: a file made by hand may name any address
        let own = areas(h);
        let fits = |a: u32, n: usize| own.iter().any(|(b, m)| a >= *b && a as u64 + n as u64 <= *b as u64 + *m as u64);
        if !self.runs.iter().all(|(a, b)| fits(*a, b.len())) {
            return Err("it is damaged".to_string());
        }
        if super::lockstep::sync_hash(c)? != self.hash {
            return Err("it did not come back as it was saved".to_string());
        }
        Ok(())
    }

    /// The state alone, for the headless run (`CORE_SAVE`).
    pub fn to_bytes(&self) -> Vec<u8> {
        let head = self.head().to_string().into_bytes();
        [&(head.len() as u32).to_le_bytes()[..], &head, &miniz_oxide::deflate::compress_to_vec_zlib(&self.body(), 3)].concat()
    }

    pub fn of_bytes(b: &[u8]) -> Option<State> {
        let (n, rest) = b.split_first_chunk::<4>()?;
        let (head, body) = rest.split_at_checked(u32::from_le_bytes(*n) as usize)?;
        State::read(&serde_json::from_slice(head).ok()?, &miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(body, BODY_MAX).ok()?)
    }

    fn head(&self) -> Value {
        json!({ "tick": self.tick, "load": hex(self.load), "hash": hex(self.hash), "regions": self.regions, "left": self.left })
    }

    fn body(&self) -> Vec<u8> {
        let mut b = Vec::new();
        for (a, bytes) in &self.runs {
            b.extend(a.to_le_bytes());
            b.extend((bytes.len() as u32).to_le_bytes());
            b.extend(bytes);
        }
        b
    }

    fn read(head: &Value, body: &[u8]) -> Option<State> {
        let mut runs = Vec::new();
        let mut rest = body;
        while !rest.is_empty() {
            let (a, r) = rest.split_first_chunk::<4>()?;
            let (n, r) = r.split_first_chunk::<4>()?;
            let (bytes, r) = r.split_at_checked(u32::from_le_bytes(*n) as usize)?;
            // no run is in the load region, the view's arrays or the presentation's memory
            let (a, end) = (u32::from_le_bytes(*a), u32::from_le_bytes(*a) as u64 + bytes.len() as u64);
            let low = end <= PRES_WINDOW.0 as u64 || a >= PRES_WINDOW.0 + PRES_WINDOW.1 && end <= SCRATCH_BASE as u64;
            let block = a >= BLOCK_BASE && end <= LOAD_BASE as u64;
            if !(low || block || a >= LOAD_MORE_BASE && end <= u32::MAX as u64) {
                return None;
            }
            runs.push((a, bytes.to_vec()));
            rest = r;
        }
        let regions = head["regions"].as_array()?.iter().map(int::<u32>).collect::<Option<Vec<u32>>>()?;
        Some(State { tick: int(&head["tick"])?, load: unhex(&head["load"])?, hash: unhex(&head["hash"])?, regions, left: int(&head["left"])?, runs })
    }
}

/// Records what the player's radar shows, for the presentation: a match takes a new picture of the map only when that changes, and the
/// first, which the match load took, was of the match's start.
pub fn record_radar<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(), String> {
    const MAP_CHANGED: u16 = 4;
    let flags = host(c).g16(L::Game::viewDirtyFlags_142f1);
    host(c).gw16(L::Game::viewDirtyFlags_142f1, flags | MAP_CHANGED);
    for slot in ["RecordRadarUnits", "RecordRadarMapped"] {
        call_void(c, Module::LosRadar, slot, &[]).map_err(|e| format!("{slot}: {e}"))?;
    }
    host(c).gw16(L::Game::viewDirtyFlags_142f1, flags);
    Ok(())
}

fn hex(v: u64) -> String {
    format!("{v:016x}")
}

fn unhex(v: &Value) -> Option<u64> {
    u64::from_str_radix(v.as_str()?, 16).ok()
}

fn int<T: TryFrom<i64>>(v: &Value) -> Option<T> {
    T::try_from(v.as_i64()?).ok()
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The saved game.

/// What a match was loaded from, for the same load again: the session's text and seeds, and the words the session left in the engine.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Start {
    pub text: String,
    pub game_seed: u32,
    pub streams: (u32, u32),
    pub words: [u16; 3],
}

/// What the list says of a saved game.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    pub side: String,
    /// The mission's name, or the map's.
    pub mission: String,
    /// The map file's name without its extension.
    pub map: String,
}

pub struct Saved {
    pub rec: MatchRecord,
    pub summary: Summary,
    /// The match as it was; None for a match to start from its beginning (a campaign's next mission).
    pub game: Option<(Start, State)>,
    pub camera: (i32, i32),
    /// The presentation module's own bytes (`Keep`).
    pub kept: Vec<u8>,
}

/// The build that wrote a save: another one's modules keep other things at other places.
fn build() -> String {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(|| {
        let mut h = fnv(FNV, env!("CARGO_PKG_VERSION").as_bytes());
        for (name, bytes) in super::machine::builtin_modules() {
            h = fnv(fnv(h, name.as_bytes()), bytes);
        }
        hex(h)
    })
    .clone()
}

/// The names, in lower case, and the sizes of the game's archives in the folder `game`, sorted.
pub fn archives(game: &str) -> Vec<(String, u64)> {
    let mut files: Vec<(String, u64)> = std::fs::read_dir(game)
        .map(|d| {
            d.flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().to_lowercase();
                    let ext = name.rsplit('.').next().unwrap_or("").to_string();
                    let size = e.metadata().ok().filter(|m| m.is_file())?.len();
                    ["hpi", "ufo", "ccx", "gp3", "gpf"].contains(&ext.as_str()).then_some((name, size))
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

fn data(game: &str) -> String {
    hex(archives(game).iter().fold(FNV, |h, (name, size)| fnv(fnv(h, name.as_bytes()), &size.to_le_bytes())))
}

/// The set of mods that the session's machine was made with; none for the base set. The process's own can be another one for a while,
/// after a room of a match between people that came to nothing.
#[derive(Clone, Default)]
pub struct Set {
    #[cfg(feature = "mods")]
    set: Option<std::sync::Arc<crate::mods::resolve::Resolved>>,
}

impl Set {
    fn now() -> Set {
        Set {
            #[cfg(feature = "mods")]
            set: crate::mods::session::active().filter(|s| !s.is_base()),
        }
    }

    /// The canonical encoding; empty for the base set.
    fn encoding(&self) -> Vec<u8> {
        #[cfg(feature = "mods")]
        if let Some(s) = &self.set {
            return s.encoding.clone();
        }
        Vec::new()
    }
}

fn hex_bytes(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex_bytes(v: &Value) -> Option<Vec<u8>> {
    let s = v.as_str()?.as_bytes();
    let digit = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    s.chunks(2).map(|p| Some(digit(p[0])? << 4 | digit(*p.get(1)?)?)).collect()
}

/// Why the mods of a save are not the session's.
fn mods_differ(saved: &[u8], set: &Set) -> Option<String> {
    let own = set.encoding();
    if saved == own {
        return None;
    }
    const HOW: &str = "Start btm with the mods it was saved with to load it.";
    #[cfg(feature = "mods")]
    {
        use crate::mods::resolve::decode;
        let list = |b: &[u8]| if b.is_empty() { Some(Vec::new()) } else { decode(b).ok().map(|d| d.list) };
        if let (Some(theirs), Some(ours)) = (list(saved), list(&own)) {
            let at = (0..theirs.len().max(ours.len())).find(|i| match (theirs.get(*i), ours.get(*i)) {
                (Some(a), Some(b)) => a.digest != b.digest || a.settings != b.settings,
                _ => true,
            });
            let name = at.and_then(|i| set.set.as_ref()?.mods.get(i).map(|m| m.manifest.name.clone()));
            return Some(match (at, name) {
                (None, _) => format!("It was saved with the same mods on another version of btm. {HOW}"),
                (Some(i), Some(name)) if i < theirs.len() => format!("It was saved with other mods: mod {}, here {name}, differs. {HOW}", i + 1),
                (Some(_), Some(name)) => format!("It was saved without the mod {name}. {HOW}"),
                (Some(i), None) => format!("It was saved with {} mods, and mod {} is missing here. {HOW}", theirs.len(), i + 1),
            });
        }
    }
    Some(format!("It was saved with other mods. {HOW}"))
}

impl Saved {
    pub(super) fn to_file(&self, game: &str, set: &Set) -> Vec<u8> {
        let r = &self.rec;
        let player = |p: &MatchPlayer| json!([p.controller, p.side, p.team, p.color, p.metal, p.energy]);
        let mut head = json!({
            "build": build(),
            "data": data(game),
            "mods": hex_bytes(&set.encoding()),
            "side": self.summary.side,
            "mission": self.summary.mission,
            "map": self.summary.map,
            "camera": [self.camera.0, self.camera.1],
            "kept": hex_bytes(&self.kept),
            "match": {
                "campaign": r.campaign,
                "map": r.map,
                "values": [r.game_type, r.difficulty, r.commander_death, r.mapping, r.line_of_sight, r.los_type, r.start_positions, r.player_slots, r.local_player],
                "players": r.players.iter().map(player).collect::<Vec<_>>(),
            },
        });
        let mut body = Vec::new();
        if let Some((start, state)) = &self.game {
            head["start"] = json!({ "text": start.text, "game_seed": start.game_seed, "streams": [start.streams.0, start.streams.1], "words": start.words });
            head["state"] = state.head();
            body = miniz_oxide::deflate::compress_to_vec_zlib(&state.body(), 3);
        }
        let head = head.to_string().into_bytes();
        [&MAGIC[..], &(head.len() as u32).to_le_bytes(), &head, &body].concat()
    }

    /// The header of a saved game's file, and what is after it.
    pub(super) fn header(file: &[u8]) -> Option<(Value, &[u8])> {
        let (n, rest) = file.strip_prefix(MAGIC)?.split_first_chunk::<4>()?;
        let n = u32::from_le_bytes(*n) as usize;
        let (head, body) = rest.split_at_checked(n).filter(|_| n <= HEADER_MAX)?;
        Some((serde_json::from_slice(head).ok()?, body))
    }

    /// Without the match's state.
    fn of_header(v: &Value) -> Option<Saved> {
        let text = |v: &Value| v.as_str().map(str::to_string);
        let m = &v["match"];
        let n: Vec<i32> = m["values"].as_array()?.iter().map(int).collect::<Option<_>>()?;
        let n: [i32; 9] = n.try_into().ok()?;
        let players = m["players"].as_array()?.iter().map(|p| Some(MatchPlayer { controller: int(&p[0])?, side: text(&p[1]), team: int(&p[2])?, color: int(&p[3])?, metal: int(&p[4])?, energy: int(&p[5])? }));
        let players: Vec<MatchPlayer> = players.collect::<Option<_>>()?;
        let known = matches!(n[0], 1 | 2) && players.len() == 10 && (0..=10).contains(&n[7]) && (0..10).contains(&n[8]);
        let rec = MatchRecord {
            game_type: n[0],
            campaign: text(&m["campaign"]),
            map: text(&m["map"]),
            difficulty: n[1],
            commander_death: n[2],
            mapping: n[3],
            line_of_sight: n[4],
            los_type: n[5],
            start_positions: n[6],
            player_slots: n[7],
            local_player: n[8],
            players,
            setup: String::new(),
        };
        let summary = Summary { side: text(&v["side"])?, mission: text(&v["mission"])?, map: text(&v["map"])? };
        let kept = unhex_bytes(&v["kept"]).filter(|k| k.len() <= KEEP_MAX)?;
        known.then_some(Saved { rec, summary, game: None, camera: (int(&v["camera"][0])?, int(&v["camera"][1])?), kept })
    }

    pub(super) fn of_file(file: &[u8], game: &str, set: &Set) -> Result<Saved, Refusal> {
        const BROKEN: &str = "Invalid savegame file";
        let Some((v, body)) = Saved::header(file) else { return no(NOT_A_SAVE, BROKEN) };
        let Some(mut saved) = Saved::of_header(&v) else { return no(NOT_A_SAVE, BROKEN) };
        if v["state"].is_null() {
            return Ok(saved);
        }
        if v["build"].as_str() != Some(build().as_str()) {
            return no(OTHER_VERSION, "It was saved by another version of btm, and only that version can load it.");
        }
        let Some(mods) = unhex_bytes(&v["mods"]) else { return no(NOT_A_SAVE, BROKEN) };
        if let Some(why) = mods_differ(&mods, set) {
            return no(OTHER_MODS, why);
        }
        if v["data"].as_str() != Some(data(game).as_str()) {
            return no(OTHER_VERSION, "The game's own files have changed since it was saved, so it can't be loaded.");
        }
        let s = &v["start"];
        let start = || {
            let words: Vec<u16> = s["words"].as_array()?.iter().map(int).collect::<Option<_>>()?;
            Some(Start { text: s["text"].as_str()?.to_string(), game_seed: int(&s["game_seed"])?, streams: (int(&s["streams"][0])?, int(&s["streams"][1])?), words: words.try_into().ok()? })
        };
        let state = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(body, BODY_MAX).ok().and_then(|b| State::read(&v["state"], &b));
        let (Some(start), Some(state)) = (start(), state) else { return no(NOT_A_SAVE, BROKEN) };
        saved.game = Some((start, state));
        Ok(saved)
    }

    pub(super) fn row(&self, name: &str, time: u32) -> [u8; ROW] {
        let mut b = [0; ROW];
        let mut text = |at: usize, n: usize, s: &str| {
            for (d, c) in b[at..at + n - 1].iter_mut().zip(s.chars()) {
                *d = u8::try_from(c as u32).unwrap_or(b'?');
            }
        };
        text(0, 32, name);
        text(48, 32, &self.summary.side);
        text(80, 64, &self.summary.mission);
        text(144, 64, &self.summary.map);
        // a campaign's record has no players: its mission has them
        let players = match self.rec.game_type {
            1 => 1,
            _ => self.rec.players.iter().take(self.rec.player_slots as usize).filter(|p| p.controller != 0).count(),
        };
        for (i, v) in [self.rec.game_type, players as i32, self.rec.difficulty, time as i32].into_iter().enumerate() {
            b[32 + 4 * i..36 + 4 * i].copy_from_slice(&v.to_le_bytes());
        }
        b
    }
}

/// The file of the saved game `name`. The names that a system keeps for its devices are refused on every system.
pub(super) fn file(name: &[u8]) -> Result<PathBuf, Refusal> {
    let ok = |c: &u8| c.is_ascii_alphanumeric() || b"_ '".contains(c);
    let text = String::from_utf8_lossy(name).trim().to_string();
    let upper = text.to_ascii_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&upper.as_str()) || upper.len() == 4 && (upper.starts_with("COM") || upper.starts_with("LPT")) && upper.as_bytes()[3].is_ascii_digit();
    if text.is_empty() || name.len() > NAME_MAX || !name.iter().all(ok) || device {
        return no(BAD_NAME, "A saved game's name has up to 20 letters, digits, spaces, _ and '.");
    }
    Ok(folder()?.join(format!("{text}.{EXTENSION}")))
}

pub(super) fn list() -> Vec<u8> {
    use std::io::Read;
    let Ok(dir) = folder().and_then(|f| std::fs::read_dir(f).map_err(|e| (NOT_HERE, e.to_string()))) else { return Vec::new() };
    let mut found: Vec<_> = dir
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let name = p.file_stem()?.to_str()?.to_string();
            let own = p.extension()?.eq_ignore_ascii_case(EXTENSION) && file(name.as_bytes()).is_ok();
            own.then_some((e.metadata().ok()?.modified().ok()?, name, p))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let rows = found.into_iter().take(LIST_MAX).filter_map(|(_, name, p)| {
        // the header alone: the state after it can be large, and there can be many files
        let mut f = std::fs::File::open(p).ok()?;
        let mut head = vec![0; 12];
        f.read_exact(&mut head).ok()?;
        let n = u32::from_le_bytes(head[8..].try_into().ok()?) as usize;
        f.take(n.min(HEADER_MAX) as u64).read_to_end(&mut head).ok()?;
        let (v, _) = Saved::header(&head)?;
        Some(Saved::of_header(&v)?.row(&name, int(&v["state"]["tick"]).unwrap_or(0)))
    });
    rows.flatten().collect()
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The session's side.

/// The match that a player plays alone or against computer players: what a save of it needs beside its memory.
pub struct Running {
    pub start: Start,
    pub rec: MatchRecord,
    pub summary: Summary,
}

/// The saved games of a session, in the host's state.
#[derive(Default)]
pub struct Saves {
    /// The game's folder, in a session of the menus: only that can save a match and go to a saved one.
    pub game: Option<String>,
    set: Set,
    pub running: Option<Running>,
    /// A saved game the module asked for: the session goes to it after the frame.
    pub asked: Option<Box<Saved>>,
    /// The match came from a save: its tick and the camera's place.
    pub loaded: Option<(u32, (i32, i32))>,
    pub kept: Vec<u8>,
    keep: Vec<u8>,
    pub why: String,
}

impl Saves {
    /// A session of the menus begins, with the process's set of mods as it is now.
    pub fn begin(&mut self, game: &str) {
        (self.game, self.set) = (Some(game.to_string()), Set::now());
    }
}

fn save(c: &mut Caller<'_, Host>, name: &[u8], camera: (i32, i32), rec: u32) -> Result<(), Refusal> {
    let Some(game) = c.data().saves.game.clone() else { return no(NOT_HERE, "A match between people can't be saved.") };
    let path = file(name)?;
    let saved = if rec != 0 {
        let Ok(rec) = super::present::otherimp::read_match(c, rec) else { return no(NOT_HERE, "There is no match to save.") };
        let Some(summary) = next_mission(c, &rec) else { return no(NOT_HERE, "There is no match to save.") };
        Saved { rec, summary, game: None, camera: (0, 0), kept: Vec::new() }
    } else {
        let Some(r) = &c.data().saves.running else { return no(NOT_HERE, "This match can't be saved.") };
        let (start, rec, summary) = (r.start.clone(), r.rec.clone(), r.summary.clone());
        let state = capture(c).map_err(|e| (NOT_HERE, format!("This match can't be saved now: {e}.")))?;
        Saved { rec, summary, game: Some((start, state)), camera, kept: Vec::new() }
    };
    let s = &mut c.data_mut().saves;
    let bytes = Saved { kept: std::mem::take(&mut s.keep), ..saved }.to_file(&game, &s.set);
    // the file is whole or it is the one from before
    let part = path.with_extension("part");
    let written = std::fs::create_dir_all(path.parent().unwrap_or(&path)).and_then(|_| write_through(&part, &bytes)).and_then(|_| std::fs::rename(&part, &path));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&part);
        return no(NOT_WRITTEN, format!("The game was not saved: {e}"));
    }
    Ok(())
}

/// Writes a file whose bytes are on the disk when it returns: a rename can reach the disk before the bytes of the file it renames.
fn write_through(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::File::create(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}

/// What the list says of a campaign's mission that is still to start; None when `rec` names none.
fn next_mission(c: &mut Caller<'_, Host>, rec: &MatchRecord) -> Option<Summary> {
    let campaign = rec.campaign.as_ref().filter(|_| rec.game_type == 1)?;
    let (mission, map) = super::session::live::campaign_mission(c.data(), campaign, rec.los_type.checked_sub(1)?)?;
    let side = super::session::live::side_name(rec, super::eslots_mission::campaign_side(c, campaign.as_bytes()));
    Some(Summary { side, mission, map })
}

fn load(c: &mut Caller<'_, Host>, name: &[u8]) -> Result<(), Refusal> {
    let Some(game) = c.data().saves.game.clone() else { return no(NOT_HERE, "A match between people can't go on to a saved game.") };
    let path = file(name)?;
    let Ok(bytes) = std::fs::read(&path) else { return no(NOT_A_SAVE, "Invalid savegame file") };
    let saved = Saved::of_file(&bytes, &game, &c.data().saves.set)?;
    let sides = c.data().present.as_ref().map(|p| p.sides.clone()).unwrap_or_default();
    let starts = super::present::otherimp::basic_checks(&saved.rec, &sides).is_none() && (saved.game.is_some() || next_mission(c, &saved.rec).is_some());
    if !starts {
        return no(NOT_A_SAVE, "Invalid savegame file");
    }
    let h = c.data_mut();
    h.saves.kept = saved.kept.clone();
    h.saves.asked = Some(Box::new(saved));
    Ok(())
}

/// What the core declares of the group, as `netlobby::declare` does: only for a machine that loads the multiplayer build.
pub fn declare(core: &mut Value) {
    core["majors"]["saves"] = json!(1);
    core["signatures"]["saves"] = json!({
        "List": [["linear", "int"], "int"],
        "Save": [["linear", "int", "int", "int", "linear"], "int"],
        "Load": [["linear", "int"], "int"],
        "Delete": [["linear", "int"], "int"],
        "Loaded": [["linear", "int"], "int"],
        "Keep": [["linear", "int"], "int"],
        "Kept": [["linear", "int"], "int"],
        "Why": [["linear", "int"], "int"],
        "Can": [[], "int"],
    });
}

fn bytes(h: &Host, ptr: u32, len: u32, max: usize) -> Vec<u8> {
    let n = len as usize;
    if n <= max && h.mem.ok(ptr, n) {
        h.mem.read(ptr, n)
    } else {
        Vec::new()
    }
}

/// `b` into the module's memory at `buf`, when it fits `cap`; its length.
fn give(h: &Host, buf: u32, cap: u32, b: &[u8]) -> i32 {
    if !b.is_empty() && b.len() <= cap as usize && h.mem.ok(buf, b.len()) {
        h.mem.write(buf, b);
    }
    b.len() as i32
}

/// The code of an answer; its sentence is kept for `Why`.
fn told(h: &mut Host, r: Result<(), Refusal>) -> i32 {
    let (code, why) = r.err().unwrap_or_default();
    if code != 0 {
        eprintln!("saved games: {why}");
    }
    h.saves.why = why;
    code
}

/// The host functions of the group.
pub fn resolve(name: &str) -> Option<Native> {
    Some(match name {
        "List" => |c, p, r| {
            let rows = list();
            ret_i32(r, give(c.data(), au32(p, 0), au32(p, 1), &rows));
            Ok(())
        },
        "Save" => |c, p, r| {
            let name = bytes(c.data(), au32(p, 0), au32(p, 1), 255);
            let done = save(c, &name, (ai32(p, 2), ai32(p, 3)), au32(p, 4));
            ret_i32(r, told(c.data_mut(), done));
            Ok(())
        },
        "Load" => |c, p, r| {
            let name = bytes(c.data(), au32(p, 0), au32(p, 1), 255);
            let done = load(c, &name);
            ret_i32(r, told(c.data_mut(), done));
            Ok(())
        },
        "Delete" => |c, p, r| {
            let name = bytes(c.data(), au32(p, 0), au32(p, 1), 255);
            let gone = file(&name).is_ok_and(|f| std::fs::remove_file(f).is_ok());
            ret_i32(r, gone as i32);
            Ok(())
        },
        "Loaded" => |c, p, r| {
            let h = c.data();
            let b = h.saves.loaded.map_or(Vec::new(), |(tick, (x, z))| [tick as i32, x, z].into_iter().flat_map(i32::to_le_bytes).collect());
            ret_i32(r, give(h, au32(p, 0), au32(p, 1), &b));
            Ok(())
        },
        "Keep" => |c, p, r| {
            let keep = bytes(c.data(), au32(p, 0), au32(p, 1), KEEP_MAX);
            ret_i32(r, !keep.is_empty() as i32);
            c.data_mut().saves.keep = keep;
            Ok(())
        },
        "Kept" => |c, p, r| {
            let h = c.data();
            ret_i32(r, give(h, au32(p, 0), au32(p, 1), &h.saves.kept));
            Ok(())
        },
        "Why" => |c, p, r| {
            let h = c.data();
            let why: Vec<u8> = h.saves.why.chars().take(255).map(|c| u8::try_from(c as u32).unwrap_or(b'?')).collect();
            ret_i32(r, give(h, au32(p, 0), au32(p, 1), &why));
            Ok(())
        },
        "Can" => |c, _, r| {
            let has = c.data().saves.game.is_some() && folder().is_ok();
            ret_i32(r, has as i32 | ((has && c.data().saves.running.is_some()) as i32) << 1);
            Ok(())
        },
        _ => return None,
    })
}
