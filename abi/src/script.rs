//! The records of the unit scripts and of the models they move (`specs/scripts.md`, section 3).
use crate::{record, BlockArray, BlockRef, LoadRef, ModelNode, Record, Unit};

const CHANNELS: u32 = 28;
const PIECES: u32 = 34;

record! {
    /// The script of a unit: a `CobScript` and the model state it poses.
    pub struct UnitScript: 1348 {
        class_word: u32 = 0,
        /// The ticks a second by which the script's speeds are divided.
        scale: i32 = 4,
        /// The address of the unit type's script data, or 0 before the script has one.
        data: u32 = 8,
        checksum: u32 = 12,
        statics: BlockArray<i32> = 16,
        pieces: BlockRef<PieceMotion> = 20,
        /// 1 while a piece may be moving.
        changed: i32 = 24,
        /// The number of channels that aren't free.
        active_count: i32 = 1340,
        state: BlockRef<ModelState> = 1344,
    }

    /// One thread of a script.
    pub struct Channel: 164 {
        state: u32 = 0,
        pc: i32 = 4,
        /// The place in `stack` of the top word, or -1.
        sp: i32 = 8,
        delay: i32 = 12,
        piece: i32 = 16,
        axis: u32 = 20,
        /// The number of the channel whose end this one waits for.
        waiting: i32 = 24,
        signal: i32 = 28,
        /// The offset in the block of the callback to tell when the thread returns, or 0.
        callback: u32 = 32,
        stack: [i32; 32] = 36,
    }

    /// How a piece moves, by axis: a `Piece`.
    pub struct PieceMotion: 76 {
        active: i32 = 0,
        move_to: [i32; 3] = 4,
        move_speed: [i32; 3] = 16,
        /// The angle to turn to, or -1 for an axis that spins.
        turn_to: [i32; 3] = 28,
        turn_speed: [i32; 3] = 40,
        /// The speed at which a spin stops gaining.
        spin: [i32; 3] = 52,
        acceleration: [i32; 3] = 64,
    }

    /// The posed model of a unit or of a feature. Its `count` pieces follow the header.
    pub struct ModelState: 88 {
        count: i32 = 0,
        cache_draw_count: i32 = 4,
        anim_dirty: i32 = 8,
        owner: BlockRef<Unit> = 12,
        bitmap: u32 = 16,
        /// The bank, the heading and the pitch of the unit, as the pose last had them: `pos`.
        angles: [u16; 3] = 24,
        root: BlockRef<ModelPiece> = 30,
    }

    pub struct ModelPiece: 54 {
        whole: [u8; 54] = 0,
        node: LoadRef<ModelNode> = 0,
        /// The fields `rot_x` to `rot_z`, which hold no rotation.
        translation: [i32; 3] = 4,
        /// The pitch, the heading and the bank: the rotation about x, y and z.
        rotation: [u16; 3] = 16,
        /// The posed place of the piece.
        offset: [i32; 3] = 22,
        /// The posed vertices, as many as the node has.
        points: BlockArray<[i32; 3]> = 34,
        /// 0 for a piece to pose afresh.
        modified: u16 = 38,
        flags: u16 = 40,
        sibling: BlockRef<ModelPiece> = 42,
        child: BlockRef<ModelPiece> = 46,
        parent: BlockRef<ModelPiece> = 50,
    }
}

impl UnitScript {
    pub const CHANNELS: u32 = 8;

    /// The channel `number`, 0 to 7.
    #[inline]
    pub fn channel(self, number: u32) -> Channel {
        // SAFETY: the eight channels lie in the record.
        unsafe { Channel::at(self.addr().wrapping_add(CHANNELS + Channel::SIZE.wrapping_mul(number))) }
    }
}

impl ModelState {
    /// The bytes of a state of `count` pieces.
    #[inline]
    pub const fn size_of(count: u32) -> u32 {
        PIECES + ModelPiece::SIZE * count
    }

    /// The piece `index`, of the `count` that the state has.
    #[inline]
    pub fn piece(self, index: i32) -> ModelPiece {
        // SAFETY: the pieces follow the header.
        unsafe { ModelPiece::at(self.addr().wrapping_add(PIECES + ModelPiece::SIZE.wrapping_mul(index as u32))) }
    }
}
