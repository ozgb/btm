//! The setup slots (`specs/mission.md`, section 4).
use crate::tdf::{eq_spans_ic, Schemas, Span};
use crate::imp;
use crate::load::*;
use crate::mem::*;
use crate::rec::*;
use crate::game;

/// Frees the record and what it points at, as `SetMissionType` does.
fn free_record(rec: u32) {
    let g = game();
    let list = follow_field(g + G_CONDITIONS);
    if list != 0 {
        imp::conditions_delete(list);
        wr32(g + G_CONDITIONS, 0);
    }
    free_ref(rec + M_UNITS);
    free_ref(rec + M_RULES);
    free_ref(rec + M_FEATURES);
    free_ref(rec + M_BRIEFING);
    let list = rd32(rec + M_MAP_LIST);
    if list != 0 {
        imp::free(list);
    }
    if rd8(rec + M_CAMPAIGN) != 0 {
        imp::tdf_close(rec + M_LIST);
    }
    imp::free(rec);
}

pub fn set_mission_type(ty: i32) {
    let g = game();
    if rd32(g + G_NET) != 0 {
        let old = record();
        if rd32(old + M_TYPE) as i32 == ty {
            return;
        }
        free_record(old);
    }
    let rec = imp::alloc(M_SIZE);
    wr32(rec + M_TYPE, ty as u32);
    set_ref(g + G_NET, rec);
}

pub fn load_campaign(file: u32) {
    let rec = record();
    let work = imp::alloc(WORK);
    let tmp = work + W_TMP;
    put_text(tmp, 256, Span::of_cstr(file));
    // the file of `list` is the engine's: the host keeps its records after the call (ABI 8.1)
    if rd8(rec + M_CAMPAIGN) != 0 {
        imp::tdf_close(rec + M_LIST);
    }
    put_text(rec + M_CAMPAIGN, 256, Span::of_cstr(tmp));
    fill(rec + M_NAMES, 2304, 0);
    wr32(rec + M_EXISTS, 0);
    if rd8(tmp) != 0 {
        set_name(rec, 0, b"camps", Span::of_cstr(rec + M_CAMPAIGN), b"TDF");
        if imp::tdf_load(rec + M_LIST, rec + M_NAMES) {
            wr32(rec + M_TNT_CHECKSUM, 0);
            wr32(rec + M_INDEX, 0);
            load(rec, Span::NONE);
        } else {
            fill(rec + M_CAMPAIGN, 256, 0);
            fill(rec + M_NAMES, 2304, 0);
            wr32(rec + M_EXISTS, 0);
        }
    }
    imp::free(work);
}

pub fn select_mission(index: i32) -> i32 {
    let rec = record();
    wr32(rec + M_TNT_CHECKSUM, 0);
    wr32(rec + M_INDEX, index as u32);
    if !has_campaign(rec) {
        return 0;
    }
    load(rec, Span::NONE)
}

/// Whether the record is of type 1 and holds a campaign: a slot that reads one calls no import on another (`specs/mission.md`, K7).
fn has_campaign(rec: u32) -> bool {
    rd32(rec + M_TYPE) == 1 && rd8(rec + M_CAMPAIGN) != 0
}

/// `LoadMissionByName` on a name that may be in the block's memory.
fn load_by_name(rec: u32, name: Span) -> i32 {
    wr32(rec + M_TNT_CHECKSUM, 0);
    match rd32(rec + M_TYPE) {
        1 => {
            if !has_campaign(rec) {
                return 0;
            }
            let wanted = name.clamp(255);
            let work = imp::alloc(WORK);
            let list = rec + M_LIST;
            let mut found = None;
            let mut i = 0;
            while select_mission_record(list, i, work + W_TMP) {
                campaign_mission_name(rd32(list + 4), work + W_FILE);
                if eq_spans_ic(Span::of_cstr(work + W_FILE), wanted) {
                    found = Some(i);
                    break;
                }
                i += 1;
            }
            imp::free(work);
            match found {
                Some(i) => {
                    wr32(rec + M_INDEX, i as u32);
                    load(rec, Span::NONE)
                }
                None => 0,
            }
        }
        2 | 3 => {
            let r = load(rec, name);
            put_text(rec + M_TEXT_B14, 256, name);
            r
        }
        _ => 0,
    }
}

