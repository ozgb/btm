//! Malformed events (ozgb/btm#25): one that names no unit where its kind needs one, a unit offset that isn't a unit, or a player outside
//! the range its kind allows, changes nothing and doesn't trap. Every kind of `routes_gen` a module takes is given to its module in a
//! running match, on made game data (`made-data`), so a kind or a field this file doesn't know fails the test until it is added here.
use super::events_digest::Digest;
use super::host::*;
use super::layout_gen as L;
use super::machine::*;
use super::routes::{self, kind::*, Module, Src, Target};
use super::routes_gen;
use super::{load, run, scenario, setup, tick};
use crate::wasm::Store;

/// What a field of an event names, and so which values are malformed.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Names {
    /// A unit, or none (0) where the kind allows it.
    Unit { or_none: bool },
    /// A player from 0 to this one.
    Player(u32),
    /// Another record of the block: an order, a move target, a unit reference, an aim callback, a piece state.
    Record { or_none: bool },
    /// Nothing the module reads as a unit, a player or a record.
    Nothing,
}

const UNIT: Names = Names::Unit { or_none: false };
const UNIT_OR_NONE: Names = Names::Unit { or_none: true };
const RECORD: Names = Names::Record { or_none: false };

/// The limits the specs state for each event ("`Apply`" of each module's spec), by the field's name, without an index.
fn names(kind: u32, field: &str) -> Names {
    match (kind, field) {
        (ECONOMY_RESET | ECONOMY_REQUEST | ECONOMY_SPEND | ECONOMY_INCOME, "unit") => UNIT_OR_NONE,
        // only the header names a unit, and the kind doesn't use it
        (MAP_PASS_MAPS | MAP_SET_SEA_LEVEL | MAP_SET_EDGE, "unit") => Names::Nothing,
        (PLAYERS_KILL_UNITS | PLAYERS_TRANSFER..=PLAYERS_SET_WATCHING, "unit") => Names::Nothing,
        (AI_PLAN..=AI_RELOAD_PROFILES, "unit") => Names::Nothing,
        (WEAPONS_AIM_DONE | WEAPONS_AREA_DAMAGE | WEAPONS_SPAWN, "unit") => Names::Nothing,
        (ORDERS_STATUS_FLAGS, "unit") => Names::Nothing,
        (MOVEMENT_DESTROY_TARGET | MOVEMENT_SET_ALTITUDE | MOVEMENT_SET_APPROACH_RADIUS | MOVEMENT_SET_HEADING, "unit") => Names::Nothing,
        (UNITS_UNLINK | SCRIPTS_FREE_STATE | SCRIPTS_INIT_STATE, "unit") => Names::Nothing,
        (UNITS_CREATE | UNITS_KILL_ALL | UNITS_RELOAD_TYPE, "unit") => UNIT_OR_NONE,
        (_, "unit") => UNIT,
        (TARGETING_SET_UNIT, "target") => UNIT,
        (ORDERS_ADD | ORDERS_COMMAND | ORDERS_GROUP_COMMAND | UNITS_ATTACH_TO_PIECE, "target") => UNIT_OR_NONE,
        // a group build reads no target, and the AI no attacker
        (ORDERS_GROUP_BUILD, "target") | (AI_REACT_TO_ATTACK, "attacker") => Names::Nothing,
        (_, "source" | "attacker" | "builder") => UNIT_OR_NONE,
        (MOVEMENT_SET_TARGET, "target") => Names::Record { or_none: true },
        (MOVEMENT_DESTROY_TARGET | MOVEMENT_SET_ALTITUDE | MOVEMENT_SET_APPROACH_RADIUS | MOVEMENT_SET_HEADING, "target") => RECORD,
        (_, "order" | "ref" | "callback" | "state") if kind != SCRIPTS_START && kind != MOVEMENT_LOAD => RECORD,
        (PLAYERS_KILL_UNITS | UNITS_CREATE, "player") | (PLAYERS_TRANSFER, "from" | "to") | (FEATURES_PLACE, "owner") => Names::Player(10),
        (_, "player" | "from" | "to" | "owner") => Names::Player(9),
        (_, "account" | "add" | "all" | "amount" | "angles" | "announce" | "args" | "bank" | "buildLeft" | "callback" | "cell") => Names::Nothing,
        (_, "clear" | "count" | "damage" | "damageKind" | "delta" | "difficulties" | "direction" | "dying" | "energy" | "event") => Names::Nothing,
        (_, "eyeHeight" | "feature" | "fields" | "fireOrder" | "fix" | "flags" | "force" | "form" | "frameIdx" | "group" | "hasPos") => Names::Nothing,
        (_, "hasScale" | "heading" | "health" | "hitPoints" | "buildPercent" | "index" | "level" | "lifetime" | "limit" | "mask") => Names::Nothing,
        (_, "max" | "metal" | "min" | "mode" | "moveOrder" | "moved" | "name" | "open" | "params" | "piece" | "pitch" | "pos" | "pose") => Names::Nothing,
        (_, "present" | "queue" | "record" | "reset" | "resource" | "resources" | "result" | "rot" | "scale" | "selfDestruct" | "set") => Names::Nothing,
        (_, "sightDistance" | "size" | "speed" | "squad" | "stamp" | "state" | "steps" | "stockpiles" | "ticks" | "type" | "types") => Names::Nothing,
        (_, "units" | "until" | "update" | "value" | "vel" | "victory" | "watching" | "weapon" | "which" | "x" | "xOrUnit" | "z") => Names::Nothing,
        (_, "zOrSentinel") => Names::Nothing,
        _ => panic!("{}: say here whether its field `{field}` names a unit, a player or a record", kind_name(kind)),
    }
}

