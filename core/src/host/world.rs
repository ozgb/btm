//! The replay of the world view fixtures of the core gate's `host` group (`docs/core-gate.md`, "The world view vectors"): a recording of
//! `subsystem economy` or `subsystem pathfinding` replayed against a fixture module, `economy_walk.wasm`, `economy_world.wasm` or
//! `pathfinding_world.wasm`, which calls the imports of `econworld` or `pathworld` and returns one word of what they answered.
//!
//! The recording has no import line, so every call the fixture makes is past the recording's lines
//! (`specs/engine-core-transition.md`, section 4.4, "A world view import past the recording's lines"): the replay answers the unit walk
//! (`FirstUnit`, `LastUnit` and `NextUnit` of either group) and `econworld.UnitInfo` itself, and every other import is a call of the
//! engine module's slot of the same name (`specs/engine.md`, section 4.9). The value of a call lists the `i` line of each import with
//! its arguments (a unit as `Unit#3`, a movement class as `MovementClass#2`, an out pointer left out), then `o result N`.
//!
//! The recording's `r` lines set fields of the world: the objects they name are made in the block by the module's `SimAlloc`, the tables
//! (`Game.units`, `Game.defs`, `Game.cells`) when a line first needs one, a linked object (`PlayerInfo#1`) when a line first names it.
use super::*;
use crate::play::layout_gen as L;
use wasmi::{FuncType, Val, ValType};

/// An import of a world view: its name, its arguments (`i` an int, `u` a unit, `c` a movement class, `o` an out pointer, which no `i` line
/// shows) and its result (`i` an int, `f` a float, `v` none).
type Import = (&'static str, &'static str, char);

const ECON: &[Import] = &[
    ("Tick", "", 'i'),
    ("Difficulty", "", 'i'),
    ("SharingEnabled", "", 'i'),
    ("Wind", "", 'f'),
    ("Tide", "", 'f'),
    ("PlayerInfo", "io", 'v'),
    ("Allied", "ii", 'i'),
    ("FirstUnit", "i", 'i'),
    ("LastUnit", "i", 'i'),
    ("NextUnit", "u", 'i'),
    ("UnitSlot", "u", 'i'),
    ("UnitInfo", "uo", 'i'),
    ("TypeInfo", "io", 'v'),
    ("CellMetal", "ii", 'i'),
];

const PATH: &[Import] = &[
    ("Tick", "", 'i'),
    ("SearchStepLimit", "", 'i'),
    ("PlayerCount", "", 'i'),
    ("IsPlaying", "i", 'i'),
    ("UnitsPerPlayer", "", 'i'),
    ("FirstUnit", "i", 'i'),
    ("LastUnit", "i", 'i'),
    ("NextUnit", "u", 'i'),
    ("UnitState", "uo", 'i'),
    ("MoveClass", "i", 'i'),
    ("InBounds", "cii", 'i'),
    ("Pass", "cii", 'i'),
    ("SeenSize", "oo", 'v'),
    ("Seen", "iii", 'i'),
    ("LineOfSight", "ciiii", 'i'),
    ("TerrainPass", "cii", 'i'),
];

const UNIT_SIZE: u32 = L::Unit::SIZE;
const CLASS_SIZE: u32 = L::MovementClass::SIZE;
const UNIT_SLOTS: u32 = 2560;

/// A word of the game record, a block offset or a number.
fn game_word(c: &mut Caller<'_, State>, off: u32) -> u32 {
    let g = c.data().eng.game;
    eng::rd32(c, g + off)
}

/// The name of a unit in an `i` line: its slot, or the number when the value is no record of the table.
fn unit_name(c: &mut Caller<'_, State>, v: i32) -> String {
    let base = game_word(c, L::Game::units);
    let d = (v as u32).wrapping_sub(base);
    if base != 0 && d % UNIT_SIZE == 0 && d / UNIT_SIZE < UNIT_SLOTS {
        format!("Unit#{}", d / UNIT_SIZE)
    } else {
        v.to_string()
    }
}

