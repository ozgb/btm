//! The engine's slots of `mission` (specs/mission.md, sections 4 and 5) and the conditions slots of `players` that the mission load calls
//! (`NewConditions`, `RegisterConditions`, `DeleteConditions`, `FreeConditions`), natively; and the helpers the match setup calls
//! (`load_match_mission`, `start_position_count`, `map_exists`, `mission_exists`).
//!
//! The record is `Game.net` (a `Ref<Mission>`, block offset); every slot works on it. Texts, tables and the record are allocations of the block.
//! What the kit leaves out is listed in `/work/core/SPEC-QUESTIONS.md` (Q-conditions and Q-mission).
use super::engine_slots::engine_slots;
use super::host::{Host, LOAD_BASE};
use super::layout_gen as L;
use super::machine::*;
use super::mem::Mem;
use super::routes::Module;
use files::tdf::{Document, Section};
use std::cell::RefCell;
use crate::wasm::{AsContextMut, Val};

engine_slots! {
    (Mission, "FreeOtaEnumCacheAndMission", s_free_mission),
    (Mission, "AdvanceMission", s_advance_mission),
    (Mission, "GetCampaignName", s_get_campaign_name),
    (Mission, "MissionExists", s_mission_exists),
    (Mission, "ComputeMapChecksum", s_compute_map_checksum),
    (Mission, "GetTerrainLength", s_get_terrain_length),
    (Mission, "CountMissions", s_count_missions),
    (Mission, "GetCampaignMissionName", s_get_campaign_mission_name),
    (Mission, "GetBriefing", s_get_briefing),
    (Mission, "GetDescription", s_get_description),
    (Mission, "GetPlanet", s_get_planet),
    (Mission, "GetTerrainSizeTier", s_get_terrain_size_tier),
    (Mission, "GetTranslatedName", s_get_translated_name),
    (Mission, "GetMemory", s_get_memory),
    (Mission, "GetNumPlayers", s_get_num_players),
    (Players, "NewConditions", s_new_conditions),
    (Players, "RegisterConditions", s_register_conditions),
    (Players, "FreeConditions", s_free_conditions),
    (Players, "DeleteConditions", s_delete_conditions),
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The engine's environment: the player's language, the translation table and the message boxes.

/// What the engine knows that no import gives a module: the preferred language (empty for none), the translation table's language prefix
/// and the translations (key, text), in the table's order, and the message boxes shown so far (`Error` captions).
#[derive(Default)]
pub struct Env {
    pub language: Vec<u8>,
    pub prefix: Vec<u8>,
    pub translations: Vec<(Vec<u8>, Vec<u8>)>,
    pub messages: Vec<String>,
}

thread_local! {
    static ENV: RefCell<Env> = RefCell::new(Env::default());
}

/// Sets the player's preferred language (empty for none).
pub fn set_language(language: &[u8]) {
    ENV.with(|e| e.borrow_mut().language = language.to_vec());
}

/// Sets the translation table: the language prefix of the localised keys and the (key, text) pairs in the table's order.
pub fn set_translations(prefix: &[u8], table: Vec<(Vec<u8>, Vec<u8>)>) {
    ENV.with(|e| {
        let mut e = e.borrow_mut();
        e.prefix = prefix.to_vec();
        e.translations = table;
    });
}

/// The message boxes the mission code showed (the texts, without the `Error` caption), oldest first; empties the list.
pub fn take_messages() -> Vec<String> {
    ENV.with(|e| std::mem::take(&mut e.borrow_mut().messages))
}

fn language() -> Vec<u8> {
    ENV.with(|e| e.borrow().language.clone())
}

fn prefix() -> Vec<u8> {
    ENV.with(|e| e.borrow().prefix.clone())
}

/// The translation of a key; a key with no translation is its own translation.
fn translate(key: &[u8]) -> Vec<u8> {
    ENV.with(|e| {
        let e = e.borrow();
        e.translations.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, t)| t.clone()).unwrap_or_else(|| key.to_vec())
    })
}

