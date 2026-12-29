//! The pieces that a unit's explode operation throws off: whole ones, in the debris cache, and debris.
use crate::block::{block_base, copy_records, follow, game, is_in_memory, known, minus, plus, reference, sim_globals, Vec3};
use crate::explosion::{add_explosion, allocate as allocate_debris, piece_bits, Flash, CAPACITY, DEBRIS_EXPLODES, EXPLODED_PIECES};
use crate::import::{color_picture, piece_position, random_int, Effect};
use crate::math::{root_of_squares, truncate};
use btm_abi::{
    Array, BlockArray, BlockRef, CacheChunk, Debris, DebrisPiece, ExplodedPiece, Face, Field, LoadRef, ModelPiece, Record, Unit, UnitMotion, Vertex,
};

/// The flags of an explode operation.
mod operation {
    pub const SHATTERS: u32 = 1;
    pub const EXPLODES: u32 = 1 << 1;
    pub const FALLS: u32 = 1 << 2;
    /// These two only go in the piece's `bits`, for the drawing.
    pub const DRAWN_1: u32 = 1 << 3;
    pub const DRAWN_0: u32 = 1 << 4;
    /// Nothing flies off.
    pub const NO_PIECE: u32 = 1 << 5;
    /// The first of six bits, each of which adds an explosion.
    pub const FIRST_EXPLOSION: u32 = 1 << 8;
    pub const EXPLOSIONS: u32 = 0x3f << 8;
}

/// How a piece that explodes flies.
struct Flight {
    spin: Spin,
    velocity: Vec3,
    /// How thick its debris is.
    scale: i32,
    bits: u32,
}

struct Spin {
    x: i32,
    y: i32,
    z: i32,
}

impl Flight {
    fn draw(flags: u32) -> Self {
        let has = |flag: u32| flags & flag != 0;
        let bit = |is_set: bool, bit: u32| if is_set { bit } else { 0 };
        let (z, x, y) = (random_int(3000), random_int(3000), random_int(3000));
        let (east, up, south) = (random_int(40), random_int(10), random_int(40));
        let shatters = has(operation::SHATTERS);
        let explodes = if shatters { piece_bits::DEBRIS_EXPLODES } else { piece_bits::EXPLODES };
        Flight {
            spin: Spin { x, y, z },
            velocity: [(20 - east) << 14, up << 16, (20 - south) << 14],
            scale: shatters as i32,
            bits: bit(has(operation::DRAWN_0), 1)
                | bit(has(operation::DRAWN_1), 1 << 1)
                | bit(shatters, piece_bits::SHATTERS)
                | bit(has(operation::FALLS), piece_bits::FALLS)
                | bit(has(operation::EXPLODES), explodes),
        }
    }
}

/// The explode operation of a unit's script, on one of its pieces.
pub fn explode_piece(unit: Unit, piece: i32, flags: u32) {
    if flags & operation::NO_PIECE == 0 {
        throw_off(unit, piece, &Flight::draw(flags));
    }
    if flags & operation::EXPLOSIONS == 0 {
        return;
    }
    let pos = piece_position(unit, piece);
    for number in 0..6 {
        if flags & operation::FIRST_EXPLOSION << number != 0 {
            add_explosion(&pos, game().piece_explosions().item(number).get(), Flash::Large, true);
        }
    }
}

