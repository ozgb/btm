//! The setup and the load of a match through the engine module's `Setup` and `Next` slots (`specs/engine-core.md`, section 4.1, "The setup and
//! the load"; `kit:docs/module-abi.md`, section 19): the core copies the scenario to the scratch area, calls `Setup`, then calls `Next` until it
//! returns 0 and makes the calls its records name. What the core makes itself (the player records, the class word table, the brackets, the
//! start units) is run between the records, where the plan's lines put it.
use super::host::*;
use super::layout_gen as L;
use super::load;
use super::machine::*;
use super::routes::Module;
use super::scenario::Scenario;
use super::setup::Setup;
use crate::wasm::AsContextMut;
use std::collections::VecDeque;
use std::sync::OnceLock;

/// A record of `Next` (`kit:docs/module-abi.md`, section 19, "A record"): ten words.
#[derive(Clone, Copy, Debug)]
pub struct Rec {
    pub entry: u32,
    pub slot: u32,
    pub flags: u32,
    pub kinds: u32,
    pub args: [u32; 6],
}

/// The progress of one run of `Next`, which the host keeps.
#[derive(Default)]
pub struct PlanRun {
    /// the records of the last batch that are not made yet
    pub pending: VecDeque<Rec>,
    /// the result of the last record of the last batch made
    pub last: i32,
    /// `Next` has returned 0
    pub done: bool,
    /// `mission.LoadMissionByName` was made
    pub mission: bool,
    /// the lines of the plan, when a gate call wants them
    pub lines: Option<Vec<String>>,
    /// the start units are made and the records after them have not run their natives yet
    pub after_start: bool,
    /// a bracket the records opened is not closed yet
    pub bracket: bool,
}

