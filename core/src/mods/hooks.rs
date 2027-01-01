//! The hook dispatch (`specs/hooks.md`): the `hooks` import group, calling and combining the handlers, the effects they
//! send and the mods' random streams and stores. Everything here is behind the `mods` feature.
use super::region::{splitmix64, Region, N};
use crate::play::host::Host;
use crate::play::mem::Mem;
use crate::play::machine::{ai32, err, host, ret_i32, Native};
use crate::play::routes::Module;
use crate::wasm::{AsContextMut, Caller, Func, Val};
use std::collections::VecDeque;

/// The hook buffer (section 4.3): the argument list, then `current` and `out`, each sized for `Raise`'s 8192 items.
pub const HOOK_BUFFER: u32 = 69632;
const CURRENT: u32 = HOOK_BUFFER + 4 * (FIXED_MOST + MAX_ITEMS);
/// The most fixed words of a hook.
const FIXED_MOST: u32 = 16;
const OUT: u32 = CURRENT + 4 * MAX_ITEMS;
/// The buffer's 126976 bytes, to the first module window's `data_base` in the manifest; 98368 of them are in use.
const HOOK_BUFFER_END: u32 = 196608;
const _: () = assert!(OUT + 4 * MAX_ITEMS <= HOOK_BUFFER_END);
const MAX_ITEMS: u32 = 8192;
/// The sends a mod may make in one tick (section 4.5).
const SENDS_PER_TICK: u32 = 1024;
/// Above every kind of the interface headers, whose modules have 32 or 64 numbers each.
pub(super) const KINDS_END: u32 = 1024;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Event,
    Allow,
    Value,
}

/// A hook point of the catalogue (section 4.9): its kind, *F*, *I*, the fixed word that is its subject and the subject's
/// range (section 3.5).
#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub name: &'static str,
    pub kind: Kind,
    pub fixed: u32,
    pub item: u32,
    pub subject: u32,
    pub range: u32,
}

pub const POINTS: [Point; N as usize] = [
    Point { name: "CanTarget", kind: Kind::Allow, fixed: 3, item: 1, subject: 2, range: 256 },
    Point { name: "CobGetValue", kind: Kind::Value, fixed: 6, item: 0, subject: 1, range: 65536 },
    Point { name: "CobSetValue", kind: Kind::Event, fixed: 3, item: 0, subject: 1, range: 65536 },
    Point { name: "UnitCreated", kind: Kind::Event, fixed: 3, item: 0, subject: 1, range: 65536 },
    Point { name: "AllowReclaim", kind: Kind::Allow, fixed: 3, item: 0, subject: 2, range: 65536 },
    Point { name: "CanFire", kind: Kind::Allow, fixed: 4, item: 0, subject: 2, range: 256 },
    Point { name: "CanReachOutOfWater", kind: Kind::Allow, fixed: 4, item: 0, subject: 2, range: 256 },
    Point { name: "ProjectileLeavesWater", kind: Kind::Allow, fixed: 3, item: 0, subject: 1, range: 256 },
    Point { name: "VeterancyLevel", kind: Kind::Value, fixed: 3, item: 0, subject: 2, range: 65536 },
    Point { name: "DeathWeapon", kind: Kind::Value, fixed: 4, item: 0, subject: 3, range: 65536 },
    Point { name: "GameFrame", kind: Kind::Event, fixed: 2, item: 0, subject: 1, range: 32 },
    Point { name: "UnitFinished", kind: Kind::Event, fixed: 4, item: 0, subject: 1, range: 65536 },
    Point { name: "UnitDestroyed", kind: Kind::Event, fixed: 5, item: 0, subject: 1, range: 65536 },
    Point { name: "UnitTransfer", kind: Kind::Event, fixed: 5, item: 0, subject: 1, range: 65536 },
    Point { name: "UnitDamaged", kind: Kind::Event, fixed: 5, item: 0, subject: 1, range: 65536 },
    Point { name: "DamageAmount", kind: Kind::Value, fixed: 4, item: 0, subject: 1, range: 65536 },
    Point { name: "WeaponFired", kind: Kind::Event, fixed: 4, item: 0, subject: 2, range: 256 },
    Point { name: "WeaponSlotsForOrder", kind: Kind::Allow, fixed: 3, item: 0, subject: 2, range: 65536 },
    Point { name: "ResourceIncome", kind: Kind::Value, fixed: 3, item: 0, subject: 0, range: 32 },
    Point { name: "GameStart", kind: Kind::Event, fixed: 1, item: 0, subject: 0, range: 32 },
    Point { name: "PlayerDefeated", kind: Kind::Event, fixed: 1, item: 0, subject: 0, range: 32 },
    Point { name: "FeatureDestroyed", kind: Kind::Event, fixed: 6, item: 0, subject: 0, range: 65536 },
    Point { name: "AllowCommand", kind: Kind::Allow, fixed: 8, item: 2, subject: 1, range: 32 },
    Point { name: "AllowBuild", kind: Kind::Allow, fixed: 5, item: 0, subject: 2, range: 65536 },
    Point { name: "ProjectileHit", kind: Kind::Allow, fixed: 9, item: 0, subject: 1, range: 256 },
    Point { name: "WorkAmount", kind: Kind::Value, fixed: 4, item: 0, subject: 2, range: 65536 },
    Point { name: "MatchResult", kind: Kind::Value, fixed: 1, item: 0, subject: 0, range: 32 },
    Point { name: "PlayerLeft", kind: Kind::Event, fixed: 1, item: 0, subject: 0, range: 32 },
    Point { name: "MatchEnded", kind: Kind::Event, fixed: 2, item: 0, subject: 0, range: 32 },
    Point { name: "ProjectileCreated", kind: Kind::Event, fixed: 8, item: 0, subject: 1, range: 256 },
    Point { name: "AIBuildRating", kind: Kind::Value, fixed: 3, item: 0, subject: 2, range: 65536 },
    Point { name: "AIBuilderLimit", kind: Kind::Value, fixed: 2, item: 0, subject: 0, range: 32 },
    Point { name: "AIStockpile", kind: Kind::Value, fixed: 5, item: 0, subject: 2, range: 65536 },
    Point { name: "AllowPatrolWork", kind: Kind::Allow, fixed: 4, item: 0, subject: 2, range: 65536 },
    Point { name: "AllowGuardMove", kind: Kind::Allow, fixed: 4, item: 0, subject: 2, range: 65536 },
    Point { name: "AllowSiteClearing", kind: Kind::Allow, fixed: 7, item: 0, subject: 2, range: 65536 },
    Point { name: "AllowComputerPlay", kind: Kind::Allow, fixed: 1, item: 0, subject: 0, range: 32 },
    Point { name: "ComputerTurn", kind: Kind::Event, fixed: 2, item: 0, subject: 0, range: 32 },
];