fn kind_name(kind: u32) -> &'static str {
    routes_gen::kind_name(kind).unwrap()
}

/// The module that takes an event kind, by the start of its name; none for an effect, which only the route table takes.
fn taker(kind: u32) -> Option<Module> {
    let name = kind_name(kind);
    if name.contains("_EFFECT_") {
        return None;
    }
    let m = Module::INBOX_ORDER.into_iter().find(|m| name.starts_with(&format!("{}_", m.name().to_ascii_uppercase())));
    Some(m.unwrap_or_else(|| panic!("{name} is no module's")))
}

/// The kinds of the interface headers.
fn kinds() -> impl Iterator<Item = u32> {
    (0..0x1_0000).filter(|k| routes::payload_size(*k).is_some())
}

/// The fields of a kind that hold one word, each with its name without an index or a member.
fn words(kind: u32) -> Vec<(&'static str, &'static str, usize)> {
    let all = routes::fields_of(kind).unwrap();
    let whole = |f: &str| !all.iter().any(|g| g.0.len() > f.len() && g.0.starts_with(f) && b".[".contains(&g.0.as_bytes()[f.len()]));
    all.iter().filter(|f| f.0 != "kind" && f.2 == 4 && whole(f.0)).map(|f| (f.0, f.0.split(['.', '[']).next().unwrap(), f.1)).collect()
}

/// A match with a unit of each sort, and what a well-formed event of it names.
struct Match {
    m: Machine,
    sc: scenario::Scenario,
    digest: Digest,
    game_type: u32,
    tick: u32,
    /// Block offsets: a unit on its way to a place, one that attacks `enemy`, a builder, a factory and the enemy. No unit has a later record
    /// than `mover`.
    mover: u32,
    attacker: u32,
    builder: u32,
    shop: u32,
    enemy: u32,
    /// A cell with a feature, and a feature with a model.
    rock: u32,
    wreck: u32,
}

const START: u32 = 40;

