//! The `services` imports of the modules (docs/module-abi.md, 9.3).
use super::host::*;
use super::layout_gen as L;
use super::machine::*;
use super::routes::Module;
use crate::wasm::{AsContextMut, Caller, Val};

fn refuse<T>(c: &mut Caller<'_, Host>, name: &str, cause: &str) -> Result<T, crate::wasm::Error> {
    fatal(c, format!("import {name}: {cause}"))
}

/// Checks that `n` bytes at `a` are inside the memory.
fn check(c: &mut Caller<'_, Host>, name: &str, arg: usize, a: u32, n: usize) -> Result<(), crate::wasm::Error> {
    if !host(c).mem.ok(a, n) {
        return refuse(c, name, &format!("pointer argument {arg} is outside the module memory"));
    }
    Ok(())
}

fn string(c: &mut Caller<'_, Host>, name: &str, arg: usize, a: u32) -> Result<Vec<u8>, crate::wasm::Error> {
    check(c, name, arg, a, 1)?;
    match host(c).mem.cstr(a, 65536) {
        Some(s) => Ok(s),
        None => refuse(c, name, "a string runs past the module memory"),
    }
}

pub fn resolve(name: &str) -> Option<Native> {
    Some(match name {
        // the services the engine module answers (docs/module-abi.md, 9.3 "Who answers a service", and section 19): a call of its slot of the
        // same name, after the host's own checks of the arguments
        "GameRand" => |c, p, r| engine_slot(c, "GameRand", p, r),
        "RandomInt" => |c, p, r| engine_slot(c, "RandomInt", p, r),
        "FatalError" => |c, p, _| {
            let a = au32(p, 0);
            let m = host(c).mem;
            let mut s = m.cstr(a, 699).unwrap_or_default();
            s.truncate(699);
            fatal(c, String::from_utf8_lossy(&s).into_owned())
        },
        // the parsers are the engine module's slots (docs/module-abi.md, 9.3, "The parsers in the engine module"): the host checks the
        // arguments, keeps the handles and turns them into the records' addresses around the call
        "BuildDataPath" => build_data_path,
        "TdfFile_Construct" => |c, p, r| {
            let a = au32(p, 0);
            check(c, "TdfFile_Construct", 0, a, 12)?;
            engine_slot(c, "TdfFile_Construct", p, r)
        },
        "TdfFile_Destruct" => |c, p, r| {
            let a = au32(p, 0);
            check(c, "TdfFile_Destruct", 0, a, 12)?;
            layout_in(c, "TdfFile_Destruct", a)?;
            engine_slot(c, "TdfFile_Destruct", p, r)?;
            release_file(c, a);
            // the file is empty now and its memory may be freed before the call returns: nothing is written back to it
            let m = table_module(host(c));
            host(c).mods[m as usize].keep.retain(|f| *f != a);
            Ok(())
        },
        "TdfFile_LoadFile" => |c, p, r| {
            let (file, path) = (au32(p, 0), au32(p, 1));
            check(c, "TdfFile_LoadFile", 0, file, 12)?;
            string(c, "TdfFile_LoadFile", 1, path)?;
            layout_in(c, "TdfFile_LoadFile", file)?;
            engine_slot(c, "TdfFile_LoadFile", p, r)?;
            if ai32(r, 0) != 0 {
                // the file's old records are freed
                release_file(c, file);
            }
            layout_out(c, file)
        },
        "TdfFile_SelectRecord" => |c, p, r| {
            let (file, name) = (au32(p, 0), au32(p, 1));
            check(c, "TdfFile_SelectRecord", 0, file, 12)?;
            string(c, "TdfFile_SelectRecord", 1, name)?;
            layout_in(c, "TdfFile_SelectRecord", file)?;
            engine_slot(c, "TdfFile_SelectRecord", p, r)?;
            layout_out(c, file)
        },
        "TdfFile_SelectRecordAt" => select_record_at,
        "TdfRecord_GetFieldInt" => |c, p, r| {
            string(c, "TdfRecord_GetFieldInt", 1, au32(p, 1))?;
            record_slot(c, "TdfRecord_GetFieldInt", p, r)
        },
        "TdfRecord_GetFieldDouble" => |c, p, r| {
            string(c, "TdfRecord_GetFieldDouble", 1, au32(p, 1))?;
            record_slot(c, "TdfRecord_GetFieldDouble", p, r)
        },
        "TdfRecord_GetFieldString" => |c, p, r| {
            let (dst, key, size, def) = (au32(p, 1), au32(p, 2), ai32(p, 3), au32(p, 4));
            string(c, "TdfRecord_GetFieldString", 2, key)?;
            if size < 1 {
                return refuse(c, "TdfRecord_GetFieldString", "the buffer size is below 1");
            }
            check(c, "TdfRecord_GetFieldString", 1, dst, size as usize)?;
            // a null default copies nothing
            let defv = if def == 0 { Vec::new() } else { string(c, "TdfRecord_GetFieldString", 4, def)? };
            // copying the default whole must not pass the memory's end
            if def != 0 && !host(c).mem.ok(dst, defv.len() + 1) {
                return refuse(c, "TdfRecord_GetFieldString", "the default runs past the module memory");
            }
            record_slot(c, "TdfRecord_GetFieldString", p, r)
        },
        "HapiBank_OpenAccount" | "HapiBank_SetIntegerItem" | "HapiBank_GetIntegerItem" => |_, _, r| {
            ret_i32(r, 0);
            Ok(())
        },
        "SimAlloc" => |c, p, r| engine_slot(c, "SimAlloc", p, r),
        "SimAllocTagged" => |c, p, r| {
            check(c, "SimAllocTagged", 0, au32(p, 0), 1)?;
            engine_slot(c, "SimAlloc", &p[1.min(p.len())..], r)
        },
        "SimFree" => |c, p, r| {
            let a = au32(p, 0);
            check(c, "SimFree", 0, a, 1)?;
            engine_slot(c, "SimFree", p, r)
        },
        "SimRealloc" => |c, p, r| {
            let a = au32(p, 0);
            check(c, "SimRealloc", 0, a, 1)?;
            engine_slot(c, "SimRealloc", p, r)
        },
        "LoadAlloc" => |c, p, r| engine_slot(c, "LoadAlloc", p, r),
        "RecordSimEvent" => record_sim_event,
        "SimCaptureAlloc" => |c, p, r| {
            let off = au32(p, 1);
            check(c, "SimCaptureAlloc", 1, off, 4)?;
            engine_slot(c, "SimCaptureAlloc", p, r)
        },
        // the GAF services: a null table, cursor or animation and a negative index of `InitGafSequence` are malformed arguments that
        // change nothing (docs/module-abi.md, 9.3); the engine module answers the rest, and refuses an address that is not load data
        "GetGafFrame" => |c, p, r| {
            let t = au32(p, 0);
            check(c, "GetGafFrame", 0, t, 1)?;
            if t == 0 {
                ret_i32(r, 0);
                return Ok(());
            }
            engine_slot(c, "GetGafFrame", p, r)
        },
        "InitGafSequence" => |c, p, r| {
            let (cur, anim, index) = (au32(p, 0), au32(p, 1), ai32(p, 2));
            check(c, "InitGafSequence", 0, cur, 12)?;
            check(c, "InitGafSequence", 1, anim, 1)?;
            if cur == 0 || anim == 0 || index < 0 {
                return Ok(());
            }
            engine_slot(c, "InitGafSequence", p, r)
        },
        "StepGafSequence" => |c, p, r| {
            let cur = au32(p, 0);
            check(c, "StepGafSequence", 0, cur, 12)?;
            if cur == 0 {
                ret_i32(r, 0);
                return Ok(());
            }
            engine_slot(c, "StepGafSequence", p, r)
        },
        "GetGafSequenceFrame" => |c, p, r| {
            let cur = au32(p, 0);
            check(c, "GetGafSequenceFrame", 0, cur, 12)?;
            if cur == 0 {
                ret_i32(r, 0);
                return Ok(());
            }
            engine_slot(c, "GetGafSequenceFrame", p, r)
        },
        "GetCobChecksum" => |_, _, r| {
            ret_i32(r, 0);
            Ok(())
        },
        "GetSlotDpid" => |c, p, r| {
            ret_i32(r, slot_dpid(host(c), ai32(p, 0)));
            Ok(())
        },
        "FindSlotByDpid" => |c, p, r| {
            let id = ai32(p, 0);
            let h = host(c);
            let v = if id == -1 { 10 } else { (0..10).find(|s| slot_dpid(h, *s) == id).unwrap_or(10) };
            ret_i32(r, v);
            Ok(())
        },
        "SchedPassDeliver" => |c, p, _| {
            let id = ai32(p, 0);
            if (1..=14).contains(&id) {
                let m = Module::INBOX_ORDER[id as usize];
                deliver_inbox(c, m)?;
            }
            Ok(())
        },
        "Emit" => emit,
        _ => return None,
    })
}