/// The key of the first translation (in the table's order) whose text equals `text`, ignoring case.
fn key_of_text(text: &[u8]) -> Option<Vec<u8>> {
    ENV.with(|e| e.borrow().translations.iter().find(|(_, t)| t.eq_ignore_ascii_case(text)).map(|(k, _)| k.clone()))
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Small helpers.

type LResult<T> = Result<T, String>;

const FALLBACK_NAME: &[u8] = b"Error -- Unnamed Mission";

/// The record's linear address, or 0 when `Game.net` is null.
fn mrec(h: &Host) -> u32 {
    h.blk(h.g32(L::Game::net))
}

/// A text written into an `n`-byte field: at most `n - 1` bytes, a 0, the rest zero.
fn put_text(m: &Mem, a: u32, n: usize, t: &[u8]) {
    m.fill(a, n, 0);
    let k = t.len().min(n.saturating_sub(1));
    m.write(a, &t[..k]);
}

fn cut(v: &[u8], n: usize) -> Vec<u8> {
    v[..v.len().min(n.saturating_sub(1))].to_vec()
}

/// A localised key (the translation table's language prefix first, then the key itself) read into `n` bytes.
fn lstr(s: &Section, key: &str, n: usize, def: &[u8]) -> (Vec<u8>, bool) {
    let p = prefix();
    let (v, f) = s.language_string(&p, key, def);
    (cut(v, n), f)
}

fn alloc<C: AsContextMut<Data = Host>>(c: &mut C, n: u32) -> LResult<u32> {
    sim_alloc(c, n)
}

fn file_opens(h: &mut Host, path: &[u8]) -> bool {
    let Some(f) = h.files.as_mut() else { return false };
    match f.open(path) {
        Some(hd) => {
            f.close(hd);
            true
        }
        None => false,
    }
}

fn file_length(h: &Host, path: &[u8]) -> i32 {
    h.files.as_ref().map(|f| f.length_by_name(path)).unwrap_or(0) as i32
}

/// The whole file, or None for a missing or empty file.
fn load_file(h: &Host, path: &[u8]) -> LResult<Option<Vec<u8>>> {
    use files::vfs::LoadOutcome;
    match h.files.as_ref().map(|f| f.load(path)) {
        Some(LoadOutcome::Data(d)) => Ok(Some(d)),
        Some(LoadOutcome::Fatal) => Err("an archived chunk could not be unpacked".to_string()),
        _ => Ok(None),
    }
}

fn load_doc(h: &Host, path: &[u8]) -> LResult<Option<Document>> {
    match load_file(h, path)? {
        Some(d) => Document::parse(&d).map(Some).map_err(|e| format!("{e}")),
        None => Ok(None),
    }
}

/// `services.BuildDataPath(dir, name, ext)`: `dir\name.ext`.
fn data_path(dir: &[u8], name: &[u8], ext: &[u8]) -> Vec<u8> {
    let mut p = dir.to_vec();
    p.push(b'\\');
    // a campaign's `missionfile` may already carry the extension (`Zipper Attack.ota`): the path is not built with it twice
    let name = match name.len().checked_sub(ext.len() + 1) {
        Some(i) if name[i] == b'.' && name[i + 1..].eq_ignore_ascii_case(ext) => &name[..i],
        _ => name,
    };
    p.extend_from_slice(name);
    p.push(b'.');
    p.extend_from_slice(ext);
    p
}

/// The path "named from (dir, name, ext)" (mission.md 4, "File names"), without the writes. `name` is not empty.
fn named_path(h: &mut Host, dir: &[u8], name: &[u8], ext: &[u8]) -> Vec<u8> {
    let make = |d: &[u8]| -> Vec<u8> {
        let mut base = d.to_vec();
        base.push(b'\\');
        base.extend_from_slice(name);
        if let Some(i) = base.iter().rposition(|b| *b == b'.') {
            base.truncate(i);
        }
        base.push(b'.');
        base.extend_from_slice(ext);
        base.truncate(255);
        base
    };
    let lang = language();
    if !lang.is_empty() {
        let mut d = dir.to_vec();
        d.push(b'-');
        d.extend_from_slice(&lang);
        let p = make(&d);
        if file_opens(h, &p) {
            return p;
        }
    }
    make(dir)
}

/// The path of the loaded mission's terrain.
#[cfg(feature = "mods")]
pub(super) fn map_file(h: &Host) -> Vec<u8> {
    name_of(h, mrec(h), 1)
}

fn name_of(h: &Host, rec: u32, i: usize) -> Vec<u8> {
    h.mem.field_str(rec + L::Mission::names + 256 * i as u32, 256)
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The conditions object (players' engine slots).

fn class_word(h: &Host, entry: u32) -> u32 {
    h.mem.r32(LOAD_BASE + 4 * entry)
}

/// `players.NewConditions`: an empty conditions object, active, with no victory or defeat conditions (a linear address).
pub fn new_conditions<C: AsContextMut<Data = Host>>(c: &mut C) -> LResult<u32> {
    let a = alloc(c, L::MissionConditions::SIZE)?;
    let h = host(c);
    h.mem.w32(a + L::MissionConditions::active, 1);
    Ok(a)
}

/// C's `%i` after any blanks: decimal, `0x` hex or octal by a leading 0, with a sign. Returns the value and the rest.
fn scan_i(t: &[u8]) -> Option<(i32, &[u8])> {
    let mut i = 0;
    while i < t.len() && matches!(t[i], b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
        i += 1;
    }
    let mut neg = false;
    if i < t.len() && (t[i] == b'-' || t[i] == b'+') {
        neg = t[i] == b'-';
        i += 1;
    }
    let mut radix = 10u32;
    if i + 1 < t.len() && t[i] == b'0' && (t[i + 1] | 0x20) == b'x' && t.get(i + 2).is_some_and(|c| c.is_ascii_hexdigit()) {
        radix = 16;
        i += 2;
    } else if i < t.len() && t[i] == b'0' {
        radix = 8;
    }
    let st = i;
    let mut v: i64 = 0;
    while i < t.len() && (t[i] as char).to_digit(radix).is_some() {
        v = v.wrapping_mul(radix as i64).wrapping_add((t[i] as char).to_digit(radix).unwrap() as i64);
        i += 1;
    }
    if i == st {
        return None;
    }
    let v = if neg { -v } else { v };
    Some((v as i32, &t[i..]))
}

/// `NAME,i,i,...`: the leading letters, a comma, then `n` integers. Missing parts read as 0.
fn scan_name_ints(t: &[u8], n: usize) -> (Vec<u8>, Vec<i32>) {
    let k = t.iter().take_while(|c| c.is_ascii_alphabetic()).count();
    let name = t[..k].to_vec();
    let mut vals = vec![];
    let mut rest = &t[k..];
    for _ in 0..n {
        if rest.first() != Some(&b',') {
            break;
        }
        match scan_i(&rest[1..]) {
            Some((v, r)) => {
                vals.push(v);
                rest = r;
            }
            None => break,
        }
    }
    vals.resize(n, 0);
    (name, vals)
}

/// One condition: a zeroed allocation of `size` with its class word (entry) and, for a class with a base, the base's word at 12;
/// appended to the victory or the defeat list.
fn make_condition<C: AsContextMut<Data = Host>>(c: &mut C, list: u32, victory: bool, entry: u32, size: u32, base: bool) -> LResult<u32> {
    let h = host(c);
    let m = h.mem;
    let obj = alloc(c, size)?;
    let h = host(c);
    m.w32(obj, class_word(h, entry));
    if base {
        m.w32(obj + 12, class_word(h, entry + 1));
    }
    let (arr, cnt) = if victory { (L::MissionConditions::victory, L::MissionConditions::victoryCount) } else { (L::MissionConditions::defeat, L::MissionConditions::defeatCount) };
    let n = m.r32(list + cnt);
    if n < 16 {
        m.w32(list + arr + 4 * n, h.off(obj));
        m.w32(list + cnt, n + 1);
    }
    Ok(obj)
}

fn put_name(m: &Mem, at: u32, name: &[u8]) {
    m.write(at, &name[..name.len().min(31)]);
}

/// `players.RegisterConditions(conditions, file)` (engine-play.md 4.3, "The conditions a mission file lists"): the header's 18 keys make
/// the victory and the defeat conditions; an empty list then gets a `VictoryDestroyAllUnits` / `DefeatAllUnitsKilled`.
pub fn register_conditions<C: AsContextMut<Data = Host>>(c: &mut C, list: u32, gh: Option<&Section>) -> LResult<()> {
    let h = host(c);
    if list == 0 {
        return Ok(());
    }
    let m = h.mem;
    if let Some(gh) = gh {
        let int = |k: &str, d: i32| gh.int_value(k, d);
        let txt = |k: &str| -> Option<Vec<u8>> {
            let (v, f) = gh.string_value(k, b"");
            f.then(|| cut(v, 255))
        };
        let anytype = |mut n: Vec<u8>| {
            if n.eq_ignore_ascii_case(b"ANYTYPE") {
                n.clear();
            }
            n
        };
        if int("KillEnemyCommander", 0) != 0 {
            make_condition(c, list, true, 39, 12, false)?;
        }
        if int("DestroyAllUnits", 0) != 0 {
            make_condition(c, list, true, 34, 12, false)?;
        }
        if int("KillAllMobileUnits", 0) != 0 {
            make_condition(c, list, true, 35, 20, true)?;
        }
        if let Some(t) = txt("BuildUnitType") {
            let c = make_condition(c, list, true, 31, 50, true)?;
            put_name(&m, c + 16, &t);
        }
        if let Some(t) = txt("CaptureUnitType") {
            let c = make_condition(c, list, true, 33, 44, false)?;
            put_name(&m, c + 12, &t);
        }
        if let Some(t) = txt("KillAllOfType") {
            let c = make_condition(c, list, true, 37, 54, true)?;
            put_name(&m, c + 16, &t);
        }
        if let Some(t) = txt("KillUnitType") {
            let (n, v) = scan_name_ints(&t, 1);
            let c = make_condition(c, list, true, 40, 48, false)?;
            put_name(&m, c + 12, &n);
            m.w32(c + 44, v[0] as u32);
        }
        if let Some(t) = txt("MoveUnitToRadius") {
            let (n, v) = scan_name_ints(&t, 3);
            let c = make_condition(c, list, true, 41, 64, true)?;
            put_name(&m, c + 16, &anytype(n));
            m.w32(c + 48, v[0] as u32);
            m.w32(c + 52, 0x12345678);
            m.w32(c + 56, v[1] as u32);
            m.w32(c + 60, (v[2] as u32) << 16);
        }
        for (key, entry) in [("UnitTypePassesX", 44u32), ("UnitTypePassesZ", 46)] {
            if let Some(t) = txt(key) {
                let (n, v) = scan_name_ints(&t, 1);
                let c = make_condition(c, list, true, entry, 52, true)?;
                put_name(&m, c + 16, &anytype(n));
                m.w32(c + 48, (v[0] >> 4) as u32);
            }
        }
        let t = int("VictoryTimerRunsOut", 0);
        if t > 0 {
            let c = make_condition(c, list, true, 43, 16, false)?;
            m.w32(c + 12, (t as u32).wrapping_mul(30));
        }
        if int("CommanderKilled", 0) != 0 {
            make_condition(c, list, false, 14, 12, false)?;
        }
        if int("AllUnitsKilled", 0) != 0 {
            make_condition(c, list, false, 6, 16, true)?;
        }
        if let Some(t) = txt("AllUnitsKilledOfType") {
            let c = make_condition(c, list, false, 8, 54, true)?;
            put_name(&m, c + 16, &t);
        }
        if let Some(t) = txt("UnitTypeKilled") {
            let (n, v) = scan_name_ints(&t, 1);
            let c = make_condition(c, list, false, 16, 48, false)?;
            put_name(&m, c + 12, &n);
            m.w32(c + 44, v[0] as u32);
        }
        let t = int("DeathTimerRunsOut", 0);
        if t > 0 {
            let c = make_condition(c, list, false, 15, 16, false)?;
            m.w32(c + 12, (t as u32).wrapping_mul(30));
        }
        let x = int("AnyUnitPassesX", -1);
        if x >= 0 {
            let c = make_condition(c, list, false, 10, 20, true)?;
            m.w32(c + 16, (x >> 4) as u32);
        }
        let z = int("AnyUnitPassesZ", -1);
        if z >= 0 {
            let c = make_condition(c, list, false, 12, 20, true)?;
            m.w32(c + 16, (z >> 4) as u32);
        }
    }
    if m.r32(list + L::MissionConditions::victoryCount) == 0 {
        make_condition(c, list, true, 34, 12, false)?;
    }
    if m.r32(list + L::MissionConditions::defeatCount) == 0 {
        make_condition(c, list, false, 6, 16, true)?;
    }
    Ok(())
}

/// `players.FreeConditions`: releases the condition objects of both lists (the lists stay empty).
pub fn free_conditions<C: AsContextMut<Data = Host>>(c: &mut C, list: u32) {
    if list == 0 {
        return;
    }
    let m = host(c).mem;
    for (arr, cnt) in [(L::MissionConditions::victory, L::MissionConditions::victoryCount), (L::MissionConditions::defeat, L::MissionConditions::defeatCount)] {
        let n = m.r32(list + cnt).min(16);
        for i in 0..n {
            let r = m.r32(list + arr + 4 * i);
            if r != 0 {
                let a = host(c).blk(r);
                sim_free(c, a);
            }
            m.w32(list + arr + 4 * i, 0);
        }
        m.w32(list + cnt, 0);
    }
}

/// `players.DeleteConditions`: frees the condition objects and then the object itself.
pub fn delete_conditions<C: AsContextMut<Data = Host>>(c: &mut C, list: u32) {
    if list == 0 {
        return;
    }
    free_conditions(c, list);
    sim_free(c, list);
}

fn s_new_conditions<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    match new_conditions(c) {
        Ok(a) => {
            ret_i32(r, a as i32);
            Ok(())
        }
        Err(e) => fatal(c, e),
    }
}

/// `RegisterConditions(list, file)`: `file` is the module's `TdfFile` (ABI 18.3), whose current record, a handle of the engine module's parse
/// (ABI 8.1), is the mission file's header. Its records are written out as text and read again, as `SelectSchema` did for such a file.
fn s_register_conditions<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (list, file) = (au32(a, 0), au32(a, 1));
    let h = host(c);
    let current = if file != 0 && h.mem.ok(file, 12) { h.mem.r32(file + 4) } else { 0 };
    let record = super::services::table(c).get((current as usize).wrapping_sub(1)).copied().flatten();
    let doc = record.and_then(|e| {
        let h = host(c);
        let mut text = Vec::new();
        engine_text(h, e.addr, false, 0, &mut 0, &mut text)?;
        Document::parse(&text).ok()
    });
    let header = doc.as_ref().and_then(|d| d.root().sections().next());
    match register_conditions(c, list, header) {
        Ok(()) => Ok(()),
        Err(e) => fatal(c, e),
    }
}

/// The most levels and records a walk over the module's memory follows (the memory is untrusted: a cycle or a very deep file ends it).
const ENGINE_WALK_DEPTH: u32 = 256;
const ENGINE_WALK_STEPS: u32 = 1 << 22;

/// The most text a walk over the module's memory collects (the memory is untrusted).
const ENGINE_WALK_BYTES: usize = 1 << 26;

/// `n` bytes at `a + off` of the module's memory, or `None` when the address overflows or leaves the memory.
fn engine_bytes(h: &Host, a: u32, off: u32, n: u32) -> Option<Vec<u8>> {
    let at = a.checked_add(off)?;
    h.mem.ok(at, n as usize).then(|| h.mem.read(at, n as usize))
}

fn engine_text(h: &Host, rec: u32, top: bool, depth: u32, steps: &mut u32, out: &mut Vec<u8>) -> Option<()> {
    *steps += 1;
    if depth > ENGINE_WALK_DEPTH || *steps > ENGINE_WALK_STEPS || out.len() > ENGINE_WALK_BYTES {
        return None;
    }
    let (child, fields) = (h.mem.r32(rec), h.mem.r32(rec.checked_add(8)?));
    if !top {
        out.push(b'[');
        out.extend(engine_bytes(h, rec, 24, h.mem.r32(rec.checked_add(20)?))?);
        out.extend(b"]\n{\n");
    }
    let mut f = fields;
    while f != 0 {
        *steps += 1;
        if *steps > ENGINE_WALK_STEPS || out.len() > ENGINE_WALK_BYTES {
            return None;
        }
        let (nl, vl) = (h.mem.r32(f.checked_add(4)?), h.mem.r32(f.checked_add(8)?));
        out.extend(engine_bytes(h, f, 12, nl)?);
        out.push(b'=');
        out.extend(engine_bytes(h, f, nl.checked_add(13)?, vl)?);
        out.extend(b";\n");
        f = h.mem.r32(f);
    }
    let mut k = child;
    while k != 0 {
        engine_text(h, k, false, depth + 1, steps, out)?;
        k = h.mem.r32(k.checked_add(4)?);
    }
    if !top {
        out.extend(b"}\n");
    }
    Some(())
}

fn s_free_conditions<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    free_conditions(c, au32(a, 0));
    Ok(())
}