impl Match {
    fn new(game: &std::path::Path) -> Match {
        let [(red, _), (blue, _)] = btm_made_data::SIDES;
        let text = format!(
            "game_type 2\nmap {}\ngame_seed 7\ncrt_seed 9\nstart_positions fixed\nticks 1000\nplayer0.controller human\nplayer0.side {red}\n\
            player1.controller human\nplayer1.side {blue}\nspawn 1 1 BLUHAND 900 700\nspawn 1 1 BLUSHOP 1000 900\nspawn 1 1 BLUCART 800 700\n\
            spawn 1 1 BLUCART 700 700\nspawn 1 0 REDPOST 1000 700\norder 2 1:BLUCART:1 attack 0:REDPOST:1\norder 2 1:BLUCART:2 move 1400 700\n",
            btm_made_data::MAP
        );
        let sc = scenario::parse("malformed", &text).unwrap();
        let mut m = Machine::new().unwrap();
        m.init_state();
        let c = &mut m.store;
        let mut files = files::vfs::GameFiles::new(game.to_str().unwrap());
        files.mount();
        host(c).files = Some(files);
        host(c).seed_stream(0, sc.crt_seed);
        host(c).test_mode = true;
        host(c).gw16(L::Game::uiOptionFlags, 0x000c);
        let mut digest = Digest::new();
        let sides = setup::load_sides(c);
        setup::alloc_records(c).unwrap();
        call_void(c, Module::Orders, "RegisterAllOrderTypes", &[]).unwrap();
        end_process_load(c);
        let mut st = setup::setup_match(c, &sc, sides).unwrap();
        run::setup_game_record(c, &sc, &mut st).unwrap();
        load::load_match(c, &sc, &st, &mut digest).unwrap();
        let game_type = st.game_type;
        let mut m = Match { m, sc, digest, game_type, tick: 0, mover: 0, attacker: 0, builder: 0, shop: 0, enemy: 0, rock: 0, wreck: 0 };
        while m.tick < START {
            m.step();
        }
        let of = |name: &str, nth: usize| {
            let h = m.m.store.data();
            let is = |u: u32| {
                let def = h.blk(h.mem.r32(h.blk(u) + L::Unit::def));
                h.mem.r16(h.blk(u) + L::Unit::unitDefIndex) != 0 && h.mem.field_str(def + L::UnitDef::unitname, 32) == name.as_bytes()
            };
            m.pool().filter(|u| is(*u)).nth(nth).unwrap_or_else(|| panic!("no {name}"))
        };
        let (mover, attacker, builder, shop, enemy) = (of("BLUCART", 1), of("BLUCART", 0), of("BLUHAND", 0), of("BLUSHOP", 0), of("REDPOST", 0));
        let h = m.m.store.data();
        let cells = h.blk(h.g32(L::Game::cells));
        let mut all = 0..h.g32(L::Game::width) * h.g32(L::Game::height);
        let rock = all.find(|i| h.mem.r16(cells + i * L::Cell::SIZE + L::Cell::feature) < 0xfffb).expect("no feature on the map");
        let types = h.blk(h.g32(L::Game::features));
        let named = |i: &u32| h.mem.field_str(types + i * L::Feature::SIZE + L::Feature::name, 128) == b"BLUCART_DEAD";
        let wreck = (0..h.g32(L::Game::featureCount)).find(named).expect("no wreck");
        Match { mover, attacker, builder, shop, enemy, rock, wreck, ..m }
    }

    fn c(&mut self) -> &mut Store<Host> {
        &mut self.m.store
    }

    /// The offsets of the unit table's records.
    fn pool(&self) -> impl Iterator<Item = u32> {
        let h = self.m.store.data();
        (h.g32(L::Game::units)..=h.g32(L::Game::unitsEnd)).step_by(L::Unit::SIZE as usize)
    }

    fn step(&mut self) -> u64 {
        self.tick += 1;
        let (n, c) = (self.tick, &mut self.m.store);
        host(c).set_game_tick(n);
        host(c).in_tick = false;
        tick::before_step(c, &self.sc, self.game_type, n);
        run::scripted_lines(c, &self.sc, n).unwrap();
        tick::logic(c, &mut self.digest).unwrap_or_else(|e| panic!("tick {n}: {e}"));
        tick::drain(c, &mut self.digest, "sharing");
        self.hash()
    }

    fn hash(&mut self) -> u64 {
        run::rows_for(self.c()).unwrap().tick
    }

    /// The block, with every record of the match, its random streams and its sim events.
    fn block(&self) -> &[u8] {
        let h = self.m.store.data();
        &h.mem.all()[BLOCK_BASE as usize..h.block_extent() as usize]
    }

