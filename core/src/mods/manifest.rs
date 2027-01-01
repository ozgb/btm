//! The mod manifest (`specs/mods.md`, section 2, "The mod manifest"): reading and checking it.
use crate::play::scene::{Picture, PictureSize, ShaderAt, ShaderBlend, ShaderPart, READS};
use crate::play::view::tables::{DEFAULT_LIMIT, MAX_LIMIT};
use super::json::{self, Json, JsonError};
use super::{Digest, HOOKS};

#[derive(Clone, Debug, PartialEq)]
pub enum PartKind {
    Data { path: String, synced: bool },
    /// A library isn't run: the mod's scripts get it with `require`.
    Lua { name: String, synced: bool, library: bool },
    /// A WGSL file for the host's renderer (`specs/client-lua.md`, section 4.16), which only the player's own machine uses.
    /// Its part has shapes when a key for them is given; without one, the file says whether it draws any.
    Shader { name: String, part: ShaderPart },
    Module { name: String, replaces: Option<String>, fuel_budget: u32, imports: Vec<String> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub kind: PartKind,
    pub digest: Digest,
    /// The boolean client setting an unsynced part is used with: always when None.
    pub when: Option<String>,
}

impl Part {
    pub fn synced(&self) -> bool {
        !matches!(self.kind, PartKind::Data { synced: false, .. } | PartKind::Lua { synced: false, .. } | PartKind::Shader { .. })
    }

