//! The parser imports of a replay once the recording's import lines have run out (`specs/engine-core-transition.md`, section 4.4, "A parser
//! import past the recording's lines"; `docs/core-gate.md`, "The parser vectors"): each is a call of the engine module's slot of the same
//! name (`specs/engine.md`, section 4.10), the host keeping the handles. The value lists the `i` line of each call with its arguments: a
//! file as `file#N`, a record as `rec#N` (numbered from 1 over the replay in the order the parses make records), a table as `FrameTable#?`
//! and a cursor as `Handle#?`.
//!
//! The records are the engine module's. The host reads two words of a record, the first child (at 0) and the next sibling (at 4), and only
//! to number the records of a parse for the `i` lines; no answer depends on them.
use super::*;
use wasmi::Val;

/// Whether the call's recorded import lines have run out: the engine module answers from then on.
pub(super) fn lines_out(c: &Caller<'_, State>) -> bool {
    c.data().entries.is_empty()
}

fn line(c: &mut Caller<'_, State>, text: String) {
    c.data_mut().extra.push(text);
}

/// The text at `p` as an `i` line shows it: quoted, or `null`.
fn quoted(c: &mut Caller<'_, State>, p: i32) -> String {
    if p == 0 {
        return "null".to_string();
    }
    let m = c.data().mem.unwrap().data(&*c);
    escape(&read_cstr(m, p as u32 as usize))
}

fn file_label(c: &mut Caller<'_, State>, file: i32) -> String {
    let st = c.data_mut();
    let at = file as u32;
    let n = match st.file_ids.iter().position(|a| *a == at) {
        Some(i) => i + 1,
        None => {
            st.file_ids.push(at);
            st.file_ids.len()
        }
    };
    format!("file#{n}")
}

fn handle_label(c: &mut Caller<'_, State>, h: i32) -> String {
    match c.data().handles.get((h as usize).wrapping_sub(1)) {
        Some(Some(h)) => h.label.clone(),
        _ => h.to_string(),
    }
}

/// The record a handle stands for. A handle (0 included) that stands for no record (one a
/// recorded line issued) is refused as an unknown one: a `TdfRecord_*` slot is only given the address of a live record.
fn record_of(c: &mut Caller<'_, State>, name: &str, h: i32) -> Result<i32, wasmi::Error> {
    match c.data().handles.get((h as usize).wrapping_sub(1)) {
        Some(Some(e)) if e.addr != 0 => Ok(e.addr as i32),
        _ => Result::Err(refuse(c.data_mut(), "import", format!("import {}: unknown handle {}", name, h as u32))),
    }
}

/// Before a `TdfFile_*` slot: the handles in the layout's `root` and `current` words become the records' addresses.
fn layout_in(c: &mut Caller<'_, State>, name: &str, file: i32) -> Result<(), wasmi::Error> {
    for off in [0u32, 4] {
        let h = eng::rd32(c, file as u32 + off);
        if h == 0 {
            continue;
        }
        let addr = match c.data().handles.get((h as usize).wrapping_sub(1)) {
            Some(Some(e)) if e.addr != 0 => e.addr,
            _ => return Result::Err(refuse(c.data_mut(), "import", format!("import {}: unknown handle {}", name, h))),
        };
        eng::wr32(c, file as u32 + off, addr);
    }
    Ok(())
}

/// After a `TdfFile_*` slot: the addresses it left in the layout become handles.
fn layout_out(c: &mut Caller<'_, State>, file: i32) -> Result<(), wasmi::Error> {
    for off in [0u32, 4] {
        let a = eng::rd32(c, file as u32 + off);
        let h = issue_record(c.data_mut(), a, file as u32)?;
        eng::wr32(c, file as u32 + off, h);
    }
    Ok(())
}

/// The handles of a file's records are released.
fn release_file(c: &mut Caller<'_, State>, file: i32) {
    for e in c.data_mut().handles.iter_mut() {
        if e.as_ref().is_some_and(|h| h.file == file as u32) {
            *e = None;
        }
    }
}

/// Numbers the records of a parse in the order the parser makes them: the root, then each record before the records inside it.
fn number_records(c: &mut Caller<'_, State>, root: u32) {
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        let st = c.data_mut();
        st.rec_count += 1;
        let k = st.rec_count;
        st.recs.insert(n, k);
        let (child, next) = (eng::rd32(c, n), eng::rd32(c, n + 4));
        if n != root && next != 0 {
            stack.push(next);
        }
        if child != 0 {
            stack.push(child);
        }
    }
}

pub(super) fn build_data_path(c: &mut Caller<'_, State>, buf: i32, d: i32, n: i32, x: i32) -> Result<i32, wasmi::Error> {
    let text = format!("i services.BuildDataPath {} {} {}", quoted(c, d), quoted(c, n), quoted(c, x));
    line(c, text);
    engine_slot(c, "BuildDataPath", &[buf, d, n, x])?;
    Ok(buf)
}

pub(super) fn construct(c: &mut Caller<'_, State>, file: i32) -> Result<(), wasmi::Error> {
    let text = format!("i services.TdfFile_Construct {}", file_label(c, file));
    line(c, text);
    engine_slot(c, "TdfFile_Construct", &[file]).map(|_| ())
}