/// The name of a movement class: its number, or the value when it is no record of `g_movementClasses`.
fn class_name(c: &mut Caller<'_, State>, v: i32) -> String {
    let first = c.data().eng.sim - c.data().eng.block_base + L::SimGlobals::g_movementClasses;
    let d = (v as u32).wrapping_sub(first);
    if d % CLASS_SIZE == 0 && d / CLASS_SIZE < 32 {
        format!("MovementClass#{}", d / CLASS_SIZE)
    } else {
        v.to_string()
    }
}

fn import_line(c: &mut Caller<'_, State>, group: &str, name: &str, kinds: &str, a: &[i32]) -> String {
    let mut line = format!("i {group}.{name}");
    for (k, v) in kinds.chars().zip(a) {
        let s = match k {
            'o' => continue,
            'u' => unit_name(c, *v),
            'c' => class_name(c, *v),
            _ => v.to_string(),
        };
        line.push(' ');
        line.push_str(&s);
    }
    line
}

/// `FirstUnit` and `LastUnit`: a word of the player's record, as it is.
fn player_word(c: &mut Caller<'_, State>, player: i32, off: u32) -> i32 {
    if !(0..10).contains(&player) {
        return 0;
    }
    game_word(c, L::Game::players + L::Player::SIZE * player as u32 + off) as i32
}

/// `econworld.UnitInfo`, from the record as `specs/engine.md`, section 4.9, states it.
fn unit_info(c: &mut Caller<'_, State>, group: &str, unit: u32, out: u32) -> Result<i32, wasmi::Error> {
    let u = c.data().eng.block_base.wrapping_add(unit);
    let m = eng::bytes(c);
    // the unit record must lie in the memory, and so must the 15 words of the answer (docs/module-abi.md, 7.2)
    let len = m.len() as u64;
    if out as u64 + 60 > len {
        let text = format!("import {group}.UnitInfo: pointer argument 1 is outside the module memory");
        return Err(super::refuse(c.data_mut(), "import", text));
    }
    if u as u64 + L::Unit::SIZE as u64 > len {
        let text = format!("import {group}.UnitInfo: pointer argument 0 is outside the module memory");
        return Err(super::refuse(c.data_mut(), "import", text));
    }
    let m = eng::bytes(c);
    let (r8, r16, r32) = (
        |m: &[u8], a: u32| m[a as usize] as u32,
        |m: &[u8], a: u32| u16::from_le_bytes([m[a as usize], m[a as usize + 1]]) as u32,
        |m: &[u8], a: u32| u32::from_le_bytes(m[a as usize..a as usize + 4].try_into().unwrap()),
    );
    let flags = r32(m, u + L::Unit::flags);
    let s16 = |m: &[u8], a: u32| r16(m, a) as u16 as i16 as i32 as u32;
    let words = [
        r8(m, u + L::Unit::playerIndex),
        r16(m, u + L::Unit::unitDefIndex),
        (flags >> 29) & 1,
        r8(m, u + L::Unit::activateFlags) & 1,
        (flags >> 11) & 1,
        (flags >> 12) & 1,
        (flags & 0xc != 0) as u32,
        r32(m, u + L::Unit::workTime),
        r32(m, u + L::Unit::buildLeft),
        r32(m, u + L::Unit::extraction),
        s16(m, u + L::Unit::cell),
        s16(m, u + L::Unit::cell + 2),
        s16(m, u + L::Unit::footprint),
        s16(m, u + L::Unit::footprint + 2),
        (r32(m, u + L::Unit::script) != 0) as u32,
    ];
    for (i, w) in words.iter().enumerate() {
        m[out as usize + 4 * i..out as usize + 4 * i + 4].copy_from_slice(&w.to_le_bytes());
    }
    Ok(((flags >> 28) & 1) as i32)
}

/// The `linear` arguments of a world view import that the host checks before the slot, as the live trampoline does
/// (`play/machine.rs`): one byte of each must lie in the memory.
pub fn linear_args(name: &str) -> &'static [usize] {
    match name {
        "PlayerInfo" | "UnitInfo" | "TypeInfo" | "UnitState" => &[1],
        "SeenSize" => &[0, 1],
        _ => &[],
    }
}

