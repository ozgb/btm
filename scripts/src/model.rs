//! The posed model of a unit or of a feature: its building, the setters of its pieces, and where a piece is (`specs/scripts.md`,
//! section 4).
use crate::block::{add, array, copy_bytes, follow, offset_of, reference, values, Vec3};
use crate::data::{Name, ScriptData};
use crate::import::{alloc_tagged, free};
use crate::math::{rotate3, TrigCache};
use crate::pose::{node_of, pose_model};
use btm_abi::{BlockArray, BlockRef, Field, LoadRef, ModelNode, ModelPiece, ModelState, Pod, Record, Unit, UnitDef};

/// The bits of `ModelPiece.flags`.
pub mod flag {
    pub const VISIBLE: u16 = 1;
    pub const COLORED: u16 = 2;
    pub const LIT: u16 = 4;
}

pub fn follow_node(node: LoadRef<ModelNode>) -> Option<ModelNode> {
    // SAFETY: the engine keeps a model's links null or good.
    unsafe { node.get() }
}

/// The piece `index`, or `None` for one the model doesn't have.
pub fn piece_of(state: ModelState, index: i32) -> Option<ModelPiece> {
    (0..state.count().get()).contains(&index).then(|| state.piece(index))
}

// ---------------------------------------------------------------- setters

/// Writes a value of a piece that the pose depends on, when it differs from the one there.
#[inline(always)]
fn set<T: Pod + PartialEq>(state: ModelState, piece: ModelPiece, field: Field<T>, value: T) {
    if field.get() != value {
        field.set(value);
        state.anim_dirty().set(1);
        mark_modified(state, piece);
    }
}

#[inline(always)]
fn mark_modified(state: ModelState, piece: ModelPiece) {
    piece.modified().set(0);
    if piece.flags().get() & flag::COLORED != 0 {
        state.cache_draw_count().set(0);
    }
}

pub fn set_translation(state: ModelState, piece: ModelPiece, axis: u32, value: i32) {
    set(state, piece, values(piece.translation()).nth(axis), value);
}

pub fn set_rotation(state: ModelState, piece: ModelPiece, axis: u32, value: u16) {
    set(state, piece, values(piece.rotation()).nth(axis), value);
}

pub fn set_visible(state: ModelState, piece: ModelPiece, visible: bool) {
    if (piece.flags().get() & flag::VISIBLE != 0) != visible {
        set_flag(piece, flag::VISIBLE, visible);
        mark_modified(state, piece);
    }
}

pub fn set_flag(piece: ModelPiece, flag: u16, on: bool) {
    piece.flags().update(|flags| if on { flags | flag } else { flags & !flag });
}

// ---------------------------------------------------------------- where a piece is

/// The offset of a piece of a unit from the unit.
pub fn piece_offset(unit: Unit, index: i32, trig: &mut TrigCache) -> Vec3 {
    let Some(piece) = follow(unit.state().get()).and_then(|state| piece_of(state, index)) else {
        return [0; 3];
    };
    let own = |piece: ModelPiece| add(node_of(piece).origin().get(), piece.translation().get());
    let mut place = own(piece);
    let mut parent = follow(piece.parent().get());
    while let Some(piece) = parent {
        parent = follow(piece.parent().get());
        let [mut pitch, mut heading, mut bank] = piece.rotation().get();
        if parent.is_none() {
            let angles = unit.angles().get();
            bank = bank.wrapping_add(angles[0]);
            heading = heading.wrapping_add(angles[1]);
            pitch = pitch.wrapping_add(angles[2]);
        }
        place = add(rotate3(trig, place, bank, heading, pitch), own(piece));
    }
    [place[0], place[1], place[2].wrapping_neg()]
}

pub fn piece_position(unit: Unit, piece: i32, trig: &mut TrigCache) -> Vec3 {
    let offset = piece_offset(unit, piece, trig);
    add(unit.pos().get(), offset)
}