pub(super) fn destruct(c: &mut Caller<'_, State>, file: i32) -> Result<(), wasmi::Error> {
    let text = format!("i services.TdfFile_Destruct {}", file_label(c, file));
    line(c, text);
    layout_in(c, "TdfFile_Destruct", file)?;
    engine_slot(c, "TdfFile_Destruct", &[file])?;
    release_file(c, file);
    Ok(())
}

pub(super) fn load_file(c: &mut Caller<'_, State>, file: i32, path: i32) -> Result<i32, wasmi::Error> {
    let text = format!("i services.TdfFile_LoadFile {} {}", file_label(c, file), quoted(c, path));
    line(c, text);
    layout_in(c, "TdfFile_LoadFile", file)?;
    let r = engine_slot(c, "TdfFile_LoadFile", &[file, path])?;
    if r != 0 {
        // the file's old records are freed: their handles go
        release_file(c, file);
        let root = eng::rd32(c, file as u32);
        number_records(c, root);
    }
    layout_out(c, file)?;
    Ok(r)
}

pub(super) fn select_record(c: &mut Caller<'_, State>, file: i32, name: i32) -> Result<i32, wasmi::Error> {
    let text = format!("i services.TdfFile_SelectRecord {} {}", file_label(c, file), quoted(c, name));
    line(c, text);
    layout_in(c, "TdfFile_SelectRecord", file)?;
    let r = engine_slot(c, "TdfFile_SelectRecord", &[file, name])?;
    layout_out(c, file)?;
    Ok(r)
}

pub(super) fn select_record_at(c: &mut Caller<'_, State>, file: i32, index: i32) -> Result<i32, wasmi::Error> {
    let text = format!("i services.TdfFile_SelectRecordAt {} {}", file_label(c, file), index);
    line(c, text);
    layout_in(c, "TdfFile_SelectRecordAt", file)?;
    let r = engine_slot(c, "TdfFile_SelectRecordAt", &[file, index])?;
    layout_out(c, file)?;
    Ok(r)
}

pub(super) fn get_int(c: &mut Caller<'_, State>, rec: i32, key: i32, def: i32) -> Result<i32, wasmi::Error> {
    let text = format!("i services.TdfRecord_GetFieldInt {} {} {}", handle_label(c, rec), quoted(c, key), def);
    line(c, text);
    let addr = record_of(c, "TdfRecord_GetFieldInt", rec)?;
    engine_slot(c, "TdfRecord_GetFieldInt", &[addr, key, def])
}

pub(super) fn get_double(c: &mut Caller<'_, State>, rec: i32, key: i32, def: f64) -> Result<f64, wasmi::Error> {
    let text = format!("i services.TdfRecord_GetFieldDouble {} {} f64:0x{:016x}", handle_label(c, rec), quoted(c, key), def.to_bits());
    line(c, text);
    let addr = record_of(c, "TdfRecord_GetFieldDouble", rec)?;
    let params = [Val::I32(addr), Val::I32(key), Val::F64(def.into())];
    let r = engine_result_val(c, "TdfRecord_GetFieldDouble", |c| eng::call_val(c, "TdfRecord_GetFieldDouble", &params))?;
    Ok(match r {
        Val::F64(v) => f64::from_bits(v.to_bits()),
        _ => 0.0,
    })
}

pub(super) fn get_string(c: &mut Caller<'_, State>, rec: i32, dst: i32, key: i32, size: i32, def: i32) -> Result<i32, wasmi::Error> {
    let text = format!("i services.TdfRecord_GetFieldString {} {} {} {}", handle_label(c, rec), quoted(c, key), size, quoted(c, def));
    line(c, text);
    let addr = record_of(c, "TdfRecord_GetFieldString", rec)?;
    engine_slot(c, "TdfRecord_GetFieldString", &[addr, dst, key, size, def])
}

pub(super) fn gaf_frame(c: &mut Caller<'_, State>, table: i32, index: i32) -> Result<i32, wasmi::Error> {
    line(c, format!("i services.GetGafFrame FrameTable#? {index}"));
    engine_slot(c, "GetGafFrame", &[table, index])
}

pub(super) fn gaf_init(c: &mut Caller<'_, State>, cur: i32, anim: i32, index: i32) -> Result<(), wasmi::Error> {
    line(c, format!("i services.InitGafSequence Handle#? FrameTable#? {index}"));
    engine_slot(c, "InitGafSequence", &[cur, anim, index]).map(|_| ())
}

pub(super) fn gaf_step(c: &mut Caller<'_, State>, cur: i32) -> Result<i32, wasmi::Error> {
    line(c, "i services.StepGafSequence Handle#?".to_string());
    engine_slot(c, "StepGafSequence", &[cur])
}

pub(super) fn gaf_sequence_frame(c: &mut Caller<'_, State>, cur: i32) -> Result<i32, wasmi::Error> {
    line(c, "i services.GetGafSequenceFrame Handle#?".to_string());
    engine_slot(c, "GetGafSequenceFrame", &[cur])
}
