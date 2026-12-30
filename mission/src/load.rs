//! The load of a mission (`specs/mission.md`, section 4, "Loading the mission"), the choice of a schema and the tables a load builds.
use crate::imp;
use crate::mem::*;
use crate::rec::*;
use crate::tdf::*;
use crate::game;

/// The module's working memory of a slot, an allocation of the block that the slot frees before it returns.
pub const WORK: u32 = 1280;
pub const W_PATH: u32 = 0;
pub const W_FILE: u32 = 256;
pub const W_TDF: u32 = 512;
pub const W_PARAMS: u32 = 528;
pub const W_EVENT: u32 = 576;
pub const W_TMP: u32 = 640;
pub const W_FIND: u32 = 896;

const NOT_TDF: &[u8] = b"mission: a file that can't be parsed as TDF text\0";
const NO_HEADER: &[u8] = b"mission: a map file with no GlobalHeader\0";

/// A file read into a buffer of the block and parsed.
pub struct File {
    buf: u32,
    pub doc: Doc,
}

impl File {
    /// Reads the file at the NUL-ended path. `None` when it doesn't load; a file that can't be parsed ends the game.
    pub fn open(path: u32) -> Option<File> {
        let n = imp::file_length(path);
        if n <= 0 {
            return None;
        }
        let buf = imp::alloc(n as u32 + 1);
        if !imp::file_read(path, buf, n) {
            imp::free(buf);
            return None;
        }
        wr8(buf + n as u32, 0);
        let len = cstr_len(buf);
        match Doc::open(buf, len) {
            Some(doc) => Some(File { buf, doc }),
            None => {
                imp::free(buf);
                imp::fatal(NOT_TDF);
                None
            }
        }
    }