/// The angles of a piece, or of the whole unit for a piece of -1, whose bank then has the number of pieces added to it.
pub fn piece_angles(unit: Unit, piece: i32) -> [u16; 3] {
    let [bank, heading, pitch] = unit.angles().get();
    let Some(state) = follow(unit.state().get()) else {
        return [bank, heading, pitch];
    };
    if piece < 0 {
        return [bank.wrapping_add(state.count().get() as u16), heading, pitch];
    }
    let [x, y, z] = state.piece(piece).rotation().get();
    [bank.wrapping_add(z), heading.wrapping_add(y), pitch.wrapping_add(x)]
}

/// The centre, from the unit, of the box around a piece's vertices and the unit's own place.
pub fn piece_centre(state: ModelState, index: i32) -> Vec3 {
    let mut low = [0; 3];
    let mut high = [0; 3];
    if let Some(piece) = piece_of(state, index) {
        let points = array(piece.points().get());
        for point in 0..node_of(piece).vertex_count().get() as u32 {
            let [x, y, z] = points.nth(point).get();
            low = [x.min(low[0]), y.min(low[1]), z.min(low[2])];
            high = [x.max(high[0]), y.max(high[1]), z.max(high[2])];
        }
    }
    add(high, low).map(|sum| sum / 2)
}

// ---------------------------------------------------------------- posing

/// Poses a model afresh by the angles of its unit.
pub fn pose_unit(unit: Unit, state: ModelState, trig: &mut TrigCache) {
    state.angles().set(unit.angles().get());
    if let Some(root) = follow(state.root().get()) {
        root.modified().set(0);
    }
    pose_model(state, trig);
    state.anim_dirty().set(0);
}

/// The update rule: poses the model of a unit that has turned, or whose pieces have moved.
pub fn update(unit: Unit, trig: &mut TrigCache) {
    let Some(state) = follow(unit.state().get()) else {
        return;
    };
    let (now, posed) = (unit.angles().get(), state.angles().get());
    let far = |axis: usize| !(-7..=7).contains(&(now[axis].wrapping_sub(posed[axis]) as i16));
    if far(0) || far(1) || far(2) {
        state.angles().set(now);
        state.anim_dirty().set(1);
        let Some(root) = follow(state.root().get()) else {
            return;
        };
        mark_modified(state, root);
    }
    if state.anim_dirty().get() != 0 {
        pose_model(state, trig);
        state.anim_dirty().set(0);
    }
}

// ---------------------------------------------------------------- building

/// The nodes of a chain of siblings and what hangs from them.
fn node_count(first: LoadRef<ModelNode>) -> u32 {
    let mut count = 0;
    let mut next = follow_node(first);
    while let Some(node) = next {
        let child = node.child().get();
        // Not a call for each leaf, which would cost fuel.
        count += 1 + if child.is_null() { 0 } else { node_count(child) };
        next = follow_node(node.sibling().get());
    }
    count
}

/// The bytes of the state of a model.
pub fn state_size(model: ModelNode) -> u32 {
    ModelState::size_of(node_count(LoadRef::to(model)))
}

/// Adds a chain of siblings and what hangs from them to the pieces, and returns the piece of the first.
fn add_pieces(state: ModelState, first: LoadRef<ModelNode>, parent: BlockRef<ModelPiece>) -> BlockRef<ModelPiece> {
    const TRIANGLE: i32 = 3;
    let mut head = BlockRef::new(0);
    let mut previous: Option<ModelPiece> = None;
    let mut next = follow_node(first);
    while let Some(node) = next {
        let index = state.count().get();
        state.count().set(index + 1);
        let piece = state.piece(index);
        piece.node().set(LoadRef::to(node));
        piece.modified().set(0);
        let visible = if node.vertex_count().get() >= TRIANGLE { flag::VISIBLE } else { 0 };
        piece.flags().set(visible | flag::COLORED | flag::LIT);
        piece.points().set(new_points(node));
        piece.parent().set(parent);
        match previous {
            Some(previous) => previous.sibling().set(reference(piece)),
            None => head = reference(piece),
        }
        let child = node.child().get();
        if !child.is_null() {
            piece.child().set(add_pieces(state, child, reference(piece)));
        }
        previous = Some(piece);
        next = follow_node(node.sibling().get());
    }
    head
}

