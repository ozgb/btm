//! The model files (`specs/units.md`, "The model"): their offsets are made addresses, once the whole file is known to be good.
use btm_abi::{Face, Field, ModelNode, Record, Table, Vertex, VertexIndex};

/// The bytes of a file that are made addresses. None may be made one twice.
pub struct Models {
    claims: [(u32, u32); 512],
    count: usize,
}

/// A file whose offsets are still offsets.
#[derive(Clone, Copy)]
struct ModelFile {
    addr: u32,
    len: u32,
}

impl ModelFile {
    /// The address of `count` records at an offset, when the file has them all.
    fn records<R: Record>(self, offset: u32, count: i32) -> Option<u32> {
        let count = u32::try_from(count).ok()?;
        (offset as u64 + count as u64 * R::SIZE as u64 <= self.len as u64).then(|| self.addr + offset)
    }

    /// `count` records at an offset, when the file has them all.
    fn table<R: Record>(self, offset: u32, count: i32) -> Option<Table<R>> {
        // SAFETY: the records are in the file.
        self.records::<R>(offset, count).map(|first| unsafe { Table::at(first) })
    }

    /// Makes an offset the address.
    fn relocate(self, field: Field<u32>) {
        field.update(|offset| self.addr.wrapping_add(offset));
    }

    /// Makes an offset the address, but for 0, which is none.
    fn relocate_if_any(self, field: Field<u32>) {
        if field.get() != 0 {
            self.relocate(field);
        }
    }
}

impl Models {
    pub const fn new() -> Self {
        Models { claims: [(0, 0); 512], count: 0 }
    }

    /// The model of a file, or `None` for a damaged one.
    pub fn load(&mut self, file: &'static mut [u8]) -> Option<ModelNode> {
        let file = ModelFile { addr: file.as_mut_ptr() as usize as u32, len: file.len() as u32 };
        self.count = 0;
        self.check(file, 0, 0, &mut (file.len / ModelNode::SIZE + 1))?;
        // SAFETY: the check found the node in the file.
        let model = unsafe { ModelNode::at(file.addr) };
        set_up(file, model);
        Some(model)
    }

    /// Takes the `size` bytes at an offset, unless some of them are taken.
    fn claim(&mut self, start: u32, size: u32) -> Option<()> {
        let end = start + size;
        if self.claims[..self.count].iter().any(|&(other, other_end)| start < other_end && other < end) {
            return None;
        }
        *self.claims.get_mut(self.count)? = (start, end);
        self.count += 1;
        Some(())
    }

    /// Checks that a node, its siblings and their children keep to the file. `left` is how many nodes there can be yet.
    fn check(&mut self, file: ModelFile, offset: u32, depth: u32, left: &mut u32) -> Option<()> {
        /// The stack has no room for more.
        const DEEPEST: u32 = 16;
        const NONE: i32 = -1;
        if depth > DEEPEST {
            return None;
        }
        let mut offset = offset;
        loop {
            *left = left.checked_sub(1)?;
            let node = file.table::<ModelNode>(offset, 1)?.nth(0);
            self.claim(offset, ModelNode::SIZE)?;
            let (vertex_count, face_count, first) = (node.vertex_count().get(), node.face_count().get(), node.first_face().get());
            let faces_offset = node.faces().bits().get();
            file.records::<Vertex>(node.vertices().bits().get(), vertex_count)?;
            let faces = file.table::<Face>(faces_offset, face_count)?;
            if face_count > 0 {
                if first != NONE && !(0..face_count).contains(&first) {
                    return None;
                }
                self.claim(faces_offset, Face::SIZE * face_count as u32)?;
            }
            for face in (0..face_count as u32).map(|index| faces.nth(index)) {
                check_face(file, face, vertex_count)?;
            }
            let (sibling, child) = (node.sibling().bits().get(), node.child().bits().get());
            if child != 0 {
                self.check(file, child, depth + 1, left)?;
            }
            if sibling == 0 {
                return Some(());
            }
            offset = sibling;
        }
    }
}

fn check_face(file: ModelFile, face: Face, vertex_count: i32) -> Option<()> {
    let count = face.vertex_count().get();
    if count <= 0 {
        return Some(());
    }
    let indices = file.table::<VertexIndex>(face.indices().get(), count)?;
    (0..count as u32).all(|index| (indices.nth(index).index().get() as i32) < vertex_count).then_some(())
}