fn slot_dpid(h: &Host, slot: i32) -> i32 {
    if !(0..=10).contains(&slot) {
        return -1;
    }
    let p = h.game + L::Game::players + slot as u32 * L::Player::SIZE;
    if h.mem.r8(p + L::Player::type_) == 0 {
        return -1;
    }
    h.mem.r32(p + L::Player::id) as i32
}

fn build_data_path(c: &mut Caller<'_, Host>, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let name = "BuildDataPath";
    for i in 0..4 {
        check(c, name, i, au32(p, i), 1)?;
    }
    let mut need = 68;
    for i in 1..4 {
        need += string(c, name, i, au32(p, i))?.len();
    }
    // the buffer must hold the longest path the three texts can build: their lengths and 68 bytes
    if !host(c).mem.ok(au32(p, 0), need) {
        return refuse(c, name, "the path runs past the module memory");
    }
    engine_slot(c, name, p, r)
}

/// The table of handles of the module whose import is running: its outermost call's (docs/module-abi.md, 8.1).
pub(super) fn table<'a, C: AsContextMut<Data = Host>>(c: &'a mut C) -> &'a mut Vec<Option<Handle>> {
    let h = host(c);
    let m = table_module(h);
    &mut h.mods[m as usize].handles
}

/// The module whose table the running import uses.
fn table_module(h: &Host) -> Module {
    let mut m = h.stack.last().map(|x| x.0).unwrap_or(Module::Engine);
    // `players.RegisterConditions`, called by the mission module with its own `TdfFile`, reads the records the mission module's calls made
    if m == Module::Players && h.stack.len() >= 2 && h.stack[h.stack.len() - 2].0 == Module::Mission {
        m = Module::Mission;
    }
    m
}

