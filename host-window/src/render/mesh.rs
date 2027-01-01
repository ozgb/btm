//! The models as vertices for the graphics adapter, and the lists a frame's models are drawn from.

use std::collections::HashMap;
use std::ops::Range;

use btm_raster::formats::Model;
use btm_raster::model::{MItem, K_TURN};
use btm_raster::raster::{Renderer, COLOURS};

use super::atlas::Atlas;
use super::bytes::Bytes;
use super::models::Moved;

pub const FLAT: u32 = 0x8000_0000;
pub const NONE: u32 = u32::MAX;

/// The bytes of a vertex: position, texture place, piece, texture, light and face, and the face's normal.
pub const VERTEX: u64 = 48;

pub struct Mesh {
    /// The indices of each piece's faces, and of their edges.
    pub faces: Vec<Range<u32>>,
    pub all_faces: Range<u32>,
    pub all_edges: Range<u32>,
    /// Per piece: its first vertex among the model's, and its number of faces.
    pub first_vertex: Vec<u32>,
    pub face_count: Vec<u32>,
    /// Per piece: the first one of its name, which a field of that name is of.
    first_named: Vec<usize>,
    /// How high it reaches above its place while its pieces are as the file has them.
    pub top: f32,
}

struct Moving {
    texref: usize,
    file: String,
    entry: usize,
}

/// Every model met so far, in one vertex and one index buffer, with the textures of their faces.
#[derive(Default)]
pub struct Meshes {
    pub by_name: HashMap<String, Option<std::rc::Rc<Mesh>>>,
    pub vertices: Bytes,
    pub indices: Bytes,
    /// The buffers grew since they were last sent.
    pub changed: bool,
    pub rects: Bytes,
    /// Per texture: first rectangle, frames, kind, and the frame now or the first rectangle for the replaced colours.
    pub texrefs: Vec<[u32; 4]>,
    textures: HashMap<String, u32>,
    moving: Vec<Moving>,
    /// The textures with a frame a player's colour, and which colours' replaced frames are sent.
    players: Vec<(Moving, [bool; COLOURS])>,
}

impl Meshes {
    /// Sends the frames for the replaced colours that are missing. They stay sent, as they don't depend on the new colour.
    pub fn replace(&mut self, r: &mut Renderer, add: &mut dyn FnMut(&btm_raster::formats::Picture) -> Option<super::atlas::Slot>) {
        for (t, sent) in &mut self.players {
            for (c, sent) in sent.iter_mut().enumerate() {
                if *sent || !r.replaces(c as i32) {
                    continue;
                }
                *sent = true;
                let slot = r.replaced_frame(&t.file, t.entry, c, false).and_then(|p| add(&p));
                let Some(s) = slot else { continue };
                let now = &mut self.texrefs[t.texref][3];
                if *now == 0 {
                    *now = (self.rects.len() / 16) as u32;
                    self.rects.u32s(&[0; 4 * COLOURS]);
                }
                self.rects.put(*now as usize * 16 + c * 16, &[s.x | s.y << 16, s.page, s.w, s.h]);
            }
        }
    }

    fn texture(&mut self, r: &mut Renderer, name: &str, add: &mut dyn FnMut(&btm_raster::formats::Picture) -> Option<super::atlas::Slot>) -> u32 {
        let key = name.to_ascii_lowercase();
        if let Some(t) = self.textures.get(&key) {
            return *t;
        }
        let Some((file, entry, gaf)) = r.tex_name(name).map(|t| (t.file.to_string(), t.entry, t.gaf.clone())) else {
            // a face whose texture no file has is drawn in this colour
            self.textures.insert(key, FLAT | 209);
            return FLAT | 209;
        };
        let (entry_name, count) = gaf.map(|g| (g.entries[entry].name.clone(), g.entries[entry].frames.len())).unwrap_or_default();
        let first = self.rects.len() / 16;
        for i in 0..count {
            let slot = r.gaf_frame(&file, &entry_name, i, None).and_then(|p| add(&p));
            match slot {
                Some(s) => self.rects.u32s(&[s.x | s.y << 16, s.page, s.w, s.h]),
                None => self.rects.u32s(&[0; 4]),
            }
        }
        let kind = match count {
            0 | 1 => 0,
            10 if file.ends_with("/logos.gaf") => 1,
            _ => 2,
        };
        let id = self.texrefs.len();
        self.texrefs.push([first as u32, count as u32, kind, 0]);
        if kind == 2 {
            self.moving.push(Moving { texref: id, file, entry });
        } else if kind == 1 {
            self.players.push((Moving { texref: id, file, entry }, [false; COLOURS]));
            self.replace(r, add);
        }
        self.textures.insert(key, id as u32);
        id as u32
    }

    /// The animated textures' frames at the renderer's clock.
    pub fn animate(&mut self, r: &mut Renderer) {
        for m in &self.moving {
            self.texrefs[m.texref][3] = r.anim_frame(&m.file, m.entry).map_or(NONE, |f| f as u32);
        }
    }