pub fn id_of(name: &str) -> Option<u32> {
    POINTS.iter().position(|p| p.name == name).map(|i| i as u32 + 1)
}

/// The names of the group and their kinds, as the game manifest's `signatures` table writes them (section 2).
pub const SIGNATURES: [(&str, &[&str], &str); 10] = [
    ("Raise", &["int", "linear", "int", "linear"], "int"),
    ("Random", &[], "int"),
    ("Send", &["linear", "int"], "int"),
    ("Outcome", &["int"], "int"),
    ("Self", &[], "int"),
    ("FindMod", &["linear"], "int"),
    ("Store", &["int"], "linear"),
    ("StoreSize", &["int"], "int"),
    ("StoreWrite", &["int", "linear", "int"], "int"),
    ("Log", &["linear", "int"], "void"),
];

/// Declares the group, major 1, in a game manifest, as a machine with a mod set loads the hooking builds that import it.
pub fn declare(manifest: &mut serde_json::Value) {
    manifest["majors"]["hooks"] = serde_json::json!(1);
    let mut sigs = serde_json::Map::new();
    for (n, args, ret) in SIGNATURES {
        sigs.insert(n.to_string(), serde_json::json!([args, ret]));
    }
    manifest["signatures"]["hooks"] = serde_json::Value::Object(sigs);
}

/// A handler module's data words (section 2).
pub const DATA_WORDS: [&str; 5] = ["g_game", "g_simGlobals", "g_extTdf", "g_blockBase", "g_modRegion"];

/// What answers a handler.
pub enum Answer {
    /// The export of handler module `module`.
    Wasm { module: usize, func: Func },
    /// Script number `script` of its mod, which the Lua runtime runs (`specs/lua.md`).
    Lua { script: u32 },
}

pub struct Handler {
    pub hook: u32,
    pub mod_index: u32,
    /// The address of its handler filter record.
    pub filter: u32,
    pub answer: Answer,
}

pub struct HandlerModule {
    pub name: String,
    pub data_words: Vec<(String, u32)>,
    pub fuel_set: Option<Func>,
    pub fuel_get: Option<Func>,
    pub fuel_budget: i64,
    /// Its imported `__stack_pointer` and the window's end, to which it is set before every call: a trap leaves it lowered.
    pub stack: Option<(crate::wasm::Global, u32)>,
}

/// The mod whose handler (or Lua load call) is running, and the tickets its sends were given in the call.
struct Running {
    mod_index: u32,
    may_send: bool,
    tickets: Vec<u32>,
}

struct Queued {
    mod_index: u32,
    ticket: u32,
    target: Module,
    effect: Vec<u8>,
}

