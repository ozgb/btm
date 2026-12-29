//! The threads of a script: a stack machine over the words of its code (`specs/scripts.md`, section 4, `RunScripts`).
use crate::animate::animate;
use crate::block::{array, follow, records, reference, values};
use crate::data::{Name, ScriptData};
use crate::import::{can_place, random_int};
use crate::math::{cob_div, TrigCache};
use crate::model::{flag, piece_of, set_flag, set_rotation, set_translation, set_visible};
use crate::{publish, sfx, unit_value};
use btm_abi::{Array, Channel, Field, ModelState, PieceMotion, Record, Unit, UnitScript};
use core::ops::ControlFlow::{self, Break, Continue};

/// What a channel does. Its word has a class in the top byte, and for a wait the kind in the next four bits.
#[derive(Clone, Copy)]
enum State {
    Free = 0,
    Running = 0x0100_0000,
    WaitsForTurn = 0x0210_0000,
    WaitsForMove = 0x0220_0000,
    Sleeps = 0x0240_0000,
    WaitsForChild = 0x0280_0000,
}

impl State {
    /// The state of a word, or `None` for one that has none.
    #[inline(always)]
    fn of(channel: Channel) -> Option<Self> {
        let word = channel.state().get();
        match (word >> 24, word >> 20 & 0xf) {
            (0, _) => Some(State::Free),
            (1, _) => Some(State::Running),
            (2, 1) => Some(State::WaitsForTurn),
            (2, 2) => Some(State::WaitsForMove),
            (2, 4) => Some(State::Sleeps),
            (2, 8) => Some(State::WaitsForChild),
            _ => None,
        }
    }

    #[inline(always)]
    fn enter(self, channel: Channel) {
        channel.state().set(self as u32);
    }
}

fn is_free(channel: Channel) -> bool {
    channel.state().get() == State::Free as u32
}

/// The operations, by the bits of `MASK`.
mod op {
    pub const MASK: u32 = 0x100f_f000;

    pub const MOVE: u32 = 0x1000_1000;
    pub const TURN: u32 = 0x1000_2000;
    pub const SPIN: u32 = 0x1000_3000;
    pub const STOP_SPIN: u32 = 0x1000_4000;
    pub const SHOW: u32 = 0x1000_5000;
    pub const HIDE: u32 = 0x1000_6000;
    pub const CACHE: u32 = 0x1000_7000;
    pub const UNCACHE: u32 = 0x1000_8000;
    pub const EXPLODE_LEGACY: u32 = 0x1000_9000;
    pub const PLAY_SOUND: u32 = 0x1000_a000;
    pub const SET_PIECE_TRANSLATION: u32 = 0x1000_b000;
    pub const SET_PIECE_ROTATION: u32 = 0x1000_c000;
    pub const SHADE: u32 = 0x1000_d000;
    pub const DONT_SHADE: u32 = 0x1000_e000;
    pub const EMIT_SFX: u32 = 0x1000_f000;
    pub const TURN_NOW: u32 = 0x1001_1000;
    pub const MOVE_NOW: u32 = 0x1001_2000;
    pub const SLEEP: u32 = 0x1001_3000;
    pub const PUSH: u32 = 0x1002_1000;
    pub const POP: u32 = 0x1002_2000;
    pub const STORE: u32 = 0x1002_3000;
    pub const DROP: u32 = 0x1002_4000;
    pub const ADD: u32 = 0x1003_1000;
    pub const SUB: u32 = 0x1003_2000;
    pub const MUL: u32 = 0x1003_3000;
    pub const DIV: u32 = 0x1003_4000;
    pub const BIT_AND: u32 = 0x1003_5000;
    pub const BIT_OR: u32 = 0x1003_6000;
    pub const BIT_XOR: u32 = 0x1003_7000;
    pub const BIT_NOT: u32 = 0x1003_8000;
    pub const RANDOM: u32 = 0x1004_1000;
    pub const GET_UNIT_VALUE: u32 = 0x1004_2000;
    pub const GET_UNIT_VALUE_4: u32 = 0x1004_3000;
    pub const IS_CARRYING_UNIT: u32 = 0x1004_4000;
    pub const GET_TRANSPORTER_ID: u32 = 0x1004_5000;
    pub const LESS: u32 = 0x1005_1000;
    pub const LESS_EQUAL: u32 = 0x1005_2000;
    pub const GREATER: u32 = 0x1005_3000;
    pub const GREATER_EQUAL: u32 = 0x1005_4000;
    pub const EQUAL: u32 = 0x1005_5000;
    pub const NOT_EQUAL: u32 = 0x1005_6000;
    pub const LOGICAL_AND: u32 = 0x1005_7000;
    pub const LOGICAL_OR: u32 = 0x1005_8000;
    pub const LOGICAL_XOR: u32 = 0x1005_9000;
    pub const LOGICAL_NOT: u32 = 0x1005_a000;
    pub const START: u32 = 0x1006_1000;
    pub const START_WAIT: u32 = 0x1006_2000;
    pub const SET_ARG: u32 = 0x1006_3000;
    pub const JUMP: u32 = 0x1006_4000;
    pub const RETURN: u32 = 0x1006_5000;
    pub const JUMP_IF_ZERO: u32 = 0x1006_6000;
    pub const KILL: u32 = 0x1006_7000;
    pub const SET_SIGNAL: u32 = 0x1006_8000;
    pub const EXPLODE_PIECE: u32 = 0x1007_1000;
    pub const SET_UNIT_VALUE: u32 = 0x1008_2000;
    pub const ATTACH_UNIT: u32 = 0x1008_3000;
    pub const DROP_UNIT: u32 = 0x1008_4000;
}