fn node_faces(node: ModelNode) -> Table<Face> {
    // SAFETY: `Models::check` found the node's faces in the file.
    unsafe { Table::at(node.faces().get().addr()) }
}

fn vertices(node: ModelNode) -> impl Iterator<Item = Vertex> {
    // SAFETY: as for the faces.
    let vertices = unsafe { Table::<Vertex>::at(node.vertices().get().addr()) };
    (0..node.vertex_count().get().max(0) as u32).map(move |index| vertices.nth(index))
}

/// Makes the offsets of a node, its siblings and their children addresses, sorts the faces, and mirrors the model.
fn set_up(file: ModelFile, node: ModelNode) {
    let mut node = node;
    loop {
        file.relocate_if_any(node.name());
        file.relocate_if_any(node.active());
        file.relocate(node.vertices().bits());
        file.relocate(node.faces().bits());
        file.relocate_if_any(node.sibling().bits());
        file.relocate_if_any(node.child().bits());
        // Read before the mirroring: in a damaged file the vertices can take the bytes of a node.
        // SAFETY: the check found both in the file.
        let (sibling, child) = unsafe { (node.sibling().get().get(), node.child().get().get()) };
        let faces = node_faces(node);
        for face in (0..node.face_count().get().max(0) as u32).map(|index| faces.nth(index)) {
            file.relocate_if_any(face.unknown_8());
            file.relocate(face.indices());
            file.relocate_if_any(face.texture());
        }
        sort_faces(node);
        for vertex in vertices(node) {
            vertex.x().update(i32::wrapping_neg);
            vertex.z().update(i32::wrapping_neg);
        }
        node.box_x().update(i32::wrapping_neg);
        node.box_z().update(i32::wrapping_neg);
        if let Some(child) = child {
            set_up(file, child);
        }
        let Some(sibling) = sibling else { return };
        node = sibling;
    }
}

fn swap(a: Face, b: Face) {
    let face = a.whole().get();
    a.whole().set(b.whole().get());
    b.whole().set(face);
}

/// Puts the face of the selection box first, and the others in the order of their heights.
fn sort_faces(node: ModelNode) {
    let count = node.face_count().get();
    if count <= 0 {
        return;
    }
    let faces = node_faces(node);
    if let Ok(first) = u32::try_from(node.first_face().get()) {
        swap(faces.nth(0), faces.nth(first));
        node.first_face().set(0);
    }
    loop {
        let mut is_sorted = true;
        for index in 1..count as u32 - 1 {
            let (face, next) = (faces.nth(index), faces.nth(index + 1));
            if face_height(node, face) > face_height(node, next) {
                swap(face, next);
                is_sorted = false;
            }
        }
        if is_sorted {
            return;
        }
    }
}

/// The mean height of a face's vertices.
fn face_height(node: ModelNode, face: Face) -> i32 {
    let count = face.vertex_count().get();
    if count <= 0 {
        return 0;
    }
    // SAFETY: the check found the indices in the file, and each one's vertex.
    let (indices, vertices) =
        unsafe { (Table::<VertexIndex>::at(face.indices().get()), Table::<Vertex>::at(node.vertices().get().addr())) };
    let height = |index: u32| vertices.nth(indices.nth(index).index().get() as u32).y().get();
    (0..count as u32).fold(0, |sum: i32, index| sum.wrapping_add(height(index))) / count
}

/// The height of the highest vertex of a node, its siblings and their children, or 0 when none is above that.
pub fn height(node: ModelNode) -> i32 {
    let mut highest = 0;
    let mut node = node;
    loop {
        let origin = node.origin().item(1).get();
        for vertex in vertices(node) {
            highest = highest.max(vertex.y().get().wrapping_add(origin));
        }
        // SAFETY: `set_up` made both addresses.
        let (sibling, child) = unsafe { (node.sibling().get().get(), node.child().get().get()) };
        if let Some(child) = child {
            highest = highest.max(height(child).wrapping_add(origin));
        }
        let Some(sibling) = sibling else { return highest };
        node = sibling;
    }
}