    /// The value a well-formed event has in a field.
    fn plain(&self, kind: u32, field: &str, base: &str) -> u32 {
        let h = self.m.store.data();
        let r = |unit: u32, off: u32| h.mem.r32(h.blk(unit) + off);
        let structure = matches!(kind, MAP_SET_YARD | UNITS_FINISH_CONSTRUCTION);
        match (names(kind, base), base) {
            (Names::Unit { .. }, "unit") if structure => self.shop,
            (Names::Unit { .. }, "unit") if (TARGETING_SET_UNIT..=TARGETING_LOAD).contains(&kind) => self.attacker,
            (Names::Unit { .. }, "unit") if kind == ORDERS_GROUP_BUILD => self.builder,
            (Names::Unit { .. }, "unit") => self.mover,
            (Names::Unit { .. }, "builder") => self.builder,
            (Names::Unit { .. }, _) => self.enemy,
            (Names::Player(_), "to") => 1,
            (Names::Player(_), _) => 0,
            (Names::Record { .. }, "order") => r(self.mover, L::Unit::list),
            (Names::Record { .. }, "ref") => r(self.attacker, L::Unit::list) + L::Order::link,
            (Names::Record { .. }, "callback") => self.mover + L::Unit::weapons + L::UnitWeaponSlot::aimCob,
            (Names::Record { .. }, "state") => r(self.mover, L::Unit::state),
            (Names::Record { .. }, _) => {
                let goal = h.mem.r32(h.blk(r(self.mover, L::Unit::motion)) + L::UnitMotion::obj);
                h.mem.r32(h.blk(goal) + L::PathGoal::target)
            }
            // positions have 16 fractional bits, and a cell 16 of what is before them
            (Names::Nothing, "pos") if kind == FEATURES_RECLAIM && field != "pos[1]" => self.plain(kind, "", if field == "pos[0]" { "x" } else { "z" }) << 20,
            (Names::Nothing, "pos") => r(self.mover, L::Unit::pos + (field.as_bytes()[field.len() - 2] - b'0') as u32 * 4),
            (Names::Nothing, "type") if (ORDERS_ADD..=ORDERS_GROUP_BUILD).contains(&kind) => 26,
            (Names::Nothing, "x") => self.rock % h.g32(L::Game::width),
            (Names::Nothing, "z") => self.rock / h.g32(L::Game::width),
            (Names::Nothing, "feature") => self.wreck,
            (Names::Nothing, "amount" | "energy" | "metal" | "scale") => 1f32.to_bits(),
            (Names::Nothing, "set" | "clear" | "weapon" | "piece" | "callback") => 0,
            (Names::Nothing, _) => 1,
        }
    }

    fn event(&self, kind: u32) -> Vec<u8> {
        let mut ev = vec![0; routes::payload_size(kind).unwrap()];
        ev[..4].copy_from_slice(&kind.to_le_bytes());
        for (field, base, at) in words(kind) {
            ev[at..at + 4].copy_from_slice(&self.plain(kind, field, base).to_le_bytes());
        }
        if let Some((at, 32)) = routes::field(kind, "name") {
            let name: &[u8] = if kind == ORDERS_QUEUE_BUILD { b"BLUCART" } else { b"Create" };
            ev[at..at + name.len()].copy_from_slice(name);
        }
        ev
    }

    /// The malformed values of a field.
    fn bad(&self, kind: u32, what: Names) -> Vec<u32> {
        let h = self.m.store.data();
        let (first, last, size) = (h.g32(L::Game::units), h.g32(L::Game::unitsEnd), L::Unit::SIZE);
        // a unit's second word, the records before and after the table, the end of the block's room, and past every memory
        let unit = [self.mover + 4, first - size, last + size, BLOCK_MAX - size, 0x8000_0000, 0u32.wrapping_sub(size)];
        let none = |or_none: bool| if or_none { vec![] } else { vec![0] };
        match what {
            Names::Unit { or_none } => [none(or_none), unit.to_vec()].concat(),
            // the reference reads the low byte
            Names::Player(last) if kind == UNITS_CREATE => vec![last + 1, 255],
            Names::Player(last) => vec![last + 1, 255, 256, 0x8000_0000, u32::MAX],
            // what a piece state is, the module can't tell
            Names::Record { or_none } if matches!(kind, SCRIPTS_FREE_STATE | SCRIPTS_INIT_STATE) => none(or_none),
            Names::Record { or_none } => [none(or_none), vec![self.mover + 4, BLOCK_MAX - 4, 0x8000_0000, u32::MAX - 3]].concat(),
            Names::Nothing => vec![],
        }
    }