/// The bytes a world view import writes through its pointer argument: the whole record, or one word of `SeenSize`. The answer must lie
/// wholly inside the memory (`specs/engine-core-transition.md`, section 4.4, "A world view answer past the module's memory").
fn answer_size(name: &str) -> u64 {
    match name {
        "PlayerInfo" => 36,
        "UnitInfo" => 60,
        "TypeInfo" => 44,
        "UnitState" => 24,
        _ => 4,
    }
}

fn answer(c: &mut Caller<'_, State>, group: &str, name: &str, a: &[i32]) -> Result<i32, wasmi::Error> {
    if c.data().stack.len() >= super::STACK_CAP {
        return Err(super::stack_refusal(c.data_mut(), name));
    }
    if group == "econworld" && !c.data().world_set {
        let text = format!("import {group}.{name}: the world view is not set");
        return Err(super::refuse(c.data_mut(), "import", text));
    }
    let len = eng::bytes(c).len() as u64;
    for &i in linear_args(name) {
        if a[i] as u32 as u64 + answer_size(name) > len {
            let text = format!("import {group}.{name}: pointer argument {i} is outside the module memory");
            return Err(super::refuse(c.data_mut(), "import", text));
        }
    }
    match name {
        "FirstUnit" => Ok(player_word(c, a[0], L::Player::unitsBegin)),
        "LastUnit" => Ok(player_word(c, a[0], L::Player::unitsEnd)),
        "NextUnit" => Ok(a[0].wrapping_add(UNIT_SIZE as i32)),
        "UnitInfo" if group == "econworld" => unit_info(c, group, a[0] as u32, a[1] as u32),
        _ => engine_slot(c, name, a),
    }
}

/// `services.SchedPassDeliver` of a `nest` run: the module's own slot again, with unit 0 and the levels still to make, from inside the
/// import, `nest_depth` times in all. A call of an import the engine module answers counts towards the cap of 16 on the stack.
fn nested_call(mut c: Caller<'_, State>, _id: i32) -> Result<(), wasmi::Error> {
    let st = c.data();
    if st.nest_made >= st.nest_depth {
        return Ok(());
    }
    let levels = st.nest_depth - st.nest_made - 1;
    let module = st.stack.first().and_then(|s| s.split('.').next()).unwrap_or("").to_string();
    let slot = st.stack.first().and_then(|s| s.split('.').nth(1)).unwrap_or("").to_string();
    if st.stack.len() >= super::STACK_CAP {
        return Err(super::stack_refusal(c.data_mut(), &slot));
    }
    let func = match c.get_export(&slot) {
        Some(wasmi::Extern::Func(f)) => f,
        _ => return Err(wasmi::Error::new("nest: the module exports no such slot")),
    };
    let st = c.data_mut();
    st.nest_made += 1;
    st.stack.push(format!("{module}.{slot}"));
    let ty = func.ty(&c);
    let mut results: Vec<Val> = ty.results().iter().map(|t| Val::default_for_ty(*t)).collect();
    // unit 0 and the levels to make, as the slot's own parameters allow (the other arguments are 0)
    let args: Vec<Val> = ty.params().iter().enumerate().map(|(i, t)| if i == 1 && matches!(t, ValType::I32) { Val::I32(levels as i32) } else { Val::default_for_ty(*t) }).collect();
    let res = func.call(&mut c, &args, &mut results);
    c.data_mut().stack.pop();
    res
}

