//! The scripts module (`specs/scripts.md`): the slots of its manifest entry.
#![no_std]

mod animate;
mod block;
mod data;
#[cfg(feature = "mods")]
mod hooks;
mod import;
mod inbox;
mod math;
mod model;
mod pose;
mod publish;
mod script;
mod sfx;
mod thread;
mod unit_value;
#[cfg(feature = "mods")]
mod values;

use block::{add, follow, offset_of, Vec3};
use btm_abi::{BlockRef, Field, ModelNode, ModelState, Pod, Record, Text, Unit, UnitDef, UnitScript, Word};
use core::ffi::CStr;
use data::{Name, ScriptData};
use math::TrigCache;
use thread::Start;

#[no_mangle]
pub static g_simGlobals: Word = Word::new(0);
#[no_mangle]
pub static g_extTdf: Word = Word::new(0);

// The linker imports the table only for a module that has a function pointer.
#[used]
static TABLE_IMPORT: extern "C" fn(Unit) = UpdateObjectState;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

/// Writes a slot's answer to its caller's memory.
fn answer<T: Pod>(out: u32, value: T) {
    // SAFETY: the caller's buffer for the answer.
    unsafe { Field::at(out) }.set(value);
}

fn name_of(text: Text) -> Name {
    // SAFETY: a `Text` is bytes that a NUL ends.
    unsafe { Name::at(text.addr()) }
}

#[no_mangle]
pub extern "C" fn Apply(event: inbox::Event, size: u32) -> i32 {
    inbox::apply(event, size).is_some() as i32
}

/// `callback` is an address, or 0.
#[no_mangle]
pub extern "C" fn StartScriptWithArgsByIndex(
    script: UnitScript,
    index: i32,
    callback: u32,
    update: i32,
    count: i32,
    a: i32,
    b: i32,
    c: i32,
    d: i32,
) -> i32 {
    let how = Start { index: Some(index), callback: offset_of(callback), update: update != 0, count, args: [a, b, c, d] };
    thread::start_with_args(script, how, &mut TrigCache::default()) as i32
}

/// The words of the arguments that aren't null go in and out of the script.
#[no_mangle]
pub extern "C" fn QueryScript(script: UnitScript, name: Text, a: u32, b: u32, c: u32, d: u32) -> i32 {
    // SAFETY: an address that isn't 0 is that of the caller's word.
    let word = |address: u32| (address != 0).then(|| unsafe { Field::<i32>::at(address) });
    let words = [word(a), word(b), word(c), word(d)];
    if script.addr() == 0 {
        return 0;
    }
    let input = words.map(|word| word.map_or(0, Field::get));
    let Some(output) = thread::query(script, name_of(name), input, &mut TrigCache::default()) else {
        return 0;
    };
    for (word, value) in words.into_iter().zip(output) {
        if let Some(word) = word {
            word.set(value);
        }
    }
    1
}

#[no_mangle]
pub extern "C" fn FindScript(script: UnitScript, name: Text) -> i32 {
    ScriptData::new(script.data().get()).and_then(|data| data.find(name_of(name))).unwrap_or(-1)
}

#[no_mangle]
pub extern "C" fn GetPieceOffset(unit: Unit, piece: i32, out: u32) {
    answer(out, model::piece_offset(unit, piece, &mut TrigCache::default()));
}

#[no_mangle]
pub extern "C" fn GetPiecePosition(unit: Unit, piece: i32, out: u32) {
    answer(out, model::piece_position(unit, piece, &mut TrigCache::default()));
}

#[no_mangle]
pub extern "C" fn GetPieceAngles(unit: Unit, piece: i32, out: u32) {
    answer(out, model::piece_angles(unit, piece));
}

/// The first word that a unit's query script leaves for `input`, or 0 when it can't run.
fn query(unit: Unit, name: &CStr, input: i32, trig: &mut TrigCache) -> i32 {
    let words = follow(unit.script().get()).and_then(|script| thread::query(script, Name::of(name), [input, 0, 0, 0], trig));
    words.map_or(0, |words| words[0])
}

#[no_mangle]
pub extern "C" fn GetNanoPiecePosition(unit: Unit, out: u32) {
    let mut trig = TrigCache::default();
    let piece = query(unit, c"QueryNanoPiece", 0, &mut trig);
    answer(out, model::piece_position(unit, piece, &mut trig));
}

#[no_mangle]
pub extern "C" fn GetAimFromPosition(unit: Unit, out: u32, weapon: i32) {
    let mut trig = TrigCache::default();
    let (aim_from, fire_from) = match weapon {
        0 => (c"AimFromPrimary", c"QueryPrimary"),
        1 => (c"AimFromSecondary", c"QuerySecondary"),
        _ => (c"AimFromTertiary", c"QueryTertiary"),
    };
    let mut piece = query(unit, aim_from, -1, &mut trig);
    if piece == -1 {
        piece = query(unit, fire_from, 0, &mut trig);
    }
    answer(out, model::piece_position(unit, piece, &mut trig));
}

#[no_mangle]
pub extern "C" fn GetSweetSpot(unit: Unit, out: u32) {
    let mut trig = TrigCache::default();
    let piece = query(unit, c"SweetSpot", 0, &mut trig);
    let centre: Vec3 = follow(unit.state().get()).map_or([0; 3], |state| {
        model::pose_unit(unit, state, &mut trig);
        model::piece_centre(state, piece)
    });
    answer(out, add(centre, unit.pos().get()));
}

#[no_mangle]
pub extern "C" fn PoseUnitModel(unit: Unit) {
    if let Some(state) = follow(unit.state().get()) {
        model::pose_unit(unit, state, &mut TrigCache::default());
    }
}

#[no_mangle]
pub extern "C" fn CreateObjectState(model: ModelNode) -> u32 {
    model::create(model).addr()
}

#[no_mangle]
pub extern "C" fn FreeObjectState(state: ModelState) {
    model::free_state(state);
}

#[no_mangle]
pub extern "C" fn UpdateObjectState(view: Unit) {
    model::update(view, &mut TrigCache::default());
}

#[no_mangle]
pub extern "C" fn ObjectStateSize(model: ModelNode) -> u32 {
    model::state_size(model)
}

#[no_mangle]
pub extern "C" fn NewUnitScript(unit: Unit) {
    script::create(unit);
}

#[no_mangle]
pub extern "C" fn SetCob(script: UnitScript, unit_type: UnitDef) {
    script::set_data(script, unit_type);
}

/// `owner` is an address, or 0.
#[no_mangle]
pub extern "C" fn CreatePlayerObjectState(model: ModelNode, unit_type: UnitDef, owner: u32) -> u32 {
    model::create_for_unit(model, unit_type, BlockRef::new(offset_of(owner))).addr()
}

/// `state` is an address, or 0.
#[no_mangle]
pub extern "C" fn SetObjectState(script: UnitScript, state: u32) {
    script.state().set(BlockRef::new(offset_of(state)));
}

#[no_mangle]
pub extern "C" fn RunScripts(script: UnitScript, elapsed: i32) {
    thread::run_scripts(script, elapsed, &mut TrigCache::default());
}

#[no_mangle]
pub extern "C" fn DeleteScript(script: UnitScript) {
    script::delete(script);
}

#[no_mangle]
pub extern "C" fn LoadScript(unit_type: UnitDef, name: Text) -> i32 {
    data::load(unit_type, name) as i32
}
