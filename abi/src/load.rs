//! The records of the load region that the block's records refer to: the pictures and the models of the game's files, with addresses in
//! place of the files' offsets.
use crate::{record, LoadRef, Record, Table};

const SEQUENCES: u32 = 12;
const FRAMES: u32 = 40;

record! {
    /// A GAF: `count` of `SequenceRef` follow it.
    pub struct Gaf: 12 {
        count: i16 = 4,
    }

    pub struct SequenceRef: 4 {
        sequence: LoadRef<Sequence> = 0,
    }

    /// A sequence of a GAF, or a frame table: `count` of `SequenceFrame` follow it.
    pub struct Sequence: 40 {
        count: u16 = 0,
        loops: u8 = 2,
        name: [u8; 32] = 8,
    }

    pub struct SequenceFrame: 8 {
        frame: LoadRef<Frame> = 0,
        duration: u16 = 4,
    }

    /// A `GafFrame`.
    pub struct Frame: 24 {
        width: u16 = 0,
        height: u16 = 2,
        x_offset: u16 = 4,
        y_offset: u16 = 6,
        /// The layout's `transparency`: the color of the pixels that aren't drawn.
        transparent: u8 = 8,
        /// The number of frames that make up this one, or 0 for a frame with pixels of its own.
        layers: u8 = 10,
        /// The pixels, or `layers` of `FrameRef`.
        data: LoadRef<FrameRef> = 16,
    }

    pub struct FrameRef: 4 {
        frame: LoadRef<Frame> = 0,
    }

    /// The animation cursor that the GAF services step: a `Handle`.
    pub struct Cursor: 12 {
        index: u16 = 0,
        value: u16 = 2,
        kind: u8 = 4,
        sequence: LoadRef<Sequence> = 8,
    }

    /// A node of a model: an `Object3do`.
    pub struct ModelNode: 52 {
        vertex_count: i32 = 4,
        face_count: i32 = 8,
        /// The face of the selection box, or -1.
        first_face: i32 = 12,
        box_x: i32 = 16,
        /// Where the node stands from its parent: `box_x`, `box_y` and `box_z`.
        origin: [i32; 3] = 16,
        box_z: i32 = 24,
        /// The address of the NUL-terminated name.
        name: u32 = 28,
        active: u32 = 32,
        vertices: LoadRef<Vertex> = 36,
        faces: LoadRef<Face> = 40,
        sibling: LoadRef<ModelNode> = 44,
        child: LoadRef<ModelNode> = 48,
    }

    /// A `PieceFrame`.
    pub struct Face: 32 {
        whole: [u32; 8] = 0,
        /// The layout's `fillColor`.
        fill: i32 = 0,
        vertex_count: i32 = 4,
        unknown_8: u32 = 8,
        /// The address of `vertex_count` of `VertexIndex`.
        indices: u32 = 12,
        /// The address of the texture's name.
        texture: u32 = 16,
        /// The three words of a loaded texture: the picture it shows, then its sequence last.
        tex: [u32; 3] = 16,
        flags: u32 = 28,
    }

    pub struct VertexIndex: 2 {
        index: u16 = 0,
    }

    /// A `Vec3`.
    pub struct Vertex: 12 {
        x: i32 = 0,
        xyz: [i32; 3] = 0,
        y: i32 = 4,
        z: i32 = 8,
    }
}

impl Gaf {
    /// The references to the sequences, `count` of them.
    #[inline]
    pub fn sequences(self) -> Table<SequenceRef> {
        // SAFETY: the references follow the record.
        unsafe { Table::at(self.addr().wrapping_add(SEQUENCES)) }
    }
}

impl Sequence {
    /// The frames, `count` of them.
    #[inline]
    pub fn frames(self) -> Table<SequenceFrame> {
        // SAFETY: the frames follow the record.
        unsafe { Table::at(self.addr().wrapping_add(FRAMES)) }
    }
}