fn define_world(linker: &mut Linker<State>) -> Result<(), wasmi::Error> {
    linker.func_wrap("services", "SchedPassDeliver", nested_call)?;
    for (group, imports) in [("econworld", ECON), ("pathworld", PATH)] {
        for &(name, kinds, result) in imports {
            let params: Vec<ValType> = kinds.chars().map(|_| ValType::I32).collect();
            let results: Vec<ValType> = match result {
                'v' => vec![],
                'f' => vec![ValType::F32],
                _ => vec![ValType::I32],
            };
            let ty = FuncType::new(params, results);
            linker.func_new(group, name, ty, move |mut c: Caller<'_, State>, p: &[Val], r: &mut [Val]| -> Result<(), wasmi::Error> {
                let a: Vec<i32> = p.iter().map(|v| v.i32().unwrap_or(0)).collect();
                let line = import_line(&mut c, group, name, kinds, &a);
                c.data_mut().world_log.push(line);
                let v = answer(&mut c, group, name, &a)?;
                match result {
                    'v' => {}
                    'f' => r[0] = Val::F32(f32::from_bits(v as u32).into()),
                    _ => r[0] = Val::I32(v),
                }
                Ok(())
            })?;
        }
    }
    Ok(())
}

/// How a field of a record is written from a recording's value.
#[derive(Clone, Copy)]
enum K {
    /// a number of 1, 2 or 4 bytes, a flags word or a float's bits
    Int(u32),
    Point,
    /// a block offset of the object a value names
    Ref,
    /// a byte array of a fixed length, as `x:0100`
    Bytes,
    /// a table behind a block offset, its elements of the size
    Array(u32),
}