    /// The name of a `lua`, `shader` or `module` part.
    pub fn name(&self) -> Option<&str> {
        match &self.kind {
            PartKind::Lua { name, .. } | PartKind::Shader { name, .. } | PartKind::Module { name, .. } => Some(name),
            PartKind::Data { .. } => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Filter {
    Subjects(Vec<i64>),
    Key(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Handler {
    pub hook: String,
    pub part: String,
    pub export: Option<String>,
    pub filter: Option<Filter>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingKind {
    Bool { default: bool },
    Int { default: i32, min: i32, max: i32 },
    Choice { default: u32, choices: Vec<String> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    pub name: String,
    pub kind: SettingKind,
}

/// An AI that can play a computer player: the name a match text gives it, and what players see.
#[derive(Clone, Debug, PartialEq)]
pub struct Computer {
    pub name: String,
    pub title: String,
    /// what a player that it plays is called in the match, in the place of its side's name
    pub player: Option<String>,
    /// the red, green and blue that a lobby starts its seat with: nothing here uses it
    pub color: Option<[u8; 3]>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Manifest {
    pub name: String,
    pub version: String,
    pub parts: Vec<Part>,
    /// What its shaders draw into beside the world.
    pub pictures: Vec<Picture>,
    pub requires: Vec<(String, i64)>,
    /// The COB value sets the `options` key turns on, and any option key this btm doesn't support.
    pub cob_value_sets: Vec<u32>,
    pub unsupported_option: Option<String>,
    /// The units each player can have (`options.sizes.max_units`) and the pathfinding steps of a tick (`options.search_steps`); 0 when left out.
    pub max_units: u32,
    pub search_steps: u32,
    /// The ticks a dead unit's number stays unused (`options.unit_number_delay`) and whether allies' jammers are left out
    /// (`options.no_allied_jamming`, 0 or 1); 0 when left out.
    pub unit_number_delay: u32,
    pub no_allied_jamming: u32,
    /// 1 when a building may be placed where only the player's own mobile units stand (`options.build_over_own_units`).
    pub build_over_own_units: u32,
    /// 1 when the units of a player get past each other (`options.pass_own_units`).
    pub pass_own_units: u32,
    pub data_keys: Option<(Vec<String>, Vec<String>)>,
    /// The files and directories of the game's own data that the set doesn't see.
    pub hides: Vec<String>,
    pub hooks: Vec<Handler>,
    pub computers: Vec<Computer>,
    /// The settings of scope `synced`: the only ones the set's encoding, the match text and the region hold.
    pub settings: Vec<Setting>,
    /// The settings of scope `client`, which each player picks for itself.
    pub client_settings: Vec<Setting>,
    /// Every setting in declaration order: whether it is a client one, and its place in its list.
    pub setting_order: Vec<(bool, usize)>,
    pub sends: Vec<i32>,
    pub store: u32,
    pub lua_memory: Option<i64>,
    /// The top-level keys the manifest has.
    pub keys: Vec<String>,
}

/// The pathfinding steps of a tick without a mod, and the most a mod may ask for.
const STOCK_SEARCH_STEPS: i64 = 1333;
const MAX_SEARCH_STEPS: i64 = 100_000;
const MAX_UNIT_NUMBER_DELAY: i64 = 18_000;

/// Why a manifest is refused: the mod's name and version when they could be read, and what is wrong.
#[derive(Debug, PartialEq)]
pub struct Bad {
    pub who: Option<(String, String)>,
    pub what: String,
}

/// The manifest's `format`.
pub const FORMAT: i64 = 1;
/// The options a mod may set, each with the least and the largest value it takes.
pub const OPTIONS: [(&str, i64, i64); 7] = [
    ("cob_value_sets", 1, 2),
    ("sizes.max_units", DEFAULT_LIMIT as i64, MAX_LIMIT as i64),
    ("search_steps", STOCK_SEARCH_STEPS, MAX_SEARCH_STEPS),
    ("unit_number_delay", 0, MAX_UNIT_NUMBER_DELAY),
    ("no_allied_jamming", 0, 1),
    ("build_over_own_units", 0, 1),
    ("pass_own_units", 0, 1),
];
pub const SUPPORTED: [(&str, i64); 6] = [("layout", 1), ("hooks", 1), ("lua", 1), ("options", 1), ("client_lua", 1), ("shaders", 1)];
/// The AIs a mod may have.
const MAX_COMPUTERS: usize = 16;
/// The hook that has one of them take its turn.
const COMPUTER_TURN: &str = "ComputerTurn";
/// The shader parts a mod may have.
const MAX_SHADERS: usize = 64;
/// The corners of a shader's shapes: a multiple of 3 up to the most.
const CORNERS: i64 = 6;
const MAX_CORNERS: i64 = 36;
/// The pictures a mod may have, the longest side of one with a size of its own, and the levels that this one has.
const MAX_PICTURES: usize = 48;
const MAX_SIDE: i64 = 4096;
const MAX_LEVELS: i64 = 13;
/// What the sides of the view are divided by in a size that goes by it.
const PARTS: [&str; 7] = ["", "/2", "/4", "/8", "/16", "/32", "/64"];
pub const IMPORTS: [&str; 9] = ["Random", "Send", "Outcome", "Self", "FindMod", "Store", "StoreSize", "StoreWrite", "Log"];

fn people_text(s: &str, max: usize) -> bool {
    (1..=max).contains(&s.len()) && s.bytes().all(|b| b >= 0x20 && b != 0x7f)
}

fn ident(s: &str, extra: &[u8]) -> bool {
    (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || extra.contains(&b))
}

/// Whether the path is a file the simulation and the presentation must read alike (`specs/mods.md`, section 2). Each numbers the unit
/// types, sounds, features and model pieces from its own files and they pass each other the numbers, and the simulation takes what
/// the menus and side panels send it without checking that its own files offer it.
fn read_by_both(path: &str) -> bool {
    let p = super::fold(path.as_bytes());
    let panel = |s: &[u8]| !s.contains(&b'/') && (s.ends_with(b"GEN") || s.ends_with(b"DL") || s.last().is_some_and(u8::is_ascii_digit));
    [&b".TDF"[..], b".FBI", b".COB", b".OTA", b".TNT"].iter().any(|e| p.ends_with(e)) || p.strip_prefix(b"GUIS/").and_then(|f| f.strip_suffix(b".GUI")).is_some_and(panel)
}

fn data_path(s: &str) -> bool {
    (1..=255).contains(&s.len())
        && s.bytes().all(|b| (0x20..=0x7e).contains(&b) && !matches!(b, b'\\' | b':' | b'*' | b'?'))
        && s.split('/').all(|c| !c.is_empty() && c != "." && c != ".." && !c.starts_with(' ') && !c.ends_with(' '))
}

fn parse_digest(s: &str) -> Option<Digest> {
    if s.len() != 64 || !s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    super::unhex32(s)
}

/// The fields of an object, checked against the keys it may have.
struct Obj<'a> {
    at: String,
    fields: &'a [(String, Json)],
}

impl<'a> Obj<'a> {
    fn new(at: &str, v: &'a Json, allowed: &[&str]) -> Result<Obj<'a>, String> {
        let Json::Obj(fields) = v else { return Err(format!("{at} is not an object")) };
        if let Some((k, _)) = fields.iter().find(|(k, _)| !allowed.contains(&k.as_str())) {
            return Err(format!("key {} is not a key of {}", join(at, k), if at.is_empty() { "the manifest" } else { at }));
        }
        Ok(Obj { at: at.to_string(), fields })
    }
    fn key(&self, k: &str) -> String {
        join(&self.at, k)
    }
    fn get(&self, k: &str) -> Option<&'a Json> {
        self.fields.iter().find(|(n, _)| n == k).map(|(_, v)| v)
    }
    fn need(&self, k: &str) -> Result<&'a Json, String> {
        self.get(k).ok_or_else(|| format!("key {} is missing", self.key(k)))
    }
    fn str_of(&self, k: &str, v: &'a Json) -> Result<&'a str, String> {
        match v {
            Json::Str(s) => Ok(s),
            _ => Err(format!("key {} is not a string", self.key(k))),
        }
    }
    fn int_of(&self, k: &str, v: &Json, lo: i64, hi: i64) -> Result<i64, String> {
        match v.int() {
            Some(n) if (lo..=hi).contains(&n) => Ok(n),
            _ => Err(format!("key {} is not an integer from {lo} to {hi}", self.key(k))),
        }
    }
    fn arr_of(&self, k: &str, v: &'a Json, max: usize) -> Result<&'a [Json], String> {
        match v {
            Json::Arr(a) if a.len() <= max => Ok(a),
            Json::Arr(_) => Err(format!("key {} has more than {max} entries", self.key(k))),
            _ => Err(format!("key {} is not an array", self.key(k))),
        }
    }
}

fn join(at: &str, k: &str) -> String {
    if at.is_empty() {
        k.to_string()
    } else {
        format!("{at}.{k}")
    }
}

/// Reads and checks a manifest's text: the JSON, every key and its limits (section 2).
pub fn read(bytes: &[u8]) -> Result<Manifest, Bad> {
    let v = match json::parse(bytes) {
        Ok(v) => v,
        Err(JsonError::Syntax) => return Err(Bad { who: None, what: "the manifest is not a JSON text".to_string() }),
        Err(JsonError::Duplicate(k)) => return Err(Bad { who: None, what: format!("key {k} is given twice") }),
    };
    let Json::Obj(_) = &v else { return Err(Bad { who: None, what: "the manifest is not a JSON object".to_string() }) };
    let who = who_of(&v);
    check(&v).map_err(|what| Bad { who, what })
}

fn who_of(v: &Json) -> Option<(String, String)> {
    let Json::Obj(f) = v else { return None };
    let get = |k: &str| f.iter().find(|(n, _)| n == k).and_then(|(_, v)| if let Json::Str(s) = v { Some(s.clone()) } else { None });
    let (n, ver) = (get("name")?, get("version")?);
    (people_text(&n, 64) && people_text(&ver, 32)).then_some((n, ver))
}

pub const TOP: [&str; 17] = ["format", "name", "version", "description", "readme", "parts", "pictures", "requires", "options", "data_keys", "hides", "hooks", "computers", "settings", "sends", "store", "lua_memory"];

/// An option's integer, within the limits OPTIONS gives it.
fn option(o: &Obj, name: &str, v: &Json) -> Result<i64, String> {
    let (_, min, max) = OPTIONS.iter().find(|(n, ..)| *n == name).ok_or_else(|| format!("option {name} is not supported by this btm"))?;
    o.int_of(&format!("options.{name}"), v, *min, *max)
}

fn check(v: &Json) -> Result<Manifest, String> {
    let o = Obj::new("", v, &TOP)?;
    let mut m = Manifest { keys: o.fields.iter().map(|(k, _)| k.clone()).collect(), ..Default::default() };
    if o.need("format")?.int() != Some(FORMAT) {
        return Err("key format is not 1".to_string());
    }
    m.name = o.str_of("name", o.need("name")?)?.to_string();
    if !people_text(&m.name, 64) {
        return Err("key name is not 1 to 64 bytes of text".to_string());
    }
    m.version = o.str_of("version", o.need("version")?)?.to_string();
    if !people_text(&m.version, 32) {
        return Err("key version is not 1 to 32 bytes of text".to_string());
    }
    if let Some(d) = o.get("description") {
        let d = o.str_of("description", d)?;
        if d.chars().count() > 500 || !people_text(d, 2000) {
            return Err("key description is not 1 to 500 characters of text".to_string());
        }
    }
    if let Some(r) = o.get("readme") {
        if !data_path(o.str_of("readme", r)?) {
            return Err("key readme is not a path in the mod's folder".to_string());
        }
    }
    if let Some(p) = o.get("pictures") {
        for (i, x) in o.arr_of("pictures", p, MAX_PICTURES)?.iter().enumerate() {
            let p = picture(&format!("pictures[{i}]"), x)?;
            if m.pictures.iter().any(|e| e.name == p.name) {
                return Err(format!("key pictures[{i}].name repeats the name {}", p.name));
            }
            m.pictures.push(p);
        }
    }
    for (i, p) in o.arr_of("parts", o.need("parts")?, 4096)?.iter().enumerate() {
        m.parts.push(part(&format!("parts[{i}]"), p, &m.pictures)?);
    }
    let mut names: Vec<&str> = Vec::new();
    for (i, p) in m.parts.iter().enumerate() {
        if let Some(n) = p.name() {
            if names.contains(&n) {
                return Err(format!("key parts[{i}].name repeats the name {n}"));
            }
            names.push(n);
        }
    }
    if m.shaders() > MAX_SHADERS {
        return Err(format!("key parts has more than {MAX_SHADERS} shader parts"));
    }
    under_the_fog(&m)?;
    if let Some(r) = o.get("requires") {
        let Json::Obj(fields) = r else { return Err("key requires is not an object".to_string()) };
        for (k, n) in fields {
            m.requires.push((k.clone(), o.int_of(&format!("requires.{k}"), n, 1, i64::MAX)?));
        }
    }
    if let Some(op) = o.get("options") {
        let Json::Obj(fields) = op else { return Err("key options is not an object".to_string()) };
        for (k, val) in fields {
            let path = |inner: &str| format!("{k}.{inner}");
            if !OPTIONS.iter().any(|(n, ..)| n.split('.').next() == Some(k.as_str())) {
                m.unsupported_option.get_or_insert_with(|| k.clone());
                continue;
            }
            match k.as_str() {
                "cob_value_sets" => {
                    for n in o.arr_of("options.cob_value_sets", val, 2)? {
                        m.cob_value_sets.push(option(&o, k, n)? as u32);
                    }
                }
                "sizes" => {
                    let Json::Obj(sizes) = val else { return Err("key options.sizes is not an object".to_string()) };
                    for (inner, n) in sizes {
                        if inner == "max_units" {
                            m.max_units = option(&o, &path(inner), n)? as u32;
                        } else {
                            m.unsupported_option.get_or_insert_with(|| path(inner));
                        }
                    }
                }
                "search_steps" => m.search_steps = option(&o, k, val)? as u32,
                "unit_number_delay" => m.unit_number_delay = option(&o, k, val)? as u32,
                "no_allied_jamming" => m.no_allied_jamming = option(&o, k, val)? as u32,
                "build_over_own_units" => m.build_over_own_units = option(&o, k, val)? as u32,
                "pass_own_units" => m.pass_own_units = option(&o, k, val)? as u32,
                _ => {
                    m.unsupported_option.get_or_insert_with(|| k.clone());
                }
            }
        }
    }
    if let Some(dk) = o.get("data_keys") {
        let d = Obj::new("data_keys", dk, &["unit", "weapon"])?;
        let mut lists = (Vec::new(), Vec::new());
        for (k, list) in [("unit", &mut lists.0), ("weapon", &mut lists.1)] {
            if let Some(a) = d.get(k) {
                for n in d.arr_of(k, a, usize::MAX)? {
                    let s = d.str_of(k, n)?;
                    if !ident(s, &[]) {
                        return Err(format!("key data_keys.{k} has a key name that is not 1 to 64 letters, digits and _"));
                    }
                    list.push(s.to_string());
                }
            }
        }
        m.data_keys = Some(lists);
    }
    if let Some(h) = o.get("hides") {
        for (i, x) in o.arr_of("hides", h, 256)?.iter().enumerate() {
            let p = o.str_of("hides", x)?;
            if !data_path(p) {
                return Err(format!("key hides[{i}] is not a path of the game's namespace"));
            }
            m.hides.push(p.to_string());
        }
    }
    if let Some(h) = o.get("hooks") {
        for (i, x) in o.arr_of("hooks", h, usize::MAX)?.iter().enumerate() {
            m.hooks.push(handler(&format!("hooks[{i}]"), x)?);
        }
    }
    if let Some(c) = o.get("computers") {
        for (i, x) in o.arr_of("computers", c, MAX_COMPUTERS)?.iter().enumerate() {
            let c = computer(&format!("computers[{i}]"), x)?;
            if m.computers.iter().any(|e| e.name == c.name) {
                return Err(format!("key computers[{i}].name repeats the name {}", c.name));
            }
            m.computers.push(c);
        }
        if m.computers.is_empty() {
            return Err("key computers is empty".to_string());
        }
    }
    if let Some(s) = o.get("settings") {
        for (i, x) in o.arr_of("settings", s, 64)?.iter().enumerate() {
            let (s, client) = setting(&format!("settings[{i}]"), x)?;
            if m.settings.iter().chain(&m.client_settings).any(|e| e.name == s.name) {
                return Err(format!("key settings[{i}].name repeats the name {}", s.name));
            }
            m.setting_order.push((client, if client { m.client_settings.len() } else { m.settings.len() }));
            if client {
                m.client_settings.push(s);
            } else {
                m.settings.push(s);
            }
        }
    }
    for (i, p) in m.parts.iter().enumerate() {
        if let Some(w) = &p.when {
            if !m.client_settings.iter().any(|s| s.name == *w && matches!(s.kind, SettingKind::Bool { .. })) {
                return Err(format!("key parts[{i}].when names {w:?}, which is not a bool setting of scope client"));
            }
        }
    }
    if let Some(s) = o.get("sends") {
        for n in o.arr_of("sends", s, 1024)? {
            let k = match n {
                Json::Str(name) => super::hooks::kind_of(name).ok_or_else(|| format!("key sends names {name:?}, which is not a change a mod may send"))? as i32,
                _ => o.int_of("sends", n, 0, i32::MAX as i64)? as i32,
            };
            if m.sends.contains(&k) {
                return Err(match n {
                    Json::Str(name) => format!("key sends repeats the kind {name}"),
                    _ => format!("key sends repeats the kind {k}"),
                });
            }
            m.sends.push(k);
        }
    }
    if let Some(s) = o.get("store") {
        m.store = o.int_of("store", s, 0, 1048576)? as u32;
    }
    if let Some(s) = o.get("lua_memory") {
        m.lua_memory = Some(s.int().ok_or("key lua_memory is not an integer")?);
    }
    Ok(m)
}

/// A picture of the mod's own for its shaders.
fn picture(at: &str, v: &Json) -> Result<Picture, String> {
    let o = Obj::new(at, v, &["name", "size", "format", "keep", "repeat", "levels"])?;
    let name = o.str_of("name", o.need("name")?)?;
    if !ident(name, b"-.") {
        return Err(format!("key {at}.name is not 1 to 64 letters, digits, _, - and ."));
    }
    let size = match o.need("size")? {
        Json::Str(s) => {
            let part = |of: &str| s.strip_prefix(of).and_then(|part| PARTS.iter().position(|p| *p == part)).map(|k| 1 << k);
            part("view").map(PictureSize::View).or(part("world").map(PictureSize::World))
        }
        Json::Arr(sides) => match sides.iter().map(|n| n.int().filter(|n| (1..=MAX_SIDE).contains(n))).collect::<Option<Vec<_>>>().as_deref() {
            Some([w, h]) => Some(PictureSize::Fixed(*w as u32, *h as u32)),
            _ => None,
        },
        _ => None,
    };
    let size = size.ok_or_else(|| format!("key {at}.size is not \"view\" or \"world\", one of these with {} after it, or a width and a height from 1 to {MAX_SIDE}", PARTS[1..].join(", ")))?;
    let wide = match o.get("format").map(|f| o.str_of("format", f)).transpose()? {
        None | Some("colour") => false,
        Some("wide") => true,
        Some(_) => return Err(format!("key {at}.format is not one of colour, wide")),
    };
    let flag = |k: &str| match o.get(k) {
        None => Ok(false),
        Some(Json::Bool(b)) => Ok(*b),
        Some(_) => Err(format!("key {at}.{k} is not true or false")),
    };
    let levels = o.get("levels").map_or(Ok(1), |v| o.int_of("levels", v, 1, MAX_LEVELS))? as u32;
    Ok(Picture { name: name.to_string(), size, wide, keep: flag("keep")?, repeat: flag("repeat")?, levels, made: Default::default() })
}

/// At "world" what the fog's black will cover is still there to be read. So a picture that is drawn there stays there: a shader after the
/// fog, or of a later frame, could show it (`specs/client-lua.md`, section 4.16).
fn under_the_fog(m: &Manifest) -> Result<(), String> {
    let shaders = || m.parts.iter().enumerate().filter_map(|(i, p)| if let PartKind::Shader { part, .. } = &p.kind { Some((i, part)) } else { None });
    for (k, p) in m.pictures.iter().enumerate() {
        if !shaders().any(|(_, s)| s.at == ShaderAt::World && s.into == Some(k as u8)) {
            continue;
        }
        if p.keep {
            return Err(format!("key pictures[{k}].keep is on a picture that a shader at \"world\" draws into, before the fog"));
        }
        if let Some((i, _)) = shaders().find(|(_, s)| s.at != ShaderAt::World && s.reads.contains(&Some(k as u8))) {
            return Err(format!("key parts[{i}].reads names {:?}, which a shader at \"world\" draws into, before the fog: only shaders at \"world\" can read it", p.name));
        }
    }
    Ok(())
}

/// The keys of a shader part that say where it runs, what it draws and which of the mod's pictures it draws into and reads.
fn shader(o: &Obj, pictures: &[Picture]) -> Result<ShaderPart, String> {
    let named = |k: &str, v| -> Result<u8, String> {
        let s = o.str_of(k, v)?;
        pictures.iter().position(|p| p.name == s).map(|i| i as u8).ok_or_else(|| format!("key {} names {s:?}, which is not one of the mod's pictures", o.key(k)))
    };
    let into = o.get("into").map(|v| named("into", v)).transpose()?;
    let mut reads = [None; READS];
    if let Some(v) = o.get("reads") {
        for (i, v) in o.arr_of("reads", v, READS)?.iter().enumerate() {
            let p = Some(named("reads", v)?);
            if reads.contains(&p) {
                return Err(format!("key {} repeats the name {}", o.key("reads"), o.str_of("reads", v)?));
            }
            reads[i] = p;
        }
    }
    let one_of = |k: &str, names: &[&str]| -> Result<Option<usize>, String> {
        let Some(v) = o.get(k) else { return Ok(None) };
        let s = o.str_of(k, v)?;
        names.iter().position(|n| *n == s).map(Some).ok_or_else(|| format!("key {} is not one of {}", o.key(k), names.join(", ")))
    };
    let at = one_of("at", &["ground", "world", "end"])?.map_or(ShaderAt::End, |i| [ShaderAt::Ground, ShaderAt::World, ShaderAt::End][i]);
    let blend = one_of("blend", &["over", "add", "max", "add-max", "set"])?.map(|i| [ShaderBlend::Over, ShaderBlend::Add, ShaderBlend::Max, ShaderBlend::AddMax, ShaderBlend::Set][i]);
    if into.is_none() && blend.is_some_and(|b| matches!(b, ShaderBlend::AddMax | ShaderBlend::Set)) {
        return Err(format!("key {} is one for shapes that are drawn into a picture of the mod's, and the part has no into", o.key("blend")));
    }
    let corners = o.get("corners").map(|v| o.int_of("corners", v, 3, MAX_CORNERS)).transpose()?;
    if corners.is_some_and(|n| n % 3 != 0) {
        return Err(format!("key {} is not a multiple of 3", o.key("corners")));
    }
    let solid = match o.get("solid") {
        None | Some(Json::Bool(false)) => false,
        Some(Json::Bool(true)) if blend.is_some_and(|b| b != ShaderBlend::Over) => return Err(format!("key {} is on shapes that are not blended over", o.key("solid"))),
        Some(Json::Bool(true)) if into.is_some() => return Err(format!("key {} is on a shader that draws into a picture, which has no heights", o.key("solid"))),
        Some(Json::Bool(true)) => true,
        Some(_) => return Err(format!("key {} is not true or false", o.key("solid"))),
    };
    let how = if solid { ShaderBlend::Solid } else { blend.unwrap_or_default() };
    let shapes = (solid || blend.is_some() || corners.is_some()).then_some((corners.unwrap_or(CORNERS) as u32, how));
    Ok(ShaderPart { at, shapes, into, reads })
}

/// `part` with what its file says: whether it draws shapes, when no key does.
pub fn shader_of(part: &ShaderPart, file: &[u8]) -> ShaderPart {
    let shapes = part.shapes.or_else(|| super::wgsl::draws_shapes(file).then_some((CORNERS as u32, ShaderBlend::Over)));
    ShaderPart { shapes, ..*part }
}

fn part(at: &str, v: &Json, pictures: &[Picture]) -> Result<Part, String> {
    let Json::Obj(fields) = v else { return Err(format!("key {at} is not an object")) };
    let kind = match fields.iter().find(|(k, _)| k == "kind").map(|(_, v)| v) {
        Some(Json::Str(k)) => k.as_str(),
        Some(_) => return Err(format!("key {at}.kind is not a string")),
        None => return Err(format!("key {at}.kind is missing")),
    };
    let replaces = fields.iter().any(|(k, _)| k == "replaces");
    let allowed: &[&str] = match (kind, replaces) {
        ("data", _) => &["kind", "digest", "path", "synced", "when"],
        ("lua", _) => &["kind", "digest", "name", "synced", "when", "library"],
        ("shader", _) => &["kind", "digest", "name", "when", "at", "corners", "blend", "solid", "into", "reads"],
        ("module", true) => &["kind", "digest", "name", "replaces"],
        ("module", false) => &["kind", "digest", "name", "fuel_budget", "imports"],
        _ => return Err(format!("key {at}.kind is not data, lua, shader or module")),
    };
    let o = Obj::new(at, v, allowed)?;
    let digest = parse_digest(o.str_of("digest", o.need("digest")?)?).ok_or_else(|| format!("key {at}.digest is not 64 lower-case hexadecimal digits"))?;
    let name = |o: &Obj| -> Result<String, String> {
        let n = o.str_of("name", o.need("name")?)?;
        if ident(n, b"-.") {
            Ok(n.to_string())
        } else {
            Err(format!("key {at}.name is not 1 to 64 letters, digits, _, - and ."))
        }
    };
    let synced = match o.get("synced") {
        None => kind != "shader",
        Some(Json::Bool(b)) => *b,
        Some(_) => return Err(format!("key {at}.synced is not true or false")),
    };
    let library = match o.get("library") {
        None => false,
        Some(Json::Bool(b)) => *b,
        Some(_) => return Err(format!("key {at}.library is not true or false")),
    };
    let when = match o.get("when") {
        None => None,
        Some(_) if library => return Err(format!("key {at}.when is on a library")),
        Some(_) if synced => return Err(format!("key {at}.when is on a synced part")),
        Some(w) => Some(o.str_of("when", w)?.to_string()),
    };
    let kind = match kind {
        "data" => {
            let p = o.str_of("path", o.need("path")?)?;
            if !data_path(p) {
                return Err(format!("key {at}.path is not a path of the game's namespace"));
            }
            if !synced && read_by_both(p) {
                return Err(format!("key {at}.path is a file that the simulation and the presentation must read alike, which can't be unsynced"));
            }
            PartKind::Data { path: p.to_string(), synced }
        }
        "lua" => PartKind::Lua { name: name(&o)?, synced, library },
        "shader" => PartKind::Shader { name: name(&o)?, part: shader(&o, pictures)? },
        _ if replaces => {
            let r = o.str_of("replaces", o.need("replaces")?)?;
            PartKind::Module { name: name(&o)?, replaces: Some(r.to_string()), fuel_budget: 0, imports: Vec::new() }
        }
        _ => {
            let fuel = o.int_of("fuel_budget", o.need("fuel_budget")?, 1, 2147483647)? as u32;
            let mut imports: Vec<String> = Vec::new();
            for n in o.arr_of("imports", o.need("imports")?, usize::MAX)? {
                let s = o.str_of("imports", n)?;
                if !IMPORTS.contains(&s) || imports.iter().any(|e| e == s) {
                    return Err(format!("key {at}.imports names {s:?}, which is not a hooks import a handler module may have once"));
                }
                imports.push(s.to_string());
            }
            PartKind::Module { name: name(&o)?, replaces: None, fuel_budget: fuel, imports }
        }
    };
    Ok(Part { kind, digest, when })
}

fn handler(at: &str, v: &Json) -> Result<Handler, String> {
    let o = Obj::new(at, v, &["hook", "part", "export", "filter"])?;
    let hook = o.str_of("hook", o.need("hook")?)?.to_string();
    let part = o.str_of("part", o.need("part")?)?.to_string();
    let export = match o.get("export") {
        None => None,
        Some(e) => {
            let s = o.str_of("export", e)?;
            if !ident(s, &[]) {
                return Err(format!("key {at}.export is not 1 to 64 letters, digits and _"));
            }
            Some(s.to_string())
        }
    };
    let filter = match o.get("filter") {
        None => None,
        Some(f) => {
            let fo = Obj::new(&format!("{at}.filter"), f, &["subjects", "key"])?;
            match (fo.get("subjects"), fo.get("key")) {
                (Some(s), None) => {
                    let mut v = Vec::new();
                    for n in fo.arr_of("subjects", s, 4096)? {
                        v.push(n.int().ok_or_else(|| format!("key {at}.filter.subjects holds a value that is not an integer"))?);
                    }
                    Some(Filter::Subjects(v))
                }
                (None, Some(k)) => {
                    let s = fo.str_of("key", k)?;
                    if !ident(s, &[]) {
                        return Err(format!("key {at}.filter.key is not 1 to 64 letters, digits and _"));
                    }
                    Some(Filter::Key(s.to_string()))
                }
                _ => return Err(format!("key {at}.filter has not exactly one of subjects and key")),
            }
        }
    };
    Ok(Handler { hook, part, export, filter })
}

fn computer(at: &str, v: &Json) -> Result<Computer, String> {
    let o = Obj::new(at, v, &["name", "title", "player", "color"])?;
    let name = o.str_of("name", o.need("name")?)?;
    if !(1..=32).contains(&name.len()) || !name.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-')) {
        return Err(format!("key {at}.name is not 1 to 32 of a to z, 0 to 9, _ and -"));
    }
    let title = o.str_of("title", o.need("title")?)?;
    if !(1..=64).contains(&title.len()) || !title.bytes().all(|b| (0x20..=0x7e).contains(&b)) {
        return Err(format!("key {at}.title is not a text of 1 to 64 bytes from 0x20 to 0x7e"));
    }
    let player = o.get("player").map(|p| o.str_of("player", p)).transpose()?;
    if player.is_some_and(|p| !(1..=20).contains(&p.len()) || !p.bytes().all(|b| (0x20..=0x7e).contains(&b)) || p.trim() != p) {
        return Err(format!("key {at}.player is not a name of 1 to 20 bytes from 0x20 to 0x7e with no space at its ends"));
    }
    let color = match o.get("color").map(|c| o.str_of("color", c)).transpose()? {
        Some(c) => Some(hex_color(c).ok_or_else(|| format!("key {at}.color is not six hex digits, such as D4FF1E"))?),
        None => None,
    };
    Ok(Computer { name: name.to_string(), title: title.to_string(), player: player.map(str::to_string), color })
}

fn hex_color(t: &str) -> Option<[u8; 3]> {
    if t.len() != 6 || !t.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let n = u32::from_str_radix(t, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

/// A setting, and whether its scope is `client`.
fn setting(at: &str, v: &Json) -> Result<(Setting, bool), String> {
    let Json::Obj(fields) = v else { return Err(format!("key {at} is not an object")) };
    let ty = match fields.iter().find(|(k, _)| k == "type").map(|(_, v)| v) {
        Some(Json::Str(t)) => t.clone(),
        Some(_) => return Err(format!("key {at}.type is not a string")),
        None => return Err(format!("key {at}.type is missing")),
    };
    let allowed: &[&str] = match ty.as_str() {
        "bool" => &["name", "type", "default", "scope"],
        "int" => &["name", "type", "default", "scope", "min", "max"],
        "choice" => &["name", "type", "default", "scope", "choices"],
        _ => return Err(format!("key {at}.type is not bool, int or choice")),
    };
    let o = Obj::new(at, v, allowed)?;
    let name = o.str_of("name", o.need("name")?)?;
    if !ident(name, &[]) {
        return Err(format!("key {at}.name is not 1 to 64 letters, digits and _"));
    }
    let client = match o.get("scope") {
        None => false,
        Some(Json::Str(s)) if s == "synced" => false,
        Some(Json::Str(s)) if s == "client" => true,
        Some(_) => return Err(format!("key {at}.scope is not synced or client")),
    };
    let d = o.need("default")?;
    let kind = match ty.as_str() {
        "bool" => match d {
            Json::Bool(b) => SettingKind::Bool { default: *b },
            _ => return Err(format!("key {at}.default is not true or false")),
        },
        "int" => {
            let (lo, hi) = (i32::MIN as i64, i32::MAX as i64);
            let min = o.int_of("min", o.need("min")?, lo, hi)?;
            let max = o.int_of("max", o.need("max")?, lo, hi)?;
            if min > max {
                return Err(format!("key {at}.min is above max"));
            }
            let default = o.int_of("default", d, min, max)?;
            SettingKind::Int { default: default as i32, min: min as i32, max: max as i32 }
        }
        _ => {
            let mut choices: Vec<String> = Vec::new();
            let list = o.arr_of("choices", o.need("choices")?, 64)?;
            if list.is_empty() {
                return Err(format!("key {at}.choices is empty"));
            }
            for c in list {
                let s = o.str_of("choices", c)?;
                if !(1..=64).contains(&s.len()) || !s.bytes().all(|b| (0x20..=0x7e).contains(&b)) || s.ends_with(' ') || choices.iter().any(|e| e == s) {
                    return Err(format!("key {at}.choices holds {s:?}, which is not a distinct text of 1 to 64 bytes from 0x20 to 0x7e that doesn't end with a space"));
                }
                choices.push(s.to_string());
            }
            let ds = o.str_of("default", d)?;
            let default = choices.iter().position(|c| c == ds).ok_or_else(|| format!("key {at}.default is not one of choices"))? as u32;
            SettingKind::Choice { default, choices }
        }
    };
    Ok((Setting { name: name.to_string(), kind }, client))
}

impl Manifest {
    pub fn has_synced_lua(&self) -> bool {
        self.parts.iter().any(|p| matches!(p.kind, PartKind::Lua { synced: true, .. }))
    }

    fn shaders(&self) -> usize {
        self.parts.iter().filter(|p| matches!(p.kind, PartKind::Shader { .. })).count()
    }

    /// A mod a player may load as its own (section 4.16): at least one part, only unsynced parts, only settings of scope
    /// `client`, and none of the keys a synced part uses.
    pub fn is_client_mod(&self) -> bool {
        !self.parts.is_empty()
            && self.parts.iter().all(|p| !p.synced())
            && self.settings.is_empty()
            && !self.keys.iter().any(|k| ["hooks", "computers", "sends", "store", "lua_memory", "options", "data_keys", "hides"].contains(&k.as_str()))
    }

    /// The bytes of the mod's Lua arena: 0 without a synced part.
    pub fn arena_size(&self) -> u32 {
        if !self.has_synced_lua() {
            return 0;
        }
        self.lua_memory.unwrap_or(4194304) as u32
    }

    /// The checks of `requires`: the first key this btm doesn't support, as the refusal's text after the mod's label.
    pub fn check_requires(&self) -> Result<(), String> {
        for (k, n) in &self.requires {
            match SUPPORTED.iter().find(|(s, _)| s == k) {
                Some((_, have)) if have == n => {}
                Some((_, have)) => return Err(format!("needs {k} version {n}; this btm has {k} version {have}")),
                None => return Err(format!("needs {k} version {n}; this btm has no {k}")),
            }
        }
        if self.shaders() > 0 && !self.requires.iter().any(|(k, _)| k == "shaders") {
            return Err("has a shader part, and its requires doesn't name the shaders version".to_string());
        }
        Ok(())
    }

    /// The checks of section 4.3, step 1, after the parts' files: options, hooks, settings, sends, store and `lua_memory`.
    pub fn check_rest(&self) -> Result<(), String> {
        let mut folded = std::collections::HashSet::new();
        for p in &self.parts {
            if let PartKind::Data { path, synced } = &p.kind {
                if !folded.insert((super::fold(path.as_bytes()), *synced)) {
                    return Err(format!("has two data parts at the path {path}"));
                }
            }
        }
        // A player without the unsynced part would have neither the game's file nor the mod's.
        for (path, _) in folded.iter().filter(|(p, synced)| !synced && !folded.contains(&(p.clone(), true))) {
            let hides = |h: &&String| path.strip_prefix(&super::fold(h.as_bytes())[..]).is_some_and(|rest| rest.first().is_none_or(|b| *b == b'/'));
            if let Some(h) = self.hides.iter().find(hides) {
                return Err(format!("hides {h}, where it has an unsynced part"));
            }
        }
        if let Some(k) = &self.unsupported_option {
            return Err(format!("option {k} is not supported by this btm"));
        }
        for h in &self.hooks {
            let Some(&(_, _, range, keyed)) = HOOKS.iter().find(|(n, ..)| *n == h.hook) else {
                return Err(format!("hook {} is not in the catalogue", h.hook));
            };
            let part = self.parts.iter().find(|p| p.name() == Some(h.part.as_str()));
            match part.map(|p| &p.kind) {
                Some(PartKind::Lua { library: true, .. }) => return Err(format!("hook {}: part {} is a library", h.hook, h.part)),
                Some(PartKind::Lua { synced: true, .. }) => {
                    if h.export.is_some() {
                        return Err(format!("hook {}: a Lua handler has an export", h.hook));
                    }
                    if h.filter.is_some() {
                        return Err(format!("hook {}: a Lua handler has a filter", h.hook));
                    }
                }
                Some(PartKind::Lua { synced: false, .. }) => return Err(format!("hook {}: part {} is unsynced", h.hook, h.part)),
                Some(PartKind::Module { replaces: None, .. }) => {
                    if h.export.is_none() {
                        return Err(format!("hook {}: a module handler has no export", h.hook));
                    }
                    match &h.filter {
                        Some(Filter::Subjects(s)) if s.iter().any(|x| *x < 0 || *x >= range as i64) => {
                            return Err(format!("hook {}: the filter lists a subject outside 0 to {}", h.hook, range - 1));
                        }
                        Some(Filter::Key(_)) if !keyed => return Err(format!("hook {}: the filter gives a key, and the hook's subject has no custom keys", h.hook)),
                        _ => {}
                    }
                }
                _ => return Err(format!("hook {}: the mod has no handler part {}", h.hook, h.part)),
            }
        }
        match (self.computers.is_empty(), self.hooks.iter().any(|h| h.hook == COMPUTER_TURN)) {
            (false, false) => return Err(format!("key computers is given, and the mod has no handler of {COMPUTER_TURN}")),
            (true, true) => return Err(format!("hook {COMPUTER_TURN}: the manifest has no computers")),
            _ => {}
        }
        if let Some(n) = self.lua_memory {
            if !self.has_synced_lua() {
                return Err("key lua_memory is given and the mod has no synced lua part".to_string());
            }
            if !(1048576..=67108864).contains(&n) || n % 65536 != 0 {
                return Err("key lua_memory is not a multiple of 65536 from 1048576 to 67108864".to_string());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const D: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    fn ok(t: &str) -> Manifest {
        read(t.as_bytes()).unwrap_or_else(|b| panic!("{t}: {}", b.what))
    }

    fn bad(t: &str) -> String {
        read(t.as_bytes()).err().unwrap_or_else(|| panic!("{t} was read")).what
    }

    #[test]
    fn a_mod_sets_the_number_delay_and_allied_jamming_in_their_ranges() {
        let of = |o: &str| read(format!(r#"{{"format": 1, "name": "x", "version": "1", "parts": [], "options": {o}}}"#).as_bytes());
        let m = of("{}").unwrap();
        assert_eq!((m.unit_number_delay, m.no_allied_jamming), (0, 0));
        // the example of docs/modding.md, "Rules in the manifest"
        assert!(include_str!("../../../docs/modding.md").contains(r#""options": {"unit_number_delay": 150, "no_allied_jamming": 1}"#));
        let m = of(r#"{"unit_number_delay": 150, "no_allied_jamming": 1}"#).unwrap();
        assert_eq!((m.unit_number_delay, m.no_allied_jamming), (150, 1));
        let m = of(r#"{"unit_number_delay": 18000, "no_allied_jamming": 1}"#).unwrap();
        assert_eq!((m.unit_number_delay, m.no_allied_jamming), (18000, 1));
        for bad in [r#"{"unit_number_delay": -1}"#, r#"{"unit_number_delay": 18001}"#, r#"{"no_allied_jamming": 2}"#, r#"{"no_allied_jamming": true}"#] {
            assert!(of(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_mod_sets_the_unit_limit_and_the_search_steps_in_their_ranges() {
        let of = |o: &str| read(format!(r#"{{"format": 1, "name": "x", "version": "1", "parts": [], "options": {o}}}"#).as_bytes());
        let m = of("{}").unwrap();
        assert_eq!((m.max_units, m.search_steps), (0, 0));
        let m = of(r#"{"sizes": {"max_units": 6553}, "search_steps": 6665}"#).unwrap();
        assert_eq!((m.max_units, m.search_steps), (6553, 6665));
        assert!(m.check_rest().is_ok());
        let m = read(include_bytes!("../../../mods/right-of-way/mod.json")).unwrap();
        assert_eq!((m.pass_own_units, m.build_over_own_units), (1, 0));
        assert!(m.check_rest().is_ok());
        for bad in [r#"{"sizes": {"max_units": 249}}"#, r#"{"sizes": {"max_units": 6554}}"#, r#"{"sizes": 1500}"#, r#"{"search_steps": 1332}"#, r#"{"search_steps": 100001}"#, r#"{"build_over_own_units": 2}"#, r#"{"build_over_own_units": true}"#, r#"{"pass_own_units": 2}"#, r#"{"pass_own_units": true}"#] {
            assert!(of(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_mods_computers_and_its_handler_need_each_other() {
        let of = |more: &str| {
            let t = format!(r#"{{"format": 1, "name": "x", "version": "1", "requires": {{"hooks": 1, "lua": 1}}, "parts": [{{"kind": "lua", "digest": "{D}", "name": "main.lua"}}]{more}}}"#);
            read(t.as_bytes()).map_err(|b| b.what).and_then(|m| m.check_rest().map(|()| m.computers))
        };
        const HANDLER: &str = r#", "hooks": [{"hook": "ComputerTurn", "part": "main.lua"}]"#;
        let list = |list: &str| of(&format!(r#"{HANDLER}, "computers": {list}"#));
        let name = "a_-0".repeat(8);
        let title = "~ ".repeat(32);
        assert_eq!(list(&format!(r#"[{{"name": "{name}", "title": "{title}"}}]"#)), Ok(vec![Computer { name, title, player: None, color: None }]));
        let named = list(r#"[{"name": "a", "title": "A", "player": "Dan", "color": "4a147F"}]"#).unwrap();
        assert_eq!((named[0].player.as_deref(), named[0].color), (Some("Dan"), Some([0x4a, 0x14, 0x7f])));
        let many = |n: usize| format!("[{}]", (0..n).map(|i| format!(r#"{{"name": "a{i}", "title": "A"}}"#)).collect::<Vec<_>>().join(", "));
        assert_eq!(list(&many(16)).unwrap().len(), 16);
        for bad in [many(0), many(17), r#"{"name": "a", "title": "A"}"#.into(), r#"[{"name": "a", "title": "A"}, {"name": "a", "title": "B"}]"#.into(), format!(r#"[{{"name": "{}", "title": "A"}}]"#, "a".repeat(33)), format!(r#"[{{"name": "a", "title": "{}"}}]"#, "A".repeat(65))] {
            assert!(list(&bad).unwrap_err().contains("computers"), "{bad}");
        }
        for bad in [r#""name": "", "title": "A""#, r#""name": "A", "title": "A""#, r#""name": "a b", "title": "A""#, r#""name": "a""#, r#""title": "A""#, r#""name": "a", "title": """#, r#""name": "a", "title": "é""#, r#""name": "a", "title": "A", "level": 1"#, r#""name": "a", "title": "A", "player": """#, r#""name": "a", "title": "A", "player": " Dan""#, r#""name": "a", "title": "A", "player": "Dän""#, r#""name": "a", "title": "A", "player": "123456789012345678901""#, r#""name": "a", "title": "A", "player": 1"#, r#""name": "a", "title": "A", "color": "4a14""#, r#""name": "a", "title": "A", "color": "+4a147""#, r#""name": "a", "title": "A", "color": 5"#] {
            assert!(list(&format!("[{{{bad}}}]")).unwrap_err().contains("computers[0]"), "{bad}");
        }
        assert_eq!(of(HANDLER).unwrap_err(), "hook ComputerTurn: the manifest has no computers");
        assert_eq!(of(&format!(r#", "computers": {}"#, many(1))).unwrap_err(), "key computers is given, and the mod has no handler of ComputerTurn");
    }

    #[test]
    fn a_whole_manifest_reads() {
        let t = format!(
            r#"{{"format": 1, "name": "TADR keys", "version": "0.1",
            "parts": [{{"kind": "data", "digest": "{D}", "path": "units/ARMX.FBI"}},
                      {{"kind": "lua", "digest": "{D}", "name": "main.lua"}},
                      {{"kind": "lua", "digest": "{D}", "name": "ui.lua", "synced": false}},
                      {{"kind": "module", "digest": "{D}", "name": "guard", "fuel_budget": 100000, "imports": ["Random", "Send"]}},
                      {{"kind": "module", "digest": "{D}", "name": "t2", "replaces": "targeting"}}],
            "requires": {{"hooks": 1, "lua": 1}},
            "options": {{"cob_value_sets": [1, 2]}},
            "data_keys": {{"unit": ["mod_armor"], "weapon": []}},
            "hooks": [{{"hook": "CanTarget", "part": "guard", "export": "can_target", "filter": {{"subjects": [16]}}}},
                      {{"hook": "UnitCreated", "part": "main.lua"}}],
            "settings": [{{"name": "range_bonus", "type": "int", "default": 0, "min": 0, "max": 100}},
                         {{"name": "on", "type": "bool", "default": true}},
                         {{"name": "mode", "type": "choice", "default": "b c", "choices": ["a", "b c"]}}],
            "sends": [3, 7], "store": 1000, "lua_memory": 2097152}}"#
        );
        let m = ok(&t);
        assert_eq!(m.parts.len(), 5);
        assert_eq!(m.settings[2].kind, SettingKind::Choice { default: 1, choices: vec!["a".into(), "b c".into()] });
        assert_eq!(m.arena_size(), 2097152);
        assert!(m.check_requires().is_ok());
        assert!(m.check_rest().is_ok());
        assert!(!m.is_client_mod());
    }

    #[test]
    fn unknown_duplicate_and_missing_keys_are_refused() {
        let base = |extra: &str| format!(r#"{{"format": 1, "name": "x", "version": "1", "parts": []{extra}}}"#);
        assert_eq!(bad(&base(r#", "colour": 1"#)), "key colour is not a key of the manifest");
        assert_eq!(bad(r#"{"format": 1, "format": 1}"#), "key format is given twice");
        assert_eq!(bad(r#"{"format": 1, "name": "x", "version": "1"}"#), "key parts is missing");
        assert_eq!(bad(&base(r#", "store": 1.0"#)), "key store is not an integer from 0 to 1048576");
        assert_eq!(bad(&base(r#", "store": 1e3"#)), "key store is not an integer from 0 to 1048576");
        assert_eq!(bad(&base(r#", "store": 1048577"#)), "key store is not an integer from 0 to 1048576");
        assert_eq!(bad(r#"{"format": 2, "name": "x", "version": "1", "parts": []}"#), "key format is not 1");
        assert_eq!(bad("[]"), "the manifest is not a JSON object");
        let many: Vec<String> = (0..1025).map(|i| i.to_string()).collect();
        assert_eq!(bad(&base(&format!(r#", "sends": [{}]"#, many.join(",")))), "key sends has more than 1024 entries");
        assert_eq!(ok(&base(&format!(r#", "sends": [{}]"#, many[..1024].join(",")))).sends.len(), 1024);
        assert!(bad(&base(r#", "sends": [-1]"#)).contains("sends"));
        assert_eq!(ok(&base(r#", "sends": ["PLAYERS_SET_STORE", 356, "UNITS_CREATE"]"#)).sends, [197, 356, 395]);
        assert_eq!(bad(&base(r#", "sends": [197, "PLAYERS_SET_STORE"]"#)), "key sends repeats the kind PLAYERS_SET_STORE");
        assert_eq!(bad(&base(r#", "sends": ["PLAYERS_SET_STORE", 197]"#)), "key sends repeats the kind 197");
        for name in ["players_set_store", "UNITS", "", "UNITS_EFFECT_KILL", "PLAYERS_EFFECT_KILL_UNIT", "ORDERS_GROUP_COMMAND"] {
            assert_eq!(bad(&base(&format!(r#", "sends": ["{name}"]"#))), format!("key sends names {name:?}, which is not a change a mod may send"));
        }
        assert!(ok(&base("")).sends.is_empty());
        assert!(bad(&base(r#", "settings": [{"name": "m", "type": "choice", "default": "a", "choices": ["a", "b "]}]"#)).contains("doesn't end with a space"));
        assert!(bad(&base(r#", "settings": [{"name": "a", "type": "bool", "default": true, "min": 0}]"#)).contains("settings[0].min"));
        assert!(bad(&format!(r#"{{"format": 1, "name": "x", "version": "1", "parts": [{{"kind": "module", "digest": "{D}", "name": "m", "replaces": "units", "fuel_budget": 5}}]}}"#)).contains("parts[0].fuel_budget"));
        assert!(bad(&format!(r#"{{"format": 1, "name": "x", "version": "1", "parts": [{{"kind": "module", "digest": "{D}", "name": "m", "fuel_budget": 5, "imports": ["Raise"]}}]}}"#)).contains("imports"));
        assert!(bad(&format!(r#"{{"format": 1, "name": "x", "version": "1", "parts": [{{"kind": "data", "digest": "{D}", "path": "units\\a.fbi"}}]}}"#)).contains("path"));
        let unsynced = |path: &str| format!(r#"{{"format": 1, "name": "x", "version": "1", "parts": [{{"kind": "data", "digest": "{D}", "path": "{path}", "synced": false}}]}}"#);
        for p in ["Units/a.fbi", "guis/ARMCOM1.GUI", "guis/armgen.gui", "guis/CORDL.GUI", "download/a.tdf", "camps/xmas.tdf", "camps/useonly/a.TDF", "gamedata/sidedata.tdf", "gamedata/ALLSOUND.TDF", "features/a/b.tdf", "scripts/armcom.cob", "maps/x.ota", "maps/x.tnt"] {
            assert!(bad(&unsynced(p)).contains("parts[0].path is a file that the simulation"), "{p}");
        }
        for p in ["guis/MAINMENU.GUI", "guis/ARMMAIN.GUI", "camps/briefs/a.txt", "objects3d/armcom.3do", "anims/fx.gaf", "sounds/a1.wav", "bitmaps/a.pcx"] {
            ok(&unsynced(p));
        }
        assert!(bad(&format!(r#"{{"format": 1, "name": "x", "version": "1", "parts": [{{"kind": "data", "digest": "{}", "path": "a"}}]}}"#, D.to_uppercase())).contains("digest"));
    }

    #[test]
    fn the_label_is_known_once_the_name_and_version_are() {
        let b = read(br#"{"format": 1, "name": "TADR keys", "version": "0.1", "parts": 3}"#).unwrap_err();
        assert_eq!(b.who, Some(("TADR keys".into(), "0.1".into())));
        let b = read(br#"{"format": 1, "name": "", "version": "0.1", "parts": []}"#).unwrap_err();
        assert_eq!(b.who, None);
    }

    #[test]
    fn a_description_is_one_line_for_people() {
        let with = |d: &str| format!(r#"{{"format": 1, "name": "x", "version": "1", "description": {d}, "parts": []}}"#);
        ok(&with(&format!("\"{}\"", "é".repeat(500))));
        for d in [format!("\"{}\"", "e".repeat(501)), r#""""#.into(), r#""a\nb""#.into()] {
            assert_eq!(bad(&with(&d)), "key description is not 1 to 500 characters of text", "{d}");
        }
        assert_eq!(bad(&with("1")), "key description is not a string");
        let m = ok(&format!(r#"{{"format": 1, "name": "x", "version": "1", "description": "d", "parts": [{{"kind": "lua", "digest": "{D}", "name": "a", "synced": false}}]}}"#));
        assert!(m.is_client_mod());
    }

    #[test]
    fn a_readme_is_a_path_in_the_mods_folder() {
        let with = |r: &str| format!(r#"{{"format": 1, "name": "x", "version": "1", "readme": {r}, "parts": [{{"kind": "lua", "digest": "{D}", "name": "a", "synced": false}}]}}"#);
        for r in ["README.md".to_string(), "docs/read me.md".to_string(), "a".repeat(255)] {
            assert!(ok(&with(&format!("\"{r}\""))).is_client_mod(), "{r}");
        }
        for r in ["", "/README.md", "../README.md", "./README.md", "docs//a.md", "docs/", "docs\\\\a.md", "C:a.md", "a.md ", "é.md", &"a".repeat(256)] {
            assert_eq!(bad(&with(&format!("\"{r}\""))), "key readme is not a path in the mod's folder", "{r}");
        }
        assert_eq!(bad(&with("1")), "key readme is not a string");
    }

    #[test]
    fn requires_and_the_later_checks() {
        let m = ok(r#"{"format": 1, "name": "x", "version": "1", "parts": [], "requires": {"hooks": 2}}"#);
        assert_eq!(m.check_requires().unwrap_err(), "needs hooks version 2; this btm has hooks version 1");
        let m = ok(r#"{"format": 1, "name": "x", "version": "1", "parts": [], "requires": {"sizes": 1}}"#);
        assert_eq!(m.check_requires().unwrap_err(), "needs sizes version 1; this btm has no sizes");
        for (o, k) in [(r#"{"nope": 1}"#, "nope"), (r#"{"sizes": {"max_shots": 9}}"#, "sizes.max_shots")] {
            let m = ok(&format!(r#"{{"format": 1, "name": "x", "version": "1", "parts": [], "options": {o}}}"#));
            assert_eq!(m.check_rest().unwrap_err(), format!("option {k} is not supported by this btm"));
        }
        let m = ok(&format!(r#"{{"format": 1, "name": "x", "version": "1", "parts": [{{"kind": "data", "digest": "{D}", "path": "a/B"}}, {{"kind": "data", "digest": "{D}", "path": "A/b"}}]}}"#));
        assert_eq!(m.check_rest().unwrap_err(), "has two data parts at the path A/b");
        let m = ok(r#"{"format": 1, "name": "x", "version": "1", "parts": [], "hooks": [{"hook": "Nope", "part": "p"}]}"#);
        assert_eq!(m.check_rest().unwrap_err(), "hook Nope is not in the catalogue");
        let m = ok(&format!(r#"{{"format": 1, "name": "x", "version": "1", "parts": [{{"kind": "module", "digest": "{D}", "name": "g", "fuel_budget": 1, "imports": []}}], "hooks": [{{"hook": "CobGetValue", "part": "g", "export": "e", "filter": {{"key": "k"}}}}]}}"#));
        assert!(m.check_rest().unwrap_err().contains("no custom keys"));
        let m = ok(&format!(r#"{{"format": 1, "name": "x", "version": "1", "parts": [{{"kind": "module", "digest": "{D}", "name": "g", "fuel_budget": 1, "imports": []}}], "hooks": [{{"hook": "CanTarget", "part": "g", "export": "e", "filter": {{"subjects": [256]}}}}]}}"#));
        assert!(m.check_rest().unwrap_err().contains("outside 0 to 255"));
        let m = ok(r#"{"format": 1, "name": "x", "version": "1", "parts": [], "lua_memory": 1048576}"#);
        assert!(m.check_rest().unwrap_err().contains("no synced lua part"));
    }

    #[test]
    fn paths_with_spaces() {
        let part = |path: &str| format!(r#"{{"format": 1, "name": "x", "version": "1", "parts": [{{"kind": "data", "digest": "{D}", "path": "{path}"}}]}}"#);
        ok(&part("features/all worlds/scars.tdf"));
        for p in ["features/ all/a.tdf", "features/all /a.tdf", "a.tdf ", " "] {
            assert!(bad(&part(p)).contains("parts[0].path"), "{p:?}");
        }
    }

    #[test]
    fn hidden_paths() {
        let hides = |list: &str| format!(r#"{{"format": 1, "name": "x", "version": "1", "parts": [], "hides": {list}}}"#);
        assert_eq!(ok(&hides(r#"["download", "weapons/a b.tdf"]"#)).hides, ["download", "weapons/a b.tdf"]);
        assert_eq!(bad(&hides(r#"["download", "../x"]"#)), "key hides[1] is not a path of the game's namespace");
        assert_eq!(bad(&hides(r#""download""#)), "key hides is not an array");

        let unsynced = |path: &str, more: &str| {
            ok(&format!(r#"{{"format": 1, "name": "x", "version": "1", "parts": [{{"kind": "data", "digest": "{D}", "path": "{path}", "synced": false}}{more}], "hides": ["Music"]}}"#)).check_rest()
        };
        assert_eq!(unsynced("music/1.mp3", "").unwrap_err(), "hides Music, where it has an unsynced part");
        assert_eq!(unsynced("musical/1.mp3", ""), Ok(()));
        let synced = format!(r#", {{"kind": "data", "digest": "{D}", "path": "music/1.mp3"}}"#);
        assert_eq!(unsynced("music/1.mp3", &synced), Ok(()));
    }

    #[test]
    fn unsynced_parts_and_client_settings() {
        let m = |part: &str, setting: &str| {
            read(format!(r#"{{"format": 1, "name": "Snow", "version": "1", "parts": [{{"kind": "data", "digest": "{D}", "path": "a.gaf"{part}}}], "settings": [{{"name": "snow", "type": "bool", "default": true{setting}}}]}}"#).as_bytes())
                .map_err(|b| b.what)
        };
        let client = r#", "scope": "client""#;
        let on = m(r#", "synced": false, "when": "snow""#, client).unwrap();
        assert!(on.is_client_mod() && on.settings.is_empty() && on.client_settings.len() == 1);
        assert!(!m(r#", "synced": false"#, "").unwrap().is_client_mod());
        assert_eq!(m(r#", "when": "snow""#, client).unwrap_err(), "key parts[0].when is on a synced part");
        assert!(m(r#", "synced": false, "when": "snow""#, "").unwrap_err().contains("not a bool setting of scope client"));
        assert_eq!(m("", r#", "scope": "mine""#).unwrap_err(), "key settings[0].scope is not synced or client");
    }

    #[test]
    fn a_shader_part_is_unsynced_and_names_its_version() {
        let m = |parts: &str, requires: &str| read(format!(r#"{{"format": 1, "name": "Dusk", "version": "1", "parts": [{parts}], "requires": {requires}, "settings": [{{"name": "haze", "type": "bool", "default": true, "scope": "client"}}]}}"#).as_bytes()).map_err(|b| b.what);
        let part = |name: &str, more: &str| format!(r#"{{"kind": "shader", "digest": "{D}", "name": "{name}"{more}}}"#);
        let own = m(&part("a.wgsl", r#", "when": "haze""#), r#"{"shaders": 1}"#).unwrap();
        assert!(own.is_client_mod() && own.check_requires().is_ok() && own.check_rest().is_ok());
        let version = |requires: &str| m(&part("a.wgsl", ""), requires).unwrap().check_requires().unwrap_err();
        assert_eq!(version(r#"{"shaders": 2}"#), "needs shaders version 2; this btm has shaders version 1");
        assert_eq!(version("{}"), "has a shader part, and its requires doesn't name the shaders version");
        assert_eq!(m(&part("a.wgsl", r#", "synced": false"#), "{}").unwrap_err(), "key parts[0].synced is not a key of parts[0]");
        assert!(m(&[part("a", ""), part("a", "")].join(","), "{}").unwrap_err().contains("repeats the name a"));
        let many = |n: usize| (0..n).map(|i| part(&i.to_string(), "")).collect::<Vec<_>>().join(",");
        assert!(m(&many(64), "{}").is_ok());
        assert_eq!(m(&many(65), "{}").unwrap_err(), "key parts has more than 64 shader parts");
    }

    #[test]
    fn a_shader_part_says_where_it_runs_and_how_its_shapes_are_drawn() {
        let m = |more: &str| read(format!(r#"{{"format": 1, "name": "Sparks", "version": "1", "parts": [{{"kind": "shader", "digest": "{D}", "name": "a.wgsl"{more}}}], "requires": {{"shaders": 1}}}}"#).as_bytes()).map_err(|b| b.what);
        let part = |more: &str| match &m(more).unwrap().parts[0].kind {
            PartKind::Shader { part, .. } => (part.at, part.shapes),
            k => panic!("{k:?}"),
        };
        assert_eq!(part(""), (ShaderAt::End, None));
        assert_eq!(part(r#", "at": "end", "solid": false"#), (ShaderAt::End, None));
        assert_eq!(part(r#", "at": "ground""#), (ShaderAt::Ground, None));
        assert_eq!(part(r#", "at": "world", "blend": "over""#), (ShaderAt::World, Some((6, ShaderBlend::Over))));
        assert_eq!(part(r#", "corners": 36, "blend": "max""#).1, Some((36, ShaderBlend::Max)));
        assert_eq!(part(r#", "corners": 3, "blend": "add", "solid": false"#).1, Some((3, ShaderBlend::Add)));
        assert_eq!(part(r#", "solid": true"#).1, Some((6, ShaderBlend::Solid)));
        for (more, why) in [
            (r#", "at": "sky""#, "key parts[0].at is not one of ground, world, end"),
            (r#", "at": 1"#, "key parts[0].at is not a string"),
            (r#", "blend": "under""#, "key parts[0].blend is not one of over, add, max, add-max, set"),
            (r#", "corners": 0"#, "key parts[0].corners is not an integer from 3 to 36"),
            (r#", "corners": 39"#, "key parts[0].corners is not an integer from 3 to 36"),
            (r#", "corners": 4"#, "key parts[0].corners is not a multiple of 3"),
            (r#", "solid": 1"#, "key parts[0].solid is not true or false"),
            (r#", "solid": true, "blend": "add""#, "key parts[0].solid is on shapes that are not blended over"),
            (r#", "shapes": 1"#, "key parts[0].shapes is not a key of parts[0]"),
        ] {
            assert_eq!(m(more).unwrap_err(), why);
        }
        // without a key for them the file says it
        let file = b"fn corner(shape: i32, corner: i32) -> BtmCorner {}";
        assert_eq!(shader_of(&ShaderPart::default(), file).shapes, Some((6, ShaderBlend::Over)));
        assert_eq!(shader_of(&ShaderPart::default(), b"fn effect(").shapes, None);
        let given = ShaderPart { at: ShaderAt::Ground, shapes: Some((9, ShaderBlend::Add)), into: Some(2), ..Default::default() };
        assert_eq!(shader_of(&given, b"fn effect("), given);
    }

    #[test]
    fn a_mod_has_pictures_that_its_shaders_draw_into_and_read() {
        let of = |pictures: &str, parts: &[&str]| {
            let parts: Vec<_> = parts.iter().enumerate().map(|(i, more)| format!(r#"{{"kind": "shader", "digest": "{D}", "name": "{i}"{more}}}"#)).collect();
            read(format!(r#"{{"format": 1, "name": "Glow", "version": "1", "pictures": {pictures}, "parts": [{}], "requires": {{"shaders": 1}}}}"#, parts.join(",")).as_bytes()).map_err(|b| b.what)
        };
        let all = r#"[{"name": "a", "size": "view"}, {"name": "b-1.x", "size": "world/64", "format": "wide", "keep": true}, {"name": "c", "size": [1, 4096], "format": "colour", "keep": false}]"#;
        let m = of(all, &[r#", "into": "b-1.x", "reads": ["c", "b-1.x"]"#, r#", "reads": []"#, r#", "at": "world", "into": "a", "blend": "max""#, r#", "at": "world", "reads": ["a", "c"]"#]).unwrap();
        let picture = |name: &str, size, wide, keep| Picture { name: name.into(), size, wide, keep, repeat: false, levels: 1, made: Default::default() };
        assert_eq!(m.pictures, [picture("a", PictureSize::View(1), false, false), picture("b-1.x", PictureSize::World(64), true, true), picture("c", PictureSize::Fixed(1, 4096), false, false)]);
        let parts: Vec<_> = m.parts.iter().map(|p| if let PartKind::Shader { part, .. } = &p.kind { (part.into, part.reads) } else { panic!() }).collect();
        let these = |all: &[u8]| std::array::from_fn(|i| all.get(i).copied());
        assert_eq!(parts, [(Some(1), these(&[2, 1])), (None, these(&[])), (Some(0), these(&[])), (None, these(&[0, 2]))]);
        assert!(m.is_client_mod());
        let many = |n: usize| format!("[{}]", (0..n).map(|i| format!(r#"{{"name": "p{i}", "size": "view/2"}}"#)).collect::<Vec<_>>().join(","));
        let names = |n: usize| (0..n).map(|i| format!(r#""p{i}""#)).collect::<Vec<_>>().join(",");
        assert!(of(&many(48), &[&format!(r#", "reads": [{}]"#, names(8))]).is_ok());
        assert_eq!(of(&many(48), &[&format!(r#", "reads": [{}]"#, names(9))]).unwrap_err(), "key parts[0].reads has more than 8 entries");
        let m = of(r#"[{"name": "a", "size": "view", "levels": 13, "repeat": true}]"#, &[r#", "into": "a", "blend": "add-max""#]).unwrap();
        assert_eq!(m.pictures, [Picture { name: "a".into(), size: PictureSize::View(1), wide: false, keep: false, repeat: true, levels: 13, made: Default::default() }]);
        assert!(matches!(&m.parts[0].kind, PartKind::Shader { part, .. } if part.shapes == Some((6, ShaderBlend::AddMax))));
        let size = r#"key pictures[0].size is not "view" or "world", one of these with /2, /4, /8, /16, /32, /64 after it, or a width and a height from 1 to 4096"#;
        for (pictures, why) in [
            ("{}", "key pictures is not an array"),
            (&many(49)[..], "key pictures has more than 48 entries"),
            ("[1]", "pictures[0] is not an object"),
            (r#"[{"size": "view"}]"#, "key pictures[0].name is missing"),
            (r#"[{"name": "a b", "size": "view"}]"#, "key pictures[0].name is not 1 to 64 letters, digits, _, - and ."),
            (r#"[{"name": "a", "size": "view"}, {"name": "a", "size": "view/2"}]"#, "key pictures[1].name repeats the name a"),
            (r#"[{"name": "a"}]"#, "key pictures[0].size is missing"),
            (r#"[{"name": "a", "size": "view/3"}]"#, size),
            (r#"[{"name": "a", "size": "1/2"}]"#, size),
            (r#"[{"name": "a", "size": "world/1"}]"#, size),
            (r#"[{"name": "a", "size": 2}]"#, size),
            (r#"[{"name": "a", "size": [4097, 1]}]"#, size),
            (r#"[{"name": "a", "size": [0, 1]}]"#, size),
            (r#"[{"name": "a", "size": [1, 1, 1]}]"#, size),
            (r#"[{"name": "a", "size": [1, "1"]}]"#, size),
            (r#"[{"name": "a", "size": "view", "format": "float"}]"#, "key pictures[0].format is not one of colour, wide"),
            (r#"[{"name": "a", "size": "view", "keep": 1}]"#, "key pictures[0].keep is not true or false"),
            (r#"[{"name": "a", "size": "view", "repeat": "x"}]"#, "key pictures[0].repeat is not true or false"),
            (r#"[{"name": "a", "size": "view", "levels": 0}]"#, "key pictures[0].levels is not an integer from 1 to 13"),
            (r#"[{"name": "a", "size": "view", "levels": 14}]"#, "key pictures[0].levels is not an integer from 1 to 13"),
            (r#"[{"name": "a", "size": "view", "wide": true}]"#, "key pictures[0].wide is not a key of pictures[0]"),
        ] {
            assert_eq!(of(pictures, &[]).unwrap_err(), why);
        }
        for (part, why) in [
            (r#", "into": "d""#, r#"key parts[0].into names "d", which is not one of the mod's pictures"#),
            (r#", "into": ["a"]"#, "key parts[0].into is not a string"),
            (r#", "reads": "a""#, "key parts[0].reads is not an array"),
            (r#", "reads": [1]"#, "key parts[0].reads is not a string"),
            (r#", "reads": ["a", "A"]"#, r#"key parts[0].reads names "A", which is not one of the mod's pictures"#),
            (r#", "reads": ["a", "c", "a"]"#, "key parts[0].reads repeats the name a"),
            (r#", "blend": "add-max""#, "key parts[0].blend is one for shapes that are drawn into a picture of the mod's, and the part has no into"),
            (r#", "blend": "set""#, "key parts[0].blend is one for shapes that are drawn into a picture of the mod's, and the part has no into"),
            (r#", "into": "a", "solid": true"#, "key parts[0].solid is on a shader that draws into a picture, which has no heights"),
        ] {
            assert_eq!(of(all, &[part]).unwrap_err(), why);
        }
        assert_eq!(bad(&format!(r#"{{"format": 1, "name": "x", "version": "1", "parts": [{{"kind": "lua", "digest": "{D}", "name": "a", "into": "b"}}]}}"#)), "key parts[0].into is not a key of parts[0]");
    }

    #[test]
    fn what_is_drawn_before_the_fog_stays_before_it() {
        let of = |keep: bool, parts: [&str; 3]| {
            let parts: Vec<_> = parts.iter().enumerate().map(|(i, more)| format!(r#"{{"kind": "shader", "digest": "{D}", "name": "{i}"{more}}}"#)).collect();
            read(format!(r#"{{"format": 1, "name": "x", "version": "1", "pictures": [{{"name": "other", "size": "view", "keep": true}}, {{"name": "p", "size": "view", "keep": {keep}}}], "parts": [{}]}}"#, parts.join(",")).as_bytes()).map(|_| ()).map_err(|b| b.what)
        };
        let (world, read) = (r#", "at": "world", "into": "p""#, r#", "reads": ["other", "p"]"#);
        assert_eq!(of(false, [world, r#", "at": "world", "reads": ["p"]"#, r#", "reads": ["other"]"#]), Ok(()));
        assert_eq!(of(true, [r#", "at": "ground", "into": "p""#, read, r#", "at": "world", "reads": ["p"]"#]), Ok(()));
        assert_eq!(of(true, [world, "", ""]).unwrap_err(), r#"key pictures[1].keep is on a picture that a shader at "world" draws into, before the fog"#);
        // one that runs before it too: a picture that isn't kept is blank by then, and the rule is the same for all
        for at in ["", r#", "at": "end""#, r#", "at": "ground""#] {
            let reader = format!("{read}{at}");
            for (i, parts) in [(0, [&reader[..], world, ""]), (2, [world, "", &reader[..]])] {
                assert_eq!(of(false, parts).unwrap_err(), format!(r#"key parts[{i}].reads names "p", which a shader at "world" draws into, before the fog: only shaders at "world" can read it"#));
            }
        }
        // what a shader at "world" reads can go on, so the pictures that it draws into can't be read after it either
        assert!(of(false, [world, r#", "at": "world", "reads": ["p"], "into": "other""#, ""]).unwrap_err().starts_with("key pictures[0].keep"));
    }

    #[test]
    fn a_library_is_no_handler_and_has_no_switch() {
        let with = |more: &str, hooks: &str| format!(r#"{{"format": 1, "name": "x", "version": "1", "parts": [{{"kind": "lua", "digest": "{D}", "name": "a"{more}}}], "hooks": [{hooks}]}}"#);
        let library = |m: &str| ok(&with(m, "")).parts.iter().map(|p| matches!(p.kind, PartKind::Lua { library: true, .. })).collect::<Vec<_>>();
        assert_eq!((library(""), library(r#", "library": false"#), library(r#", "library": true"#)), (vec![false], vec![false], vec![true]));
        assert_eq!(bad(&with(r#", "library": 1"#, "")), "key parts[0].library is not true or false");
        assert_eq!(bad(&with(r#", "library": true, "synced": false, "when": "on""#, "")), "key parts[0].when is on a library");
        assert!(bad(&format!(r#"{{"format": 1, "name": "x", "version": "1", "parts": [{{"kind": "data", "digest": "{D}", "path": "a", "library": true}}]}}"#)).contains("parts[0].library"));
        let hook = r#"{"hook": "GameFrame", "part": "a"}"#;
        assert_eq!(ok(&with(r#", "library": true"#, hook)).check_rest().unwrap_err(), "hook GameFrame: part a is a library");
        ok(&with("", hook)).check_rest().unwrap();
    }

    #[test]
    fn a_client_mod_has_only_unsynced_scripts() {
        let m = ok(&format!(r#"{{"format": 1, "name": "Megamap", "version": "1.2", "parts": [{{"kind": "lua", "digest": "{D}", "name": "m.lua", "synced": false}}]}}"#));
        assert!(m.is_client_mod());
        let m = ok(&format!(r#"{{"format": 1, "name": "Megamap", "version": "1.2", "parts": [{{"kind": "lua", "digest": "{D}", "name": "m.lua", "synced": false}}], "store": 0}}"#));
        assert!(!m.is_client_mod());
        assert!(!ok(r#"{"format": 1, "name": "x", "version": "1", "parts": []}"#).is_client_mod());
    }
}