/// The dispatch's state beside the region: none of it lasts past a module run but the region's own bytes.
pub struct Hooks {
    pub handlers: Vec<Handler>,
    pub modules: Vec<HandlerModule>,
    /// Per raising module (by `Module` index), bit *h* when its manifest entry lists hook *h* in `raises`.
    pub raises: [u64; N as usize],
    /// Per mod: its manifest name and its `sends` list.
    pub names: Vec<String>,
    pub sends: Vec<Vec<i32>>,
    running: Option<Running>,
    queue: VecDeque<Queued>,
    delivering: bool,
    /// Bit *p* when player *p*'s `Leave` was delivered: a guest who leaves by the menu has two.
    left: u16,
    /// The raises that reached the dispatch, for the tests.
    pub raised: u64,
    /// Per mod: the steps its handlers' calls took, while the costs are measured, and its lines of `Log` in this tick.
    pub costs: Vec<super::author::Track>,
    pub logged: Vec<u32>,
    /// The Lua runtime, when the set has it.
    pub lua: Option<Box<super::lua::Lua>>,
}

impl Hooks {
    pub fn new(names: Vec<String>, sends: Vec<Vec<i32>>) -> Hooks {
        let (costs, logged) = (vec![Default::default(); names.len()], vec![0; names.len()]);
        Hooks { handlers: Vec::new(), modules: Vec::new(), raises: [0; N as usize], names, sends, running: None, queue: VecDeque::new(), delivering: false, left: 0, raised: 0, costs, logged, lua: None }
    }

    /// The players whose `Leave` was delivered, a bit each, for a saved game.
    pub fn left(&self) -> u16 {
        self.left
    }

    pub fn set_left(&mut self, left: u16) {
        self.left = left;
    }

    /// The name of mod `m`.
    pub fn name(&self, m: u32) -> &str {
        self.names.get(m as usize).map_or("", String::as_str)
    }
}

fn refuse(name: &str, why: &str) -> Result<(), crate::wasm::Error> {
    Err(err(format!("import hooks.{name}: {why}")))
}

fn parts(h: &mut Host) -> Option<(&Region, &mut Hooks)> {
    let r = h.mod_region.as_deref()?;
    let k = h.hooks.as_deref_mut()?;
    Some((r, k))
}

fn record(r: &Region, m: u32) -> u32 {
    r.base + r.layout.mods[m as usize].record
}

/// The mod whose AI plays computer player `p` (section 4.9, `ComputerTurn`).
fn player_of(mem: &Mem, r: &Region, p: i32) -> Option<u32> {
    let e = r.played(p)?;
    (mem.r32(e) != 0).then(|| mem.r32(e + 4))
}

fn dropped(mem: &Mem, r: &Region, m: u32) -> bool {
    mem.r32(record(r, m)) != 0
}

/// Whether a handler's filter record holds subject `s` (section 3.5).
fn holds(mem: &Mem, filter: u32, s: i32, range: u32) -> bool {
    let kind = mem.r32(filter + 8);
    if kind == 0 {
        return true;
    }
    if s < 0 || s as u32 >= range {
        return false;
    }
    mem.r8(filter + 80 + s as u32 / 8) >> (s as u32 % 8) & 1 != 0
}

/// The import group's host functions.
pub fn resolve(name: &str) -> Option<Native> {
    Some(match name {
        "Raise" => raise as Native,
        "Random" => random as Native,
        "Send" => send as Native,
        "Outcome" => outcome as Native,
        "Self" => self_ as Native,
        "FindMod" => find_mod as Native,
        "Store" => store as Native,
        "StoreSize" => store_size as Native,
        "StoreWrite" => store_write as Native,
        "Log" => log as Native,
        _ => return None,
    })
}

/// The running mod, or the refusal of an import called when no handler runs (section 2).
fn running(h: &mut Host, name: &str) -> Result<u32, crate::wasm::Error> {
    match h.hooks.as_ref().and_then(|k| k.running.as_ref()) {
        Some(r) => Ok(r.mod_index),
        None => Err(err(format!("import hooks.{name}: no handler is running"))),
    }
}

fn reaches(h: &Host, a: u32, n: u64) -> bool {
    a as u64 + n <= h.mem.len() as u64
}