fn field(class: &str, name: &str) -> Option<(u32, K)> {
    use K::*;
    Some(match (class, name) {
        ("Game", "difficulty") => (L::Game::difficulty, Int(4)),
        ("Game", "flags_2a44") => (L::Game::flags_2a44, Int(2)),
        ("Game", "windStrength") => (L::Game::windStrength, Int(4)),
        ("Game", "tidal") => (L::Game::tidal, Int(4)),
        ("Game", "numPlayers") => (L::Game::numPlayers, Int(2)),
        ("Game", "unitsPerPlayer") => (L::Game::unitsPerPlayer, Int(2)),
        ("Game", "width") => (L::Game::width, Int(4)),
        ("Game", "height") => (L::Game::height, Int(4)),
        ("Game", "unitDefCount") => (L::Game::unitDefCount, Int(4)),
        ("Game", "visibilityMask") => (L::Game::visibilityMask, Array(2)),
        ("Player", "active") => (L::Player::active, Int(4)),
        ("Player", "type") => (L::Player::type_, Int(1)),
        ("Player", "index") => (L::Player::index, Int(1)),
        ("Player", "info") => (L::Player::info, Ref),
        ("Player", "unitCount") => (L::Player::unitCount, Int(2)),
        ("Player", "unitsCreated") => (L::Player::unitsCreated, Int(4)),
        ("Player", "flags") => (L::Player::flags, Int(2)),
        ("Player", "allied") => (L::Player::allied, Bytes),
        ("Player", "unitsBegin") => (L::Player::unitsBegin, Ref),
        ("Player", "unitsEnd") => (L::Player::unitsEnd, Ref),
        ("PlayerInfo", "kind") => (L::PlayerInfo::kind, Int(1)),
        ("PlayerInfo", "flags_97_wide") => (L::PlayerInfo::flags_97, Int(2)),
        ("Unit", "flags") => (L::Unit::flags, Int(4)),
        ("Unit", "playerIndex") => (L::Unit::playerIndex, Int(1)),
        ("Unit", "unitDefIndex") => (L::Unit::unitDefIndex, Int(2)),
        ("Unit", "activateFlags") => (L::Unit::activateFlags, Int(1)),
        ("Unit", "workTime") => (L::Unit::workTime, Int(4)),
        ("Unit", "buildLeft") => (L::Unit::buildLeft, Int(4)),
        ("Unit", "extraction") => (L::Unit::extraction, Int(4)),
        ("Unit", "cell") => (L::Unit::cell, Point),
        ("Unit", "footprint") => (L::Unit::footprint, Point),
        ("Unit", "script") => (L::Unit::script, Ref),
        ("Unit", "motion") => (L::Unit::motion, Ref),
        ("Unit", "player") => (L::Unit::player, Ref),
        ("Unit", "heading") => (L::Unit::heading, Int(2)),
        ("UnitMotion", "movementClass") => (L::UnitMotion::movementClass, Ref),
        ("MovementClass", "footprintX") => (L::MovementClass::footprintX, Int(2)),
        ("MovementClass", "footprintZ") => (L::MovementClass::footprintZ, Int(2)),
        ("UnitDef", "energymake") => (L::UnitDef::energymake, Int(4)),
        ("UnitDef", "energyuse") => (L::UnitDef::energyuse, Int(4)),
        ("UnitDef", "metalmake") => (L::UnitDef::metalmake, Int(4)),
        ("UnitDef", "extractsMetal") => (L::UnitDef::extractsMetal, Int(4)),
        ("UnitDef", "windgenerator") => (L::UnitDef::windgenerator, Int(4)),
        ("UnitDef", "tidalgenerator") => (L::UnitDef::tidalgenerator, Int(4)),
        ("UnitDef", "cloakcost") => (L::UnitDef::cloakcost, Int(4)),
        ("UnitDef", "cloakcostmoving") => (L::UnitDef::cloakcostmoving, Int(4)),
        ("UnitDef", "energystorage") => (L::UnitDef::energystorage, Int(4)),
        ("UnitDef", "metalstorage") => (L::UnitDef::metalstorage, Int(4)),
        ("UnitDef", "makesMetal") => (L::UnitDef::makesMetal, Int(1)),
        ("Game", "seaLevel") => (L::Game::seaLevel, Int(1)),
        ("Game", "mapFlags") => (L::Game::mapFlags, Int(2)),
        ("Cell", "metal") => (L::Cell::metal, Int(1)),
        ("Cell", "high") => (L::Cell::high, Int(1)),
        ("Cell", "low") => (L::Cell::low, Int(1)),
        ("Cell", "feature") => (L::Cell::feature, Int(2)),
        ("Cell", "offsetY") => (L::Cell::offsetY, Int(1)),
        ("Cell", "offsetX") => (L::Cell::offsetX, Int(1)),
        ("PassMap", "footprintX") => (L::PassMap::footprintX, Int(2)),
        ("PassMap", "footprintZ") => (L::PassMap::footprintZ, Int(2)),
        ("PassMap", "maxWaterDepth") => (L::PassMap::maxWaterDepth, Int(2)),
        ("PassMap", "minWaterDepth") => (L::PassMap::minWaterDepth, Int(2)),
        ("PassMap", "maxSlope") => (L::PassMap::maxSlope, Int(1)),
        ("PassMap", "badSlope") => (L::PassMap::badSlope, Int(1)),
        ("PassMap", "maxWaterSlope") => (L::PassMap::maxWaterSlope, Int(1)),
        ("PassMap", "badWaterSlope") => (L::PassMap::badWaterSlope, Int(1)),
        ("PassMap", "width") => (L::PassMap::width, Int(4)),
        ("PassMap", "height") => (L::PassMap::height, Int(4)),
        ("PassMap", "cells") => (L::PassMap::cells, Array(4)),
        _ => return None,
    })
}

fn hex_bytes(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    (0..b.len() / 2).filter_map(|i| std::str::from_utf8(&b[2 * i..2 * i + 2]).ok().and_then(|h| u8::from_str_radix(h, 16).ok())).collect()
}

/// The objects of a replay: the block's records, and the tables and linked objects made as the recording's lines name them.
struct World<'a> {
    l: &'a mut Loader<State>,
    bb: u32,
    game: u32,
    sim: u32,
    linked: HashMap<String, u32>,
    refused: Option<String>,
}