/// Where the word of a PUSH or a STORE is, by the low bits of the opcode.
mod place {
    pub const MASK: u32 = 7;
    pub const CODE: u32 = 1;
    pub const STACK: u32 = 2;
    pub const STATIC: u32 = 4;
}

/// The unit value that opens and closes the yard.
const YARD_OPEN: i32 = 18;
/// The ticks a second.
const RATE: i32 = 30;

/// Starts a thread of a script, and returns its channel's number, or `None` when no channel is free or there is no such script.
pub fn start(script: UnitScript, index: Option<i32>) -> Option<u32> {
    let data = ScriptData::new(script.data().get())?;
    let index = index.filter(|index| (0..data.count().get()).contains(index))?;
    let number = (0..UnitScript::CHANNELS).find(|&number| is_free(script.channel(number)))?;
    let channel = script.channel(number);
    State::Running.enter(channel);
    channel.pc().set(data.entry(index));
    channel.sp().set(-1);
    channel.callback().set(0);
    channel.signal().set(1);
    script.active_count().update(|count| count + 1);
    Some(number)
}

/// The words of a thread's stack that its first arguments take.
pub fn arguments(channel: Channel) -> Field<[i32; 4]> {
    // SAFETY: the stack has 32 words.
    unsafe { Field::at(channel.stack().addr()) }
}

/// Frees a channel, and wakes none that wait for it.
fn free(script: UnitScript, number: u32) {
    State::Free.enter(script.channel(number));
    script.active_count().update(|count| count - 1);
}

/// Ends a thread, and wakes those that wait for it.
fn end(script: UnitScript, number: u32) {
    free(script, number);
    for other in 0..UnitScript::CHANNELS {
        let channel = script.channel(other);
        if matches!(State::of(channel), Some(State::WaitsForChild)) && channel.waiting().get() == number as i32 {
            State::Running.enter(channel);
        }
    }
}

/// Runs the threads of a script, and moves its pieces.
pub fn run_scripts(script: UnitScript, elapsed: i32, trig: &mut TrigCache) {
    if script.active_count().get() != 0 {
        for number in 0..UnitScript::CHANNELS {
            run(script, number, elapsed, trig);
        }
    }
    animate(script, elapsed);
}

/// Runs a thread until it stops, when it doesn't wait.
fn run(script: UnitScript, number: u32, elapsed: i32, trig: &mut TrigCache) {
    let channel = script.channel(number);
    let speed_of = |field: fn(PieceMotion) -> Field<[i32; 3]>| {
        let motion = records(script.pieces().get()).nth(channel.piece().get() as u32);
        values(field(motion)).nth(channel.axis().get()).get()
    };
    let runs = match State::of(channel) {
        Some(State::Running) => true,
        Some(State::WaitsForTurn) => speed_of(PieceMotion::turn_speed) == 0,
        Some(State::WaitsForMove) => speed_of(PieceMotion::move_speed) == 0,
        Some(State::Sleeps) => {
            channel.delay().update(|delay| delay.wrapping_sub(elapsed));
            channel.delay().get() <= 0
        }
        Some(State::Free | State::WaitsForChild) | None => false,
    };
    if !runs {
        return;
    }
    State::Running.enter(channel);
    let mut thread = Thread::of(script, number);
    while thread.step(trig).is_continue() {}
}

