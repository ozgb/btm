//! A model in the load region, in the layout that the scripts services read (`specs/features.md`, "A loaded model").
use super::{fatal, LoadedFile};
use crate::import::load_slice;
use btm_abi::{Face, Field, ModelNode, Record, Table, Vertex, VertexIndex};
use core::ffi::CStr;

/// What a node with addresses refers to.
#[derive(Clone, Copy)]
struct Parts {
    faces: Table<Face>,
    face_count: i32,
    vertices: Table<Vertex>,
}

/// The file is not a model.
struct Malformed;

/// Loads a file, or ends the game.
pub fn load(path: &CStr) -> ModelNode {
    let Some(file) = LoadedFile::read(path) else { fatal(b"missing model ", path.to_bytes()) };
    match build(file) {
        Ok(root) => root,
        Err(Malformed) => fatal(b"malformed model ", path.to_bytes()),
    }
}

fn build(file: LoadedFile) -> Result<ModelNode, Malformed> {
    // Each node is treated once, so that a file whose nodes go round in a circle ends too.
    let most = file.size / ModelNode::SIZE;
    let waiting = load_slice::<u32>(most as usize + 2);
    waiting[0] = file.base;
    let mut count = 1;
    let mut seen = 0;
    while count > 0 {
        count -= 1;
        let addr = waiting[count];
        seen += 1;
        if seen > most || !file.holds_at(addr, ModelNode::SIZE) {
            return Err(Malformed);
        }
        // SAFETY: the file holds the node.
        let node = unsafe { ModelNode::at(addr) };
        check(file, node)?;
        let parts = locate(file, node);
        order_faces(file, node, parts)?;
        mirror(node, parts.vertices);
        for next in [node.sibling().get(), node.child().get()] {
            if !next.is_null() {
                waiting[count] = next.addr();
                count += 1;
            }
        }
    }
    // SAFETY: the loop found the first node in the file.
    Ok(unsafe { file.start() })
}

/// Whether the file holds the node's faces, their indices and its vertices, all still offsets.
fn check(file: LoadedFile, node: ModelNode) -> Result<(), Malformed> {
    let holds = |offset, count: u32, size: u32| count <= file.size / size && file.holds(offset, size * count);
    let faces = node.face_count().get() as u32;
    if !holds(node.faces().get().addr(), faces, Face::SIZE) || !holds(node.vertices().get().addr(), node.vertex_count().get() as u32, Vertex::SIZE) {
        return Err(Malformed);
    }
    // SAFETY: the file holds the faces.
    let table = unsafe { Table::<Face>::at(file.base.wrapping_add(node.faces().get().addr())) };
    for index in 0..faces {
        let face = table.nth(index);
        if !holds(face.indices().get(), face.vertex_count().get() as u32, 2) {
            return Err(Malformed);
        }
    }
    Ok(())
}

/// Makes the offsets of a node and of its faces addresses.
fn locate(file: LoadedFile, node: ModelNode) -> Parts {
    let add_base = |offset: Field<u32>| offset.set(offset.get().wrapping_add(file.base));
    let add_base_unless_null = |offset: Field<u32>| {
        if offset.get() != 0 {
            add_base(offset);
        }
    };
    add_base_unless_null(node.name());
    add_base_unless_null(node.active());
    add_base(node.vertices().bits());
    add_base(node.faces().bits());
    add_base_unless_null(node.sibling().bits());
    add_base_unless_null(node.child().bits());
    // SAFETY: `check` found the faces and the vertices in the file.
    let (faces, vertices) = unsafe { (Table::at(node.faces().get().addr()), Table::at(node.vertices().get().addr())) };
    let parts = Parts { faces, face_count: node.face_count().get(), vertices };
    for index in 0..parts.face_count {
        let face = parts.faces.nth(index as u32);
        add_base_unless_null(face.unknown_8());
        add_base(face.indices());
        add_base_unless_null(face.texture());
    }
    parts
}

/// Puts the face of the selection box first, and the others after it from the lowest to the highest.
fn order_faces(file: LoadedFile, node: ModelNode, parts: Parts) -> Result<(), Malformed> {
    let Parts { faces, face_count: count, vertices } = parts;
    let first = node.first_face().get();
    if first != -1 && count > 0 {
        if (1..count).contains(&first) {
            let (front, chosen) = (faces.nth(0).whole(), faces.nth(first as u32).whole());
            let face = chosen.get();
            chosen.set(front.get());
            front.set(face);
        }
        node.first_face().set(0);
    }
    if count <= 2 {
        return Ok(());
    }
    let heights = load_slice::<i32>(count as usize);
    for (index, height) in heights.iter_mut().enumerate().skip(1) {
        *height = face_height(file, faces.nth(index as u32), vertices).ok_or(Malformed)?;
    }
    for index in 2..heights.len() {
        let height = heights[index];
        let face = faces.nth(index as u32).whole().get();
        let mut place = index;
        while place > 1 && heights[place - 1] > height {
            heights[place] = heights[place - 1];
            faces.nth(place as u32).whole().set(faces.nth(place as u32 - 1).whole().get());
            place -= 1;
        }
        heights[place] = height;
        faces.nth(place as u32).whole().set(face);
    }
    Ok(())
}

/// The mean height of a face's vertices. `None` when one of them is not in the file.
fn face_height(file: LoadedFile, face: Face, vertices: Table<Vertex>) -> Option<i32> {
    let count = face.vertex_count().get();
    // SAFETY: `check` found the indices in the file.
    let indices = unsafe { Table::<VertexIndex>::at(face.indices().get()) };
    let mut sum = 0i32;
    for index in 0..count {
        let height = vertices.nth(indices.nth(index as u32).index().get() as u32).y();
        if !file.holds_at(height.addr(), 4) {
            return None;
        }
        sum = sum.wrapping_add(height.get());
    }
    Some(sum.checked_div(count).unwrap_or(0))
}

/// Turns the node round: the files have x and z the other way.
fn mirror(node: ModelNode, vertices: Table<Vertex>) {
    let negate = |value: Field<i32>| value.set(value.get().wrapping_neg());
    for index in 0..node.vertex_count().get() {
        let vertex = vertices.nth(index as u32);
        negate(vertex.x());
        negate(vertex.z());
    }
    negate(node.box_x());
    negate(node.box_z());
}
