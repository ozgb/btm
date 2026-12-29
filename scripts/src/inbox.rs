//! The events of the inbox (`specs/scripts.md`, section 4, `Apply`).
use crate::block::{follow, game, records};
use crate::data::{Name, ScriptData};
use crate::math::TrigCache;
use crate::model::{self, flag};
use crate::thread::{self, Start};
use btm_abi::{record, BlockRef, ModelState, Record, Unit};

record! {
    /// An event. The fields from 8 on are those of its kind.
    pub struct Event: 76 {
        kind: i32 = 0,
        unit: BlockRef<Unit> = 4,
        // SCRIPTS_START
        form: i32 = 8,
        index: i32 = 12,
        name: [u8; 32] = 16,
        callback: u32 = 48,
        update: i32 = 52,
        count: i32 = 56,
        args: [i32; 4] = 60,
        // SCRIPTS_DETACH_PIECE
        piece: i32 = 8,
        pose: i32 = 12,
        // SCRIPTS_FREE_STATE and SCRIPTS_INIT_STATE
        state: BlockRef<ModelState> = 8,
        feature: u32 = 12,
    }
}

enum Kind {
    Start,
    DetachPiece,
    FreeState,
    InitState,
}

impl Kind {
    /// The kind of an event whose payload is long enough for it.
    fn of(event: Event, size: u32) -> Option<Self> {
        const HEADER: u32 = 8;
        if size < HEADER {
            return None;
        }
        let (kind, needed) = match event.kind().get() {
            416 => (Kind::Start, 76),
            417 => (Kind::DetachPiece, 16),
            418 => (Kind::FreeState, 16),
            419 => (Kind::InitState, 16),
            _ => return None,
        };
        (size >= needed).then_some(kind)
    }
}

/// Applies an event, or returns `None` for one that changes nothing.
pub fn apply(event: Event, size: u32) -> Option<()> {
    match Kind::of(event, size)? {
        Kind::Start => start(event),
        Kind::DetachPiece => detach_piece(event),
        Kind::FreeState => {
            model::free_state(follow(event.state().get())?);
            Some(())
        }
        Kind::InitState => init_state(event),
    }
}

/// The unit an event names, or `None` when that is not a unit of the pool.
fn pool_unit(unit: BlockRef<Unit>) -> Option<Unit> {
    let first = game().units().get().offset();
    let offset = unit.offset().wrapping_sub(first);
    let in_pool = offset.is_multiple_of(Unit::SIZE) && offset <= game().units_end().get().offset().wrapping_sub(first);
    follow(unit).filter(|_| in_pool)
}

fn start(event: Event) -> Option<()> {
    enum Form {
        Name,
        NameWithArgs,
        IndexWithArgs,
    }
    let unit = pool_unit(event.unit().get())?;
    let form = match event.form().get() {
        0 => Form::Name,
        1 => Form::NameWithArgs,
        2 => Form::IndexWithArgs,
        _ => return None,
    };
    let script = follow(unit.script().get())?;
    let mut trig = TrigCache::default();
    let index = match form {
        Form::IndexWithArgs => Some(event.index().get()),
        Form::Name | Form::NameWithArgs => {
            let mut name = event.name().get();
            name[31] = 0;
            // SAFETY: the last byte is a NUL, and the name outlives the look-up.
            let name = unsafe { Name::at(name.as_ptr() as usize as u32) };
            ScriptData::new(script.data().get()).and_then(|data| data.find(name))
        }
    };
    let callback = event.callback().get();
    let update = event.update().get() != 0;
    if let Form::Name = form {
        if let Some(number) = thread::start(script, index) {
            script.channel(number).callback().set(callback);
            if update {
                thread::run_scripts(script, 0, &mut trig);
            }
        }
    } else {
        let how = Start { index, callback, update, count: event.count().get(), args: event.args().get() };
        thread::start_with_args(script, how, &mut trig);
    }
    Some(())
}

/// Hides a piece, of a model posed first when the event says so.
fn detach_piece(event: Event) -> Option<()> {
    let unit = pool_unit(event.unit().get())?;
    if let Some(state) = follow(unit.state().get()) {
        if event.pose().get() == 1 {
            model::pose_unit(unit, state, &mut TrigCache::default());
        }
        model::set_flag(state.piece(event.piece().get()), flag::VISIBLE, false);
    }
    Some(())
}

fn init_state(event: Event) -> Option<()> {
    let state = follow(event.state().get())?;
    let feature = records(game().features().get()).nth(event.feature().get());
    if let Some(model) = model::follow_node(feature.object().get()) {
        model::rebuild(state, model);
    }
    Some(())
}