/// Runs a thread of the script `name` at once, with four words on its stack, and returns those words after it, or `None` when it
/// can't start.
pub fn query(script: UnitScript, name: Name, input: [i32; 4], trig: &mut TrigCache) -> Option<[i32; 4]> {
    let index = ScriptData::new(script.data().get()).and_then(|data| data.find(name));
    let number = start(script, index)?;
    let channel = script.channel(number);
    arguments(channel).set(input);
    channel.sp().set(3);
    run(script, number, 0, trig);
    Some(arguments(channel).get())
}

/// A start with arguments.
pub struct Start {
    pub index: Option<i32>,
    /// The offset in the block of the callback, or 0.
    pub callback: u32,
    /// Whether the script runs at once.
    pub update: bool,
    pub count: i32,
    pub args: [i32; 4],
}

/// Starts a thread with arguments. A callback hears at once of one that can't start.
pub fn start_with_args(script: UnitScript, how: Start, trig: &mut TrigCache) -> bool {
    let Some(number) = start(script, how.index) else {
        publish::aim_done(how.callback, 0);
        return false;
    };
    let channel = script.channel(number);
    channel.callback().set(how.callback);
    arguments(channel).set(how.args);
    channel.sp().set(how.count.wrapping_sub(1));
    if how.update {
        run_scripts(script, 0, trig);
    }
    true
}

/// A thread that runs. `pc` and `sp` go back to the channel when it stops, and before an import that others can read it in.
struct Thread {
    script: UnitScript,
    number: u32,
    channel: Channel,
    /// A script can run without a model or a unit. What needs one is then passed over.
    model: Option<ModelState>,
    unit: Option<Unit>,
    code: Array<i32>,
    statics: Array<i32>,
    stack: Array<i32>,
    pc: i32,
    sp: i32,
}

impl Thread {
    #[inline(always)]
    fn of(script: UnitScript, number: u32) -> Self {
        let channel = script.channel(number);
        let model = follow(script.state().get());
        // SAFETY: a thread only starts in a script that has its data, whose code is the file's.
        let code = unsafe { Array::at(ScriptData::at(script.data().get()).code().get()) };
        Thread {
            script,
            number,
            channel,
            model,
            unit: model.and_then(|model| follow(model.owner().get())),
            code,
            statics: array(script.statics().get()),
            stack: values(channel.stack()),
            pc: channel.pc().get(),
            sp: channel.sp().get(),
        }
    }

    #[inline(always)]
    fn save(&self) {
        self.channel.pc().set(self.pc);
        self.channel.sp().set(self.sp);
    }

    /// Stops the thread until its channel's state lets it run again.
    #[inline(always)]
    fn stop(&self) -> ControlFlow<()> {
        self.save();
        Break(())
    }

    #[inline(always)]
    fn push(&mut self, value: i32) {
        self.sp = self.sp.wrapping_add(1);
        self.stack.nth(self.sp as u32).set(value);
    }

    #[inline(always)]
    fn pop(&mut self) -> i32 {
        let value = self.stack.nth(self.sp as u32).get();
        self.sp = self.sp.wrapping_sub(1);
        value
    }

    /// Replaces the top two words `b` and `a`, `a` on top, by one of them both.
    #[inline(always)]
    fn binary(&mut self, value: impl FnOnce(i32, i32) -> i32) {
        let a = self.pop();
        let b = self.pop();
        self.push(value(b, a));
        self.pc += 1;
    }

    #[inline(always)]
    fn compare(&mut self, holds: impl FnOnce(i32, i32) -> bool) {
        self.binary(|b, a| holds(b, a) as i32);
    }

    #[inline(always)]
    fn motion(&self, piece: i32) -> PieceMotion {
        records(self.script.pieces().get()).nth(piece as u32)
    }

    /// Has the animation step look at a piece.
    #[inline(always)]
    fn activate(&self, motion: PieceMotion) {
        motion.active().set(1);
        self.script.changed().set(1);
    }