    /// Gives `m` an event, with economy's SPEND as the import that takes it.
    fn give(&mut self, m: Module, ev: &[u8]) -> Result<i32, String> {
        let c = self.c();
        let kind = u32::from_le_bytes(ev[..4].try_into().unwrap());
        let r = if kind == ECONOMY_SPEND {
            let mark = host(c).scratch_top;
            let at = host(c).scratch_put(ev).unwrap();
            let r = call_i(c, m, "Spend", &[at as i32]);
            host(c).scratch_top = mark;
            r
        } else if kind == UNITS_RELOAD_TYPE {
            // a reload runs inside the load bracket the console's reload opens
            load_begin(c, crate::engine::LOAD_RELOAD)?;
            let r = apply_event(c, m, ev);
            load_end(c, crate::engine::LOAD_RELOAD);
            r
        } else {
            apply_event(c, m, ev)
        };
        r.map_err(|e| format!("trapped: {e}"))
    }

    /// Runs `f`, which must change nothing, and puts the block back when it did.
    fn unchanged(&mut self, said: &str, wrong: &mut Vec<String>, f: impl FnOnce(&mut Match) -> Result<(), String>) {
        let before = self.block().to_vec();
        let queued = |m: &Match| m.m.store.data().inbox.iter().map(|q| q.len()).sum::<usize>();
        let waiting = queued(self);
        let done = f(self);
        let after = self.block();
        let at = (0..before.len().max(after.len()) / 4096 + 1).find(|p| before.chunks(4096).nth(*p) != after.chunks(4096).nth(*p));
        let mut why = done.err().into_iter().collect::<Vec<_>>();
        if let Some(p) = at {
            why.push(format!("wrote the block near {:#x}", p * 4096));
        }
        if queued(self) != waiting {
            why.push("published".to_string());
        }
        if !why.is_empty() {
            wrong.push(format!("{said}: {}", why.join(", ")));
            self.put_back(&before);
        }
    }

    fn put_back(&mut self, before: &[u8]) {
        let h = self.m.store.data_mut();
        let end = (h.block_extent() - BLOCK_BASE) as usize;
        h.mem.fill(BLOCK_BASE + before.len() as u32, end.saturating_sub(before.len()), 0);
        h.mem.write(BLOCK_BASE, before);
        h.fatal = None;
        h.inbox.iter_mut().for_each(|q| q.clear());
    }
}