impl World<'_> {
    fn rd(&mut self, a: u32) -> u32 {
        eng::rd32(&mut self.l.store, a)
    }

    fn wr(&mut self, a: u32, v: u32) {
        eng::wr32(&mut self.l.store, a, v)
    }

    fn put(&mut self, a: u32, bytes: &[u8]) {
        let m = eng::bytes(&mut self.l.store);
        match (a as usize).checked_add(bytes.len()) {
            Some(end) if end <= m.len() => m[a as usize..end].copy_from_slice(bytes),
            _ => {
                self.refused.get_or_insert("replay: a write of the recording lies outside the module memory".to_string());
            }
        }
    }

    /// A zeroed record of the block, as a block offset; a refusal of the module ends the replay with its text.
    fn alloc(&mut self, n: u32) -> u32 {
        match eng::sim_alloc(&mut self.l.store, n) {
            Ok(p) => p - self.bb,
            Result::Err(text) => {
                self.refused.get_or_insert(text);
                0
            }
        }
    }

    /// A table of the game record: the block offset the field holds, made when the field is 0.
    fn table(&mut self, field: u32, bytes: u32) -> u32 {
        let at = self.game + field;
        match self.rd(at) {
            0 => {
                let t = self.alloc(bytes);
                self.wr(at, t);
                t
            }
            t => t,
        }
    }

    /// A record number past its table: the replay ends with a refusal, and the write lands on the game record.
    fn out_of_table(&mut self, class: &str) -> u32 {
        self.refused.get_or_insert(format!("replay: {class} number of the recording lies outside its table"));
        self.game
    }

    /// The address of the record `Class#n` names.
    fn record(&mut self, class: &str, n: u32) -> u32 {
        match class {
            "Game" => self.game,
            "Player" if n >= 10 => self.out_of_table(class),
            "Player" => self.game + L::Game::players + L::Player::SIZE * n,
            "MovementClass" | "PassMap" if n >= 32 => self.out_of_table(class),
            "Unit" if n >= UNIT_SLOTS => self.out_of_table(class),
            "UnitDef" if n >= 256 => self.out_of_table(class),
            "Cell" if n >= 65536 => self.out_of_table(class),
            "Unit" => self.bb + self.table(L::Game::units, UNIT_SLOTS * UNIT_SIZE) + UNIT_SIZE * n,
            "MovementClass" => self.sim + L::SimGlobals::g_movementClasses + CLASS_SIZE * n,
            "PassMap" => self.sim + L::SimGlobals::g_passMaps + L::PassMap::SIZE * n,
            "UnitDef" => self.bb + self.table(L::Game::defs, 256 * L::UnitDef::SIZE) + L::UnitDef::SIZE * n,
            "Cell" => self.bb + self.table(L::Game::cells, 65536 * L::Cell::SIZE) + L::Cell::SIZE * n,
            _ => {
                let key = format!("{class}#{n}");
                let size = match class {
                    "PlayerInfo" => L::PlayerInfo::SIZE,
                    _ => 64,
                };
                let off = match self.linked.get(&key) {
                    Some(o) => *o,
                    None => {
                        let o = self.alloc(size);
                        self.linked.insert(key, o);
                        o
                    }
                };
                self.bb + off
            }
        }
    }

    /// The block offset a value (`Unit#3`, `Player#1`, `null`) names.
    fn target(&mut self, value: &str) -> u32 {
        match value.split_once('#') {
            Some((class, n)) => {
                let n = n.trim().parse().unwrap_or(0);
                self.record(class, n) - self.bb
            }
            None => 0,
        }
    }

    /// One `r` line.
    fn set(&mut self, name: &str, value: &str) {
        let Some((object, fname)) = name.split_once('.') else { return };
        // `Kind#first+count.field`: the same field of `count` elements from `first`, the values in order, `value*n` repeating one n times
        // (`docs/replay-format.md`, "Lines")
        if let Some((class, run)) = object.split_once('#') {
            if let Some((first, count)) = run.split_once('+') {
                let (first, count): (u32, u32) = (first.parse().unwrap_or(0), count.parse().unwrap_or(0));
                let mut i: u32 = 0;
                'run: for tok in value.split(' ').filter(|t| !t.is_empty()) {
                    let (v, n) = match tok.rsplit_once('*') {
                        Some((v, n)) => (v, n.parse::<u64>().unwrap_or(1)),
                        None => (tok, 1),
                    };
                    for _ in 0..n {
                        // a run ends at its count, at the end of the addresses and at the first element the host refuses
                        let Some(at) = first.checked_add(i).filter(|_| i < count && self.refused.is_none()) else { break 'run };
                        self.set(&format!("{class}#{at}.{fname}"), v);
                        i += 1;
                    }
                }
                return;
            }
        }
        let (class, n) = match object.split_once('#') {
            Some((c, n)) => (c, n.parse().unwrap_or(0)),
            None => (object, 0),
        };
        let Some((off, kind)) = field(class, fname) else { return };
        let at = self.record(class, n) + off;
        match kind {
            K::Int(size) => {
                let v = if value.starts_with("f32:") { parse_f32(value) } else { parse_num(value) as u32 };
                self.put(at, &v.to_le_bytes()[..size as usize]);
            }
            K::Point => {
                let (x, y) = parse_point(value);
                let mut b = x.to_le_bytes().to_vec();
                b.extend_from_slice(&y.to_le_bytes());
                self.put(at, &b);
            }
            K::Ref => {
                let t = self.target(value);
                self.wr(at, t);
            }
            K::Bytes => self.put(at, &hex_bytes(value.strip_prefix("x:").unwrap_or(value))),
            K::Array(elem) => {
                if value == "null" {
                    self.wr(at, 0);
                    return;
                }
                let mut runs = value.split(' ').peekable();
                if let Some(len) = runs.peek().and_then(|t| t.strip_prefix('[')).and_then(|t| t.strip_suffix(']')).and_then(|t| t.parse::<u32>().ok()) {
                    runs.next();
                    let t = match len.checked_mul(elem) {
                        Some(n) => self.alloc(n),
                        None => {
                            self.refused.get_or_insert("replay: an array of the recording is too large".to_string());
                            0
                        }
                    };
                    self.wr(at, t);
                }
                let table = self.rd(at);
                for run in runs {
                    if let Some((index, hex)) = run.split_once(':') {
                        let start = (self.bb as u64) + table as u64 + (elem as u64) * index.parse::<u32>().unwrap_or(0) as u64;
                        if table == 0 || start > u32::MAX as u64 {
                            self.refused.get_or_insert("replay: an array run of the recording lies outside its table".to_string());
                            continue;
                        }
                        self.put(start as u32, &hex_bytes(hex));
                    }
                }
            }
        }
    }
}

