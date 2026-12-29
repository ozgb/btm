//! The pose and its maths against their plain forms: the series of each whole angle, the kit's turn, and the pose rule as
//! specs/scripts.md, section 4, states it, step by step.
use crate::block::{add, array, copy_bytes, follow, reference, Vec3};
use crate::math::{series, to_x87, trig, turn, turn_exact, Trig, TrigCache};
use crate::memory::{Memory, BLOCK, START};
use crate::pose::{node_of, pose_model};
use btm_abi::{Array, BlockArray, LoadRef, ModelNode, ModelPiece, ModelState, Record};

/// Numbers that repeat from run to run (xorshift).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u32) -> u32 {
        ((self.next() >> 32) % n as u64) as u32
    }
    /// A signed number of any size up to 32 bits, sizes evenly likely.
    fn any_size(&mut self) -> i32 {
        (self.next() as i32) >> self.below(32)
    }
}

#[test]
fn every_angle_has_the_sine_and_cosine_of_its_series() {
    for angle in 1..=u16::MAX {
        let t = angle as i16 as i32;
        let [s, c] = series(t.abs());
        let got = trig(angle);
        let want = (to_x87(s.unsigned_abs(), (s < 0) != (t < 0)), to_x87(c.unsigned_abs(), c < 0));
        assert_eq!(((got.sm, got.se), (got.cm, got.ce)), want, "angle {angle}");
    }
}

#[test]
fn a_turn_in_fixed_point_is_the_exact_turn() {
    let mut r = Rng(88172645463325252);
    let same = |t: &Trig, x: i32, z: i32| assert_eq!(turn(t, x, z), turn_exact(t, x, z), "angle {}, ({x}, {z})", t.angle);
    let edge = 1 << 26;
    for angle in 1..=u16::MAX {
        let t = trig(angle);
        for (x, z) in [(edge, edge), (-edge, -edge), (edge - 1, -edge), (-edge - 1, 0), (i32::MIN, i32::MAX), (i32::MIN, i32::MIN), (65536, 0), (0, -65536), (1, 1)] {
            same(&t, x, z);
        }
        for _ in 0..60 {
            let (x, z) = (r.any_size(), r.any_size());
            same(&t, x, z);
            same(&t, x, x);
            same(&t, x & !0xffff, z & !0xffff);
        }
    }
}

const STATE: u32 = START + 0x1000;
const NODES: u32 = START + 0x4000;
const POINTS: u32 = START + 0x10000;

fn state() -> ModelState {
    // SAFETY: the state lies in the memory.
    unsafe { ModelState::at(STATE) }
}

fn pieces() -> impl Iterator<Item = ModelPiece> {
    (0..state().count().get()).map(|index| state().piece(index))
}

fn vertices(piece: ModelPiece) -> Array<Vec3> {
    // SAFETY: a node's vertices lie in the memory.
    unsafe { Array::at(node_of(piece).vertices().get().addr()) }
}

fn vertex_count(piece: ModelPiece) -> u32 {
    node_of(piece).vertex_count().get() as u32
}

/// The first piece in order whose child chain holds `piece`.
fn parent(piece: ModelPiece) -> Option<ModelPiece> {
    pieces().find(|parent| {
        let children = std::iter::successors(follow(parent.child().get()), |child| follow(child.sibling().get()));
        children.into_iter().any(|child| child.addr() == piece.addr())
    })
}

/// `piece`, its parent, and so on up.
fn line(piece: ModelPiece) -> Vec<ModelPiece> {
    std::iter::successors(Some(piece), |piece| parent(*piece)).collect()
}