/// Whether the words of the file at `file` are the engine's records between calls (8.1): a layout in the block (the campaign file of the
/// `Mission` record) or the `TdfFile` the caller of the running `SelectSchema` parsed.
fn engine_file(h: &Host, file: u32) -> bool {
    let m = table_module(h);
    (file >= BLOCK_BASE && file < BLOCK_BASE + h.block_size) || (file != 0 && h.mods[m as usize].caller_file == file)
}

/// The outermost call of module `m` returns: the files it kept (8.1) take the engine's records back in their `root` and `current` words, and
/// the handles are gone.
pub(super) fn release_table(h: &mut Host, m: Module) {
    let keep = std::mem::take(&mut h.mods[m as usize].keep);
    for file in keep {
        for off in [0, 4] {
            let w = h.mem.r32(file + off);
            if w == 0 {
                continue;
            }
            if let Some(e) = h.mods[m as usize].handles.get(w as usize - 1).copied().flatten().filter(|e| e.file == file) {
                h.mem.w32(file + off, e.addr);
            }
        }
    }
    let mi = &mut h.mods[m as usize];
    mi.handles.clear();
    mi.caller_file = 0;
}

/// The record of a handle, or the refusal of a null or unknown one.
fn record_of(c: &mut Caller<'_, Host>, name: &str, handle: u32) -> Result<u32, crate::wasm::Error> {
    if handle == 0 {
        return refuse(c, name, "null handle");
    }
    match table(c).get(handle as usize - 1).copied().flatten() {
        Some(e) if e.addr != 0 => Ok(e.addr),
        _ => refuse(c, name, &format!("unknown handle {handle}")),
    }
}

/// A `TdfRecord_*` slot: the handle is checked, and the record's address takes its place.
fn record_slot(c: &mut Caller<'_, Host>, name: &str, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    if host(c).reg_section.is_some() {
        return mission_record(c, name, p, r);
    }
    let addr = record_of(c, name, au32(p, 0))?;
    let mut args = p.to_vec();
    args[0] = Val::I32(addr as i32);
    engine_slot(c, name, &args, r)
}

/// A `TdfRecord_*` slot on the record that a mission load hands to `players.RegisterConditions`: answered from the parsed section, as the
/// engine module answers it for a record of its own (the key read without regard to case, the first field of the name).
fn mission_record(c: &mut Caller<'_, Host>, name: &str, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let Some(section) = host(c).reg_section.clone() else { return refuse(c, name, "no mission record is open") };
    let key = string(c, name, 1 + (name == "TdfRecord_GetFieldString") as usize, au32(p, 1 + (name == "TdfRecord_GetFieldString") as usize))?;
    match name {
        "TdfRecord_GetFieldInt" => ret_i32(r, section.int_value(&key, ai32(p, 2))),
        "TdfRecord_GetFieldString" => {
            let (dst, size, def) = (au32(p, 1), ai32(p, 3), au32(p, 4));
            if size <= 0 {
                return refuse(c, name, "buffer size is not positive");
            }
            let defv = string(c, name, 4, def)?;
            let (value, found) = section.string_value(&key, &defv);
            let value = value.to_vec();
            let n = value.len().min(size as usize - 1);
            let m = host(c).mem;
            m.write(dst, &value[..n]);
            m.w8(dst + n as u32, 0);
            ret_i32(r, found as i32);
        }
        _ => return refuse(c, name, "not read for a mission record"),
    }
    Ok(())
}