/// A replay of a world view recording against a fixture module (`sub` is `economy` or `pathfinding`), with `search_steps` in the block's
/// head (0 for none).
pub(super) fn replay_world(recording: &str, module_path: &str, sub: &str, search_steps: u32, nest: Option<u32>) -> Result<Vec<Vec<String>>, Err> {
    let mut l = Loader::new(State::default());
    l.set_manifest(MANIFEST.as_bytes())?;
    let (bb, scratch, scratch_size) = {
        let m = l.manifest.as_ref().ok_or_else(|| Err::new("manifest"))?;
        (m.block_base.ok_or_else(|| Err::new("manifest"))? as u32, m.scratch.map(|s| s.0 as u32).unwrap_or(0), m.scratch.map(|s| s.1).unwrap_or(0))
    };
    l.create_memory()?;
    let mem = l.memory.unwrap();
    l.store.data_mut().mem = Some(mem);
    init_engine(&mut l)?;
    // a replay has no scenario and is no test-mode run: `SharingEnabled` reads the network flag alone (`world_scalars`)
    l.store.data_mut().eng.test_mode = false;
    l.store.data_mut().nest_depth = nest.unwrap_or(0);
    // the search steps per tick, a word of the block's head the host writes: the fifth argument of the call
    eng::wr32(&mut l.store, bb + eng::HEAD_STEPS, search_steps);
    let wasm = std::fs::read(module_path).map_err(|_| Err::named("compile", sub))?;
    l.load(sub, &wasm, false, define_world)?;
    let (game, sim) = (l.store.data().eng.game, l.store.data().eng.sim);
    let data_words: Vec<(String, u32)> = l.modules[sub].data_words.clone();
    let mut region = 0u32;
    let mut out = Vec::new();
    for call in parse_recording(recording) {
        let ticks = if call.ticks == "-" { 0 } else { parse_num(&call.ticks) as u32 };
        for (n, a) in &data_words {
            let v = match n.as_str() {
                "g_game" => game,
                "g_simGlobals" => sim,
                "g_blockBase" => bb,
                "g_extTdf" => u32::from_le_bytes(*b"tdf\0"),
                "g_region" => region,
                _ => 0,
            };
            eng::wr32(&mut l.store, *a, v);
        }
        let mut w = World { l: &mut l, bb, game, sim, linked: HashMap::new(), refused: None };
        for (n, v) in &call.r {
            w.set(n, v);
        }
        w.wr(game + L::Game::ticks, ticks);
        let find = |n: &str| call.a.iter().find(|(k, _)| k == n).map(|(_, v)| v.clone());
        let num = |n: &str| find(n).map(|v| parse_num(&v) as i32).unwrap_or(0);
        let mut args: Vec<i32> = Vec::new();
        let mut size = 0usize;
        match call.slot.as_str() {
            "Init" => {
                w.l.store.data_mut().world_set = true;
                let map: Vec<u32> = find("map").map(|v| v.trim_matches(|c| c == '(' || c == ')').split(',').map(|x| parse_num(x) as u32).collect()).unwrap_or_default();
                for (i, x) in map.iter().enumerate() {
                    w.put(scratch.wrapping_add(4 * i as u32), &x.to_le_bytes());
                }
                region = bb.wrapping_add(num("region") as u32);
                size = num("size") as usize;
                args.push(scratch as i32);
                if sub == "economy" {
                    args.push(scratch as i32);
                }
                args.push(region as i32);
                args.push(size as i32);
            }
            "RequestGranted" => {
                let unit = find("unit").map(|v| w.target(&v)).unwrap_or(0);
                args.push(unit as i32);
                args.push(num("resources"));
            }
            "Poll" => {
                // an argument copy has the scratch area less the last 16384 bytes, which hold the text answers of imports
                let room = scratch_size.saturating_sub(16384);
                if num("size") as u32 as u64 > room {
                    let text = format!("slot {}: the argument does not fit the scratch area", call.slot);
                    return Result::Err(Err { class: "glue", modules: vec![sub.to_string()], message: Some(text) });
                }
                args.extend([0, num("size"), 0, num("capacity")])
            }
            _ => {}
        }
        if let Some(text) = w.refused.take() {
            return Result::Err(Err { class: eng::failure_class(&text), modules: vec![sub.to_string()], message: Some(text) });
        }
        l.tick();
        let st = l.store.data_mut();
        st.world_log.clear();
        st.eng.failure = None;
        l.store.data_mut().stack.push(format!("{sub}.{}", call.slot));
        l.store.data_mut().nest_made = 0;
        let res = l.call(sub, &call.slot, &args);
        l.store.data_mut().stack.clear();
        let r = match res {
            Ok(r) => r,
            Result::Err(e) => {
                if let Some((class, text)) = l.store.data_mut().refusal.take() {
                    return Result::Err(Err { class, modules: vec![sub.to_string()], message: Some(text) });
                }
                if let Some(text) = l.store.data_mut().eng.failure.take() {
                    return Result::Err(Err { class: eng::failure_class(&text), modules: vec![sub.to_string()], message: Some(text) });
                }
                return Result::Err(e);
            }
        };
        let mut lines: Vec<String> = Vec::new();
        if call.slot == "Init" {
            let at = region as usize;
            let m = mem.data(&l.store);
            let end = at.saturating_add(size.min(512));
            if end > m.len() {
                let text = "replay: the region of Init lies outside the module memory".to_string();
                return Result::Err(Err { class: eng::failure_class(&text), modules: vec![sub.to_string()], message: Some(text) });
            }
            let hex: String = m[at..end].iter().map(|b| format!("{b:02x}")).collect();
            lines.push(format!("w region [{size}]{hex}"));
        }
        lines.append(&mut l.store.data_mut().world_log);
        if let Some(r) = r {
            lines.push(format!("o result {r}"));
        }
        out.push(lines);
    }
    Ok(out)
}