/// Runs `f` with the made game's folder, on a stack for the core's modules, which call each other deeply.
fn with_game(name: &str, f: impl FnOnce(&std::path::Path) + Send + 'static) {
    let dir = std::env::temp_dir().join(format!("btm-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    btm_made_data::write(&dir).unwrap();
    let game = dir.clone();
    let done = std::thread::Builder::new().stack_size(1 << 28).spawn(move || f(&game)).unwrap().join();
    let _ = std::fs::remove_dir_all(&dir);
    if let Err(e) = done {
        std::panic::resume_unwind(e);
    }
}

#[test]
fn a_malformed_event_changes_nothing() {
    with_game("malformed-events", |game| {
        let mut m = Match::new(game);
        let (hash, mut wrong, mut n) = (m.hash(), Vec::new(), 0);
        for kind in kinds() {
            let Some(to) = taker(kind) else { continue };
            for (field, base, at) in words(kind) {
                for v in m.bad(kind, names(kind, base)) {
                    let mut ev = m.event(kind);
                    ev[at..at + 4].copy_from_slice(&v.to_le_bytes());
                    n += 1;
                    m.unchanged(&format!("{} with {field} {v:#x}", kind_name(kind)), &mut wrong, |m| match m.give(to, &ev)? {
                        0 => Ok(()),
                        r => Err(format!("outcome {r}")),
                    });
                }
            }
        }
        assert!(wrong.is_empty(), "{} of {n} malformed events:\n{}", wrong.len(), wrong.join("\n"));
        assert_eq!(m.hash(), hash);
    });
}

/// What a module may publish: each publisher and kind of the route table, with the words of the effect that reach an event's unit, player
/// or record, and the event's kind and field.
fn effects() -> Vec<(Module, u32, Vec<(usize, u32, Names)>)> {
    let mut out: Vec<(Module, u32, Vec<(usize, u32, Names)>)> = Vec::new();
    for row in routes::all_routes() {
        let (kind, from): (u32, Vec<(usize, usize)>) = match row.target {
            Target::AsPublished => (row.kind, words(row.kind).iter().map(|w| (w.2, w.2)).collect()),
            Target::Event { kind, ops, .. } => {
                let copied = ops.iter().filter_map(|o| match o.src {
                    Src::Copy { off, size: 4 } => Some((off, o.dst_off)),
                    _ => None,
                });
                (kind, copied.collect())
            }
            // the changed cells, which name neither
            Target::Slot { .. } => continue,
        };
        if out.last().is_none_or(|(p, k, _)| (*p, *k) != (row.publisher, row.kind)) {
            out.push((row.publisher, row.kind, Vec::new()));
        }
        for (off, at) in from {
            let base = words(kind).iter().find(|w| w.2 == at).unwrap().1;
            match names(kind, base) {
                Names::Nothing => {}
                what => out.last_mut().unwrap().2.push((off, kind, what)),
            }
        }
    }
    out.retain(|e| !e.2.is_empty());
    out
}

impl Match {
    /// An effect whose every unit, player and record is malformed, in the `n`th way.
    fn bad_effect(&self, kind: u32, words: &[(usize, u32, Names)], n: usize) -> Vec<u8> {
        let mut e = vec![0; routes::payload_size(kind).unwrap()];
        e[..4].copy_from_slice(&kind.to_le_bytes());
        for (off, to, what) in words {
            let bad = self.bad(*to, *what);
            e[*off..off + 4].copy_from_slice(&bad[n % bad.len()].to_le_bytes());
        }
        e
    }
}

/// The ways of `Match::bad`, of which a unit has the most.
const WAYS: usize = 7;

#[test]
fn a_module_that_publishes_malformed_effects_changes_nothing() {
    with_game("malformed-effects", |game| {
        const TICKS: u32 = 60;
        let mut clean = Match::new(game);
        let hashes: Vec<u64> = (0..TICKS).map(|_| clean.step()).collect();
        drop(clean);

        let mut m = Match::new(game);
        let mut wrong = Vec::new();
        for (from, kind, words) in effects() {
            for n in 0..WAYS {
                let e = m.bad_effect(kind, &words, n);
                m.unchanged(&format!("{}'s {}, way {n}", from.name(), kind_name(kind)), &mut wrong, |m| publish(m.c(), from, &e).map_err(|e| format!("trapped: {e}")));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        // as if they were published in the tick, so that the modules' inboxes hold them
        for (n, hash) in hashes.into_iter().enumerate() {
            for (from, kind, words) in effects() {
                let e = m.bad_effect(kind, &words, n);
                host(m.c()).in_tick = true;
                publish(m.c(), from, &e).unwrap();
            }
            assert_eq!(m.step(), hash, "tick {}", m.tick);
        }
    });
}

/// What the made match gives no use for: wind_meteors' `Apply` has no outcome; the hit fells no feature; the sharing kinds need a match
/// over a network; a unit is linked already; and the target of the mover's order isn't a move target.
const NOT_TAKEN: [u32; 13] = [
    FEATURES_DAMAGE,
    WIND_METEORS_ENABLE,
    WIND_METEORS_DISABLE,
    WIND_METEORS_PARAMS,
    WIND_METEORS_START,
    WIND_METEORS_LIMITS,
    WIND_METEORS_RESET,
    LOS_RADAR_SHARE_MAPPING,
    LOS_RADAR_SHARE_RADAR,
    MAP_BUCKET_PREPEND,
    MOVEMENT_SET_ALTITUDE,
    MOVEMENT_SET_APPROACH_RADIUS,
    MOVEMENT_SET_HEADING,
];

/// The events of the test above are malformed by the one word it changes: without it each is taken, by a unit in the table's last record
/// too.
#[test]
fn the_same_events_well_formed_are_taken() {
    with_game("well-formed-events", |game| {
        let mut m = Match::new(game);
        let h = m.m.store.data();
        h.gw32(L::Game::unitsEnd, m.mover);
        h.gw16(L::Game::poolCount, ((m.mover - h.g32(L::Game::units)) / L::Unit::SIZE + 1) as u16);
        let before = m.block().to_vec();
        let mut refused = Vec::new();
        for kind in kinds() {
            let Some(to) = taker(kind) else { continue };
            let ev = m.event(kind);
            let done = m.give(to, &ev);
            if done != Ok(NOT_TAKEN.contains(&kind) as i32 ^ 1) {
                refused.push((kind_name(kind), done));
            }
            m.put_back(&before);
        }
        assert!(refused.is_empty(), "{refused:#?}");
    });
}