    /// Runs the operation at `pc`.
    #[inline(always)]
    fn step(&mut self, trig: &mut TrigCache) -> ControlFlow<()> {
        let word = |after: u32| self.code.nth((self.pc as u32).wrapping_add(after)).get();
        let opcode = word(0) as u32;
        // What most operations have for operands. Others have a script and a count, a place, or a word of the code.
        let (piece, axis) = (word(1), word(2) as u32);
        match opcode & op::MASK {
            op::MOVE => self.start_move(piece, axis),
            op::TURN => self.start_turn(piece, axis),
            op::SPIN => self.start_spin(piece, axis),
            op::STOP_SPIN => self.stop_spin(piece, axis),
            op::SHOW => self.show(piece, true),
            op::HIDE => self.show(piece, false),
            op::CACHE => self.flag(piece, flag::COLORED, true),
            op::UNCACHE => self.flag(piece, flag::COLORED, false),
            op::SHADE => self.flag(piece, flag::LIT, true),
            op::DONT_SHADE => self.flag(piece, flag::LIT, false),
            op::EXPLODE_LEGACY => {
                self.sp = self.sp.wrapping_sub(2);
                self.pc += 2;
            }
            op::PLAY_SOUND => self.pc += 2,
            op::SET_PIECE_TRANSLATION => self.place_piece(piece, axis),
            op::SET_PIECE_ROTATION => self.rotate_piece(piece, axis),
            op::EMIT_SFX => {
                let effect = self.pop();
                self.pc += 2;
                if let Some(unit) = self.unit {
                    sfx::emit(unit, piece, effect, trig);
                }
            }
            op::TURN_NOW => return self.wait_for_piece(State::WaitsForTurn, piece, axis),
            op::MOVE_NOW => return self.wait_for_piece(State::WaitsForMove, piece, axis),
            op::SLEEP => {
                let milliseconds = self.pop();
                self.channel.delay().set(milliseconds.wrapping_mul(RATE) / 1000);
                State::Sleeps.enter(self.channel);
                self.pc += 1;
                return self.stop();
            }
            op::PUSH => {
                let value = match opcode & place::MASK {
                    place::CODE => piece,
                    place::STACK => self.stack.nth(piece as u32).get(),
                    place::STATIC => self.statics.nth(piece as u32).get(),
                    _ => 0,
                };
                self.push(value);
                self.pc += 2;
            }
            op::POP => {
                self.sp = self.sp.wrapping_add(1);
                self.pc += 1;
            }
            op::STORE => {
                match opcode & place::MASK {
                    place::STACK => {
                        let value = self.pop();
                        self.stack.nth(piece as u32).set(value);
                    }
                    place::STATIC => {
                        let value = self.pop();
                        self.statics.nth(piece as u32).set(value);
                    }
                    _ => {}
                }
                self.pc += 2;
            }
            op::DROP => {
                self.sp = self.sp.wrapping_sub(1);
                self.pc += 1;
            }
            op::ADD => self.binary(i32::wrapping_add),
            op::SUB => self.binary(i32::wrapping_sub),
            op::MUL => self.binary(i32::wrapping_mul),
            op::DIV => self.binary(cob_div),
            op::BIT_AND => self.binary(|b, a| b & a),
            op::BIT_OR => self.binary(|b, a| b | a),
            op::BIT_XOR | op::LOGICAL_XOR => self.binary(|b, a| b ^ a),
            op::BIT_NOT => {
                let a = self.pop();
                self.push(!a);
                self.pc += 1;
            }
            op::RANDOM => self.binary(|low, high| random_int(high.wrapping_sub(low).wrapping_add(1)).wrapping_add(low)),
            op::GET_UNIT_VALUE => {
                let number = self.pop();
                self.push_unit_value(number, [0; 4], trig);
            }
            op::GET_UNIT_VALUE_4 => {
                let [d, c, b, a, number] = [self.pop(), self.pop(), self.pop(), self.pop(), self.pop()];
                self.push_unit_value(number, [a, b, c, d], trig);
            }
            op::IS_CARRYING_UNIT => {
                let id = self.pop();
                self.push(self.carries(id) as i32);
                self.pc += 1;
            }
            op::GET_TRANSPORTER_ID => {
                let carrier = self.unit.and_then(|unit| follow(unit.carrier().get()));
                self.push(carrier.map_or(0, |carrier| carrier.id().get() as i32));
                self.pc += 1;
            }
            op::LESS => self.compare(|b, a| b < a),
            op::LESS_EQUAL => self.compare(|b, a| b <= a),
            op::GREATER => self.compare(|b, a| b > a),
            op::GREATER_EQUAL => self.compare(|b, a| b >= a),
            op::EQUAL => self.compare(|b, a| b == a),
            op::NOT_EQUAL => self.compare(|b, a| b != a),
            op::LOGICAL_AND => self.compare(|b, a| b != 0 && a != 0),
            op::LOGICAL_OR => self.compare(|b, a| b != 0 || a != 0),
            op::LOGICAL_NOT => {
                let a = self.pop();
                self.push((a == 0) as i32);
                self.pc += 1;
            }
            op::START => {
                self.start_child(piece, axis as i32);
                self.pc += 3;
            }
            op::START_WAIT => {
                let child = self.start_child(piece, axis as i32);
                self.channel.waiting().set(child.map_or(-1, |child| child as i32));
                State::WaitsForChild.enter(self.channel);
                self.pc += 3;
                return self.stop();
            }
            op::SET_ARG => {
                self.sp = self.sp.wrapping_sub((axis as i32).max(0));
                self.pc += 3;
            }
            op::JUMP => self.pc = piece,
            op::RETURN => return self.finish(),
            op::JUMP_IF_ZERO => {
                if self.pop() == 0 {
                    self.pc = piece;
                } else {
                    self.pc += 2;
                }
            }
            op::KILL => return self.kill(),
            op::SET_SIGNAL => {
                let signal = self.pop();
                self.channel.signal().set(signal);
                self.pc += 1;
            }
            op::EXPLODE_PIECE => {
                let flags = self.pop();
                self.pc += 2;
                self.save();
                if let (Some(unit), Some(_)) = (self.unit, self.model.and_then(|model| piece_of(model, piece))) {
                    publish::explode_piece(unit, piece, flags);
                }
            }
            op::SET_UNIT_VALUE => self.set_unit_value(),
            op::ATTACH_UNIT => self.attach(),
            op::DROP_UNIT => self.drop_unit(),
            _ => {
                free(self.script, self.number);
                return self.stop();
            }
        }
        Continue(())
    }