fn manifest() -> &'static Vec<(String, Vec<String>)> {
    static M: OnceLock<Vec<(String, Vec<String>)>> = OnceLock::new();
    M.get_or_init(|| {
        let v: serde_json::Value = serde_json::from_str(include_str!("manifest.json")).unwrap_or_default();
        v["modules"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|m| {
                        let name = m["name"].as_str().unwrap_or("").to_string();
                        let ex = m["exports"].as_array().map(|e| e.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
                        (name, ex)
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

fn names(r: &Rec) -> Option<(Module, &'static str)> {
    let (m, ex) = manifest().get(r.entry as usize)?;
    Some((Module::from_name(m)?, ex.get(r.slot as usize)?.as_str()))
}

fn rec_at(h: &Host, at: u32) -> Rec {
    let w = |i: u32| h.mem.r32(at + 4 * i);
    Rec { entry: w(0), slot: w(1), flags: w(2), kinds: w(3), args: [w(4), w(5), w(6), w(7), w(8), w(9)] }
}

/// The kinds of the arguments of a slot of the plan (module-abi.md, section 19, the table of "What a record may call"): 0 `int`,
/// 1 `block offset`; `None` for a slot outside the table.
fn arg_kinds(m: Module, slot: &str) -> Option<&'static [u32]> {
    Some(match (m, slot) {
        (Module::Units, "RefreshUnitInfo" | "InitUnitCategories" | "LoadUnitTypes" | "LoadDownloadMenus" | "AllocateUnitMemory")
        | (Module::Features, "LoadFeatureFileList" | "NopAfterFeatureEnum" | "ResolveFeatureLinks" | "FreeFeatureFileList")
        | (Module::Weapons, "AllocWeaponArray" | "LoadWeaponTypes" | "InitExplosions")
        | (Module::LosRadar, "LoadTntMap" | "InitRadar")
        | (Module::WindMeteors, "InitMeteors")
        | (Module::Players, "InitPlayers" | "InitPlayerResources" | "RebuildAIFeatureCells") => &[],
        (Module::Mission, "SetMissionType")
        | (Module::WindMeteors, "UpdateWind")
        | (Module::Players, "UpdatePlayersOnStream")
        | (Module::Engine, "MoveClass") => &[0],
        (Module::Mission, "LoadCampaign" | "LoadMissionByName") => &[1],
        (Module::Pathfinding | Module::Economy | Module::Players | Module::LosRadar, "RegionSize") => &[1],
        (Module::Units, "GetMovementLimits") | (Module::Map, "BuildAllPassMaps") | (Module::WindMeteors, "Apply") => &[1, 0],
        (Module::Economy | Module::LosRadar | Module::Players | Module::Pathfinding, "Init") => &[1, 1, 0],
        _ => return None,
    })
}

/// The refusals of a record that module-abi.md, section 19, "Its refusals", states. `bracket` is whether a bracket is open.
fn check(r: &Rec, bracket: &mut bool, block_size: u32) -> Result<(), String> {
    let Some((mname, ex)) = manifest().get(r.entry as usize) else { return Err(format!("Next: unknown entry {}.", r.entry)) };
    let Some(sname) = ex.get(r.slot as usize) else { return Err(format!("Next: unknown slot {} of entry {}.", r.slot, r.entry)) };
    let not_slot = || format!("Next: {mname}.{sname} is not a slot of the plan.");
    let m = Module::from_name(mname).ok_or_else(not_slot)?;
    let kinds = arg_kinds(m, sname).ok_or_else(not_slot)?;
    let n = (r.kinds & 15) as usize;
    let kind_name = |k: u32| if k == 1 { "block offset" } else { "int" };
    for i in 0..n.max(kinds.len()).min(6) {
        let want = kinds.get(i).copied();
        if i >= n || want != Some((r.kinds >> (4 + 2 * i)) & 3) {
            return Err(format!("Next: argument {i} of {mname}.{sname} is not a {}.", kind_name(want.unwrap_or(0))));
        }
        if want == Some(1) && r.args[i] >= block_size {
            return Err("Next: a block offset is past the block.".to_string());
        }
    }
    if n != kinds.len() {
        return Err(format!("Next: argument {} of {mname}.{sname} is not a {}.", kinds.len().min(n), kind_name(0)));
    }
    let kind = (r.flags >> 4) & 3;
    if r.flags & 1 != 0 {
        if kind != 1 {
            return Err("Next: the bracket of the record is not the match load's.".to_string());
        }
        *bracket = true;
    }
    if r.flags & 2 != 0 {
        if !*bracket || kind != 1 {
            return Err("Next: the bracket of the record is not the match load's.".to_string());
        }
        *bracket = false;
    }
    Ok(())
}

/// The scenario's text as `Setup` reads it: the lines of the keys that btm itself reads (the mods', the shared sight, a player's name)
/// are emptied, so that the line numbers a refusal names stay those of the file.
pub fn kit_lines(text: &[u8]) -> Vec<u8> {
    // the line as `Setup` lexes it (P1): the key after the blanks (space, TAB) up to the first of the six white bytes, a value after it
    // that is not empty; a line `Setup` would refuse, or a key it does not know that btm does not read, is left for it to judge
    let own = |line: &[u8]| {
        let line = &line[..line.len().min(511)];
        let rest = &line[line.iter().take_while(|b| matches!(**b, b' ' | b'\t')).count()..];
        let klen = rest.iter().take_while(|b| !matches!(**b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')).count();
        let key = &rest[..klen];
        let val = rest.get(klen + 1..).unwrap_or(&[]);
        let val = &val[val.iter().take_while(|b| matches!(**b, b' ' | b'\t')).count()..];
        // the value ends at the line's end or its NUL
        let val = &val[..val.iter().position(|b| *b == 0).unwrap_or(val.len())];
        if val.iter().all(|b| matches!(*b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')) {
            return false;
        }
        let mods = cfg!(feature = "mods");
        matches!(key, b"ai_mod" | b"ai_mod_players")
            || (mods && matches!(key, b"mod" | b"mod_setting" | b"mod_set" | b"client_mod" | b"client_mod_policy" | b"share_sight"))
            || key.strip_prefix(b"player").and_then(|k| k.get(1..).map(|r| (k[0], r))).is_some_and(|(n, k)| n.is_ascii_digit() && (k == b".name" || (mods && k == b".computer")))
    };
    let mut out = Vec::with_capacity(text.len());
    for l in text.split_inclusive(|b| *b == b'\n') {
        if own(l) {
            // `Setup` cuts a line after 511 bytes and counts each piece: the blank lines are as many as the pieces
            let lf = l.last() == Some(&b'\n');
            let content = l.len() - usize::from(lf) - usize::from(lf && l.len() >= 2 && l[l.len() - 2] == b'\r');
            let pieces = if lf { content / 511 + 1 } else { content.div_ceil(511).max(1) };
            out.extend(std::iter::repeat_n(b'\n', pieces));
        } else {
            out.extend_from_slice(l);
        }
    }
    out
}

/// The scenario text a match the menus started is set up from: the keys of its record, as a file.
pub fn text_of(sc: &Scenario) -> Vec<u8> {
    if !sc.text.is_empty() {
        return kit_lines(&sc.text);
    }
    use std::fmt::Write;
    let mut t = String::new();
    let _ = writeln!(t, "ticks {}", sc.ticks.max(1));
    let _ = writeln!(t, "game_type {}", sc.game_type);
    let _ = writeln!(t, "map {}", sc.map.clone().unwrap_or_default());
    let _ = writeln!(t, "difficulty {}", sc.difficulty.min(2));
    let named = |i: usize| sc.slots[i].named;
    let highest = (0..10).filter(|i| named(*i)).max();
    if sc.game_type == 1 {
        let _ = writeln!(t, "campaign \"{}\"", sc.campaign.clone().unwrap_or_default());
        // a campaign mission has two players whatever the record says
        for (i, c) in ["human", "ai"].iter().enumerate() {
            let _ = writeln!(t, "player{i}.controller {c}");
            if let Some(side) = sc.slots[i].side.as_deref() {
                let _ = writeln!(t, "player{i}.side {side}");
            }
        }
        if sc.local_player.is_some_and(|l| l < 2) {
            let _ = writeln!(t, "local_player {}", sc.local_player.unwrap_or(0));
        }
        return t.into_bytes();
    }
    let _ = writeln!(t, "commander_death {}", sc.commander_death.min(2));
    let _ = writeln!(t, "mapping {}", sc.mapping & 1);
    let _ = writeln!(t, "line_of_sight {}", sc.line_of_sight & 1);
    let _ = writeln!(t, "los_type {}", sc.los_type & 1);
    let _ = writeln!(t, "start_positions {}", if sc.start_random { "random" } else { "fixed" });
    if let (Some(n), Some(hi)) = (sc.player_slots, highest) {
        if (2..=10).contains(&n) && n as usize > hi {
            let _ = writeln!(t, "player_slots {n}");
        }
    }
    for (i, k) in sc.slots.iter().enumerate().filter(|(i, _)| named(*i)) {
        let _ = writeln!(t, "player{i}.controller {}", if k.controller.as_deref() == Some("human") { "human" } else { "ai" });
        if let Some(side) = k.side.as_deref() {
            let _ = writeln!(t, "player{i}.side {side}");
        }
        if let Some(v) = k.team.filter(|v| (0..=5).contains(v)) {
            let _ = writeln!(t, "player{i}.team {v}");
        }
        if let Some(v) = k.color.filter(|v| (0..=9).contains(v)) {
            let _ = writeln!(t, "player{i}.color {v}");
        }
        if let Some(v) = k.metal {
            let _ = writeln!(t, "player{i}.metal {}", v as i64 as u32);
        }
        if let Some(v) = k.energy {
            let _ = writeln!(t, "player{i}.energy {}", v as i64 as u32);
        }
    }
    if let Some(l) = sc.local_player.filter(|l| *l < 10 && named(*l as usize)) {
        let _ = writeln!(t, "local_player {l}");
    }
    t.into_bytes()
}

fn engine_err<C: AsContextMut<Data = Host>>(c: &mut C, e: crate::wasm::Error) -> String {
    host(c).fatal.clone().unwrap_or_else(|| e.to_string())
}

/// `Setup` of the scenario with the seat `seat`: its result and the line word a refusal wrote.
pub fn setup_raw<C: AsContextMut<Data = Host>>(c: &mut C, text: &[u8], seat: i32) -> Result<(i32, u32), String> {
    let h = host(c);
    let keep = text.len().min(SCRATCH_SIZE as usize);
    h.mem.write(SCRATCH_BASE, &text[..keep]);
    let lines = h.plan.lines.take();
    h.plan = PlanRun { lines, ..Default::default() };
    let r = call_i(c, Module::Engine, "Setup", &[SCRATCH_BASE as i32, i32::try_from(text.len()).unwrap_or(i32::MAX), seat]).map_err(|e| engine_err(c, e))?;
    let h = host(c);
    let line = if r != 0 { h.mem.r32(SCRATCH_BASE) } else { 0 };
    Ok((r, line))
}

/// The start of the message of a scenario `Setup` refused: the run ends with exit status 2.
pub const REFUSED: &str = "testmode: the scenario ";

/// `Setup` of the scenario; an error when the module refuses it.
pub fn call_setup<C: AsContextMut<Data = Host>>(c: &mut C, text: &[u8], seat: i32, path: &str) -> Result<(), String> {
    let (r, line) = setup_raw(c, text, seat)?;
    if r != 0 {
        let at = if line == 0 { String::new() } else { format!(" line {line}") };
        return Err(format!("{REFUSED}{path} is refused:{at} (status {r})"));
    }
    Ok(())
}

/// What the core refuses of a file `Setup` has accepted, as the core's own reader refused it before: the `screen` line (the display size is
/// not the core's yet: a separate change) and a `block_bytes` out of the manifest's range, which `Setup` does not read in a file with a
/// `load` line (specs/engine.md, part P1) and which the scenario's reading refuses (specs/engine-core-transition.md, section 4.4).
pub fn refuse_scenario(sc: &Scenario) -> Result<(), String> {
    if let Some(line) = sc.keys.get("screen") {
        return Err(format!("{REFUSED}{} is refused: testmode: scenario line {line}: screen is not a key (status 2)", sc.path));
    }
    if let Some(line) = sc.block_bad {
        return Err(format!("{REFUSED}{} is refused: testmode: scenario line {line}: block_bytes is out of range (status 2)", sc.path));
    }
    Ok(())
}

/// Whether the accepted scenario has a plan: its first `Next` returns a batch. (The batch is kept: `Setup` resets it.)
pub fn has_plan<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<bool, String> {
    fill(c)?;
    Ok(!host(c).plan.pending.is_empty())
}

/// `Next` until a batch comes, or the plan is done. The result word is the last record's of the batch before.
fn fill<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(), String> {
    let h = host(c);
    if !h.plan.pending.is_empty() || h.plan.done {
        return Ok(());
    }
    h.mem.w32(SCRATCH_BASE, h.plan.last as u32);
    let n = call_i(c, Module::Engine, "Next", &[SCRATCH_BASE as i32, SCRATCH_SIZE as i32]).map_err(|e| engine_err(c, e))?;
    let h = host(c);
    if n == 0 {
        h.plan.done = true;
        return Ok(());
    }
    if n < 0 || n as u32 > (SCRATCH_SIZE - 4) / 40 {
        return Err("Next: the batch is past cap.".to_string());
    }
    let recs: Vec<Rec> = (0..n as u32).map(|i| rec_at(h, SCRATCH_BASE + 4 + 40 * i)).collect();
    let mut bracket = h.plan.bracket;
    for r in &recs {
        check(r, &mut bracket, h.block_size)?;
    }
    h.plan.bracket = bracket;
    h.plan.pending.extend(recs);
    Ok(())
}

fn push_line<C: AsContextMut<Data = Host>>(c: &mut C, line: String) {
    if let Some(l) = host(c).plan.lines.as_mut() {
        l.push(line);
    }
}

/// The text of the line of a record, as the gate states a plan line (`kit:docs/core-gate.md`, "engine_setup").
fn render(h: &Host, m: Module, slot: &str, r: &Rec, result: i32) -> String {
    let n = (r.kinds & 15) as usize;
    let text_at = |off: u32| String::from_utf8_lossy(&h.mem.cstr(h.blk(off), 4096).unwrap_or_default()).into_owned();
    let (info, tag) = match m {
        Module::Pathfinding => ("PathMapInfo", "AISearch region"),
        Module::Economy => ("EconMapInfo", "Economy region"),
        Module::Players => ("PlayersMapInfo", "Players region"),
        _ => ("LosRadarMapInfo", "LosRadar region"),
    };
    let words = match m {
        Module::Pathfinding => 4,
        Module::Economy => 2,
        _ => 1,
    };
    let mut args: Vec<String> = Vec::new();
    for i in 0..n.min(6) {
        let kind = (r.kinds >> (4 + 2 * i)) & 3;
        let v = r.args[i];
        args.push(match (m, slot, i, kind) {
            (Module::Mission, "LoadCampaign" | "LoadMissionByName", 0, _) => format!("block text \"{}\"", text_at(v)),
            (Module::Units, "GetMovementLimits", 0, _) | (Module::Map, "BuildAllPassMaps", 0, _) => "block limits".to_string(),
            (Module::WindMeteors, "Apply", 0, _) => "block event WIND_METEORS_RESET".to_string(),
            (_, "RegionSize", 0, _) => {
                let a = h.blk(v);
                let w: Vec<String> = (0..words).map(|k| format!("{}", h.mem.r32(a + 4 * k) as i32)).collect();
                format!("block {info}{{{}}}", w.join(","))
            }
            (_, "Init", 0, _) => format!("block {info}"),
            (_, "Init", 1, _) => format!("block region \"{tag}\""),
            (_, "Init", 2, _) => "size".to_string(),
            (_, _, _, 0) => format!("{}", v as i32),
            _ => format!("block {v}"),
        });
    }
    let mut line = format!("{}.{}({})", m.name(), slot, args.join(", "));
    match (m, slot) {
        (Module::Mission, "LoadMissionByName") => line.push_str(&format!(" = {}", if result != 0 { 1 } else { 0 })),
        (Module::Units, "GetMovementLimits") => line.push_str(&format!(" = {result}")),
        (Module::Engine, "MoveClass") => line.push_str(&format!(" = {}", if result != 0 { 1 } else { 0 })),
        _ => {}
    }
    if r.flags & 1 != 0 {
        line = format!("[open 1] {line}");
    }
    if r.flags & 2 != 0 {
        line.push_str(" [close 1]");
    }
    line
}

/// The call of one record, and the core's own steps and the line around it. The result of the slot.
fn make<C: AsContextMut<Data = Host>>(c: &mut C, sc: &Scenario, st: &Setup, r: &Rec) -> Result<i32, String> {
    let Some((m, slot)) = names(r) else { return Err(format!("Next: unknown slot {} of entry {}.", r.slot, r.entry)) };
    let h = host(c);
    let n = (r.kinds & 15) as usize;
    let mut args: Vec<i32> = Vec::new();
    for i in 0..n.min(6) {
        let v = r.args[i];
        args.push(match (r.kinds >> (4 + 2 * i)) & 3 {
            0 => v as i32,
            1 => h.blk(v) as i32,
            _ => unreachable!("check admits the kinds 0 and 1 only"),
        });
    }
    // the world view of `economy.Init` is the core's: the call has it second
    if (m, slot) == (Module::Economy, "Init") && args.len() == 3 {
        args.insert(1, 0);
    }
    let kind = ((r.flags >> 4) & 3) as i32;
    if r.flags & 1 != 0 {
        // the first record of the match load: the core's part before the bracket, the bracket, the core's part inside it
        load::before_bracket(c, sc, st);
        load_begin(c, kind)?;
        load::in_bracket(c, sc, st)?;
    }
    let loaded = call_i(c, m, slot, &args);
    if matches!((m, slot), (Module::Weapons, "LoadWeaponTypes") | (Module::Units, "LoadUnitTypes")) {
        load::key_area_full(c, &loaded)?;
    }
    let result = loaded.map_err(|e| engine_err(c, e))?;
    if r.flags & 2 != 0 {
        load_end(c, kind);
    }
    let h = host(c);
    if h.plan.lines.is_some() {
        let line = render(h, m, slot, r, result);
        push_line(c, line);
    }
    Ok(result)
}

/// The records, each made in order and followed by what the core makes after it. `first_part` ends after the mission's load; the other part
/// goes to the end of the plan.
fn run_records<C: AsContextMut<Data = Host>>(c: &mut C, sc: &Scenario, st: &Setup, first_part: bool) -> Result<(), String> {
    loop {
        fill(c)?;
        let Some(r) = host(c).plan.pending.pop_front() else { return Ok(()) };
        let Some((m, slot)) = names(&r) else { return Err(format!("Next: unknown slot {} of entry {}.", r.slot, r.entry)) };
        // the records after the start units run the core's steps that follow them first, but for the players' resources of a skirmish
        if host(c).plan.after_start && (m, slot) != (Module::Players, "InitPlayerResources") {
            host(c).plan.after_start = false;
            load::after_start_units(c, st)?;
        }
        let result = make(c, sc, st, &r)?;
        host(c).plan.last = result;
        match (m, slot) {
            (Module::Mission, "SetMissionType") => players_setup(c, sc, st)?,
            (Module::Mission, "LoadCampaign") => {
                let h = host(c);
                let rec = super::eslots_mission::mrec(h);
                if rec == 0 || h.mem.r8(rec + L::Mission::names) == 0 {
                    return Err(format!("testmode: no campaign named \"{}\"", st.campaign.clone().unwrap_or_default()));
                }
            }
            (Module::Mission, "LoadMissionByName") => {
                if result == 0 {
                    return Err(if st.game_type == 1 { format!("testmode: no mission named \"{}\"", st.map) } else { format!("testmode: no map named \"{}\"", st.map) });
                }
                host(c).plan.mission = true;
                if first_part {
                    // the seat line, between the mission and the next record
                    let seat = host(c).g8(L::Game::localPlayer);
                    push_line(c, format!("seat {seat}"));
                    return Ok(());
                }
            }
            (Module::Units, "LoadUnitTypes") => super::gaf_tables::bind_models(c)?,
            (Module::Weapons, "InitExplosions") => {
                load::start_match(c, st)?;
                push_line(c, "start units".to_string());
                host(c).plan.after_start = true;
            }
            _ => {}
        }
    }
}

/// The players of the setup, between `mission.SetMissionType` and the load of the mission.
fn players_setup<C: AsContextMut<Data = Host>>(c: &mut C, sc: &Scenario, st: &Setup) -> Result<(), String> {
    let remote: u16 = (0..10).filter(|i| sc.slots[*i].remote).fold(0, |a, i| a | (1 << i));
    let mission = [0, 1].map(|i| (st.slot_side[i], st.slot_color[i]));
    // `Setup` wrote the seat: the players' setup leaves `Game.localPlayer` and `Game.playerIndex` alone
    host(c).seat_from_setup = true;
    let made = super::eslots_players::setup_players_from_options(c, st.player_count, sc.local_player.map(|v| v as u8), remote, mission);
    host(c).seat_from_setup = false;
    made.map_err(|e| e.to_string())?;
    if sc.share_sight {
        super::eslots_players::share_sight(host(c));
    }
    #[cfg(feature = "mods")]
    let of_ais = crate::mods::session::computer_names();
    #[cfg(not(feature = "mods"))]
    let of_ais = Vec::new();
    super::setup::put_player_names(host(c), sc, st.game_type, &of_ais);
    Ok(())
}

/// The setup: `Setup`, then the records up to the mission (`units.RefreshUnitInfo`, `mission.SetMissionType`, `mission.LoadCampaign` and
/// `mission.LoadMissionByName`), with the players of the match made after the second.
pub fn setup_part<C: AsContextMut<Data = Host>>(c: &mut C, sc: &Scenario, st: &Setup) -> Result<(), String> {
    let seat = host(c).plan_seat;
    let text = text_of(sc);
    call_setup(c, &text, seat, &sc.path)?;
    refuse_scenario(sc)?;
    run_records(c, sc, st, true)?;
    if !host(c).plan.mission {
        // a file with a `load` line (or `frontend 1`) has no plan: its match is a saved game's, or the menus'
        return Err(format!("testmode: the scenario {} has no plan: its match does not come from its keys", sc.path));
    }
    Ok(())
}

/// The load: the records from `features.LoadFeatureFileList` to the last one, with the core's own steps between them.
pub fn load_part<C: AsContextMut<Data = Host>>(c: &mut C, sc: &Scenario, st: &Setup) -> Result<(), String> {
    run_records(c, sc, st, false)?;
    if host(c).plan.after_start {
        host(c).plan.after_start = false;
        load::after_start_units(c, st)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::kit_lines;

    #[test]
    fn only_the_keys_btm_reads_are_blanked() {
        assert_eq!(kit_lines(b"ai_mod x\n  player3.name \"a\"\nai_mod_players 1\n"), b"\n\n\n");
        // the mods' keys are btm's only in the mods build; elsewhere `Setup` refuses them
        let mods: &[u8] = b"mod0 x\nmod foo\nshare_sight 1\nplayer1.computer x\n";
        let want: &[u8] = if cfg!(feature = "mods") { b"mod0 x\n\n\n\n" } else { mods };
        assert_eq!(kit_lines(mods), want);
        // a key `Setup` does not lex as one of the list, or a line with no value, is kept for it to judge
        let keep: &[u8] = b"\x0bmod0 x\nplayer.name x\nplayer12.name x\nplayer1.names x\nplayer1.name\nplayer1.name \x0b\nai_modx 1\nmodx 1\n";
        assert_eq!(kit_lines(keep), keep);
    }
}