fn raise(c: &mut Caller<'_, Host>, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (hook, args, count, answers) = (ai32(p, 0), ai32(p, 1) as u32, ai32(p, 2), ai32(p, 3) as u32);
    let h = host(c);
    let caller = h.stack.last().map(|(m, _)| *m);
    let Some((reg, k)) = parts(h) else { return refuse("Raise", "the mod set has no hook") };
    let _ = reg;
    if hook < 1 || hook > N as i32 {
        return refuse("Raise", &format!("hook {hook} is not 1 to {N}"));
    }
    let point = POINTS[hook as usize - 1];
    if !caller.is_some_and(|m| k.raises[m as usize] >> hook & 1 != 0) {
        return refuse("Raise", &format!("hook {} is not in the module's raises", point.name));
    }
    if !(0..=MAX_ITEMS as i32).contains(&count) {
        return refuse("Raise", &format!("count {count} is outside 0 to {MAX_ITEMS}"));
    }
    if point.item == 0 && count != 1 {
        return refuse("Raise", &format!("count {count} is not 1 for {}", point.name));
    }
    let words = point.fixed + count as u32 * point.item;
    if words > FIXED_MOST + MAX_ITEMS {
        return refuse("Raise", &format!("{count} items of {} are more than the hook buffer holds", point.name));
    }
    if !reaches(h, args, 4 * words as u64) {
        return refuse("Raise", "the argument list runs past the module memory");
    }
    let answered = point.kind != Kind::Event;
    if answered && !reaches(h, answers, 4 * count as u64) {
        return refuse("Raise", "the answer words run past the module memory");
    }
    let engine: Vec<u32> = if answered { (0..count as u32).map(|i| h.mem.r32(answers + 4 * i)).collect() } else { Vec::new() };
    if point.kind == Kind::Allow && engine.iter().any(|w| *w > 2) {
        return refuse("Raise", "an Allow answer word is not 0, 1 or 2");
    }
    // in a match between people the engine raises these itself, for every player
    let engines = matches!(point.name, "MatchResult" | "MatchEnded") && crate::play::viewer::on();
    if count == 0 || engines {
        ret_i32(r, 0);
        return Ok(());
    }
    let list = h.mem.read(args, 4 * words as usize);
    let changed = dispatch(c, hook as u32, &list, count as u32, &engine)?;
    let h = host(c);
    let mut result = 0;
    if answered {
        for (i, (got, was)) in changed.iter().zip(&engine).enumerate() {
            h.mem.w32(answers + 4 * i as u32, *got);
            let differs = match point.kind {
                Kind::Allow => (*was == 1) != (*got == 1),
                _ => got != was,
            };
            result += differs as i32;
        }
    }
    ret_i32(r, result);
    Ok(())
}

/// Whether a handler that isn't of a dropped mod hears hook `hook` for subject `s`: the test before a raise of the engine's own code.
pub fn wanted(h: &mut Host, hook: u32, s: i32) -> bool {
    let mem = h.mem;
    let range = POINTS[hook as usize - 1].range;
    parts(h).is_some_and(|(reg, k)| k.handlers.iter().any(|x| x.hook == hook && !dropped(&mem, reg, x.mod_index) && holds(&mem, x.filter, s, range)))
}

/// Raises an Allow hook of one item from the engine's own code, which the engine allows: whether it stays allowed. The effects its
/// handlers send are applied at the next `deliver`.
pub fn allowed<C: AsContextMut<Data = Host>>(c: &mut C, hook: u32, words: &[i32]) -> Result<bool, crate::wasm::Error> {
    Ok(value(c, hook, words, 1)? == 1)
}

/// Raises a Value hook from the engine's own code, whose value is `engine`: the handlers' value. Effects as for `allowed`.
pub fn value<C: AsContextMut<Data = Host>>(c: &mut C, hook: u32, words: &[i32], engine: i32) -> Result<i32, crate::wasm::Error> {
    let list: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    Ok(dispatch(c, hook, &list, 1, &[engine as u32])?.first().map_or(engine, |v| *v as i32))
}

/// Notes that player `p` leaves the match; whether it is the first time.
pub fn leaves(h: &mut Host, p: u8) -> bool {
    parts(h).is_some_and(|(_, k)| {
        let first = k.left >> p & 1 == 0;
        k.left |= 1 << p;
        first
    })
}

/// Raises an Event hook from the engine's own code. Effects as for `allowed`.
pub fn tell<C: AsContextMut<Data = Host>>(c: &mut C, hook: u32, words: &[i32]) -> Result<(), crate::wasm::Error> {
    let list: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    dispatch(c, hook, &list, 1, &[])?;
    Ok(())
}

/// Calls the hook's handlers in order with the argument list `list` and combines their answers (sections 4.3 and 4.4): each item's
/// result, for Allow 1 allowed or 0 refused.
fn dispatch<C: AsContextMut<Data = Host>>(c: &mut C, hook: u32, list: &[u8], count: u32, engine: &[u32]) -> Result<Vec<u32>, crate::wasm::Error> {
    let point = POINTS[hook as usize - 1];
    let h = host(c);
    h.mem.write(HOOK_BUFFER, list);
    let subject = h.mem.r32(HOOK_BUFFER + 4 * point.subject) as i32;
    let mem = h.mem;
    let Some((reg, k)) = parts(h) else { return Ok(engine.to_vec()) };
    k.raised += 1;
    let only = (point.name == "ComputerTurn").then(|| player_of(&mem, reg, subject));
    let todo: Vec<usize> = (0..k.handlers.len())
        .filter(|i| {
            let x = &k.handlers[*i];
            let its = only.is_none_or(|m| m == Some(x.mod_index));
            x.hook == hook && its && !dropped(&mem, reg, x.mod_index) && holds(&mem, x.filter, subject, point.range)
        })
        .collect();
    let mut current = engine.to_vec();
    for i in todo {
        let h = host(c);
        let mem = h.mem;
        // an earlier handler of this raise may have dropped the mod
        if parts(h).is_some_and(|(reg, k)| dropped(&mem, reg, k.handlers[i].mod_index)) {
            continue;
        }
        let (cur, out) = match point.kind {
            Kind::Event => (0, 0),
            kind => {
                for (j, w) in current.iter().enumerate() {
                    h.mem.w32(CURRENT + 4 * j as u32, *w);
                    h.mem.w32(OUT + 4 * j as u32, if kind == Kind::Allow { 0 } else { *w });
                }
                (CURRENT, OUT)
            }
        };
        let Some(out_words) = call(c, i, hook, count, cur, out)? else { continue };
        for (j, w) in out_words.iter().enumerate() {
            match point.kind {
                Kind::Allow => {
                    current[j] = match (current[j], *w) {
                        (0, _) => 0,
                        (_, 2) => 0,
                        (_, 1) => 1,
                        (a, _) => a,
                    }
                }
                Kind::Value => current[j] = *w,
                Kind::Event => {}
            }
        }
    }
    if point.kind == Kind::Allow {
        for w in &mut current {
            *w = (*w == 1) as u32;
        }
    }
    Ok(current)
}