    pub fn get(&mut self, r: &mut Renderer, name: &str, model: &Model, atlas: &mut Atlas, device: &wgpu::Device, queue: &wgpu::Queue) -> Option<std::rc::Rc<Mesh>> {
        if let Some(m) = self.by_name.get(name) {
            return m.clone();
        }
        let mesh = self.build(r, model, &mut |p| atlas.add(device, queue, p));
        let mesh = Some(std::rc::Rc::new(mesh));
        self.by_name.insert(name.to_string(), mesh.clone());
        mesh
    }

    fn build(&mut self, r: &mut Renderer, model: &Model, add: &mut dyn FnMut(&btm_raster::formats::Picture) -> Option<super::atlas::Slot>) -> Mesh {
        let start = (self.indices.len() / 4) as u32;
        let mut edges: Vec<u32> = Vec::new();
        let (mut faces, mut first_vertex, mut face_count) = (Vec::new(), Vec::new(), Vec::new());
        let mut light = 0;
        let (mut high, mut top): (Vec<i32>, i32) = (Vec::new(), 0);
        for (pi, piece) in model.pieces.iter().enumerate() {
            // where `place_pieces` has it with nothing moved
            high.push(match piece.parent {
                None if pi != 0 => 0,
                None => piece.offset[1],
                Some(p) => high[p].wrapping_add(piece.offset[1]),
            });
            top = piece.verts.iter().fold(top, |top, v| top.max(high[pi].wrapping_add(v[1])));
            let from = (self.indices.len() / 4) as u32;
            first_vertex.push(light);
            let skip = (piece.selection != -1) as usize;
            let mut face = 0;
            for prim in piece.prims.iter().skip(skip) {
                let n = prim.idx.len();
                let texture = match &prim.tex {
                    None => FLAT | (prim.colour as u8 as u32),
                    Some(t) => self.texture(r, t, add),
                };
                if n < 3 || (texture & FLAT == 0 && n != 4) || prim.idx.iter().any(|&i| i as usize >= piece.verts.len()) {
                    continue;
                }
                let at = |k: usize| piece.verts[prim.idx[k % n] as usize].map(|c| c as f32 / 65536.0);
                let mut normal = [0.0; 3];
                for k in 0..n {
                    let (p, q) = (at(k), at(k + 1));
                    for (c, sum) in normal.iter_mut().enumerate() {
                        let (u, w) = ((c + 1) % 3, (c + 2) % 3);
                        *sum += p[u] * q[w] - p[w] * q[u];
                    }
                }
                let base = (self.vertices.len() as u64 / VERTEX) as u32;
                for (k, &i) in prim.idx.iter().enumerate() {
                    let uv = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]][k & 3];
                    self.vertices.f32s(&at(k));
                    self.vertices.f32s(&uv);
                    self.vertices.u32s(&[pi as u32, texture, light + i as u32, face]);
                    self.vertices.f32s(&normal);
                }
                for k in 1..n as u32 - 1 {
                    self.indices.u32s(&[base, base + k, base + k + 1]);
                }
                for k in 0..n as u32 {
                    edges.extend([base + k, base + (k + 1) % n as u32]);
                }
                face += 1;
            }
            faces.push(from..(self.indices.len() / 4) as u32);
            face_count.push(face);
            light += piece.verts.len() as u32;
        }
        let end = (self.indices.len() / 4) as u32;
        self.indices.u32s(&edges);
        self.changed = true;
        let first_named = model.pieces.iter().enumerate().map(|(i, p)| model.find(&p.name).unwrap_or(i)).collect();
        Mesh { faces, all_faces: start..end, all_edges: end..(self.indices.len() / 4) as u32, first_vertex, face_count, first_named, top: top as f32 / 65536.0 }
    }
}

/// Rows of a turn and a move.
#[derive(Clone, Copy)]
pub struct Place(pub [[f32; 4]; 3]);

impl Place {
    pub const HERE: Place = Place([[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]]);

    /// The turn of `btm_raster::model::rot`, then a move (16.16).
    pub fn new(a: [i32; 3], by: [f64; 3]) -> Place {
        let mut m = Place::HERE;
        // each step turns two of the coordinates
        for (angle, u, w) in [(a[0], 0, 1), (a[2], 1, 2), (a[1], 0, 2)] {
            // most pieces are not turned
            if angle as i16 == 0 {
                continue;
            }
            let (s, c) = (angle as i16 as f64 * K_TURN).sin_cos();
            let (s, c) = (s as f32, c as f32);
            let (ru, rw) = (m.0[u], m.0[w]);
            for k in 0..4 {
                m.0[u][k] = ru[k] * c - rw[k] * s;
                m.0[w][k] = ru[k] * s + rw[k] * c;
            }
        }
        for (row, b) in m.0.iter_mut().zip(by) {
            row[3] += (b / 65536.0) as f32;
        }
        m
    }

    /// A point (16.16) where this takes it.
    pub fn turned(&self, v: [i32; 3]) -> [i32; 3] {
        self.0.map(|r| ((0..3).map(|k| (r[k] * v[k] as f32) as f64).sum::<f64>() + r[3] as f64 * 65536.0) as i32)
    }