    pub fn close(self) {
        imp::free(self.buf);
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The campaign: the file in the record's `list`, read through the TDF imports.

/// Selects mission record `index` of the campaign file in `list` (`specs/mission.md`, "Campaign records"): 0 into the current-record word, so that
/// the select looks in the root, then `MISSION<index>` (`buf`, 24 bytes, holds the name). The handle of the record is then in the word.
pub fn select_mission_record(list: u32, index: i32, buf: u32) -> bool {
    if index < 0 {
        return false;
    }
    wr32(list + 4, 0);
    copy(buf, addr_of(b"MISSION"), 7);
    let mut digits = [0u8; 10];
    let mut n = 0;
    let mut v = index as u32;
    loop {
        digits[n] = b'0' + (v % 10) as u8;
        n += 1;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    let mut k = 0;
    while k < n {
        wr8(buf + 7 + k as u32, digits[n - 1 - k]);
        k += 1;
    }
    wr8(buf + 7 + n as u32, 0);
    imp::tdf_select_text(list, buf)
}

/// The text of a mission record's localised `missionname`: the key's, or the engine's fallback text, read into the 256 bytes at `out`.
pub fn campaign_mission_name(handle: u32, out: u32) {
    fill(out, 256, 0);
    imp::tdf_string(handle, out, b"missionname\0", 256, addr_of(b"Error -- Unnamed Mission\0"));
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The schema.

const EASY_FIRST: [&[u8]; 3] = [b"Easy", b"Medium", b"Hard"];
const MEDIUM_FIRST: [&[u8]; 3] = [b"Medium", b"Easy", b"Hard"];
const HARD_FIRST: [&[u8]; 3] = [b"Hard", b"Medium", b"Easy"];
const NETWORK: [&[u8]; 4] = [b"Network 1", b"Network 2", b"Network 3", b"Network 4"];

/// The address of the skirmish options table, or 0: `Game.options` holds a linear address (ABI 7.1).
fn options_table() -> u32 {
    let v = rd32(game() + G_OPTIONS);
    // A table (10 slots of 24 bytes) that would end outside the memory is a null table.
    let end = v as u64 + 24 * 10;
    let size = core::arch::wasm32::memory_size(0) as u64 * 65536;
    if v == 0 || end > size {
        0
    } else {
        v
    }
}

/// *P*, the players of the match.
pub fn players(ty: i32) -> u32 {
    let g = game();
    let mut p = rd16(g + G_NUM_PLAYERS) as u32;
    if ty == 3 {
        let mut i = 0;
        while i < 10 {
            let v = rd32(g + G_TABLE_2C28 + 4 * i) as i32;
            if v != -1 && v != 0 {
                p = i + 1;
            }
            i += 1;
        }
    } else if ty == 2 {
        let o = options_table();
        if o != 0 {
            let mut i = 0;
            while i < 10 {
                if rd32(o + 24 * i) != 0 {
                    p = i + 1;
                }
                i += 1;
            }
        }
    }
    p
}

/// The number of start positions of a schema: the sub-records of its `specials` whose `specialwhat` starts with `StartPos`.
fn start_positions(doc: &Doc, schema: Span) -> u32 {
    let Some(specials) = doc.record(schema, b"specials") else {
        return 0;
    };
    let mut c = 0;
    let mut it = doc.iter(specials);
    while let Some(item) = it.next() {
        if let Item::Record(_, body) = item {
            let [what] = doc.keys(body, [b"specialwhat"]);
            if what.present() && starts_ic(what.clamp(15), b"StartPos") {
                c += 1;
            }
        }
    }
    c
}

/// The names to look for, in order (`specs/mission.md`, "The schema"); none for a type that reads nothing.
fn schema_names(ty: i32) -> Option<&'static [&'static [u8]]> {
    match ty {
        1 => match rd32(game() + G_DIFFICULTY) as i32 {
            0 => Some(&EASY_FIRST),
            1 => Some(&MEDIUM_FIRST),
            2 => Some(&HARD_FIRST),
            _ => None,
        },
        2 | 3 => Some(&NETWORK),
        _ => None,
    }
}

/// The schema `SelectSchema` chooses for the type in the file, as the body of its record. `weigh` is a given `schema` buffer.
pub fn choose_schema(doc: &Doc, ty: i32, weigh: bool) -> Option<Span> {
    let names = schema_names(ty)?;
    let Some(header) = doc.record(doc.root, b"GlobalHeader") else {
        imp::fatal(NO_HEADER);
        return None;
    };
    let p = if weigh && ty != 1 { players(ty) } else { 0 };
    let mut best = Span::NONE;
    let mut top = 0u32;
    for name in names {
        let mut first = Span::NONE;
        each_schema(doc, header, |schema| {
            let [kind] = doc.keys(schema, [b"type"]);
            if !kind.present() || !eq_ic(kind.clamp(31), name) {
                return false;
            }
            if ty == 1 || !weigh {
                first = schema;
                return true;
            }
            let c = start_positions(doc, schema);
            if c != 0 && (c == p || p == 0 || (c > top && top != p)) {
                best = schema;
                top = c;
            }
            false
        });
        if first.present() {
            return Some(first);
        }
    }
    best.present().then_some(best)
}

/// Writes `Schema <n>` and a NUL at `at` (at most 18 bytes).
fn schema_text(at: u32, n: u64) {
    copy(at, addr_of(b"Schema "), 7);
    let mut digits = [0u8; 20];
    let (mut k, mut v) = (0, n);
    loop {
        digits[k] = b'0' + (v % 10) as u8;
        k += 1;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    let mut i = 0;
    while i < k {
        wr8(at + 7 + i as u32, digits[k - 1 - i]);
        i += 1;
    }
    wr8(at + 7 + k as u32, 0);
}

/// `SelectSchema` on a file the caller parsed (`specs/mission.md`, "On a file the caller parsed"): the same choice, read through the TDF
/// imports, with the file's current record moved by writing 0 or a handle into its current-record word. `out` is the buffer the schema's record
/// name goes to, or 0.
pub fn choose_schema_parsed(ty: i32, parser: u32, out: u32) -> i32 {
    let Some(names) = schema_names(ty) else { return 0 };
    let weigh = out != 0 && ty != 1;
    let p = if weigh { players(ty) } else { 0 };
    let current = parser + 4;
    let mut name = [0u8; 24];
    let mut text = [0u8; 32];
    let (name_at, text_at) = (name.as_mut_ptr() as usize as u32, text.as_mut_ptr() as usize as u32);
    let (mut best, mut top) = (0u32, 0u32);
    for wanted in names {
        let mut n = 0u64;
        loop {
            // each step starts from the root
            wr32(current, 0);
            if !imp::tdf_select_text(parser, addr_of(b"GlobalHeader\0")) {
                imp::fatal(NO_HEADER);
                return 0;
            }
            schema_text(name_at, n);
            if !imp::tdf_select_text(parser, name_at) {
                break;
            }
            n += 1;
            let schema = rd32(current);
            fill(text_at, 32, 0);
            if !imp::tdf_string(schema, text_at, b"type\0", 32, addr_of(b"\0")) || !eq_ic(Span::of_cstr(text_at), wanted) {
                continue;
            }
            if !weigh {
                if out != 0 {
                    schema_text(out, n - 1);
                }
                return 1;
            }
            let mut c = 0;
            wr32(current, schema);
            if imp::tdf_select_text(parser, addr_of(b"specials\0")) {
                let specials = rd32(current);
                let mut i = 0;
                loop {
                    wr32(current, specials);
                    if !imp::tdf_select_at(parser, i) {
                        break;
                    }
                    fill(text_at, 16, 0);
                    if imp::tdf_string(rd32(current), text_at, b"specialwhat\0", 16, addr_of(b"\0")) && starts_ic(Span::of_cstr(text_at), b"StartPos") {
                        c += 1;
                    }
                    i += 1;
                }
            }
            if c != 0 && (c == p || p == 0 || (c > top && top != p)) {
                best = schema;
                top = c;
                schema_text(out, n - 1);
            }
        }
    }
    wr32(current, best);
    (best != 0) as i32
}

/// Calls `f` with the body of `Schema 0`, `Schema 1`, ... in that order, until the first missing one or until `f` returns true.
/// One pass over the header when the records are in order; a record met before its turn waits for a further pass.
fn each_schema(doc: &Doc, header: Span, mut f: impl FnMut(Span) -> bool) {
    let mut m = 0u64;
    loop {
        let mut later = false;
        let mut it = doc.iter(header);
        while let Some(item) = it.next() {
            if let Item::Record(name, body) = item {
                match schema_index(name) {
                    Some(n) if n == m => {
                        if f(body) {
                            return;
                        }
                        m += 1;
                    }
                    Some(n) if n > m => later = true,
                    _ => {}
                }
            }
        }
        if !later {
            return;
        }
    }
}

/// *n* of a record name `Schema <n>` (decimal, no leading zeros).
fn schema_index(name: Span) -> Option<u64> {
    if !starts_ic(name, b"Schema ") || name.len() < 8 {
        return None;
    }
    let digits = Span { s: name.s + 7, e: name.e };
    if digits.len() > 10 || (digits.len() > 1 && digits.byte(0) == b'0') {
        return None;
    }
    let mut v = 0u64;
    let mut i = 0;
    while i < digits.len() {
        let b = digits.byte(i);
        if !b.is_ascii_digit() {
            return None;
        }
        v = v * 10 + (b - b'0') as u64;
        i += 1;
    }
    Some(v)
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The load.

/// What a load holds that it frees on every path.
struct State {
    work: u32,
    tdf_open: bool,
    file: Option<File>,
}

/// Loads the mission of the record: a map by its name for the types 2 and 3, the current mission of the campaign file in `list` for the type 1.
/// 1 when it loads.
pub fn load(rec: u32, name: Span) -> i32 {
    let mut st = State { work: imp::alloc(WORK), tdf_open: false, file: None };
    let r = load_steps(rec, name, &mut st);
    if let Some(f) = st.file.take() {
        f.close();
    }
    if st.tdf_open {
        imp::tdf_close(st.work + W_TDF);
    }
    imp::free(st.work);
    r
}

fn header_checksum(header: Span) -> u32 {
    let l = header.len();
    if l < 3 {
        return 0;
    }
    let (mut a, mut x, mut c, mut d) = (0u8, 0u8, 0u8, 0u8);
    let mut i = 0;
    while i < l - 2 {
        let b = rd8(header.s + i);
        a = a.wrapping_add(b);
        x ^= b;
        c = c.wrapping_add(i as u8 ^ b);
        d ^= (i as u8).wrapping_add(b);
        i += 1;
    }
    (d as u32) << 24 | (c as u32) << 16 | (x as u32) << 8 | a as u32
}

fn float_bits(v: f64) -> u32 {
    (v as f32).to_bits()
}

fn load_steps(rec: u32, name: Span, st: &mut State) -> i32 {
    let g = game();
    let w = st.work;
    let ty = rd32(rec + M_TYPE) as i32;

    imp::conditions_delete(follow_field(g + G_CONDITIONS));
    set_ref(g + G_CONDITIONS, imp::conditions_new());
    wr32(rec + M_SURFACE_METAL, -1i32 as u32);
    wr32(rec + M_MIN_WIND, -1i32 as u32);
    wr32(rec + M_MAX_WIND, -1i32 as u32);
    wr32(rec + M_GRAVITY, -1i32 as u32);
    wr32(rec + M_TIDAL, (-1.0f32).to_bits());
    wr32(rec + M_LAVA, 0);
    wr32(rec + M_NO_SEA_LEVEL, 0);
    fill(rec + M_PLANET, 128, 0);
    fill(rec + M_DESCRIPTION, 128, 0);
    free_ref(rec + M_UNITS);
    free_ref(rec + M_RULES);
    free_ref(rec + M_FEATURES);
    free_ref(rec + M_BRIEFING);
    wr32(rec + M_UNIT_COUNT, 0);
    wr32(rec + M_RULE_COUNT, 0);
    wr32(rec + M_FEATURE_COUNT, 0);

    // The map file.
    let tdf = w + W_TDF;
    let path = w + W_PATH;
    let map_name = match ty {
        1 => {
            if rd8(rec + M_CAMPAIGN) == 0 {
                return 0;
            }
            let list = rec + M_LIST;
            if !select_mission_record(list, rd32(rec + M_INDEX) as i32, w + W_TMP) {
                return 0;
            }
            let handle = rd32(list + 4);
            fill(rec + M_MISSION_NAME, 256, 0);
            imp::tdf_string(handle, rec + M_MISSION_NAME, b"missionname\0", 256, 0);
            fill(w + W_FILE, 256, 0);
            if !imp::tdf_string(handle, w + W_FILE, b"missionfile\0", 256, addr_of(b"\0")) {
                return 0;
            }
            Span::of_cstr(w + W_FILE)
        }
        2 | 3 => name,
        _ => return 0,
    };
    make_path(path, b"Maps", map_name, b"OTA");
    imp::tdf_open(tdf);
    st.tdf_open = true;
    let loads = imp::tdf_load(tdf, path);
    if ty != 1 {
        wr32(rec + M_EXISTS, 0);
        put_text(rec + M_MISSION_NAME, 256, name);
    }
    if !loads {
        return 0;
    }
    if ty != 1 {
        set_name(rec, 1, b"Maps", name, b"TNT");
    }
    st.file = File::open(path);
    let Some(file) = st.file.as_ref() else { return 0 };
    let doc = file.doc;
    let Some(header) = doc.record(doc.root, b"GlobalHeader") else {
        return 0;
    };

    let h = doc.keys(
        header,
        [
            b"maxunits",
            b"brief",
            b"narration",
            b"missionhint",
            b"glamour",
            b"glamoursound",
            b"UseOnlyUnits",
            b"mapping",
            b"lineofsight",
            b"memory",
            b"numplayers",
            b"Planet",
            b"nomovie",
            b"missiondescription",
            b"minwindspeed",
            b"maxwindspeed",
            b"gravity",
            b"lavaworld",
            b"nosealeveltrigger",
            b"waterdoesdamage",
            b"waterdamage",
            b"tidalstrength",
            b"killmul",
            b"timemul",
        ],
    );
    if ty == 1 {
        let v = if h[0].present() { atoi(h[0]) } else { 200 };
        wr16(g + G_MAX_UNITS, v as u16);
        set_name(rec, 1, b"Maps", map_name, b"TNT");
    }
    wr32(rec + M_HEADER_CHECKSUM, header_checksum(header));
    set_name(rec, 2, b"camps\\briefs", h[1].clamp(255), b"TXT");
    let brief = rec + M_NAMES + 256 * 2;
    if rd8(brief) != 0 {
        let size = imp::file_length(brief);
        if size > 0 {
            let buf = imp::alloc(size as u32 + 1);
            if imp::file_read(brief, buf, size) {
                wr8(buf + size as u32, 0);
                set_ref(rec + M_BRIEFING, buf);
            } else {
                imp::free(buf);
            }
        }
    }
    set_name(rec, 3, b"camps\\briefs", h[2].clamp(255), b"WAV");
    set_name(rec, 4, b"camps\\hints", h[3].clamp(255), b"TXT");
    set_name(rec, 5, b"", h[4].clamp(255), b"PCX");
    set_name(rec, 8, b"camps\\briefs", h[5].clamp(255), b"WAV");
    set_name(rec, 6, b"camps\\useonly", h[6].clamp(255), b"TDF");
    wr32(g + G_SINGLE_MAPPING, atoi(h[7]) as u32);
    wr32(g + G_SINGLE_LOS, atoi(h[8]) as u32);
    wr32(g + G_SINGLE_LOS_TYPE, 1);
    wr32(g + G_SINGLE_COMMANDER_DEATH, 0);
    put_key(rec + M_MEMORY, 128, h[9], b"");
    put_key(rec + M_NUM_PLAYERS, 128, h[10], b"");
    put_key(rec + M_PLANET, 128, h[11], b"");
    wr32(g + G_SKIP, atoi(h[12]) as u32);
    put_key(rec + M_DESCRIPTION, 128, h[13], b"No description available");
    wr32(rec + M_MIN_WIND, atoi(h[14]) as u32);
    wr32(rec + M_MAX_WIND, atoi(h[15]) as u32);
    wr32(rec + M_GRAVITY, atoi(h[16]) as u32);
    wr32(rec + M_LAVA, atoi(h[17]) as u32);
    wr32(rec + M_NO_SEA_LEVEL, atoi(h[18]) as u32);
    wr32(rec + M_WATER_DAMAGES, atoi(h[19]) as u32);
    wr32(rec + M_WATER_DAMAGE, atoi(h[20]) as u32);
    imp::tdf_select(tdf, b"GlobalHeader\0");
    imp::conditions_register(follow_field(g + G_CONDITIONS), tdf);
    wr32(rec + M_TIDAL, float_bits(atof(h[21])));
    wr32(rec + M_KILL_MUL, float_bits(atof(h[22])));
    wr32(rec + M_TIME_MUL, float_bits(atof(h[23])));

    // The schema.
    let Some(schema) = choose_schema(&doc, ty, true) else {
        return 0;
    };
    let s = doc.keys(
        schema,
        [
            b"HumanMetal",
            b"HumanEnergy",
            b"ComputerMetal",
            b"ComputerEnergy",
            b"SurfaceMetal",
            b"aiprofile",
            b"MeteorWeapon",
            b"MeteorRadius",
            b"MeteorDensity",
            b"MeteorDuration",
            b"MeteorInterval",
        ],
    );
    wr32(rec + M_START_METAL, (atoi(s[0]) as f32).to_bits());
    wr32(rec + M_START_ENERGY, (atoi(s[1]) as f32).to_bits());
    wr32(rec + M_START_METAL + 4, (atoi(s[2]) as f32).to_bits());
    wr32(rec + M_START_ENERGY + 4, (atoi(s[3]) as f32).to_bits());
    wr32(rec + M_SURFACE_METAL, atoi(s[4]) as u32);
    set_name(rec, 7, b"ai", s[5].clamp(255), b"txt");
    if rd8(rec + M_NAMES + 256 * 7) == 0 {
        set_name(rec, 7, b"ai", Span::of(b"default"), b"txt");
    }

    // The meteor shower.
    let params = w + W_PARAMS;
    fill(params, 48, 0);
    if s[6].present() {
        put_text(params, 32, s[6]);
    }
    if rd8(params) != 0 {
        wr32(params + 32, atoi(s[7]) as u32);
        let density = atof(s[8]) as f32;
        let duration = atof(s[9]) as f32;
        let interval = atof(s[10]) as f32;
        wr32(params + 36, density.to_bits());
        wr32(params + 40, duration.to_bits());
        wr32(params + 44, interval.to_bits());
        if rd32(params + 32) == 0 || density == 0.0 || duration == 0.0 || interval == 0.0 {
            imp::meteor_defaults(params);
        }
        emit(w, 64, params);
    } else {
        emit(w, 65, params);
        imp::meteor_defaults(params);
    }
    emit(w, 66, params);

    // The tables.
    load_units(&doc, schema, rec);
    load_rules(&doc, schema, rec);
    load_features(&doc, schema, rec);
    1
}

/// Publishes a wind_meteors event: the header alone, or with the params for 66.
fn emit(work: u32, kind: u32, params: u32) {
    let event = work + W_EVENT;
    fill(event, 52, 0);
    wr32(event, kind);
    if kind == 66 {
        copy(event + 4, params, 48);
        imp::publish(event, 52);
    } else {
        imp::publish(event, 4);
    }
}

fn load_units(doc: &Doc, schema: Span, rec: u32) {
    let units = doc.record(schema, b"units");
    let mut count = 0u32;
    let mut text = 0u32;
    if let Some(units) = units {
        let mut it = doc.iter(units);
        while let Some(item) = it.next() {
            if let Item::Record(_, body) = item {
                count += 1;
                for v in doc.keys(body, [b"Unitname", b"Ident", b"InitialMission"]) {
                    if v.present() {
                        text += v.clamp(1023).len() + 1;
                    }
                }
            }
        }
    }
    let table = imp::alloc(count * 36 + text);
    set_ref(rec + M_UNITS, table);
    wr32(rec + M_UNIT_COUNT, count);
    let Some(units) = units else { return };
    let mut unit = table;
    let mut at = table + count * 36;
    let mut it = doc.iter(units);
    while let Some(item) = it.next() {
        let Item::Record(_, body) = item else { continue };
        let k = doc.keys(
            body,
            [
                b"Unitname",
                b"Ident",
                b"InitialMission",
                b"XPos",
                b"YPos",
                b"ZPos",
                b"Angle",
                b"Player",
                b"HealthPercentage",
                b"BuildPriority",
                b"CreationCountdown",
                b"MissionCriticalUnit",
                b"AiIgnore",
                b"AiPriorityTarget",
                b"Immunity",
                b"InitialGroup",
            ],
        );
        let mut i = 0;
        while i < 3 {
            if k[i].present() {
                let t = k[i].clamp(1023);
                copy(at, t.s, t.len());
                wr8(at + t.len(), 0);
                set_ref(unit + 4 * i as u32, at);
                at += t.len() + 1;
            }
            i += 1;
        }
        wr32(unit + 12, atoi(k[3]).wrapping_mul(65536) as u32);
        wr32(unit + 16, atoi(k[4]).wrapping_mul(65536) as u32);
        wr32(unit + 20, atoi(k[5]).wrapping_mul(65536) as u32);
        wr16(unit + 24, (atoi(k[6]).wrapping_mul(65536) / 360) as u16);
        let health = if k[8].present() { atoi(k[8]) } else { 100 };
        wr16(unit + 26, health as u16);
        wr32(unit + 28, atoi(k[10]) as u32);
        wr16(unit + 32, atoi(k[9]) as u16);
        let player = atoi(k[7]) as u8;
        wr8(unit + 34, if player == 0 { 1 } else { player });
        let flags = (atoi(k[11]) as u8 & 1) << 4
            | (atoi(k[12]) as u8 & 1) << 5
            | (atoi(k[13]) as u8 & 1) << 6
            | (atoi(k[14]) as u8 & 1) << 7
            | (atoi(k[15]) as u8 & 15);
        wr8(unit + 35, flags);
        unit += 36;
    }
}

fn load_rules(doc: &Doc, schema: Span, rec: u32) {
    let specials = doc.record(schema, b"specials");
    let mut count = 0u32;
    if let Some(sp) = specials {
        let mut it = doc.iter(sp);
        while let Some(item) = it.next() {
            if let Item::Record(..) = item {
                count += 1;
            }
        }
    }
    let table = imp::alloc(count * 12);
    set_ref(rec + M_RULES, table);
    wr32(rec + M_RULE_COUNT, count);
    let Some(sp) = specials else { return };
    let mut rule = table;
    let mut unnumbered = 0i32;
    let mut it = doc.iter(sp);
    while let Some(item) = it.next() {
        let Item::Record(_, body) = item else { continue };
        let [what, x, z] = doc.keys(body, [b"specialwhat", b"XPos", b"ZPos"]);
        let what = what.clamp(255);
        if what.present() && starts_ic(what, b"StartPos") {
            wr32(rule, 1);
            wr16(rule + 8, atoi(x) as u16);
            wr16(rule + 10, atoi(z) as u16);
            let value = if what.len() > 8 && what.byte(8).is_ascii_digit() {
                atoi(Span { s: what.s + 8, e: what.e })
            } else {
                unnumbered += 1;
                unnumbered
            };
            let id = if value > 0 { value - 1 } else { value };
            wr32(rule + 4, id as u32);
        }
        rule += 12;
    }
}

fn load_features(doc: &Doc, schema: Span, rec: u32) {
    let features = doc.record(schema, b"features");
    let mut count = 0u32;
    if let Some(f) = features {
        let mut it = doc.iter(f);
        while let Some(item) = it.next() {
            if let Item::Record(..) = item {
                count += 1;
            }
        }
    }
    let table = imp::alloc(count * 136);
    set_ref(rec + M_FEATURES, table);
    wr32(rec + M_FEATURE_COUNT, count);
    let Some(f) = features else { return };
    let mut feature = table;
    let mut it = doc.iter(f);
    while let Some(item) = it.next() {
        let Item::Record(_, body) = item else { continue };
        let [name, x, z] = doc.keys(body, [b"Featurename", b"XPos", b"ZPos"]);
        let x = if x.present() { atoi(x) } else { -1 };
        let z = if z.present() { atoi(z) } else { -1 };
        put_key(feature, 128, name, b"");
        if x < 0 || z < 0 {
            fill(feature, 128, 0);
        }
        wr32(feature + 128, x as u32);
        wr32(feature + 132, z as u32);
        feature += 136;
    }
}