/// A copy of a node's vertices in the block.
fn new_points(node: ModelNode) -> BlockArray<Vec3> {
    let size = (node.vertex_count().get() as u32).wrapping_mul(size_of::<Vec3>() as u32);
    let points = alloc_tagged(c"Point List", size);
    // SAFETY: the points are allocated for as many vertices as the node has.
    unsafe { copy_bytes(points, node.vertices().get().addr(), size) };
    BlockArray::new(offset_of(points))
}

/// Builds the state of a model over whatever the bytes at `state` hold.
///
/// # Safety
/// `state` is the address of `size` bytes in the block, those of `state_size`.
unsafe fn build_at(state: u32, size: u32, model: ModelNode) -> ModelState {
    core::ptr::write_bytes(state as usize as *mut u8, 0, size as usize);
    let state = ModelState::at(state);
    state.root().set(add_pieces(state, LoadRef::to(model), BlockRef::new(0)));
    state.anim_dirty().set(1);
    state
}

pub fn create(model: ModelNode) -> ModelState {
    let size = state_size(model);
    // SAFETY: the bytes are allocated for the state.
    unsafe { build_at(alloc_tagged(c"Object State", size), size, model) }
}

/// Builds the state of a model in the place of another that its owner has room for.
pub fn rebuild(state: ModelState, model: ModelNode) {
    // SAFETY: the owner sized the state's room by `ObjectStateSize`.
    unsafe { build_at(state.addr(), state_size(model), model) };
}

pub fn free_state(state: ModelState) {
    for index in 0..state.count().get() {
        let points = state.piece(index).points().get();
        if !points.is_null() {
            // SAFETY: the piece's points were allocated for it, and end with it.
            unsafe { free(array(points).nth(0).addr()) };
        }
    }
    // SAFETY: the state was allocated as one, and its owner gives it up.
    unsafe { free(state.addr()) };
}

/// The state of a unit's model, its pieces in the order of the type's script.
pub fn create_for_unit(model: ModelNode, unit_type: UnitDef, owner: BlockRef<Unit>) -> ModelState {
    let state = create(model);
    state.owner().set(owner);
    let count = state.count().get();
    if let Some(data) = ScriptData::new(unit_type.script_data().get()) {
        order_pieces(state, count, data);
    }
    for index in 0..count {
        let piece = state.piece(index);
        let node = node_of(piece);
        piece.sibling().set(piece_with(state, count, node.sibling().get()));
        piece.child().set(piece_with(state, count, node.child().get()));
        piece.parent().set(piece_with(state, count, parent_node(state, count, node)));
    }
    state.root().set(piece_with(state, count, LoadRef::to(model)));
    state
}

/// Swaps the pieces about, so that each script piece's number is that of the model piece of its name.
fn order_pieces(state: ModelState, count: i32, data: ScriptData) {
    for index in 0..data.piece_count().get() {
        let name = data.piece_name(index);
        // SAFETY: a node's name is NUL-terminated bytes.
        let named = |other: &i32| unsafe { Name::at(node_of(state.piece(*other)).name().get()) }.is_but_for_case(name);
        if let Some(other) = (index..count).find(named).filter(|other| *other != index) {
            let (a, b) = (state.piece(index).whole(), state.piece(other).whole());
            let bytes = a.get();
            a.set(b.get());
            b.set(bytes);
        }
    }
}

/// The piece whose node is `node`, or null.
fn piece_with(state: ModelState, count: i32, node: LoadRef<ModelNode>) -> BlockRef<ModelPiece> {
    if node.is_null() {
        return BlockRef::new(0);
    }
    let piece = (0..count).map(|index| state.piece(index)).find(|piece| piece.node().get().addr() == node.addr());
    piece.map_or(BlockRef::new(0), reference)
}

/// The node that has `node` as a child, or as a sibling of one.
fn parent_node(state: ModelState, count: i32, node: ModelNode) -> LoadRef<ModelNode> {
    for index in 0..count {
        let parent = state.piece(index).node().get();
        let mut child = node_of(state.piece(index)).child().get();
        while let Some(other) = follow_node(child) {
            if other.addr() == node.addr() {
                return parent;
            }
            child = other.sibling().get();
        }
    }
    LoadRef::NULL
}
