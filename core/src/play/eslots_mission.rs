//! The engine's slots of `mission` (specs/mission.md, sections 4 and 5) and the engine's calls of the conditions
//! object, which the `players` module makes (`NewConditions`, `RegisterConditions`, `DeleteConditions`, `FreeConditions`); and the helpers the match setup calls
//! (`load_match_mission`, `start_position_count`, `map_exists`, `mission_exists`).
//!
//! The record is `Game.net` (a `Ref<Mission>`, block offset); every slot works on it. Texts, tables and the record are allocations of the block.
//! What the kit leaves out is listed in `/work/core/SPEC-QUESTIONS.md` (Q-conditions and Q-mission).
use super::engine_slots::engine_slots;
use super::host::Host;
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
pub(super) fn mrec(h: &Host) -> u32 {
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
// The conditions object: the slots of the `players` module.

/// `players.NewConditions()`: the address of an empty, active conditions object.
fn new_conditions<C: AsContextMut<Data = Host>>(c: &mut C) -> LResult<u32> {
    match call_i(c, Module::Players, "NewConditions", &[]) {
        Ok(0) => Err("players.NewConditions gave no object".into()),
        Ok(a) => Ok(a as u32),
        Err(e) => Err(super::load::werr(c, e)),
    }
}

/// `players.RegisterConditions(conditions, file)` with the mission file's header record `gh`: the module reads the record through the
/// `TdfRecord_*` services, whose record handle (the `TdfFile`'s word at 4, 1 here) the host answers from `gh` itself (the file is the core's own, not the engine module's).
fn register_conditions<C: AsContextMut<Data = Host>>(c: &mut C, list: u32, gh: &Section) -> LResult<()> {
    let h = host(c);
    let file = h.scratch_put(&[0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]).ok_or("the scratch area is full")?;
    h.reg_section = Some(gh.clone());
    let r = call_void(c, Module::Players, "RegisterConditions", &[list as i32, file as i32]);
    let h = host(c);
    h.reg_section = None;
    r.map_err(|e| super::load::werr(c, e))
}

/// `players.FreeConditions(conditions)` and then the object itself: the match-end free of the mission record.
fn free_conditions<C: AsContextMut<Data = Host>>(c: &mut C, list: u32) -> LResult<()> {
    call_void(c, Module::Players, "FreeConditions", &[list as i32]).map_err(|e| super::load::werr(c, e))?;
    sim_free(c, list);
    Ok(())
}

/// `players.DeleteConditions(conditions)`: the last mission's conditions, null at the first load.
fn delete_conditions<C: AsContextMut<Data = Host>>(c: &mut C, list: u32) -> LResult<()> {
    call_void(c, Module::Players, "DeleteConditions", &[list as i32]).map_err(|e| super::load::werr(c, e))
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The record: making, freeing, the campaign file.

/// Releases the record's units (their strings are inside the table's allocation), rules, features and briefing; counts 0, refs null.
fn free_tables<C: AsContextMut<Data = Host>>(c: &mut C, rec: u32) {
    let h = host(c);
    let m = h.mem;
    let units = h.blk(m.r32(rec + L::Mission::units));
    if units != 0 {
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

/// Unloads the campaign file of the record: the engine module frees its records (ABI 8.1, "A file the engine keeps").
fn list_unload<C: AsContextMut<Data = Host>>(c: &mut C, rec: u32) {
    let h = host(c);
    if h.mem.r8(rec + L::Mission::campaign) != 0 {
        let list = rec + L::Mission::list;
        let _ = call_void(c, Module::Engine, "TdfFile_Destruct", &[list as i32]);
    }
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
        let _ = free_conditions(c, list);
        host(c).gw32(L::Game::list_391ed, 0);
    }
    free_tables(c, rec);
    let ml = host(c).mem.r32(rec + L::Mission::mapList);
    if ml != 0 {
        sim_free(c, ml);
    }
    list_unload(c, rec);
    sim_free(c, rec);
}

fn s_free_mission<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    free_record(c);
    host(c).gw32(L::Game::net, 0);
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The campaign.

/// Mission record `index` of the campaign file in the record's `list`, selected with the engine module's parser (whose records the file's words
/// hold between calls, ABI 8.1) and handed, as its address, to `f`. None for a record with no campaign, a negative index and a record that is missing.
fn with_list_record<C: AsContextMut<Data = Host>, R>(c: &mut C, rec: u32, index: i32, f: impl FnOnce(&mut C, u32) -> R) -> Option<R> {
    let h = host(c);
    let list = rec + L::Mission::list;
    if index < 0 || h.mem.r8(rec + L::Mission::campaign) == 0 || h.mem.r32(list) == 0 {
        return None;
    }
    let mark = h.scratch_top;
    // no record is current, so that the select looks in the root
    h.mem.w32(list + 4, 0);
    let name = h.scratch_put(format!("MISSION{index}\0").as_bytes());
    // an engine call that fails (the handle table full, say) ends the run with its error: it is not a missing record
    let found = match name.map(|at| call_i(c, Module::Engine, "TdfFile_SelectRecord", &[list as i32, at as i32])) {
        Some(Ok(v)) => v != 0,
        Some(Err(e)) => {
            host(c).fatal.get_or_insert(e.to_string());
            false
        }
        None => false,
    };
    let r = if found {
        let record = host(c).mem.r32(list + 4);
        Some(f(c, record))
    } else {
        None
    };
    host(c).scratch_top = mark;
    r
}

/// A localised key (the translation table's language prefix first, then the key itself) of a record of the engine module, read into `n` bytes.
fn list_string<C: AsContextMut<Data = Host>>(c: &mut C, record: u32, key: &str, n: usize, def: &[u8]) -> Vec<u8> {
    let p = prefix();
    let mut keys = Vec::new();
    if !p.is_empty() {
        keys.push([p.as_slice(), key.as_bytes()].concat());
    }
    keys.push(key.as_bytes().to_vec());
    let mark = host(c).scratch_top;
    let mut out = None;
    let buffer = host(c).scratch_zero(n as u32);
    let empty = host(c).scratch_put(b"\0");
    if let (Some(buffer), Some(empty)) = (buffer, empty) {
        for k in keys {
            let mut text = k;
            text.push(0);
            let Some(at) = host(c).scratch_put(&text) else { break };
            let args = [record as i32, buffer as i32, at as i32, n as i32, empty as i32];
            let got = call_i(c, Module::Engine, "TdfRecord_GetFieldString", &args).unwrap_or_else(|e| {
                host(c).fatal.get_or_insert(e.to_string());
                0
            });
            if got != 0 {
                out = host(c).mem.cstr(buffer, n);
                break;
            }
        }
    }
    host(c).scratch_top = mark;
    out.unwrap_or_else(|| cut(def, n))
}

/// The campaign's count: the mission records `MISSION0`, `MISSION1`, ... of the campaign file in `list` that exist before the first missing one.
fn campaign_count<C: AsContextMut<Data = Host>>(c: &mut C, rec: u32) -> i32 {
    let mut n = 0;
    while with_list_record(c, rec, n, |_, _| ()).is_some() {
        n += 1;
    }
    n
}

/// The localised `missionname` of mission record `index` of `list`, read into `size` bytes with the fallback text; None when the record is missing.
fn list_mission_name<C: AsContextMut<Data = Host>>(c: &mut C, rec: u32, index: i32, size: usize) -> Option<Vec<u8>> {
    with_list_record(c, rec, index, |c, record| list_string(c, record, "missionname", size, FALLBACK_NAME))
}

/// The localised `missionname` of mission record `index` of a campaign file read by the engine itself.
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
    let n = if rec == 0 { 0 } else { campaign_count(c, rec) };
    ret_i32(r, n);
    Ok(())
}

fn s_mission_exists<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let rec = mrec(h);
    let exists = rec != 0 && with_list_record(c, rec, ai32(a, 0), |_, _| ()).is_some();
    ret_i32(r, exists as i32);
    Ok(())
}

fn s_get_campaign_mission_name<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (index, out, size) = (ai32(a, 0), au32(a, 1), ai32(a, 2));
    let rec = mrec(host(c));
    let mut res = 0;
    if rec != 0 && size >= 1 {
        if let Some(name) = list_mission_name(c, rec, index, size as usize) {
            put_text(&host(c).mem, out, size as usize, &name);
            res = 1;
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
    if with_list_record(c, rec, next, |_, _| ()).is_some() {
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

/// What the mission lacks, for the scenario errors of engine-play.md 4.13. (Test-only: a run's load is the plan's records, `plan::run_records`.)
#[cfg(test)]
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

#[cfg(test)]
impl From<String> for MissionError {
    fn from(s: String) -> MissionError {
        MissionError::Fatal(s)
    }
}

/// The mission part of engine-play.md 4.2 items 3 and 4, through the module's setup slots: the mission type is the game type; for type 1 the campaign
/// `camps/<campaign>.tdf` is loaded and then the mission named `map` of it is selected, `difficulty` choosing the schema; for types 2 and 3 the map
/// named `map` is loaded.
#[cfg(test)]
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
    use crate::play::host::LOAD_BASE;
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

    /// The conditions object is the `players` module's now: the engine's calls of it (`new_conditions`, `free_conditions`, `delete_conditions`).
    #[test]
    fn conditions_calls_reach_the_players_module() {
        let mut r = rig("cond");
        let list = new_conditions(&mut r.store).unwrap();
        let h = host(&mut r.store);
        assert_eq!(h.mem.r32(list + L::MissionConditions::active), 1);
        assert_eq!(h.mem.r32(list + L::MissionConditions::victoryCount), 0);
        free_conditions(&mut r.store, list).unwrap();
        delete_conditions(&mut r.store, 0).unwrap();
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
        campaign_slots(&mut r);
    }

    /// The engine's campaign slots read the file the module left in `list` (ABI 8.1, "A file the engine keeps"), at a later call.
    fn campaign_slots(r: &mut Rig) {
        let mut res = [Val::I32(0)];
        let mut slot = |r: &mut Rig, name: &str, args: &[i32]| {
            let a: Vec<Val> = args.iter().map(|v| Val::I32(*v)).collect();
            call_engine_slot(&mut r.store, Module::Mission, name, &a, &mut res).unwrap().unwrap();
            res[0].i32().unwrap()
        };
        assert_eq!(slot(r, "CountMissions", &[]), 3);
        assert_eq!((slot(r, "MissionExists", &[2]), slot(r, "MissionExists", &[3]), slot(r, "MissionExists", &[-1])), (1, 0, 0));
        let out = host(&mut r.store).scratch_zero(64).unwrap();
        assert_eq!(slot(r, "GetCampaignMissionName", &[1, out as i32, 64]), 1);
        assert_eq!(host(&mut r.store).mem.cstr(out, 64).unwrap(), b"Second");
        assert_eq!(slot(r, "GetCampaignMissionName", &[3, out as i32, 64]), 0);
        // the module left mission 0: its next, 1 and then 2 (whose load fails, it has no missionfile) exist, and 3 doesn't
        assert_eq!(slot(r, "AdvanceMission", &[]), 1);
        assert_eq!(slot(r, "AdvanceMission", &[]), 1);
        let h = host(&mut r.store);
        assert_eq!(h.mem.r32(mrec(h) + L::Mission::missionIndex), 2);
        assert_eq!(slot(r, "AdvanceMission", &[]), 0);
        // the module reads it again in a later call, and the engine's slots after that
        assert_eq!(call_i(&mut r.store, Module::Mission, "SelectMission", &[1]).unwrap(), 1);
        assert_eq!(slot(r, "CountMissions", &[]), 3);
        // freeing the record frees the file with it
        call_engine_slot(&mut r.store, Module::Mission, "FreeOtaEnumCacheAndMission", &[], &mut res).unwrap().unwrap();
        assert_eq!(host(&mut r.store).g32(L::Game::net), 0);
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
        h.gw32(L::Game::options, opts);
        let name = h.scratch_put(b"A Map\0").unwrap();
        assert_eq!(call_i(&mut r.store, Module::Mission, "LoadMissionByName", &[name as i32]).unwrap(), 1);
        let h = host(&mut r.store);
        let rec = mrec(h);
        assert_eq!(h.mem.r32(rec + L::Mission::ruleCount), 3);
        // SelectSchema on a file the caller parsed: the engine module's parser holds it, and the module reads it through the TDF imports
        let (file, buf) = {
            let h = host(&mut r.store);
            let file = h.scratch_zero(12).unwrap();
            let path = h.scratch_put(b"Maps\\A Map.OTA\0").unwrap();
            assert_eq!(call_i(&mut r.store, Module::Engine, "TdfFile_LoadFile", &[file as i32, path as i32]).unwrap(), 1);
            (file, host(&mut r.store).scratch_zero(32).unwrap())
        };
        // type 2, P = 3: Schema 1 (the weighing), whose name is copied; the file's current record is that schema
        assert_eq!(call_i(&mut r.store, Module::Mission, "SelectSchema", &[2, file as i32, buf as i32]).unwrap(), 1);
        let h = host(&mut r.store);
        assert_eq!(h.mem.cstr(buf, 32).unwrap(), b"Schema 1");
        assert_ne!(h.mem.r32(file + 4), 0);
        // the file's words are the engine's records after the call: the engine module's parser takes them
        let key = h.scratch_put(b"type\0").unwrap();
        let rec = h.mem.r32(file + 4);
        let out = h.scratch_zero(32).unwrap();
        let empty = h.scratch_put(b"\0").unwrap();
        let args = [rec as i32, out as i32, key as i32, 32, empty as i32];
        assert_eq!(call_i(&mut r.store, Module::Engine, "TdfRecord_GetFieldString", &args).unwrap(), 1);
        assert_eq!(host(&mut r.store).mem.cstr(out, 32).unwrap(), b"Network 2");
        // type 1 with no `schema` buffer: the first match of the difficulty's names (Easy has none here), then none at all
        host(&mut r.store).gw32(L::Game::difficulty, 0);
        assert_eq!(call_i(&mut r.store, Module::Mission, "SelectSchema", &[1, file as i32, 0]).unwrap(), 0);
        assert_eq!(host(&mut r.store).mem.r32(file + 4), 0);
        // type 3, no buffer: the first `Network` schema
        host(&mut r.store).mem.w32(file + 4, 0);
        assert_eq!(call_i(&mut r.store, Module::Mission, "SelectSchema", &[3, file as i32, 0]).unwrap(), 1);
        assert_ne!(host(&mut r.store).mem.r32(file + 4), 0);
    }
}