pub fn load_mission_by_name(name: u32) -> i32 {
    load_by_name(record(), Span::of_cstr(name))
}

const MAPS: &[u8] = b"Maps\\*.ota\0";

/// Whether the map file has a schema for the type 3 choice (one walk of its header). A file with no `GlobalHeader` ends the game.
fn usable_map(doc: &crate::tdf::Doc) -> bool {
    if !doc.header.present() {
        imp::fatal(NO_HEADER);
        return false;
    }
    // The type 3 choice takes a schema whose `type` is `Network <n>`: a header with no such text has none.
    if !doc.header_has(b"network ") {
        return false;
    }
    let table = Schemas::new(doc);
    doc.header_walk([], table);
    let usable = choose_schema(doc, table, 3, false).is_some();
    table.free();
    usable
}

/// The first usable map of the listing: its list name, in the buffer `name`.
fn first_map(work: u32) -> Option<Span> {
    let find = work + W_FIND;
    let path = work + W_PATH;
    let handle = imp::search_first(addr_of(MAPS), find);
    if handle == -1 {
        return None;
    }
    let mut found = None;
    loop {
        let name = Span::of_cstr(find + 20);
        let dots = name.len() <= 2 && (0..name.len()).all(|i| name.byte(i) == b'.');
        if !dots && make_path(path, b"Maps", name, b"OTA") {
            if let Some(f) = File::open(path) {
                let usable = usable_map(&f.doc);
                f.close();
                if usable {
                    found = Some(name);
                    break;
                }
            }
        }
        if !imp::search_next(handle, find) {
            break;
        }
    }
    imp::search_close(handle);
    found
}

pub fn refresh_map_list(multiplayer: i32) {
    let rec = record();
    if rd32(rec + M_MULTI) != 0 && multiplayer == 0 && rd32(rec + M_MAP_LIST) != 0 {
        imp::free(rd32(rec + M_MAP_LIST));
        wr32(rec + M_MAP_LIST, 0);
    }
    if rd32(rec + M_MAP_LIST) == 0 {
        let work = imp::alloc(WORK);
        let found = first_map(work);
        let mut len = 0;
        if let Some(name) = found {
            len = name.len();
            let mut i = len;
            while i > 0 {
                i -= 1;
                if name.byte(i) == b'.' {
                    len = i;
                    break;
                }
            }
        }
        let list = imp::alloc(len + 2);
        if let Some(name) = found {
            copy(list, name.s, len);
        }
        wr32(rec + M_MAP_LIST, list);
        wr32(rec + M_MAP_COUNT, found.is_some() as u32);
        imp::free(work);
    }
    let first = Span::of_cstr(rd32(rec + M_MAP_LIST));
    load_by_name(rec, first);
    wr32(rec + M_MULTI, multiplayer as u32);
}

pub fn set_unit_position(index: i32, pos: u32) {
    let rec = record();
    if pos == 0 || index < 0 || index as u32 >= rd32(rec + M_UNIT_COUNT) {
        return;
    }
    let unit = follow_field(rec + M_UNITS) + 36 * index as u32;
    wr32(unit + 12, rd32(pos));
    wr32(unit + 16, rd32(pos + 4));
    wr32(unit + 20, rd32(pos + 8));
}

/// `SelectSchema` for the `TdfFile` the caller parsed; a null `parser` is outside the contract and gives 0.
pub fn select_schema(ty: i32, parser: u32, schema: u32) -> i32 {
    if parser == 0 {
        return 0;
    }
    choose_schema_parsed(ty, parser, schema)
}