    fn start_move(&mut self, piece: i32, axis: u32) {
        let to = self.pop();
        let speed = self.pop() / RATE;
        if let Some(model) = self.model {
            let motion = self.motion(piece);
            values(motion.move_to()).nth(axis).set(to);
            let back = to < values(model.piece(piece).translation()).nth(axis).get();
            values(motion.move_speed()).nth(axis).set(if back { speed.wrapping_neg() } else { speed });
            self.activate(motion);
        }
        self.pc += 3;
    }

    /// Turns a piece to an angle by the shorter way.
    fn start_turn(&mut self, piece: i32, axis: u32) {
        const HALF_CIRCLE: i32 = 0x8000;
        let to = self.pop() & 0xffff;
        let speed = self.pop() / RATE;
        if let Some(model) = self.model {
            let motion = self.motion(piece);
            values(motion.turn_to()).nth(axis).set(to);
            values(motion.acceleration()).nth(axis).set(0);
            let delta = to - values(model.piece(piece).rotation()).nth(axis).get() as i32;
            let back = (delta.abs() > HALF_CIRCLE) != (delta < 0);
            values(motion.turn_speed()).nth(axis).set(match delta {
                0 => 0,
                _ if back => speed.wrapping_neg(),
                _ => speed,
            });
            self.activate(motion);
        }
        self.pc += 3;
    }

    fn start_spin(&mut self, piece: i32, axis: u32) {
        let speed = self.pop() / RATE;
        let acceleration = self.pop() / RATE;
        if self.model.is_some() {
            let motion = self.motion(piece);
            values(motion.turn_to()).nth(axis).set(-1);
            values(motion.spin()).nth(axis).set(speed);
            values(motion.acceleration()).nth(axis).set(acceleration);
            if acceleration == 0 {
                values(motion.turn_speed()).nth(axis).set(speed);
            }
            self.activate(motion);
        }
        self.pc += 3;
    }

    fn stop_spin(&mut self, piece: i32, axis: u32) {
        let acceleration = (self.pop() / RATE).wrapping_neg();
        if self.model.is_some() {
            let motion = self.motion(piece);
            values(motion.spin()).nth(axis).set(0);
            values(motion.acceleration()).nth(axis).set(acceleration);
            if acceleration == 0 {
                values(motion.turn_speed()).nth(axis).set(0);
            }
        }
        self.pc += 3;
    }

    fn show(&mut self, piece: i32, visible: bool) {
        if let Some(model) = self.model {
            set_visible(model, model.piece(piece), visible);
        }
        self.pc += 2;
    }