/// The pose rule: every piece restored first, then every piece under the root turned once by itself and by each ancestor.
fn plain_pose() {
    let root = follow(state().root().get()).unwrap();
    let restored: Vec<ModelPiece> = pieces().filter(|piece| line(*piece).iter().any(|piece| piece.modified().get() == 0)).collect();
    for piece in restored {
        let points = array(piece.points().get()).nth(0).addr();
        // SAFETY: a piece has a point for each vertex of its node.
        unsafe { copy_bytes(points, vertices(piece).nth(0).addr(), 12 * vertex_count(piece)) };
        piece.offset().set([0; 3]);
        piece.modified().set(0);
    }
    for piece in pieces() {
        let line = line(piece);
        if piece.modified().get() != 0 || line[line.len() - 1].addr() != root.addr() {
            continue;
        }
        let mut points: Vec<_> = (0..vertex_count(piece)).map(|point| array(piece.points().get()).nth(point)).collect();
        points.push(piece.offset());
        for by in line {
            let own = if by.addr() == root.addr() { state().angles().get() } else { [0; 3] };
            let [pitch, heading, bank] = by.rotation().get();
            let turn = |angle: u16, x: i32, z: i32| if angle == 0 { (x, z) } else { turn_exact(&trig(angle), x, z) };
            for point in &points {
                let [x, y, z] = point.get();
                let (x, y) = turn(bank.wrapping_add(own[0]), x, y);
                let (y, z) = turn(pitch.wrapping_add(own[2]), y, z);
                let (x, z) = turn(heading.wrapping_add(own[1]), x, z);
                point.set(add([x, y, z], add(by.translation().get(), node_of(by).origin().get())));
            }
        }
    }
}

/// A model of `n` pieces in a random tree (some beside the root at the top), its points and offsets left from another pose.
fn model(r: &mut Rng, n: u32) {
    state().count().set(n as i32);
    state().root().set(reference(state().piece(0)));
    let angle = |r: &mut Rng| if r.below(2) == 0 { 0 } else { r.next() as u16 };
    let vector = |r: &mut Rng, shift: u32| -> Vec3 { std::array::from_fn(|_| r.any_size() >> shift) };
    state().angles().set(std::array::from_fn(|_| angle(r)));
    let whole = r.below(2) == 0;
    let mut at = POINTS;
    for i in 0..n {
        let piece = state().piece(i as i32);
        // SAFETY: the nodes lie in the memory.
        let node = unsafe { ModelNode::at(NODES + 64 * i) };
        let count = r.below(9);
        piece.node().set(LoadRef::to(node));
        node.vertex_count().set(count as i32);
        node.vertices().set(LoadRef::new(at));
        piece.points().set(BlockArray::new(at + 12 * count - BLOCK));
        for point in 0..2 * count {
            // SAFETY: the vertices and the points lie in the memory.
            unsafe { Array::<Vec3>::at(at) }.nth(point).set(vector(r, 6));
        }
        at += 24 * count;
        piece.translation().set(vector(r, 8));
        node.origin().set(vector(r, 8));
        piece.offset().set(std::array::from_fn(|_| r.next() as i32));
        piece.rotation().set(std::array::from_fn(|_| if r.below(3) == 0 { angle(r) } else { 0 }));
        piece.modified().set(if (i == 0 && whole) || r.below(4) == 0 { 0 } else { 1 });
        // the new piece goes to the head of a chain: an earlier piece's children, or the root's siblings
        let link = match i {
            0 => continue,
            _ if r.below(12) == 0 => state().piece(0).sibling(),
            _ => state().piece(r.below(i) as i32).child(),
        };
        piece.sibling().set(link.get());
        link.set(reference(piece));
    }
}

#[test]
fn a_pose_leaves_the_memory_of_the_plain_rule() {
    let mut r = Rng(1);
    for round in 0..3000 {
        // past 64 pieces the parents are searched, not looked up
        let n = if round % 100 == 0 { 60 + r.below(10) } else { r.below(24) };
        let mut memory = Memory::new();
        model(&mut r, n);
        let before = memory.bytes().to_vec();
        plain_pose();
        let plain = memory.bytes().to_vec();
        memory.bytes().copy_from_slice(&before);
        pose_model(state(), &mut TrigCache::default());
        let first = memory.bytes().iter().zip(&plain).position(|(a, b)| a != b);
        assert_eq!(first, None, "round {round}, {n} pieces: the first byte that differs");
    }
}