    /// This place inside `outer`.
    pub fn within(&self, outer: &Place) -> Place {
        let mut m = [[0.0; 4]; 3];
        for (row, o) in m.iter_mut().zip(&outer.0) {
            for (k, cell) in row.iter_mut().enumerate() {
                *cell = (0..3).map(|j| o[j] * self.0[j][k]).sum::<f32>() + if k == 3 { o[3] } else { 0.0 };
            }
        }
        Place(m)
    }
}

/// The lists of `place_pieces`, kept from one model to the next.
#[derive(Default)]
pub struct Placing {
    /// Per piece of the model: which field of the item is its.
    field: Vec<Option<usize>>,
    /// The pieces in the order of the fields.
    drawn: Vec<usize>,
    /// Per piece: the number of faces drawn before its own.
    first: Vec<u32>,
    places: Vec<Place>,
}

impl Mesh {
    /// The piece that a field of this name is of, `model.find`'s. The fields are nearly always in the order of the pieces, one way or the
    /// other, so it is looked for beside the one before it first.
    fn piece(&self, model: &Model, name: &str, before: Option<usize>) -> Option<usize> {
        let beside = before.map_or([0, model.pieces.len().wrapping_sub(1)], |i| [i + 1, i.wrapping_sub(1)]);
        let named = |i: &usize| model.pieces.get(*i).is_some_and(|p| p.name.eq_ignore_ascii_case(name));
        beside.into_iter().find(named).map(|i| self.first_named[i]).or_else(|| model.find(name))
    }
}

/// The pieces of an item as the shader takes them, in the model's order, all turned by `whole`; the number of faces. `now` is where the
/// item is, if not where its words say.
pub fn place_pieces(out: &mut Bytes, lists: &mut Placing, (model, mesh): (&Model, &Mesh), it: &MItem, now: Option<&Moved>, whole: Option<&Place>) -> u32 {
    let n = model.pieces.len();
    let Placing { field, drawn, first, places } = lists;
    field.clear();
    field.resize(n, None);
    drawn.clear();
    let mut before = None;
    for (k, f) in it.pieces.iter().enumerate() {
        let Some(i) = mesh.piece(model, &f.name, before) else { continue };
        before = Some(i);
        if field[i].is_none() {
            field[i] = Some(k);
            drawn.push(i);
        }
    }
    // The last field's piece is drawn first, and the kept pieces before the live ones.
    first.clear();
    first.resize(n, 0);
    let mut faces = 0;
    for kept in [true, false] {
        for &i in drawn.iter().rev() {
            if field[i].is_some_and(|k| (it.pieces[k].flags & 2 != 0) == kept) {
                first[i] = faces;
                faces += mesh.face_count[i];
            }
        }
    }
    let turned = now.map_or(it.a, |now| now.a);
    places.clear();
    for (i, piece) in model.pieces.iter().enumerate() {
        let [t, m] = field[i].map_or([[0; 3]; 2], |k| now.map_or([it.pieces[k].t, it.pieces[k].m], |now| now.pieces[k]));
        let mut a = [t[2], t[1], t[0]];
        if piece.parent.is_none() {
            for k in 0..3 {
                a[k] = a[k].wrapping_add(turned[k]);
            }
        }
        let by = std::array::from_fn(|k| m[k] as f64 + piece.offset[k] as f64);
        // the siblings of the root are not placed, and a piece comes after its parent
        let place = match piece.parent {
            None if i != 0 => Place::HERE,
            None => Place::new(a, by),
            Some(p) => Place::new(a, by).within(&places[p]),
        };
        places.push(place);
        for row in &whole.map_or(place, |w| place.within(w)).0 {
            out.f32s(row);
        }
        out.u32s(&[field[i].map_or(0, |k| it.pieces[k].flags as u32 & 3), first[i], 0, 0]);
    }
    faces
}

#[cfg(test)]
mod tests {
    use super::*;
    use btm_raster::model::rot;

    #[test]
    fn a_place_turns_as_the_rasteriser_does() {
        let apply = |m: &Place, v: [f32; 3]| m.0.map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2] + r[3]);
        let v = [3 << 16, -5 << 16, 7 << 16];
        for a in [[0, 0, 0], [4000, 0, 0], [0, -9000, 0], [0, 0, 16384], [1234, 20000, -7000]] {
            let want = rot(v, a[0], a[1], a[2]).map(|c| c as f32 / 65536.0);
            let got = apply(&Place::new(a, [65536.0, 0.0, 0.0]), v.map(|c| c as f32 / 65536.0));
            for k in 0..3 {
                assert!((got[k] - want[k] - (k == 0) as i32 as f32).abs() < 1e-3, "{a:?}: {got:?} {want:?}");
            }
        }
        let (inner, outer) = (Place::new([100, 200, 300], [1e6, 2e6, 3e6]), Place::new([4000, 5000, 6000], [7e6, 8e6, 9e6]));
        let p = [1.0, 2.0, 3.0];
        let (one, two) = (apply(&inner.within(&outer), p), apply(&outer, apply(&inner, p)));
        assert!((0..3).all(|k| (one[k] - two[k]).abs() < 1e-3));
    }
}