/// Detaches a piece, which then flies or shatters.
fn throw_off(unit: Unit, index: i32, flight: &Flight) {
    const TICKS: i32 = 900;
    let piece = known(unit.state().get()).piece(index);
    Effect::DetachPiece { unit, piece: index }.publish();
    if flight.bits & piece_bits::SHATTERS != 0 {
        shatter(unit, piece, flight);
        return;
    }
    let slots = sim_globals().exploded_pieces();
    let Some(slot) = (0..EXPLODED_PIECES).map(|slot| slots.item(slot)).find(|slot| slot.get().is_null()) else { return };
    // SAFETY: the engine keeps a piece's node null or good.
    let count = unsafe { piece.node().get().get() }.map_or(0, |node| node.vertex_count().get());
    let size = count.wrapping_mul(Vertex::SIZE as i32).wrapping_add((ExplodedPiece::SIZE + ModelPiece::SIZE) as i32);
    let Some(exploded) = allocate(slot, size) else { return };
    // SAFETY: the allocation has room for the piece and its vertices after the exploded piece.
    let (copy, vertices) = unsafe {
        let copy = ModelPiece::at(exploded.addr().wrapping_add(ExplodedPiece::SIZE));
        (copy, Vertex::at(copy.addr().wrapping_add(ModelPiece::SIZE)))
    };
    exploded.unit().set(reference(unit));
    exploded.index().set(index);
    exploded.spin_z().set(flight.spin.z);
    exploded.spin_x().set(flight.spin.x);
    exploded.spin_y().set(flight.spin.y);
    exploded.velocity().set(flight.velocity);
    exploded.ticks().set(TICKS);
    exploded.scale().set(flight.scale);
    exploded.bits().set(flight.bits);
    exploded.piece().set(reference(copy));
    // SAFETY: the piece is the model's, and has as many vertices as its node says.
    unsafe {
        copy_records(piece, copy, 1);
        if (0..=4096).contains(&count) {
            copy_records(first_vertex(piece), vertices, count as u32);
        }
    }
    copy.points().set(BlockArray::new(reference(vertices).offset()));
    copy.offset().update(|pos| plus(pos, unit.pos().get()));
}

/// The first of the piece's points, as the node's vertices are.
fn first_vertex(piece: ModelPiece) -> Vertex {
    // SAFETY: the engine keeps a piece's points in the block.
    unsafe { Vertex::at(piece.points().get().get(block_base()).nth(0).addr()) }
}

/// The chunk `distance` bytes after `chunk`, among the cache's.
fn chunk_after(chunk: CacheChunk, distance: i32) -> CacheChunk {
    // SAFETY: the chunks' sizes add up to the cache's.
    unsafe { CacheChunk::at(chunk.addr().wrapping_add(distance as u32)) }
}

/// What the owner of a chunk refers to.
fn body(chunk: CacheChunk) -> BlockRef<ExplodedPiece> {
    BlockRef::new(reference(chunk).offset().wrapping_add(CacheChunk::SIZE))
}

/// Takes a chunk from its owner, when that still refers to it.
fn release(chunk: CacheChunk) {
    let owner = chunk.owner().get();
    if owner == 0 {
        return;
    }
    // SAFETY: a chunk's owner is the offset of a reference in the block.
    let slot = unsafe { Field::<BlockRef<ExplodedPiece>>::at(block_base().wrapping_add(owner)) };
    if slot.get().offset() == body(chunk).offset() {
        slot.set(BlockRef::new(0));
    }
}

/// Allocates `need` bytes of the debris cache for a slot that is null. The cache goes round, over its oldest pieces.
fn allocate(slot: Field<BlockRef<ExplodedPiece>>, need: i32) -> Option<ExplodedPiece> {
    /// A rest up to this size stays in the chunk.
    const LEAST_REST: i32 = CacheChunk::SIZE as i32;
    let cache = sim_globals().debris_cache();
    let capacity = cache.capacity().get();
    let size = need.wrapping_add(CacheChunk::SIZE as i32);
    if need <= 0 || size > capacity {
        return None;
    }
    let (first, mut start) = (known(cache.base().get()), known(cache.cursor().get()));
    let end = chunk_after(first, capacity);
    if chunk_after(start, size).addr() > end.addr() {
        while start.addr() < end.addr() {
            release(start);
            match start.size().get() {
                size if size > 0 => start = chunk_after(start, size),
                _ => break,
            }
        }
        start = first;
    }
    let mut total = 0;
    while total < size {
        let chunk = chunk_after(start, total);
        release(chunk);
        match chunk.size().get() {
            size if size > 0 => total += size,
            _ => break,
        }
    }
    let rest = total - size;
    if rest > LEAST_REST {
        let next = chunk_after(start, size);
        next.owner().set(0);
        next.size().set(rest);
        cache.cursor().set(reference(next));
        start.size().set(size);
    } else {
        let next = chunk_after(start, total);
        cache.cursor().set(reference(if next.addr() >= end.addr() { first } else { next }));
        start.size().set(total);
    }
    start.owner().set(slot.addr().wrapping_sub(block_base()));
    slot.set(body(start));
    follow(slot.get())
}

