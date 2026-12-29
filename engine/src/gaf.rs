//! The frame tables of the load region, and the cursors that go through them (`specs/engine.md`, 4.10, "The GAF services").
use crate::block::given;
use crate::load::check_address;
use crate::tdf::Link;
use btm_abi::{record, Record, Table};

record! {
    /// A frame table or an animation, before its frames.
    pub struct Animation: 40 {
        frame_count: u16 = 0,
        /// 0 for an animation that does not loop.
        loops: u8 = 2,
    }

    pub struct AnimationFrame: 8 {
        /// The address of the frame, or 0.
        frame: u32 = 0,
        /// In ticks.
        duration: u16 = 4,
    }

    pub struct Cursor: 12 {
        frame: u16 = 0,
        ticks_left: u16 = 2,
        loops: u8 = 4,
        animation: Link<Animation> = 8,
    }
}

impl Animation {
    /// Only the frames below the count are read.
    fn frames(self) -> Table<AnimationFrame> {
        // SAFETY: the frames follow the record.
        unsafe { Table::at(self.addr() + Self::SIZE) }
    }

    fn frame_address(self, index: u32) -> u32 {
        if index >= self.frame_count().get() as u32 {
            return 0;
        }
        let address = self.frames().nth(index).frame().get();
        check_address(address);
        address
    }
}

impl Cursor {
    /// The animation of a cursor, or `None` for a null cursor or one that has none.
    fn checked_animation(self) -> Option<Animation> {
        let animation = given(self)?.animation().get().target()?;
        check_address(animation.addr());
        Some(animation)
    }

    fn start(self, animation: Animation, frame: u16) {
        self.frame().set(frame);
        self.ticks_left().set(animation.frames().nth(frame as u32).duration().get());
    }
}

#[no_mangle]
pub extern "C" fn GetGafFrame(table: Animation, index: i32) -> u32 {
    let Some(table) = given(table) else { return 0 };
    check_address(table.addr());
    // A negative index is above every count.
    table.frame_address(index as u32)
}

#[no_mangle]
pub extern "C" fn InitGafSequence(cursor: Cursor, animation: Animation, index: i32) {
    let (Some(cursor), Some(animation)) = (given(cursor), given(animation)) else { return };
    if index < 0 {
        return;
    }
    check_address(animation.addr());
    let is_frame = index < animation.frame_count().get() as i32;
    cursor.start(animation, if is_frame { index as u16 } else { 0 });
    cursor.loops().set(animation.loops().get());
    cursor.animation().set(Link::to(Some(animation)));
}

/// Whether the cursor went on to another frame, or to its end.
#[no_mangle]
pub extern "C" fn StepGafSequence(cursor: Cursor) -> u32 {
    let Some(animation) = cursor.checked_animation() else { return 0 };
    let ticks_left = cursor.ticks_left().get();
    if ticks_left >= 2 {
        cursor.ticks_left().set(ticks_left - 1);
        return 0;
    }
    match cursor.frame().get().checked_add(1) {
        Some(next) if next < animation.frame_count().get() => cursor.start(animation, next),
        _ if cursor.loops().get() != 0 => cursor.start(animation, 0),
        _ => cursor.animation().set(Link::to(None)),
    }
    1
}

#[no_mangle]
pub extern "C" fn GetGafSequenceFrame(cursor: Cursor) -> u32 {
    cursor.checked_animation().map_or(0, |animation| animation.frame_address(cursor.frame().get() as u32))
}