/// The value the engine writes in a module's data word `name` before each call.
pub fn data_word(h: &Host, name: &str) -> u32 {
    match name {
        "g_game" => h.game,
        "g_simGlobals" => h.sim,
        "g_extTdf" => u32::from_le_bytes(*b"tdf\0"),
        "g_blockBase" => crate::play::host::BLOCK_BASE,
        "g_modRegion" => h.mod_region.as_ref().map_or(0, |r| r.base),
        _ => 0,
    }
}

/// One handler call: its `out` words when it succeeds, None when it fails (its sends discarded) or traps (its mod dropped).
fn call<C: AsContextMut<Data = Host>>(c: &mut C, i: usize, hook: u32, count: u32, cur: u32, out: u32) -> Result<Option<Vec<u32>>, crate::wasm::Error> {
    let point = POINTS[hook as usize - 1];
    let h = host(c);
    let Some((_, k)) = parts(h) else { return Ok(None) };
    let m = k.handlers[i].mod_index;
    let (answer, script) = match &k.handlers[i].answer {
        Answer::Wasm { module, func } => (Some((*module, *func)), 0),
        Answer::Lua { script } => (None, *script),
    };
    k.running = Some(Running { mod_index: m, may_send: true, tickets: Vec::new() });
    let called = match answer {
        Some((module, func)) => {
            let (words, fuel_set, fuel_get, budget, stack) = {
                let hm = &k.modules[module];
                (hm.data_words.clone(), hm.fuel_set, hm.fuel_get, hm.fuel_budget, hm.stack)
            };
            for (n, a) in &words {
                h.mem.w32(*a, data_word(h, n));
            }
            if let Some((g, top)) = stack {
                crate::wasm::set_global_i32(&mut *c, &g, top as i32).map_err(crate::wasm::error)?;
            }
            let mut res = [Val::I32(0)];
            let called = match fuel_set {
                Some(f) => f.call(&mut *c, &[Val::I64(budget)], &mut []),
                None => Ok(()),
            }
            .and_then(|_| func.call(&mut *c, &[Val::I32(hook as i32), Val::I32(HOOK_BUFFER as i32), Val::I32(count as i32), Val::I32(cur as i32), Val::I32(out as i32)], &mut res))
            .map(|_| match res[0] {
                Val::I32(v) => v,
                _ => 1,
            });
            spent(c, m, fuel_get, budget);
            called
        }
        None => super::lua::handler(c, m, script, hook, point.kind, HOOK_BUFFER, count, cur, out),
    };
    let h = host(c);
    let run = parts(h).and_then(|(_, k)| k.running.take());
    let tickets = run.map(|r| r.tickets).unwrap_or_default();
    let ok = matches!(called, Ok(0));
    let words: Vec<u32> = if point.kind == Kind::Event { Vec::new() } else { (0..count).map(|j| h.mem.r32(out + 4 * j)).collect() };
    let ok = ok && !(point.kind == Kind::Allow && words.iter().any(|w| *w > 2));
    if ok {
        return Ok(Some(words));
    }
    discard(h, m, &tickets);
    match (&called, answer) {
        (Err(e), None) => super::lua::trapped(c, m, e)?,
        (Err(e), Some((module, _))) => {
            if let Some(r) = h.mod_region.as_deref() {
                h.mem.w32(record(r, m), 1);
            }
            if let Some(k) = h.hooks.as_deref() {
                super::author::error("mods: ", k.name(m), &format!("dropped: module {} trapped in {}: {}", k.modules[module].name, point.name, crate::wasm::cause(e)));
            }
        }
        (Ok(_), None) => super::lua::failed(h, m),
        (Ok(_), Some(_)) => {}
    }
    Ok(None)
}