/// Makes debris of each face of a piece that has four vertices.
fn shatter(unit: Unit, piece: ModelPiece, flight: &Flight) {
    /// A node with more faces is no model's.
    const MOST_FACES: i32 = 1024;
    // SAFETY: the engine keeps a piece's node null or good, and a node's faces.
    let Some((node, faces)) = (unsafe { piece.node().get().get().and_then(|node| Some((node, node.faces().get().get()?))) }) else { return };
    let count = node.face_count().get();
    if !(0..=MOST_FACES).contains(&count) || !is_in_memory(faces.addr(), Face::SIZE * count as u32) {
        return;
    }
    let source = Source {
        color: known(known(unit.player().get()).info().get()).color().get(),
        pos: plus(piece.offset().get(), unit.pos().get()),
        vertices: (!piece.points().get().is_null()).then(|| first_vertex(piece)),
        motion: follow(unit.motion().get()),
        rise: game().gravity().get().wrapping_mul(30),
    };
    let selection = node.first_face().get();
    for index in 0..count {
        // SAFETY: the node has `count` faces in a row.
        let face = unsafe { Face::at(faces.addr().wrapping_add(Face::SIZE * index as u32)) };
        if face.vertex_count().get() != 4 || face.flags().get() & face_flags::NOT_DRAWN != 0 || index == selection {
            continue;
        }
        let Some(debris) = allocate_debris() else { return };
        debris.pos().set(source.pos);
        let Some(free) = free_piece() else { return };
        break_off(debris, free, face, &source, flight);
    }
}

/// What all the debris of a piece shares.
struct Source {
    color: u8,
    pos: Vec3,
    vertices: Option<Vertex>,
    motion: Option<UnitMotion>,
    /// What debris rises with, so that it is in the air for a while.
    rise: i32,
}

/// The bits of `Face.flags`.
mod face_flags {
    pub const NOT_DRAWN: u32 = 1;
    /// The texture is a sequence, of which the player's color picks the picture.
    pub const ANIMATED: u32 = 1 << 1;
    pub const PLAYER_COLORED: u32 = 1 << 2;
}

fn free_piece() -> Option<DebrisPiece> {
    let pieces = game().debris_pieces();
    (0..CAPACITY as u32).map(|index| pieces.nth(index)).find(|piece| piece.state().get() == -1)
}