/// Before a `TdfFile_*` slot: the handles in the layout's `root` and `current` words become the records' addresses.
fn layout_in(c: &mut Caller<'_, Host>, name: &str, file: u32) -> Result<(), crate::wasm::Error> {
    adopt(c, file)?;
    for off in [0, 4] {
        let hnd = host(c).mem.r32(file + off);
        if hnd != 0 {
            let addr = record_of(c, name, hnd)?;
            // a handle in a file's word names a record of that file (8.1, "A file the caller parsed")
            if table(c).get(hnd as usize - 1).copied().flatten().is_some_and(|e| e.file != file) {
                return refuse(c, name, &format!("handle {hnd} names a record of another file"));
            }
            host(c).mem.w32(file + off, addr);
        }
    }
    Ok(())
}

/// The first import this call that is given a file whose words are the engine's records takes them as handles (8.1, "A file the engine keeps").
fn adopt(c: &mut Caller<'_, Host>, file: u32) -> Result<(), crate::wasm::Error> {
    if engine_file(host(c), file) && !table(c).iter().flatten().any(|e| e.file == file) {
        layout_out(c, file)?;
    }
    Ok(())
}

/// `TdfFile_SelectRecordAt(file, index)`: the child at `index` of the current record (of the root when none is current), answered by the host
/// from the engine's records, whose first two words are the first child and the next sibling (`engine/src/tdf.rs`; the engine module has no slot for it).
fn select_record_at(c: &mut Caller<'_, Host>, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let name = "TdfFile_SelectRecordAt";
    let (file, index) = (au32(p, 0), ai32(p, 1));
    check(c, name, 0, file, 12)?;
    layout_in(c, name, file)?;
    let m = host(c).mem;
    let current = m.r32(file + 4);
    let from = if current != 0 { current } else { m.r32(file) };
    let mut found = 0;
    if from != 0 && index >= 0 {
        found = m.r32(from);
        let mut i = 0;
        while found != 0 && i < index {
            found = m.r32(found + 4);
            i += 1;
        }
    }
    m.w32(file + 4, found);
    ret_i32(r, (found != 0) as i32);
    layout_out(c, file)
}

/// After a `TdfFile_*` slot: the addresses it left in the layout become handles, a record's by first use.
pub(super) fn layout_out<C: AsContextMut<Data = Host>>(c: &mut C, file: u32) -> Result<(), crate::wasm::Error> {
    if engine_file(host(c), file) {
        let m = table_module(host(c));
        let keep = &mut host(c).mods[m as usize].keep;
        if !keep.contains(&file) {
            keep.push(file);
        }
    }
    for off in [0, 4] {
        let addr = host(c).mem.r32(file + off);
        if addr == 0 {
            continue;
        }
        let t = table(c);
        let n = match t.iter().position(|e| e.is_some_and(|e| e.addr == addr)) {
            Some(i) => i + 1,
            None => {
                let e = Some(Handle { addr, file });
                match t.iter().position(|e| e.is_none()) {
                    Some(i) => {
                        t[i] = e;
                        i + 1
                    }
                    None if t.len() < 32 => {
                        t.push(e);
                        t.len()
                    }
                    None => {
                        let who = host(c).stack.last().map(|x| x.0.name()).unwrap_or("engine");
                        return fatal(c, format!("{who}: the handle table is full"));
                    }
                }
            }
        };
        host(c).mem.w32(file + off, n as u32);
    }
    Ok(())
}

/// A file's records are unloaded: their handles are released.
fn release_file(c: &mut Caller<'_, Host>, file: u32) {
    for e in table(c).iter_mut() {
        if e.is_some_and(|e| e.file == file) {
            *e = None;
        }
    }
}

/// The slot of the engine module with the import's own arguments.
fn engine_slot(c: &mut Caller<'_, Host>, slot: &str, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    invoke_raw(c, Module::Engine, slot, p, r)
}

fn record_sim_event(c: &mut Caller<'_, Host>, p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (args, count) = (au32(p, 2), au32(p, 3));
    check(c, "RecordSimEvent", 2, args, 1)?;
    // the buffer is checked before the call (docs/module-abi.md, section 13)
    if count != 0 && !host(c).mem.ok(args, 4 * count as usize) {
        return refuse(c, "RecordSimEvent", "the buffer runs past the module memory");
    }
    engine_slot(c, "RecordSimEvent", p, r)
}