/// Counts the steps of a call for mod `m` that had `budget` of them, while the costs are measured.
pub fn spent<C: AsContextMut<Data = Host>>(c: &mut C, m: u32, fuel_get: Option<Func>, budget: i64) {
    let Some(f) = fuel_get.filter(|_| super::author::costs()) else { return };
    let mut left = [Val::I64(0)];
    if f.call(&mut *c, &[], &mut left).is_err() {
        return;
    }
    let [Val::I64(left)] = left else { return };
    if let Some(t) = host(c).hooks.as_deref_mut().and_then(|k| k.costs.get_mut(m as usize)) {
        t.add((budget - left.max(0)).max(0) as u64);
    }
}

/// Takes a failed handler's sends off the queue: their outcomes become 0, refused.
fn discard(h: &mut Host, m: u32, tickets: &[u32]) {
    let Some((reg, k)) = parts(h) else { return };
    k.queue.retain(|q| !(q.mod_index == m && tickets.contains(&q.ticket)));
    let rec = record(reg, m);
    for t in tickets {
        h.mem.w8(rec + 24 + (t - 1) % 1024, 0);
    }
}

fn random(c: &mut Caller<'_, Host>, _: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let m = running(h, "Random")?;
    let Some((reg, _)) = parts(h) else { return refuse("Random", "no handler is running") };
    let at = record(reg, m) + 8;
    let mut s = h.mem.r64(at);
    let v = splitmix64(&mut s);
    h.mem.write(at, &s.to_le_bytes());
    ret_i32(r, (v >> 32) as i32);
    Ok(())
}