fn s_delete_conditions<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    delete_conditions(c, au32(a, 0));
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The record: making, freeing, the campaign file.

/// Releases the record's units (and their strings), rules, features and briefing; counts 0, refs null.
fn free_tables<C: AsContextMut<Data = Host>>(c: &mut C, rec: u32) {
    let h = host(c);
    let m = h.mem;
    let units = h.blk(m.r32(rec + L::Mission::units));
    let n = m.r32(rec + L::Mission::unitCount);
    if units != 0 {
        for i in 0..n.min(1 << 20) {
            let u = units + L::MissionUnit::SIZE * i;
            for f in [L::MissionUnit::name, L::MissionUnit::ident, L::MissionUnit::initialMission] {
                let s = m.r32(u + f);
                if s != 0 {
                    let a = host(c).blk(s);
                    sim_free(c, a);
                }
            }
        }
        sim_free(c, units);
    }
    for (r, cnt) in [(L::Mission::rules, L::Mission::ruleCount), (L::Mission::features, L::Mission::featureCount)] {
        let t = host(c).blk(m.r32(rec + r));
        if t != 0 {
            sim_free(c, t);
        }
        m.w32(rec + r, 0);
        m.w32(rec + cnt, 0);
    }
    m.w32(rec + L::Mission::units, 0);
    m.w32(rec + L::Mission::unitCount, 0);
    let b = host(c).blk(m.r32(rec + L::Mission::briefing));
    if b != 0 {
        sim_free(c, b);
    }
    m.w32(rec + L::Mission::briefing, 0);
}