fn emit(c: &mut Caller<'_, Host>, p: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (ptr, size) = (au32(p, 0), ai32(p, 1));
    check(c, "Emit", 0, ptr, 1)?;
    if !(4..=128).contains(&size) {
        return refuse(c, "Emit", "the size is outside an effect");
    }
    if !host(c).mem.ok(ptr, size as usize) {
        return refuse(c, "Emit", "the effect runs past the module memory");
    }
    let h = host(c);
    let caller = h.stack.last().map(|x| x.0).unwrap_or(Module::Engine);
    let effect = h.mem.read(ptr, size as usize);
    let kind = u32::from_le_bytes([effect[0], effect[1], effect[2], effect[3]]);
    match h.mods[caller as usize].publishes.get(&kind) {
        None => return refuse(c, "Emit", "the kind is not in the module's publishes table"),
        Some(n) if *n != size as u32 => return refuse(c, "Emit", "the size is not the payload's size of its kind"),
        _ => {}
    }
    if kind == 80 && effect.len() >= 8 {
        // WEAPONS_SPAWN's weapon slot is one of the 256 of the table
        let w = i32::from_le_bytes([effect[4], effect[5], effect[6], effect[7]]);
        if !(0..256).contains(&w) {
            return refuse(c, "Emit", "the weapon slot is outside the table of weapons");
        }
    }
    // mission has no outbox of its own: its publishes (the three wind_meteors kinds of a load) are the engine's (docs/module-abi.md, 18.3)
    publish(c, if caller == Module::Mission { Module::Engine } else { caller }, &effect)
}

/// The calls of the `network` group (`interfaces/network.h`), each answered by the engine module's slot of the same name: outside a net
/// game they send nothing and write nothing, and the two script calls return 0. The numbers after a name are its arguments that are
/// addresses of the module's memory, checked before the slot is called.
pub fn resolve_network(name: &str) -> Option<Native> {
    macro_rules! slots {
        ($($n:literal $([$($arg:literal),*])?),*) => {
            match name {
                $($n => Some(|c, p, r| {
                    $($(check(c, $n, $arg, au32(p, $arg), 1)?;)*)?
                    engine_slot(c, $n, p, r)
                }),)*
                _ => None,
            }
        };
    }
    slots!(
        "BroadcastPlayerInfo", "SendNewUnit", "SendBuilderLink", "SendUnitKilled", "SendUnitDamage", "SendAttach", "SendOwnershipTransfer",
        "SendActivateFlags", "SendWeaponFire" [3, 4], "SendWeaponFireAt" [1, 2], "SendProjectileDetonated", "SendFeatureHit", "SendFeatureKilled",
        "SendFeatureBurning", "SendFeatureReclaimed", "SendScriptCall", "SendScriptCallByName" [1], "SendShareMetal", "SendShareEnergy",
        "SendShareMapInfo", "BroadcastPlayerEconomy", "SendUnitStates"
    )
}

/// The imports of the engine module (`docs/module-abi.md`, section 19, "What it imports").
pub fn resolve_engine_host(name: &str) -> Option<Native> {
    Some(match name {
        "Fail" => |c, p, _| {
            let (at, len) = (au32(p, 0), au32(p, 1));
            let h = host(c);
            let msg = String::from_utf8_lossy(&h.mem.read(at, len.min(4096) as usize)).into_owned();
            // the end of the sim block (section 13): the text on the error output, then an abort; no log line, no dialog, not exit 2
            if msg.starts_with("sim block: ") {
                eprintln!("{msg}");
                std::process::abort();
            }
            // an import's refusal is a trap of the module that made the import; any other text ends the run as it stands
            let text = match (msg.starts_with("import "), h.stack.len().checked_sub(2).and_then(|i| h.stack.get(i))) {
                (true, Some((m, _))) => format!("{} trapped at tick {}: {}", m.name(), h.tick, msg),
                _ => msg,
            };
            fatal(c, text)
        },
        "Log" => |c, p, _| {
            let (at, len) = (au32(p, 0), au32(p, 1));
            let msg = String::from_utf8_lossy(&host(c).mem.read(at, len.min(4096) as usize)).into_owned();
            if !msg.starts_with("sim block: ") {
                eprintln!("engine: {msg}");
            }
            Ok(())
        },
        "TestMode" => |c, _, r| {
            ret_i32(r, host(c).test_mode as i32);
            Ok(())
        },
        _ => return None,
    })
}