    fn flag(&mut self, piece: i32, flag: u16, on: bool) {
        if let Some(model) = self.model {
            set_flag(model.piece(piece), flag, on);
            model.bitmap().set(0);
        }
        self.pc += 2;
    }

    fn place_piece(&mut self, piece: i32, axis: u32) {
        let place = self.pop();
        if let Some(model) = self.model {
            let motion = self.motion(piece);
            values(motion.move_to()).nth(axis).set(place);
            values(motion.move_speed()).nth(axis).set(0);
            set_translation(model, model.piece(piece), axis, place);
        }
        self.pc += 3;
    }

    fn rotate_piece(&mut self, piece: i32, axis: u32) {
        let angle = self.pop() as u16;
        if let Some(model) = self.model {
            let motion = self.motion(piece);
            values(motion.turn_to()).nth(axis).set(angle as i32);
            values(motion.acceleration()).nth(axis).set(0);
            values(motion.turn_speed()).nth(axis).set(0);
            set_rotation(model, model.piece(piece), axis, angle);
        }
        self.pc += 3;
    }

    #[inline(always)]
    fn wait_for_piece(&mut self, state: State, piece: i32, axis: u32) -> ControlFlow<()> {
        state.enter(self.channel);
        self.channel.axis().set(axis);
        self.channel.piece().set(piece);
        self.pc += 3;
        self.stop()
    }

    #[inline(always)]
    fn push_unit_value(&mut self, number: i32, args: [i32; 4], trig: &mut TrigCache) {
        self.save();
        let value = unit_value::read(self.unit, number, args, trig);
        self.push(value);
        self.pc += 1;
    }

    fn carries(&self, id: i32) -> bool {
        let mut cargo = self.unit.and_then(|unit| follow(unit.cargo().get()));
        while let Some(unit) = cargo {
            if unit.id().get() as i32 == id {
                return true;
            }
            cargo = follow(unit.cargo_next().get());
        }
        false
    }

    /// Starts a thread with this one's signal and its top `count` words, the first pushed first.
    fn start_child(&mut self, index: i32, count: i32) -> Option<u32> {
        let number = start(self.script, Some(index))?;
        let child = self.script.channel(number);
        for word in (0..count).rev() {
            let value = self.pop();
            values(child.stack()).nth(word as u32).set(value);
        }
        child.signal().set(self.channel.signal().get());
        Some(number)
    }

    /// Ends the thread, and gives its callback the top word.
    fn finish(&mut self) -> ControlFlow<()> {
        let callback = self.channel.callback().get();
        if callback != 0 {
            let result = self.pop();
            self.save();
            publish::aim_done(callback, result);
        }
        end(self.script, self.number);
        self.stop()
    }

    /// Ends the threads whose signal has a bit of the top word, this one perhaps too.
    fn kill(&mut self) -> ControlFlow<()> {
        let mask = self.pop();
        self.pc += 1;
        let mut killed = false;
        for number in 0..UnitScript::CHANNELS {
            let channel = self.script.channel(number);
            if !is_free(channel) && channel.signal().get() & mask != 0 {
                end(self.script, number);
                killed |= number == self.number;
            }
        }
        if killed {
            self.stop()
        } else {
            Continue(())
        }
    }

    fn set_unit_value(&mut self) {
        let value = self.pop();
        let number = self.pop();
        self.pc += 1;
        self.save();
        if let Some(unit) = self.unit {
            if number == YARD_OPEN {
                publish::set_yard(unit, value);
            }
            publish::script_value(unit, number, value);
        }
        #[cfg(feature = "mods")]
        crate::hooks::cob_set_value(self.unit, number, value);
    }

    fn attach(&mut self) {
        let [mode, piece, id] = [self.pop(), self.pop(), self.pop()];
        self.pc += 1;
        self.save();
        if let (Some(unit), Some(cargo)) = (self.unit, unit_value::living(id)) {
            let carrier = cargo.carrier().get();
            if carrier.is_null() || carrier.offset() == reference(unit).offset() {
                publish::attach_to_piece(cargo, unit, piece, mode);
            }
        }
    }

    fn drop_unit(&mut self) {
        let id = self.pop();
        self.pc += 1;
        self.save();
        if let (Some(unit), Some(cargo)) = (self.unit, unit_value::living(id)) {
            let carried = cargo.carrier().get().offset() == reference(unit).offset();
            if carried && can_place(cargo, cargo.cell().get()) {
                publish::detach(cargo);
            }
        }
    }
}