/// Unloads the campaign file of the record.
fn list_unload(h: &mut Host, rec: u32) {
    let root = h.mem.r32(rec + L::Mission::list);
    let fi = (root >> 16) as usize;
    if root != 0 && fi < h.tdf.len() {
        h.tdf[fi] = super::host::TdfEntry { doc: Document::default(), records: vec![Vec::new()] };
    }
    h.mem.fill(rec + L::Mission::list, 12, 0);
}

/// A copy of the campaign file the record holds.
fn list_doc(h: &Host, rec: u32) -> Option<Document> {
    let root = h.mem.r32(rec + L::Mission::list);
    if root == 0 {
        return None;
    }
    h.tdf.get((root >> 16) as usize).map(|e| e.doc.clone())
}

/// Frees the record: the conditions, the tables, the briefing, the map list, the campaign file, the record.
fn free_record<C: AsContextMut<Data = Host>>(c: &mut C) {
    let h = host(c);
    let rec = mrec(h);
    if rec == 0 {
        return;
    }
    let list = h.blk(h.g32(L::Game::list_391ed));
    if list != 0 {
        free_conditions(c, list);
        sim_free(c, list);
        host(c).gw32(L::Game::list_391ed, 0);
    }
    free_tables(c, rec);
    let ml = host(c).mem.r32(rec + L::Mission::mapList);
    if ml != 0 {
        sim_free(c, ml);
    }
    list_unload(host(c), rec);
    sim_free(c, rec);
}

fn s_free_mission<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    free_record(c);
    host(c).gw32(L::Game::net, 0);
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The campaign.

/// The campaign's count: the mission records `MISSION0`, `MISSION1`, ... that exist before the first missing one.
fn campaign_count(h: &Host, rec: u32) -> i32 {
    if h.mem.r8(rec + L::Mission::campaign) == 0 {
        return 0;
    }
    let Some(doc) = list_doc(h, rec) else { return 0 };
    let mut n = 0;
    while doc.root().section(format!("MISSION{n}")).is_some() {
        n += 1;
    }
    n
}

/// The localised `missionname` of mission record `index`, read into `size` bytes with the fallback text; None when the record is missing.
fn mission_record_name(doc: &Document, index: i32, size: usize) -> Option<Vec<u8>> {
    if index < 0 {
        return None;
    }
    let sec = doc.root().section(format!("MISSION{index}"))?;
    Some(lstr(sec, "missionname", size, FALLBACK_NAME).0)
}

fn s_get_campaign_name<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let rec = mrec(h);
    let v = if rec != 0 && h.mem.r8(rec + L::Mission::campaign) != 0 { rec + L::Mission::campaign } else { 0 };
    ret_i32(r, v as i32);
    Ok(())
}

fn s_count_missions<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let rec = mrec(h);
    ret_i32(r, if rec == 0 { 0 } else { campaign_count(h, rec) });
    Ok(())
}

fn s_mission_exists<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let rec = mrec(h);
    ret_i32(r, (rec != 0 && campaign_count(h, rec) > ai32(a, 0)) as i32);
    Ok(())
}

fn s_get_campaign_mission_name<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (index, out, size) = (ai32(a, 0), au32(a, 1), ai32(a, 2));
    let h = host(c);
    let rec = mrec(h);
    let mut res = 0;
    if rec != 0 && size >= 1 && h.mem.r8(rec + L::Mission::campaign) != 0 {
        if let Some(doc) = list_doc(h, rec) {
            if let Some(name) = mission_record_name(&doc, index, size as usize) {
                put_text(&h.mem, out, size as usize, &name);
                res = 1;
            }
        }
    }
    ret_i32(r, res);
    Ok(())
}

fn s_advance_mission<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let rec = mrec(h);
    if rec == 0 {
        ret_i32(r, 0);
        return Ok(());
    }
    let next = (h.mem.r32(rec + L::Mission::missionIndex) as i32).wrapping_add(1);
    if campaign_count(h, rec) > next {
        // the module's `SelectMission` sets `tntChecksum` and `missionIndex` and loads the mission; its result is ignored (Q9)
        call_i(c, Module::Mission, "SelectMission", &[next])?;
        ret_i32(r, 1);
    } else {
        ret_i32(r, 0);
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Simple queries.

fn field_addr<C: AsContextMut<Data = Host>>(c: &mut C, r: &mut [Val], off: u32) -> Result<(), crate::wasm::Error> {
    let rec = mrec(host(c));
    ret_i32(r, if rec == 0 { 0 } else { (rec + off) as i32 });
    Ok(())
}

fn s_get_description<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    field_addr(c, r, L::Mission::description)
}
fn s_get_planet<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    field_addr(c, r, L::Mission::planet)
}
fn s_get_memory<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    field_addr(c, r, L::Mission::memory)
}
fn s_get_num_players<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    field_addr(c, r, L::Mission::numPlayers)
}
fn s_get_translated_name<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    field_addr(c, r, L::Mission::text_b14)
}

fn s_get_briefing<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let rec = mrec(h);
    let v = if rec == 0 { 0 } else { h.blk(h.mem.r32(rec + L::Mission::briefing)) };
    ret_i32(r, v as i32);
    Ok(())
}

fn s_get_terrain_length<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let rec = mrec(h);
    ret_i32(r, if rec == 0 { 0 } else { h.mem.r32(rec + L::Mission::exists) as i32 });
    Ok(())
}