/// btm's own kinds, which no kit has (section 4.5): the kind, its name, the words after it, and the module whose mods build takes it.
type OwnKind = (u32, &'static str, &'static [&'static str], Module);
pub const OWN_KINDS: [OwnKind; 5] = [
    (65536, "PLAYERS_SET_ALLIED", &["unit", "from", "to", "allied"], Module::Players),
    (65537, "WEAPONS_SET_PROJECTILE", &["unit", "shot", "what", "x", "y", "z", "vx", "vy", "vz", "target", "tx", "ty", "tz", "ticks", "owner"], Module::Weapons),
    (65538, "WEAPONS_END_PROJECTILE", &["unit", "shot", "explode"], Module::Weapons),
    (65539, "LOS_RADAR_SET_FULL_SENSORS", &["unit", "player", "on"], Module::LosRadar),
    (65540, "LOS_RADAR_SET_SEE_CLOAKED", &["unit", "player", "on"], Module::LosRadar),
];

/// The size of a kind's payload.
fn payload_size(kind: u32) -> Option<usize> {
    OWN_KINDS.iter().find(|k| k.0 == kind).map(|k| 4 + 4 * k.2.len()).or_else(|| crate::play::routes::payload_size(kind))
}

/// The kind's module (section 4.5), whose `Apply` takes it: the interface its name starts with, for a kind that is not an
/// effect. Orders' group kinds are `ExpandGroupCommand`'s, and its `Apply` refuses them.
pub(super) fn apply_target(kind: u32) -> Option<Module> {
    if let Some(k) = OWN_KINDS.iter().find(|k| k.0 == kind) {
        return Some(k.3);
    }
    use crate::play::routes::kind;
    let name = crate::play::routes_gen::kind_name(kind)?;
    if name.contains("_EFFECT_") || kind == kind::ORDERS_GROUP_COMMAND || kind == kind::ORDERS_GROUP_BUILD {
        return None;
    }
    ["wind_meteors", "los_radar", "economy", "features", "targeting", "map", "players", "ai", "weapons", "orders", "movement", "units", "scripts", "pathfinding"]
        .iter()
        .find(|m| name.starts_with(&format!("{}_", m.to_ascii_uppercase())))
        .and_then(|m| Module::from_name(m))
}

/// The kind of that name, when some module's `Apply` takes it: a manifest's `sends` may name it (`specs/mods.md`, section 2).
pub fn kind_of(name: &str) -> Option<u32> {
    let own = OWN_KINDS.iter().find(|k| k.1 == name).map(|k| k.0);
    own.or_else(|| (0..KINDS_END).find(|k| crate::play::routes_gen::kind_name(*k) == Some(name) && apply_target(*k).is_some()))
}

/// The name of a kind, the kit's or btm's own.
pub fn name_of(kind: u32) -> Option<&'static str> {
    OWN_KINDS.iter().find(|k| k.0 == kind).map(|k| k.1).or_else(|| crate::play::routes_gen::kind_name(kind))
}

fn send(c: &mut Caller<'_, Host>, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (effect, size) = (ai32(p, 0) as u32, ai32(p, 1));
    let h = host(c);
    let m = running(h, "Send")?;
    let may = h.hooks.as_ref().and_then(|k| k.running.as_ref()).is_some_and(|r| r.may_send);
    if !may {
        return refuse("Send", "no handler is running");
    }
    if size < 0 || !reaches(h, effect, size as u64) {
        return refuse("Send", "the effect runs past the module memory");
    }
    let kind = if size >= 4 { h.mem.r32(effect) } else { u32::MAX };
    let bytes = h.mem.read(effect, size as usize);
    let target = apply_target(kind).filter(|t| *t == Module::Pathfinding || h.mods[*t as usize].funcs.contains_key("Apply"));
    let mem = h.mem;
    let Some((reg, k)) = parts(h) else { return refuse("Send", "no handler is running") };
    let listed = k.sends.get(m as usize).is_some_and(|s| s.contains(&(kind as i32)));
    let sized = payload_size(kind) == Some(size as usize);
    let rec = record(reg, m);
    let (sent, first) = (mem.r32(rec + 4), mem.r32(rec + 16));
    let (Some(target), true, true, true) = (target, listed, sized, sent.wrapping_sub(first) < SENDS_PER_TICK) else {
        ret_i32(r, 0);
        return Ok(());
    };
    let ticket = sent + 1;
    mem.w32(rec + 4, ticket);
    mem.w8(rec + 24 + (ticket - 1) % 1024, 2);
    k.queue.push_back(Queued { mod_index: m, ticket, target, effect: bytes });
    if let Some(run) = k.running.as_mut() {
        run.tickets.push(ticket);
    }
    ret_i32(r, ticket as i32);
    Ok(())
}

fn outcome(c: &mut Caller<'_, Host>, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let t = ai32(p, 0);
    let h = host(c);
    let m = running(h, "Outcome")?;
    let Some((reg, _)) = parts(h) else { return refuse("Outcome", "no handler is running") };
    let rec = record(reg, m);
    let sent = h.mem.r32(rec + 4);
    let v = if t <= 0 || t as u32 > sent || (t as u64) + 1024 < sent as u64 + 1 { -1 } else { h.mem.r8(rec + 24 + (t as u32 - 1) % 1024) as i32 };
    ret_i32(r, v);
    Ok(())
}

fn self_(c: &mut Caller<'_, Host>, _: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let m = running(host(c), "Self")?;
    ret_i32(r, m as i32);
    Ok(())
}

fn find_mod(c: &mut Caller<'_, Host>, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let at = ai32(p, 0) as u32;
    let h = host(c);
    running(h, "FindMod")?;
    let all = h.mem.all();
    let Some(n) = all.get(at as usize..).and_then(|s| s.iter().position(|b| *b == 0)) else {
        return refuse("FindMod", "the name runs past the module memory");
    };
    let name = &all[at as usize..at as usize + n];
    let i = h.hooks.as_ref().and_then(|k| k.names.iter().position(|x| x.as_bytes() == name));
    ret_i32(r, i.map_or(-1, |i| i as i32));
    Ok(())
}

/// Mod `m`'s store: its address and size, None when `m` is no index.
pub fn store_of(h: &Host, m: i32) -> Option<(u32, u32)> {
    let reg = h.mod_region.as_deref()?;
    let a = reg.layout.mods.get(usize::try_from(m).ok()?)?;
    Some((reg.base + a.store, a.store_size))
}

fn store(c: &mut Caller<'_, Host>, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    running(h, "Store")?;
    let v = match store_of(h, ai32(p, 0)) {
        Some((a, n)) if n > 0 => a as i32,
        _ => 0,
    };
    ret_i32(r, v);
    Ok(())
}

fn store_size(c: &mut Caller<'_, Host>, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    running(h, "StoreSize")?;
    ret_i32(r, store_of(h, ai32(p, 0)).map_or(0, |(_, n)| n as i32));
    Ok(())
}

fn store_write(c: &mut Caller<'_, Host>, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (offset, src, size) = (ai32(p, 0), ai32(p, 1) as u32, ai32(p, 2));
    let h = host(c);
    let m = running(h, "StoreWrite")?;
    let Some((at, n)) = store_of(h, m as i32) else { return refuse("StoreWrite", "no handler is running") };
    if offset < 0 || size < 0 || offset as u64 + size as u64 > n as u64 {
        ret_i32(r, 0);
        return Ok(());
    }
    if !reaches(h, src, size as u64) {
        return refuse("StoreWrite", "the source runs past the module memory");
    }
    let bytes = h.mem.read(src, size as usize);
    h.mem.write(at + offset as u32, &bytes);
    if let Some(reg) = h.mod_region.as_deref() {
        reg.mark_store(&h.mem, m as usize);
    }
    ret_i32(r, 1);
    Ok(())
}

/// `Log`: a line of the calling mod on the error stream, which nothing in the match can read back.
fn log(c: &mut Caller<'_, Host>, p: &[Val], _: &mut [Val]) -> Result<(), crate::wasm::Error> {
    use super::author::{LOG_BYTES, LOG_LINES};
    let (at, size) = (ai32(p, 0) as u32, ai32(p, 1));
    let h = host(c);
    let m = running(h, "Log")?;
    if size < 0 || !reaches(h, at, size as u64) {
        return refuse("Log", "the text runs past the module memory");
    }
    let (tick, text) = (h.tick, h.mem.read(at, (size as usize).min(LOG_BYTES)));
    let Some(k) = h.hooks.as_deref_mut() else { return Ok(()) };
    let name = k.names[m as usize].clone();
    k.logged[m as usize] = k.logged[m as usize].saturating_add(1);
    match k.logged[m as usize] {
        n if n <= LOG_LINES => eprintln!("{name}: tick {tick}: {}", log_line(&text, size as usize > LOG_BYTES)),
        n if n == LOG_LINES + 1 => eprintln!("{name}: tick {tick}: more than {LOG_LINES} lines in a tick: the others are left out"),
        _ => {}
    }
    Ok(())
}

/// A text as one line: its control characters are spaces, and a character that the limit cut in two is gone.
pub(super) fn log_line(t: &[u8], cut: bool) -> String {
    let whole = match std::str::from_utf8(t) {
        Err(e) if cut && e.error_len().is_none() => &t[..e.valid_up_to()],
        _ => t,
    };
    String::from_utf8_lossy(whole).replace(char::is_control, " ")
}

/// Runs `f` as mod `m`'s handler for every import but `Send`, as the Lua runtime's `Start` and `Load` calls at the match load
/// do (section 2). The Lua integration calls it around each of them.
pub fn as_loading_mod<C: AsContextMut<Data = Host>, T>(c: &mut C, m: u32, f: impl FnOnce(&mut C) -> T) -> T {
    if let Some(k) = host(c).hooks.as_deref_mut() {
        k.running = Some(Running { mod_index: m, may_send: false, tickets: Vec::new() });
    }
    let v = f(c);
    if let Some(k) = host(c).hooks.as_deref_mut() {
        k.running = None;
    }
    v
}

/// The mods' load point (section 3.5): after row 13 of the match load and before row 14. The Lua runtime's `Start` and
/// `Load` calls, then the handler filter records, a Lua handler's written by its `Filter` call, then the interest bitsets.
pub fn load_point<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(), String> {
    // a session's next match on the same machine counts from nothing
    if let Some(k) = host(c).hooks.as_deref_mut() {
        k.costs.iter_mut().for_each(|t| *t = Default::default());
        k.logged.fill(0);
    }
    super::lua::load(c)?;
    let h = host(c);
    let Some(r) = h.mod_region.as_deref() else { return Ok(()) };
    r.write_records(&h.mem);
    let lua: Vec<(usize, u32, u32, u32, u32)> = h
        .hooks
        .as_deref()
        .map(|k| {
            k.handlers
                .iter()
                .enumerate()
                .filter_map(|(i, x)| match x.answer {
                    Answer::Lua { script } => Some((i, x.mod_index, script, x.hook, x.filter)),
                    Answer::Wasm { .. } => None,
                })
                .collect()
        })
        .unwrap_or_default();
    super::lua::filters(c, &lua)?;
    let h = host(c);
    if let Some(r) = h.mod_region.as_deref() {
        r.write_bitsets(&h.mem);
    }
    Ok(())
}

/// At the tick counter's increment: every mod's `tickFirst` becomes its `sent` (section 4.5), and its lines of `Log` are counted anew.
pub fn new_tick(h: &mut Host) {
    if let Some(k) = h.hooks.as_deref_mut() {
        k.logged.fill(0);
        if super::author::costs() {
            k.costs.iter_mut().for_each(super::author::Track::close);
        }
    }
    let Some(r) = h.mod_region.as_deref() else { return };
    for a in &r.layout.mods {
        let rec = r.base + a.record;
        h.mem.w32(rec + 16, h.mem.r32(rec + 4));
    }
}

/// Applies the sent effects once a module run ends, oldest first, each in a run of its own (section 4.5). Effects sent while
/// they are applied join the same queue.
pub fn deliver<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(), crate::wasm::Error> {
    super::lua::report(c)?;
    let Some(k) = host(c).hooks.as_deref_mut() else { return Ok(()) };
    if k.delivering || k.queue.is_empty() {
        return Ok(());
    }
    k.delivering = true;
    let r = deliver_all(c);
    if let Some(k) = host(c).hooks.as_deref_mut() {
        k.delivering = false;
    }
    r
}

fn deliver_all<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(), crate::wasm::Error> {
    loop {
        let Some(q) = host(c).hooks.as_deref_mut().and_then(|k| k.queue.pop_front()) else { return Ok(()) };
        let apply = host(c).mods[q.target as usize].funcs.get("Apply").cloned();
        let void = apply.is_some_and(|f| crate::wasm::result_type(&f, &*c).is_none());
        let by = host(c).hooks.as_deref().map_or(String::new(), |k| k.name(q.mod_index).to_string());
        let got = crate::play::machine::apply_from(c, q.target, &q.effect, &by)?;
        let h = host(c);
        if let Some(reg) = h.mod_region.as_deref() {
            h.mem.w8(record(reg, q.mod_index) + 24 + (q.ticket - 1) % 1024, (void || got != 0) as u8);
        }
    }
}
