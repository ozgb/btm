//! The pose rule (specs/scripts.md, section 4): where each piece's vertices lie, from the pieces' angles and deltas.
use crate::block::{add, array, copy_bytes, follow, g_blockBase, reference, Vec3};
use crate::math::{Rot3, TrigCache};
use btm_abi::{Array, BlockRef, ModelNode, ModelPiece, ModelState, Record};

/// The node of a piece, which every piece has.
#[inline(always)]
pub fn node_of(piece: ModelPiece) -> ModelNode {
    // SAFETY: a piece is made for a node of the engine's.
    unsafe { ModelNode::at(piece.node().get().addr()) }
}

const TABLE: usize = 64;

/// The pieces that others descend from. The pose reads no `parent` field, as the recordings of the pose hold none.
struct Parents {
    state: ModelState,
    count: i32,
    /// By piece: the one it descends from, in a model of at most `TABLE` pieces. A larger one is searched.
    table: [BlockRef<ModelPiece>; TABLE],
}

impl Parents {
    /// One pass over the child chains. A piece descends from the first, in piece order, whose `child` chain (the child and its
    /// siblings) holds it.
    fn of(state: ModelState) -> Self {
        let count = state.count().get();
        let mut parents = Parents { state, count, table: [BlockRef::new(0); TABLE] };
        if count as usize > TABLE {
            return parents;
        }
        for index in 0..count {
            let piece = state.piece(index);
            let mut next = follow(piece.child().get());
            while let Some(child) = next {
                if let Some(parent) = parents.place(child).and_then(|place| parents.table.get_mut(place)) {
                    if parent.is_null() {
                        *parent = reference(piece);
                    }
                }
                next = follow(child.sibling().get());
            }
        }
        parents
    }

    /// The place of a piece in the model.
    #[inline(always)]
    fn place(&self, piece: ModelPiece) -> Option<usize> {
        let place = piece.addr().wrapping_sub(self.state.piece(0).addr()) / ModelPiece::SIZE;
        ((place as i32) < self.count && self.state.piece(place as i32).addr() == piece.addr()).then_some(place as usize)
    }

    #[inline(always)]
    fn parent(&self, piece: ModelPiece) -> Option<ModelPiece> {
        if self.count as usize <= TABLE {
            return self.place(piece).and_then(|place| follow(*self.table.get(place)?));
        }
        self.search(piece)
    }

    #[inline(never)]
    fn search(&self, piece: ModelPiece) -> Option<ModelPiece> {
        for index in 0..self.count {
            let parent = self.state.piece(index);
            let mut next = follow(parent.child().get());
            while let Some(child) = next {
                if child.addr() == piece.addr() {
                    return Some(parent);
                }
                next = follow(child.sibling().get());
            }
        }
        None
    }
}

/// What a piece turns and shifts the points it visits by: bank, heading and pitch, and the delta.
struct Visit {
    turn: [u16; 3],
    shift: Vec3,
}

/// Restores the pieces and applies each piece's own and its ancestors' angles and deltas. The spec restores every piece and
/// then poses them. A piece's points depend on no other piece's, and a restored piece stays so, so each piece is done in
/// one go here: a posed piece turns its object's vertices, not a copy of them. The visits that turn nothing only shift,
/// and are added up (the additions wrap, so their order doesn't matter) into the pass of a visit that turns.
pub fn pose_model(state: ModelState, trig: &mut TrigCache) {
    let parents = Parents::of(state);
    let root = g_blockBase.get().wrapping_add(state.root().get().offset());
    let visit = |piece: ModelPiece| {
        let up = parents.parent(piece);
        let [pitch, heading, bank] = piece.rotation().get();
        let mut turn = [bank, heading, pitch];
        if up.is_none() && piece.addr() == root {
            let own = state.angles().get();
            turn = [bank.wrapping_add(own[0]), heading.wrapping_add(own[1]), pitch.wrapping_add(own[2])];
        }
        (up, Visit { turn, shift: add(piece.translation().get(), node_of(piece).origin().get()) })
    };
    for index in 0..parents.count {
        let piece = state.piece(index);
        // restored when it or an ancestor has `modified` 0
        let mut top = piece;
        let mut restore = false;
        loop {
            restore |= top.modified().get() == 0;
            match parents.parent(top) {
                Some(up) => top = up,
                None => break,
            }
        }
        if !restore {
            continue;
        }
        piece.modified().set(0);
        let node = node_of(piece);
        let count = node.vertex_count().get() as u32;
        let points = array(piece.points().get());
        // SAFETY: the node has `count` vertices, three words each.
        let vertices = unsafe { Array::<Vec3>::at(node.vertices().get().addr()) };
        if top.addr() != root {
            // a top-level piece that isn't the root, or one below it: not posed
            let size = count.wrapping_mul(size_of::<Vec3>() as u32);
            // SAFETY: the piece has a point for each vertex.
            unsafe { copy_bytes(points.nth(0).addr(), vertices.nth(0).addr(), size) };
            piece.offset().set([0; 3]);
            continue;
        }
        let mut from = vertices;
        let mut offset = [0; 3];
        let (mut up, mut at) = visit(piece);
        let mut before = [0; 3];
        while at.turn == [0; 3] {
            let Some(above) = up else { break };
            before = add(before, at.shift);
            (up, at) = visit(above);
        }
        loop {
            let rot = Rot3::new(trig, at.turn[0], at.turn[1], at.turn[2]);
            let mut after = at.shift;
            let mut next = None;
            while let Some(piece) = up {
                let (above, v) = visit(piece);
                up = above;
                if v.turn != [0; 3] {
                    next = Some(v);
                    break;
                }
                after = add(after, v.shift);
            }
            let turned = |place: Vec3| add(rot.apply(add(place, before)), after);
            for point in 0..count {
                points.nth(point).set(turned(from.nth(point).get()));
            }
            offset = turned(offset);
            from = points;
            before = [0; 3];
            match next {
                Some(v) => at = v,
                None => break,
            }
        }
        piece.offset().set(offset);
    }
}