fn s_get_terrain_size_tier<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let rec = mrec(h);
    let e = if rec == 0 { 0 } else { h.mem.r32(rec + L::Mission::exists) as i32 };
    let v = if e < 0x3e6666 {
        16
    } else if e < 0x600000 {
        24
    } else if e < 0x800000 {
        32
    } else if e < 0xa00000 {
        48
    } else if e < 0xc00000 {
        64
    } else {
        128
    };
    ret_i32(r, v);
    Ok(())
}
/// The number of start positions of the loaded mission or map: the rules of type 1.
pub fn start_position_count<C: AsContextMut<Data = Host>>(c: &mut C) -> u32 {
    let h = host(c);
    let rec = mrec(h);
    if rec == 0 {
        return 0;
    }
    let rules = h.blk(h.mem.r32(rec + L::Mission::rules));
    let n = h.mem.r32(rec + L::Mission::ruleCount);
    if rules == 0 {
        return 0;
    }
    (0..n).filter(|i| h.mem.r32(rules + L::MissionRule::SIZE * i + L::MissionRule::type_) == 1).count() as u32
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The checksum.

/// Section 5's checksum K of `b`.
pub fn checksum_k(b: &[u8]) -> u32 {
    let (mut a, mut x, mut cc, mut d) = (0u8, 0u8, 0u8, 0u8);
    for (i, v) in b.iter().enumerate() {
        let i8_ = i as u8;
        a = a.wrapping_add(*v);
        x ^= *v;
        cc = cc.wrapping_add(i8_ ^ *v);
        d ^= i8_.wrapping_add(*v);
    }
    ((d as u32) << 24) | ((cc as u32) << 16) | ((x as u32) << 8) | a as u32
}

fn read_range(h: &Host, name: &[u8], pos: i64, size: i64, total: i64) -> Vec<u8> {
    use files::vfs::ReadAtOutcome;
    // never read past the file, whatever the header says
    let size = size.min((total - pos).max(0));
    if size <= 0 {
        return Vec::new();
    }
    match h.files.as_ref().map(|f| f.read_at(name, pos, size)) {
        Some(ReadAtOutcome::Buffer(b)) => b,
        _ => Vec::new(),
    }
}

fn s_compute_map_checksum<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let rec = mrec(h);
    if rec == 0 {
        ret_i32(r, 0);
        return Ok(());
    }
    let m = h.mem;
    let hc = m.r32(rec + L::Mission::headerChecksum);
    let tnt = m.r32(rec + L::Mission::tntChecksum);
    if tnt != 0 {
        ret_i32(r, (hc ^ tnt) as i32);
        return Ok(());
    }
    let name = name_of(h, rec, 1);
    if name.is_empty() || !file_opens(h, &name) {
        ret_i32(r, 0);
        return Ok(());
    }
    let total = file_length(h, &name) as i64;
    let head = read_range(h, &name, 0, 64, total);
    let w32 = |o: usize| -> u32 { head.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).unwrap_or(0) };
    if head.len() < 64 || w32(0) != 0x2000 {
        ret_i32(r, 0);
        return Ok(());
    }
    let (w, hh, p, n, o) = (w32(4) as i32 as i64, w32(8) as i32 as i64, w32(16) as i64, w32(28) as i32 as i64, w32(32) as i64);
    let plot_size = w * hh * 4;
    let plot = if (0..=i32::MAX as i64).contains(&plot_size) { read_range(h, &name, p, plot_size, total) } else { Vec::new() };
    let feat_size = n * 132;
    let feats = if feat_size > 0 && feat_size <= i32::MAX as i64 { read_range(h, &name, o, feat_size, total) } else { Vec::new() };
    let k = checksum_k(&head) ^ checksum_k(&plot) ^ checksum_k(&feats);
    m.w32(rec + L::Mission::tntChecksum, k);
    ret_i32(r, (hc ^ k) as i32);
    Ok(())
}



// ---------------------------------------------------------------------------------------------------------------------------------
// What the match setup calls.

/// What the mission lacks, for the scenario errors of engine-play.md 4.13.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MissionError {
    /// `no map named "<name>"`
    NoMap,
    /// `no mission named "<name>"`
    NoMission,
    /// `no campaign named "<name>"`
    NoCampaign,
    /// a fatal error of the load (a corrupt file, a full block)
    Fatal(String),
}

impl From<String> for MissionError {
    fn from(s: String) -> MissionError {
        MissionError::Fatal(s)
    }
}

/// The mission part of engine-play.md 4.2 items 3 and 4, through the module's setup slots: the mission type is the game type; for type 1 the campaign
/// `camps/<campaign>.tdf` is loaded and then the mission named `map` of it is selected, `difficulty` choosing the schema; for types 2 and 3 the map
/// named `map` is loaded.
pub fn load_match_mission<C: AsContextMut<Data = Host>>(c: &mut C, game_type: u32, campaign: Option<&[u8]>, map: &[u8], difficulty: u32) -> Result<(), MissionError> {
    if !(1..=3).contains(&game_type) {
        return Err(MissionError::Fatal(format!("game type {game_type} has no mission")));
    }
    let h = host(c);
    h.gw32(L::Game::difficulty, difficulty);
    let fail = |e: crate::wasm::Error| MissionError::Fatal(e.to_string());
    call_void(c, Module::Mission, "SetMissionType", &[game_type as i32]).map_err(fail)?;
    let text = |c: &mut C, t: &[u8]| -> Result<u32, MissionError> {
        let mut v = t.to_vec();
        v.push(0);
        host(c).scratch_put(&v).ok_or_else(|| MissionError::Fatal("no room for a name".to_string()))
    };
    if game_type == 1 {
        let camp = campaign.ok_or(MissionError::NoCampaign)?;
        let at = text(c, camp)?;
        call_void(c, Module::Mission, "LoadCampaign", &[at as i32]).map_err(fail)?;
        let h = host(c);
        let rec = mrec(h);
        // a campaign file that does not load leaves the record with no campaign file name
        if rec == 0 || h.mem.r8(rec + L::Mission::names) == 0 {
            return Err(MissionError::NoCampaign);
        }
        let at = text(c, map)?;
        if call_i(c, Module::Mission, "LoadMissionByName", &[at as i32]).map_err(fail)? == 0 {
            return Err(MissionError::NoMission);
        }
    } else {
        let at = text(c, map)?;
        if call_i(c, Module::Mission, "LoadMissionByName", &[at as i32]).map_err(fail)? == 0 {
            return Err(MissionError::NoMap);
        }
    }
    Ok(())
}

/// Whether the data holds a map of that name (`Maps\<name>.OTA`, or the key of a translation whose text is the name).
pub fn map_exists<C: AsContextMut<Data = Host>>(c: &mut C, name: &[u8]) -> bool {
    let h = host(c);
    let has = |h: &Host, n: &[u8]| matches!(load_file(h, &data_path(b"Maps", n, b"OTA")), Ok(Some(_)));
    has(h, name) || key_of_text(name).is_some_and(|k| has(h, &k))
}

/// The name of the first mission of a campaign (its localised `missionname`): the mission a menu session's `StartMatch` plays under game
/// type 1, whose record names the stored settings' map and not the mission (presentation-frontend.md, 4.B.9).
pub fn first_mission_name<C: AsContextMut<Data = Host>>(c: &mut C, campaign: &[u8]) -> Option<Vec<u8>> {
    let h = host(c);
    if let Some(f) = h.files.as_mut() {
        f.mount();
    }
    let path = named_path(h, b"camps", campaign, b"TDF");
    let Ok(Some(doc)) = load_doc(h, &path) else { return None };
    mission_record_name(&doc, 0, 256)
}

/// The `campaignside` of the `HEADER` of the campaign file `camps\<campaign>.TDF`, as written. Its callers have mounted the files.
pub fn campaign_side<C: AsContextMut<Data = Host>>(c: &mut C, campaign: &[u8]) -> Option<Vec<u8>> {
    let h = host(c);
    let path = named_path(h, b"camps", campaign, b"TDF");
    let Ok(Some(doc)) = load_doc(h, &path) else { return None };
    doc.root().section("HEADER")?.raw_value("campaignside").map(|v| v.to_vec())
}

/// Whether the campaign file `camps\<campaign>.TDF` holds a mission of that name (its localised `missionname`, ignoring case).
pub fn mission_exists<C: AsContextMut<Data = Host>>(c: &mut C, campaign: &[u8], name: &[u8]) -> bool {
    let h = host(c);
    let path = named_path(h, b"camps", campaign, b"TDF");
    let Ok(Some(doc)) = load_doc(h, &path) else { return false };
    (0..).map_while(|i| mission_record_name(&doc, i, 256)).any(|n| n.eq_ignore_ascii_case(name))
}