/// Makes the debris the face, with a thickness.
fn break_off(debris: Debris, piece: DebrisPiece, face: Face, source: &Source, flight: &Flight) {
    debris.piece().set(reference(piece));
    piece.state().set(0);
    let explodes = if flight.bits & piece_bits::DEBRIS_EXPLODES != 0 { DEBRIS_EXPLODES } else { 0 };
    debris.flags().update(|flags| flags & !DEBRIS_EXPLODES | explodes);
    if let Some(motion) = source.motion {
        debris.drift().set(motion.velocity().get().map(|speed| speed >> 1));
    }
    let push = |draw: i32| (80 - draw) << 9;
    let (east, south, up) = (random_int(160), random_int(160), random_int(160));
    let mut velocity = [push(east), push(up).wrapping_add(source.rise), push(south)];
    let (x, y, z) = (random_int(1600), random_int(1600), random_int(1600));
    debris.spin().set([800 - x, 800 - y, 800 - z]);
    debris.angles().set([0; 3]);
    debris.anim().sequence().set(LoadRef::NULL);
    debris.second_anim().sequence().set(LoadRef::NULL);

    let corners = corners(face, source.vertices);
    let normal = normal(corners);
    let along = |axis: usize| truncate((normal[axis] * 512.0) as f64) as i16 as i32;
    velocity[0] = velocity[0].wrapping_add(random_int(200).wrapping_mul(along(0)));
    velocity[2] = velocity[2].wrapping_sub(random_int(200).wrapping_mul(along(2)));
    debris.velocity().set(velocity);

    let thickness = normal.map(|part| truncate(part as f64 * 65535.0).wrapping_mul(flight.scale));
    set_vertices(piece, corners, thickness);
    let own_faces = known(piece.faces().get());
    for side in 0..6 {
        // SAFETY: each debris piece has six faces.
        let side = unsafe { Face::at(own_faces.addr().wrapping_add(Face::SIZE * side)) };
        paint(side, face, source.color);
    }
}

/// The face's four vertices, (0, 0, 0) for each that it hasn't got.
fn corners(face: Face, vertices: Option<Vertex>) -> [Vec3; 4] {
    let indices = face.indices().get();
    let are_good = is_in_memory(indices, 8);
    // SAFETY: a face with four vertices has four indices, of vertices of its piece.
    let corner = |place: u32| unsafe {
        let index = if are_good { Array::<u16>::at(indices).nth(place).get() } else { 0 };
        vertices.map_or([0; 3], |first| Vertex::at(first.addr().wrapping_add(Vertex::SIZE * index as u32)).xyz().get())
    };
    [corner(0), corner(1), corner(2), corner(3)]
}

/// The unit normal of the plane through the first three corners.
fn normal(corners: [Vec3; 4]) -> [f32; 3] {
    let units = |corner: Vec3| corner.map(|part| (part as f64 * 1.5259021893143654e-05) as f32);
    let less = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let [a, b, c] = [units(corners[0]), units(corners[1]), units(corners[2])];
    let (u, v) = (less(c, b), less(a, b));
    let part = |i: usize, j: usize| ((u[i] as f64 * v[j] as f64) - (u[j] as f64 * v[i] as f64)) as f32 as f64;
    let (x, y, z) = (part(1, 2), part(2, 0), part(0, 1));
    let length = root_of_squares(x, y, z);
    [(x / length) as f32, (y / length) as f32, (z / length) as f32]
}

/// Gives the piece the corners, then the same ones moved back by `thickness` in the opposite order, all about their middle.
fn set_vertices(piece: DebrisPiece, corners: [Vec3; 4], thickness: Vec3) {
    let back = corners.map(|corner| minus(corner, thickness));
    let sum = |sum: Vec3, corner: &Vec3| plus(sum, *corner);
    let middle = back.iter().fold(corners.iter().fold([0; 3], sum), sum).map(|sum| sum / 8);
    let first = known(piece.vertices().get());
    // SAFETY: each debris piece has eight vertices.
    let set = |place: usize, corner: Vec3| unsafe {
        Vertex::at(first.addr().wrapping_add(Vertex::SIZE * place as u32)).xyz().set(minus(corner, middle));
    };
    for place in 0..4 {
        set(place, corners[place]);
        set(7 - place, back[place]);
    }
}

/// Gives a side of a debris piece the look of the face it came from.
fn paint(side: Face, face: Face, color: u8) {
    side.fill().set(face.fill().get());
    side.tex().set(face.tex().get());
    let mut flags = face.flags().get();
    if flags & face_flags::ANIMATED != 0 && flags & face_flags::PLAYER_COLORED != 0 {
        side.texture().set(color_picture(side.tex().item(2).get(), color));
        flags &= !face_flags::ANIMATED;
    }
    side.flags().set(flags);
}