// ---------------------------------------------------------------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::engine_slots::call_engine_slot;
    use std::path::PathBuf;
    use crate::wasm::Store;

    struct Rig {
        store: Store<Host>,
        dir: PathBuf,
    }

    fn write(dir: &PathBuf, rel: &str, text: &[u8]) {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn rig(tag: &str) -> Rig {
        let dir = std::env::temp_dir().join(format!("mission-test-{}-{}", std::process::id(), tag));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut store = crate::play::machine::test_store();
        {
            let host = host(&mut store);
            host.files = Some(files::vfs::GameFiles::new(&dir));
            host.emit_log = Some(Vec::new());
        }
        set_language(b"");
        set_translations(b"", Vec::new());
        let _ = take_messages();
        Rig { store, dir }
    }

    /// The slots that read the record, on a record written by hand (the module's loads are the module's own).
    #[test]
    fn size_tier_and_checksum_read_the_record() {
        let mut r = rig("ck");
        // a TNT header: 0x2000, w=2, h=1, plot at 64, 1 feature at 72
        let mut tnt = vec![0u8; 64];
        tnt[0..4].copy_from_slice(&0x2000u32.to_le_bytes());
        tnt[4..8].copy_from_slice(&2u32.to_le_bytes());
        tnt[8..12].copy_from_slice(&1u32.to_le_bytes());
        tnt[16..20].copy_from_slice(&64u32.to_le_bytes());
        tnt[28..32].copy_from_slice(&1u32.to_le_bytes());
        tnt[32..36].copy_from_slice(&72u32.to_le_bytes());
        tnt.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        tnt.extend((0..132).map(|i| i as u8));
        write(&r.dir, "maps/m.tnt", &tnt);
        let mut res = [Val::I32(0)];
        call_engine_slot(&mut r.store, Module::Mission, "FreeOtaEnumCacheAndMission", &[], &mut res).unwrap().unwrap();
        let rec = alloc(&mut r.store, L::Mission::SIZE).unwrap();
        let h = host(&mut r.store);
        h.gw32(L::Game::net, h.off(rec));
        h.mem.write(rec + L::Mission::names + 256, b"Maps\\m.TNT\0");
        h.mem.w32(rec + L::Mission::exists, tnt.len() as u32);
        let k = checksum_k(&tnt[..64]) ^ checksum_k(&tnt[64..72]) ^ checksum_k(&tnt[72..204]);
        call_engine_slot(&mut r.store, Module::Mission, "ComputeMapChecksum", &[], &mut res).unwrap().unwrap();
        assert_eq!(res[0].i32(), Some(k as i32));
        assert_eq!(host(&mut r.store).mem.r32(rec + L::Mission::tntChecksum), k);
        for (len, tier) in [(0u32, 16), (0x3e6665, 16), (0x3e6666, 24), (0x600000, 32), (0x800000, 48), (0xa00000, 64), (0xc00000, 128)] {
            host(&mut r.store).mem.w32(rec + L::Mission::exists, len);
            call_engine_slot(&mut r.store, Module::Mission, "GetTerrainSizeTier", &[], &mut res).unwrap().unwrap();
            assert_eq!(res[0].i32(), Some(tier));
        }
    }

    #[test]
    fn conditions_slots() {
        let mut r = rig("cond");
        let mut res = [Val::I32(0)];
        call_engine_slot(&mut r.store, Module::Players, "NewConditions", &[], &mut res).unwrap().unwrap();
        let Val::I32(list) = res[0] else { panic!() };
        let list = list as u32;
        let h = host(&mut r.store);
        assert_eq!(h.mem.r32(list + L::MissionConditions::active), 1);
        assert_eq!(h.mem.r32(list + L::MissionConditions::victoryCount), 0);
        call_engine_slot(&mut r.store, Module::Players, "RegisterConditions", &[Val::I32(list as i32), Val::I32(0)], &mut []).unwrap().unwrap();
        let h = host(&mut r.store);
        assert_eq!(h.mem.r32(list + L::MissionConditions::victoryCount), 1);
        // registering twice adds nothing
        call_engine_slot(&mut r.store, Module::Players, "RegisterConditions", &[Val::I32(list as i32), Val::I32(0)], &mut []).unwrap().unwrap();
        call_engine_slot(&mut r.store, Module::Players, "FreeConditions", &[Val::I32(list as i32)], &mut []).unwrap().unwrap();
        let h = host(&mut r.store);
        assert_eq!(h.mem.r32(list + L::MissionConditions::victoryCount), 0);
        call_engine_slot(&mut r.store, Module::Players, "DeleteConditions", &[Val::I32(list as i32)], &mut []).unwrap().unwrap();
        call_engine_slot(&mut r.store, Module::Players, "DeleteConditions", &[Val::I32(0)], &mut []).unwrap().unwrap();
    }

    // The module's own loads, run through its setup slots.
    const MAP: &[u8] = b"[GlobalHeader]
{
    missionname=Test Valley;
    missiondescription=A small valley.;
    memory=64;
    numplayers=2;
    Planet=Green;
    brief=ARM01;
    narration=ARM01;
    glamour=glam;
    UseOnlyUnits=ARM01;
    mapping=1;
    lineofsight=1;
    nomovie=1;
    minwindspeed=100;
    maxwindspeed=3000;
    gravity=112;
    tidalstrength=2.5;
    killmul=50;
    timemul=0.5;
    waterdamage=7;
    maxunits=300;
    [Schema 0]
    {
        Type=Network 1;
        HumanMetal=1000;
        HumanEnergy=1500;
        ComputerMetal=500;
        ComputerEnergy=700;
        SurfaceMetal=3;
        [specials]
        {
            [special0]
            {
                specialwhat=StartPos1;
                XPos=560;
                ZPos=240;
            }
            [special1]
            {
                specialwhat=StartPos2;
                XPos=3376;
                ZPos=1408;
            }
            [special2]
            {
                specialwhat=Lava;
            }
        }
        [features]
        {
            [feature0]
            {
                Featurename=Tree;
                XPos=10;
                ZPos=20;
            }
            [feature1]
            {
                Featurename=Rock;
                XPos=-1;
                ZPos=5;
            }
        }
    }
    [Schema 1]
    {
        Type=Network 2;
        [specials]
        {
            [s0] { specialwhat=StartPos; XPos=1; ZPos=2; }
            [s1] { specialwhat=startpos; XPos=3; ZPos=4; }
            [s2] { specialwhat=StartPos3; XPos=5; ZPos=6; }
        }
    }
}
";

    fn setup(r: &mut Rig, players: u16) {
        let h = host(&mut r.store);
        h.gw16(L::Game::numPlayers, players);
    }

    #[test]
    fn skirmish_map_load_leaves_the_record() {
        let mut r = rig("skirm");
        write(&r.dir, "maps/The Pass.ota", MAP);
        write(&r.dir, "maps/The Pass.tnt", &[0u8; 100]);
        write(&r.dir, "camps/briefs/ARM01.txt", b"Hello commander");
        write(&r.dir, "ai/default.txt", b"x");
        setup(&mut r, 2);
        load_match_mission(&mut r.store, 2, None, b"The Pass", 1).unwrap();
        let h = host(&mut r.store);
        let rec = mrec(h);
        assert_ne!(rec, 0);
        let m = h.mem;
        assert_eq!(m.r32(rec + L::Mission::type_), 2);
        assert_eq!(m.field_str(rec + L::Mission::missionName, 256), b"The Pass");
        assert_eq!(m.field_str(rec + L::Mission::text_b14, 256), b"The Pass");
        assert_eq!(m.field_str(rec + L::Mission::names + 256, 256), b"Maps\\The Pass.TNT");
        assert_eq!(m.r32(rec + L::Mission::exists), 100);
        assert_eq!(m.field_str(rec + L::Mission::names + 256 * 2, 256), b"camps\\briefs\\ARM01.TXT");
        let b = h.blk(m.r32(rec + L::Mission::briefing));
        assert_eq!(m.cstr(b, 100).unwrap(), b"Hello commander");
        assert_eq!(m.field_str(rec + L::Mission::names + 256 * 3, 256), b"camps\\briefs\\ARM01.WAV");
        assert_eq!(m.field_str(rec + L::Mission::names + 256 * 4, 256), b"");
        assert_eq!(m.field_str(rec + L::Mission::names + 256 * 5, 256), b"\\glam.PCX");
        assert_eq!(m.field_str(rec + L::Mission::names + 256 * 6, 256), b"camps\\useonly\\ARM01.TDF");
        assert_eq!(m.field_str(rec + L::Mission::names + 256 * 7, 256), b"ai\\default.txt");
        assert_eq!(m.field_str(rec + L::Mission::description, 128), b"A small valley.");
        assert_eq!(m.field_str(rec + L::Mission::planet, 128), b"Green");
        assert_eq!(m.field_str(rec + L::Mission::memory, 128), b"64");
        assert_eq!(m.r32(rec + L::Mission::minWindSpeed), 100);
        assert_eq!(m.r32(rec + L::Mission::maxWindSpeed), 3000);
        assert_eq!(m.r32(rec + L::Mission::gravity), 112);
        assert_eq!(m.rf32(rec + L::Mission::tidalStrength), 2.5);
        assert_eq!(m.rf32(rec + L::Mission::killMul), 50.0);
        assert_eq!(m.rf32(rec + L::Mission::timeMul), 0.5);
        assert_eq!(m.r32(rec + L::Mission::waterDamage), 7);
        assert_eq!(m.r32(rec + L::Mission::surfaceMetal), 3);
        assert_eq!(m.rf32(rec + L::Mission::startMetal), 1000.0);
        assert_eq!(m.rf32(rec + L::Mission::startEnergy), 1500.0);
        assert_eq!(m.rf32(rec + L::Mission::startMetal + 4), 500.0);
        assert_eq!(m.rf32(rec + L::Mission::startEnergy + 4), 700.0);
        assert_eq!(m.rf32(rec + L::Mission::startMetal + 8), 0.0);
        assert_eq!(h.g32(L::Game::singleMapping), 1);
        assert_eq!(h.g32(L::Game::singleLOSType), 1);
        assert_eq!(h.g32(L::Game::skip), 1);
        assert_eq!(h.g16(L::Game::maxUnitsSetting), 0, "type 2 does not write maxunits");
        // rules: StartPos1 -> id 0, StartPos2 -> id 1, Lava zeroed
        assert_eq!(m.r32(rec + L::Mission::ruleCount), 3);
        let rules = h.blk(m.r32(rec + L::Mission::rules));
        assert_eq!((m.r32(rules + 4), m.r16(rules + 8), m.r16(rules + 10)), (0, 560, 240));
        assert_eq!((m.r32(rules + 12), m.r32(rules + 16), m.r16(rules + 20)), (1, 1, 3376));
        assert_eq!((m.r32(rules + 24), m.r32(rules + 28)), (0, 0));
        // features
        assert_eq!(m.r32(rec + L::Mission::featureCount), 2);
        let f = h.blk(m.r32(rec + L::Mission::features));
        assert_eq!(m.field_str(f, 128), b"Tree");
        assert_eq!((m.r32(f + 128), m.r32(f + 132)), (10, 20));
        assert_eq!(m.field_str(f + 136, 128), b"");
        assert_eq!(m.r32(f + 136 + 128), u32::MAX);
        // the meteors: no weapon -> DISABLE then PARAMS
        let log = h.emit_log.as_ref().unwrap();
        assert_eq!(log.len(), 2);
        assert_eq!(log[0].1, 65u32.to_le_bytes());
        assert_eq!(log[1].1.len(), 52);
        // conditions: the default pair
        let list = h.blk(h.g32(L::Game::list_391ed));
        assert_ne!(list, 0);
        assert_eq!(m.r32(list + L::MissionConditions::active), 1);
        assert_eq!(m.r32(list + L::MissionConditions::victoryCount), 1);
        assert_eq!(m.r32(list + L::MissionConditions::defeatCount), 1);
        let v = h.blk(m.r32(list));
        assert_eq!(m.r32(v), m.r32(LOAD_BASE + 4 * 34));
        let d = h.blk(m.r32(list + L::MissionConditions::defeat));
        assert_eq!((m.r32(d), m.r32(d + 12)), (m.r32(LOAD_BASE + 24), m.r32(LOAD_BASE + 28)));
        assert_eq!(call_i(&mut r.store, Module::Mission, "CountStartPositions", &[]).unwrap(), 2);
    }

    #[test]
    fn unnumbered_start_positions_count_and_numbered_ones_read_digits() {
        let mut r = rig("sp");
        write(&r.dir, "maps/M.ota", MAP);
        setup(&mut r, 3);
        // 3 players -> Schema 1: StartPos, startpos, StartPos3
        load_match_mission(&mut r.store, 2, None, b"M", 1).unwrap();
        let h = host(&mut r.store);
        let rec = mrec(h);
        let rules = h.blk(h.mem.r32(rec + L::Mission::rules));
        let ids: Vec<u32> = (0..3).map(|i| h.mem.r32(rules + 12 * i + 4)).collect();
        assert_eq!(ids, vec![0, 1, 2]);
        assert_eq!(h.mem.r32(rec + L::Mission::ruleCount), 3);
    }

    const CAMP: &[u8] = b"[MISSION0]
{
    missionname=First Blood;
    missionfile=arm01;
}
[MISSION1]
{
    missionname=Second;
    missionfile=arm02;
}
[MISSION2]
{
    missionname=Third;
}
";

    const MISSION: &[u8] = b"[GlobalHeader]
{
    maxunits=100;
    brief=NOPE;
    [Schema 0]
    {
        Type=Easy;
        HumanMetal=10;
        ComputerMetal=20;
        [units]
        {
            [unit0]
            {
                Unitname=ARMCK;
                Ident=;
                XPos=3808;
                YPos=245;
                ZPos=704;
                Angle=188;
                Player=1;
            }
            [unit1]
            {
                Unitname=CORCK;
                Ident=hero;
                InitialMission=M 10 20;
                Player=2;
                HealthPercentage=50;
                MissionCriticalUnit=1;
                AiIgnore=1;
                InitialGroup=17;
                Angle=-90;
            }
        }
    }
    [Schema 1]
    {
        Type=Medium;
        HumanMetal=11;
    }
    [Schema 2]
    {
        Type=Hard;
        HumanMetal=12;
        MeteorWeapon=METEOR;
        MeteorRadius=100;
        MeteorDensity=1.5;
        MeteorDuration=2;
        MeteorInterval=3;
    }
}
";

    #[test]
    fn campaign_mission_load_and_queries() {
        let mut r = rig("camp");
        write(&r.dir, "camps/Test Camp.tdf", CAMP);
        write(&r.dir, "maps/arm01.ota", MISSION);
        write(&r.dir, "maps/arm02.ota", MISSION);
        setup(&mut r, 2);
        assert_eq!(load_match_mission(&mut r.store, 1, Some(b"Nope"), b"x", 1), Err(MissionError::NoCampaign));
        assert_eq!(load_match_mission(&mut r.store, 1, Some(b"Test Camp"), b"zzz", 1), Err(MissionError::NoMission));
        // Third has no missionfile
        assert_eq!(load_match_mission(&mut r.store, 1, Some(b"Test Camp"), b"Third", 1), Err(MissionError::NoMission));
        // difficulty 2 picks Hard (first), which has the meteor shower
        load_match_mission(&mut r.store, 1, Some(b"Test Camp"), b"SECOND", 2).unwrap();
        let h = host(&mut r.store);
        let rec = mrec(h);
        let m = h.mem;
        assert_eq!(m.r32(rec + L::Mission::missionIndex), 1);
        assert_eq!(m.field_str(rec + L::Mission::missionName, 256), b"Second");
        assert_eq!(m.field_str(rec + L::Mission::campaign, 256), b"Test Camp");
        assert_eq!(m.field_str(rec + L::Mission::names, 256), b"camps\\Test Camp.TDF");
        assert_eq!(m.field_str(rec + L::Mission::names + 256, 256), b"Maps\\arm02.TNT");
        assert_eq!(m.r32(rec + L::Mission::exists), 0);
        assert_eq!(h.g16(L::Game::maxUnitsSetting), 100);
        assert_eq!(m.rf32(rec + L::Mission::startMetal), 12.0);
        let log = h.emit_log.as_ref().unwrap();
        let last = &log[log.len() - 2..];
        assert_eq!(last[0].1, 64u32.to_le_bytes());
        assert_eq!(last[1].1[0..4], 66u32.to_le_bytes());
        assert_eq!(&last[1].1[4..10], b"METEOR");
        assert_eq!(i32::from_le_bytes(last[1].1[36..40].try_into().unwrap()), 100);
        assert_eq!(f32::from_le_bytes(last[1].1[40..44].try_into().unwrap()), 1.5);
        // units of the Hard schema: none
        assert_eq!(m.r32(rec + L::Mission::unitCount), 0);
        // difficulty 0: Easy, with two units
        let h = host(&mut r.store);
        h.gw32(L::Game::difficulty, 0);
        assert_eq!(call_i(&mut r.store, Module::Mission, "SelectMission", &[0]).unwrap(), 1);
        let h = host(&mut r.store);
        let rec = mrec(h);
        let m = h.mem;
        assert_eq!(m.r32(rec + L::Mission::missionIndex), 0);
        assert_eq!(m.rf32(rec + L::Mission::startMetal), 10.0);
        assert_eq!(m.rf32(rec + L::Mission::startMetal + 4), 20.0);
        assert_eq!(m.r32(rec + L::Mission::unitCount), 2);
        let u = h.blk(m.r32(rec + L::Mission::units));
        assert_eq!(m.cstr(h.blk(m.r32(u)), 99).unwrap(), b"ARMCK");
        assert_eq!(m.cstr(h.blk(m.r32(u + 4)), 99).unwrap(), b"");
        assert_eq!(m.r32(u + 8), 0, "no InitialMission key: null");
        assert_eq!(m.r32(u + 12), 3808 << 16);
        assert_eq!(m.r32(u + 16), 245 << 16);
        assert_eq!(m.r32(u + 20), 704 << 16);
        assert_eq!(m.r16(u + 24) as i16, 34224u16 as i16);
        assert_eq!(m.r16(u + 26), 100);
        assert_eq!(m.r8(u + 34), 1);
        assert_eq!(m.r8(u + 35), 0);
        let u1 = u + 36;
        assert_eq!(m.cstr(h.blk(m.r32(u1 + 8)), 99).unwrap(), b"M 10 20");
        assert_eq!(m.r8(u1 + 34), 2);
        assert_eq!(m.r16(u1 + 26), 50);
        assert_eq!(m.r8(u1 + 35), 0x10 | 0x20 | 1);
        assert_eq!(m.r16(u1 + 24) as i16, (-90i32 * 65536 / 360) as i16);
        // SetMissionUnitPosition through the slot
        let pos = h.scratch_put(&[1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0]).unwrap();
        call_void(&mut r.store, Module::Mission, "SetMissionUnitPosition", &[1, pos as i32]).unwrap();
        call_void(&mut r.store, Module::Mission, "SetMissionUnitPosition", &[5, pos as i32]).unwrap();
        let h = host(&mut r.store);
        assert_eq!((h.mem.r32(u1 + 12), h.mem.r32(u1 + 16), h.mem.r32(u1 + 20)), (1, 2, 3));
        assert_eq!(h.mem.r32(u + 12), 3808 << 16);
    }


    #[test]
    fn a_failed_load_leaves_the_record_half_written() {
        let mut r = rig("nomap");
        write(&r.dir, "maps/bad.ota", b"[Other]\n{\n}\n");
        setup(&mut r, 2);
        assert_eq!(load_match_mission(&mut r.store, 3, None, b"nope", 1), Err(MissionError::NoMap));
        assert_eq!(load_match_mission(&mut r.store, 2, None, b"bad", 1), Err(MissionError::NoMap));
        let h = host(&mut r.store);
        let rec = mrec(h);
        assert_eq!(h.mem.r32(rec + L::Mission::gravity), u32::MAX);
        assert_eq!(h.mem.rf32(rec + L::Mission::tidalStrength), -1.0);
    }

    #[test]
    fn the_map_list_takes_the_first_usable_map_and_the_options_give_the_players() {
        let mut r = rig("list");
        write(&r.dir, "maps/b map.ota", MAP);
        write(&r.dir, "maps/A Map.ota", MAP);
        write(&r.dir, "maps/plain.ota", b"[GlobalHeader]\n{\n[Schema 0]\n{\ntype=Easy;\n}\n}\n");
        setup(&mut r, 2);
        call_void(&mut r.store, Module::Mission, "SetMissionType", &[2]).unwrap();
        call_void(&mut r.store, Module::Mission, "RefreshMapList", &[0]).unwrap();
        let h = host(&mut r.store);
        let rec = mrec(h);
        assert_eq!(h.mem.r32(rec + L::Mission::mapCount), 1);
        assert_eq!(h.mem.cstr(h.mem.r32(rec + L::Mission::mapList), 99).unwrap(), b"A Map");
        assert_eq!(h.mem.field_str(rec + L::Mission::missionName, 256), b"A Map");
        // type 2 with the skirmish options: slot 2 is the highest non-open one, so P = 3 and Schema 1 (three start positions) is the best fit
        let opts = sim_alloc(&mut r.store, 320).unwrap();
        let h = host(&mut r.store);
        h.mem.w32(opts + 48, 2);
        h.gw32(L::Game::options, h.off(opts));
        let name = h.scratch_put(b"A Map\0").unwrap();
        assert_eq!(call_i(&mut r.store, Module::Mission, "LoadMissionByName", &[name as i32]).unwrap(), 1);
        let h = host(&mut r.store);
        let rec = mrec(h);
        assert_eq!(h.mem.r32(rec + L::Mission::ruleCount), 3);
        // the exported SelectSchema gives 1 for a file the caller parsed and writes nothing
        let buf = h.scratch_zero(32).unwrap();
        assert_eq!(call_i(&mut r.store, Module::Mission, "SelectSchema", &[2, 0, buf as i32]).unwrap(), 1);
        assert_eq!(host(&mut r.store).mem.r8(buf), 0);
    }
}
