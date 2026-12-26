//! The operations that draw models.

use btm_raster::formats::Model;
use btm_raster::items::pair;
use btm_raster::model::{parse_mitem, pose, rot, whole, BuildBands, MItem};
use btm_raster::raster::{decode_name, name_str, pnum, Renderer};
use std::rc::Rc;

use super::heights::{facing, Over};
use super::mesh::{place_pieces, Mesh, Place, NONE};
use super::pipelines::Kind;
use super::{GpuRenderer, Step, SLICES};

const NO_DEPTH: u32 = 1;
const SHADOW: u32 = 2;
const SKEWED: u32 = 4;
const TINTED: u32 = 8;
const HOVER: u32 = 16;
const BUILDING: u32 = 32;
const ALL_LIVE: u32 = 64;
const ALL_KEPT: u32 = 128;
const KEPT_ONLY: u32 = 256;
const WIRE: u32 = 512;
const SMOOTH: u32 = 1024;
/// Its player's colour is replaced.
const REPLACED: u32 = 2048;

/// Below every height: no water.
const DRY: f32 = -1e9;

/// An entry of the shader's `items`.
#[derive(Clone, Copy)]
struct Item {
    origin: [f32; 2],
    z_add: f32,
    clip: [i32; 4],
    pieces: u32,
    light: u32,
    colour: u32,
    /// The number of the unit it is (`unit_number`), which goes with the colour.
    unit: u16,
    /// The upper half is what is added to the pieces' heights for the world's, and the 4 bits below it what the model is (`model_height`),
    /// or without a height what lies over the world (`model_over`).
    bits: u32,
    water: f32,
    faces: u32,
    alpha: f32,
    level: f32,
    low: f32,
    above: i32,
    below: i32,
    between: i32,
}

/// A cargo as it is drawn.
struct Carried {
    mesh: Rc<Mesh>,
    item: Item,
    /// It is under construction.
    bands: Option<BuildBands>,
    /// How much higher than its carrier it is.
    up: i32,
}

/// The key of the picture an item is drawn from, and whether that picture has a depth plane (host-display.md, "model").
struct Path {
    no_picture: bool,
    no_depth: bool,
}

fn replaced(r: &Renderer, colour: i32) -> u32 {
    if r.replaces(colour) { REPLACED } else { 0 }
}

impl GpuRenderer {
    /// A step of its own depth slice, so that it covers whatever was drawn before it.
    fn next_slice(&mut self) -> u32 {
        self.slices += 1;
        self.slices - 1
    }

    fn mesh_step(&mut self, kind: Kind, faces: std::ops::Range<u32>, it: &Item, slice: u32) {
        if faces.is_empty() {
            return;
        }
        // one that says what lies over the world, and has no height, leaves the rest
        let over = kind == Kind::ModelNearest && it.bits >> 16 == 0 && it.bits >> 12 != 0;
        let kind = if over { Kind::ModelOver } else { kind };
        self.put_blacks();
        let n = (self.items.len() / 80) as u32;
        self.items.f32s(&[it.origin[0], it.origin[1], it.z_add, slice as f32]);
        self.items.f32s(&it.clip.map(|c| c as f32));
        // no model has so many colours that this makes one of another
        self.items.u32s(&[it.pieces, it.light, it.colour.min(0xffff) | (it.unit as u32) << 16, it.bits]);
        self.items.f32s(&[it.water, it.faces as f32, it.alpha, it.level, it.low]);
        self.items.u32s(&[it.above as u32, it.below as u32, it.between as u32]);
        self.steps.push(Step::Mesh(kind, faces, n));
        self.drew(it.clip);
    }

    fn mesh_of(&mut self, r: &mut Renderer, name: &str) -> Option<(Rc<Model>, Rc<Mesh>)> {
        let model = r.model(name)?;
        let mesh = self.meshes.get(r, name, &model, &mut self.kept, &self.device, &self.queue)?;
        Some((model, mesh))
    }

    /// As the rasteriser chooses it: a picture kept by the item's key decides for the items that use it.
    fn path(&mut self, it: &MItem) -> Path {
        let no_picture = it.cache == b'-' && !it.has('s') && !it.has('z');
        let own = (!it.has('z') && it.build.to_bits() == 0) || no_picture;
        let uses = !no_picture && it.cache != b'n' && it.cache != b'-';
        let no_depth = match self.has_depth.get(&it.key) {
            Some(d) if uses => !d,
            _ => own,
        };
        if !no_picture && it.cache != b'-' {
            self.has_depth.insert(it.key.clone(), !no_depth);
        }
        Path { no_picture, no_depth }
    }

    fn lights_of(&mut self, r: &Renderer, model: &Model, mesh: &Mesh, it: &MItem) -> u32 {
        let start = (self.lights.len() / 4) as u32;
        let vertices: usize = model.pieces.iter().map(|p| p.verts.len()).sum();
        let mut rows = vec![15.0; vertices];
        let posed = pose(model, it);
        for pi in &posed.order {
            for (k, row) in r.shade_rows(model, &posed, pi, it.light).into_iter().enumerate() {
                rows[mesh.first_vertex[pi.mi] as usize + k] = row as f32;
            }
        }
        self.lights.f32s(&rows);
        start
    }

    /// The nearest faces of a model under construction and its outline. The model stands `up` higher than its bands count from.
    fn built(&mut self, mesh: &Mesh, base: Item, bands: &BuildBands, up: i32, slice: u32) {
        let mut shown = base;
        shown.bits |= BUILDING;
        (shown.level, shown.low) = ((bands.level as i32 + up) as f32, (bands.low as i32 + up) as f32);
        (shown.above, shown.below, shown.between) = (bands.above, bands.below, bands.between);
        self.mesh_step(Kind::ModelNearest, mesh.all_faces.clone(), &shown, slice);
        let mut wire = base;
        wire.bits |= WIRE;
        wire.between = bands.outline as i32;
        self.mesh_step(Kind::Wire, mesh.all_edges.clone(), &wire, slice);
    }

    /// A `model` operation on the screen, with the `cargo` ones that follow it.
    pub fn model(&mut self, r: &mut Renderer, tk: &[&str], tick: i32, cargos: &[Vec<&str>]) {
        if tk.len() < 6 {
            return;
        }
        let clip = std::array::from_fn(|i| pnum(tk[2 + i]));
        let Some(it) = parse_mitem(&tk[6..]) else { return };
        let Some((model, mesh)) = self.mesh_of(r, &it.model) else { return };
        if self.slices + 2 + cargos.len() as u32 >= SLICES {
            self.flush();
        }
        let path = self.path(&it);
        let (structure, build) = (it.has('s'), it.build.to_bits() != 0);
        let hover = it.has('h');
        let bias = if hover { 125 } else { 50 };
        let wy = whole(it.w[1]);
        let map = r.cur_map.clone().and_then(|m| r.map(&m));
        let sea = map.as_ref().map_or(0, |m| m.sea);
        let water = if sea > wy && !path.no_depth { ((sea - wy + bias) as u8) as f32 } else { DRY };

        let pieces = (self.pieces.len() / 64) as u32;
        let faces = place_pieces(&mut self.pieces, &model, &mesh, &it);
        let lit = structure && !it.has('l') && !path.no_picture;
        let light = if lit { self.lights_of(r, &model, &mesh, &it) } else { NONE };
        let mut base = Item {
            origin: [it.x as f32, it.y as f32],
            z_add: bias as f32,
            clip,
            pieces,
            light,
            colour: it.colour as u32,
            unit: 0,
            bits: replaced(r, it.colour),
            water: DRY,
            faces,
            alpha: 1.0,
            level: 0.0,
            low: 0.0,
            above: -1,
            below: -1,
            between: -1,
        };

        // On an effect's or a cloaked model only the nearest faces show: they are found first.
        let see_through = it.cloak || (structure && build && !path.no_depth);
        let mut shadow = None;
        if !it.has('n') && !path.no_picture {
            // no `terrain` before the model: the ground counts as 0 (host/SPEC-QUESTIONS.md)
            let ground = map.as_ref().map_or(0, |m| m.ground(it.w[0], it.w[2]));
            let mut s = base;
            s.origin = [(it.x + 5) as f32, (it.y + (wy >> 1) - (ground >> 1)) as f32];
            s.bits = SHADOW | self.model_over(Over::Shadow);
            let cast = if hover && !path.no_depth {
                s.bits |= HOVER;
                true
            } else if structure && !(path.no_depth && hover) {
                s.bits |= SKEWED | KEPT_ONLY;
                it.has('u') || wy >= sea
            } else {
                s.water = water;
                !it.has('v')
            };
            if !structure {
                s.bits |= if build { ALL_KEPT } else { KEPT_ONLY };
            }
            if cast {
                shadow = Some((s, self.next_slice()));
            }
        }

        let slice = self.next_slice();
        if path.no_depth {
            base.bits |= NO_DEPTH;
        }
        if path.no_picture {
            base.bits |= ALL_LIVE;
        }
        if structure && build {
            base.bits |= ALL_KEPT;
        }
        if structure && !it.has('a') {
            base.bits |= SMOOTH;
        }
        if hover && !path.no_depth {
            base.bits |= HOVER;
        }
        base.water = water;
        if it.has('t') {
            base.bits |= TINTED;
        }
        if it.cloak {
            base.alpha = 0.5;
            base.bits |= self.model_over(Over::Ghost);
        } else {
            base.bits |= self.model_height(wy - bias);
            base.unit = self.unit_number(0);
        }
        // a structure has no shadow under it, which shows where the effect leaves the structure out
        let cuts = see_through && structure;
        let carried = if path.no_picture { Vec::new() } else { self.carried(r, tick, &it, base, path.no_depth, cargos) };
        if cuts {
            self.mesh_step(Kind::ModelDepth, mesh.all_faces.clone(), &base, slice);
        }
        if let Some((s, slice)) = shadow {
            self.mesh_step(Kind::Shadow, mesh.all_faces.clone(), &s, slice);
        }
        if !see_through {
            self.mesh_step(Kind::Model, mesh.all_faces.clone(), &base, slice);
        } else {
            if !cuts {
                self.mesh_step(Kind::ModelDepth, mesh.all_faces.clone(), &base, slice);
            }
            // the carrier shows through none of its cargo, nor the cargo through it
            for c in carried.iter().filter(|c| c.item.alpha < 1.0) {
                self.mesh_step(Kind::ModelDepth, c.mesh.all_faces.clone(), &c.item, slice);
            }
            if structure && build {
                self.built(&mesh, base, &BuildBands::new(&it, tick), 0, slice);
            } else {
                self.mesh_step(Kind::ModelNearest, mesh.all_faces.clone(), &base, slice);
            }
        }

        for c in &carried {
            // a carrier with no depth is covered by its cargo
            let slice = if path.no_depth { self.next_slice() } else { slice };
            if let Some(bands) = &c.bands {
                self.mesh_step(Kind::ModelDepth, c.mesh.all_faces.clone(), &c.item, slice);
                self.built(&c.mesh, c.item, bands, c.up, slice);
            } else {
                let kind = if c.item.alpha < 1.0 { Kind::ModelNearest } else { Kind::Model };
                self.mesh_step(kind, c.mesh.all_faces.clone(), &c.item, slice);
            }
        }
    }

    /// The cargo of a model that is drawn as `base`.
    fn carried(&mut self, r: &mut Renderer, tick: i32, it: &MItem, base: Item, no_depth: bool, cargos: &[Vec<&str>]) -> Vec<Carried> {
        let mut carried = Vec::new();
        for (n, c) in cargos.iter().enumerate().filter(|(_, c)| c.len() >= 6) {
            let Some(ci) = parse_mitem(&c[6..]) else { continue };
            let Some((model, mesh)) = self.mesh_of(r, &ci.model) else { continue };
            let [dx, dy, dz] = std::array::from_fn(|k| whole(ci.w[k].wrapping_sub(it.w[k])));
            let pieces = (self.pieces.len() / 64) as u32;
            let faces = place_pieces(&mut self.pieces, &model, &mesh, &ci);
            let mut item = base;
            item.origin = [(it.x + dx) as f32, (it.y + dz - (dy >> 1)) as f32];
            item.z_add = (if ci.has('h') { 125 } else { 50 } + dy) as f32;
            (item.pieces, item.faces, item.light, item.colour) = (pieces, faces, NONE, ci.colour as u32);
            item.bits = base.bits & 0xfff & !(ALL_KEPT | ALL_LIVE | SMOOTH | REPLACED) | replaced(r, ci.colour);
            if no_depth {
                item.alpha = 1.0;
            }
            item.unit = 0;
            if item.alpha == 1.0 {
                item.bits |= self.model_height(whole(ci.w[1]) - item.z_add as i32);
                item.unit = self.unit_number(n + 1);
            } else {
                item.bits |= self.model_over(Over::Ghost);
            }
            self.has_depth.insert(ci.key.clone(), true);
            let bands = (!no_depth && ci.build.to_bits() != 0).then(|| BuildBands::new(&ci, tick));
            carried.push(Carried { mesh, item, bands, up: dy });
        }
        carried
    }

    /// A piece of a model that flies on its own.
    pub(super) fn piece(&mut self, r: &mut Renderer, kind: &str, clip: [i32; 4], f: &[&str]) {
        let a = |i: usize| f.get(i).map_or(0, |s| pnum(s));
        let (colour, at) = if kind == "debris" { (a(1), 2) } else { (0, 1) };
        if f.len() < at + 6 || f[4] == "-" {
            return;
        }
        let Some((name, piece)) = f[0].rsplit_once(':') else { return };
        let name = name_str(&decode_name(name)).to_ascii_lowercase();
        let Some((model, mesh)) = self.mesh_of(r, &name) else { return };
        let Some(i) = model.find(&name_str(&decode_name(piece))) else { return };
        if self.slices + 1 >= SLICES {
            self.flush();
        }
        let pieces = (self.pieces.len() / 64) as u32;
        // the shader takes the height off the way down the screen, so the world's z goes in turned round
        let by = [a(at) as f64, a(at + 1) as f64, -(a(at + 2) as f64)];
        let place = Place::new([a(at + 3), a(at + 4), a(at + 5)], by);
        for row in &place.0 {
            self.pieces.f32s(row);
        }
        self.pieces.u32s(&[1, 0, 0, 0]);
        let it = Item {
            origin: [128.0, 32.0],
            z_add: 0.0,
            clip,
            // the vertices name their piece in the model, and this is the only one sent
            pieces: pieces.wrapping_sub(i as u32),
            light: NONE,
            colour: colour as u32,
            unit: 0,
            // a projectile is in the game's own colour
            bits: NO_DEPTH | ALL_LIVE | self.model_height(0) | if kind == "debris" { replaced(r, colour) } else { 0 },
            water: DRY,
            faces: mesh.face_count[i],
            alpha: 1.0,
            level: 0.0,
            low: 0.0,
            above: -1,
            below: -1,
            between: -1,
        };
        let slice = self.next_slice();
        self.mesh_step(Kind::Model, mesh.faces[i].clone(), &it, slice);
    }

    /// A box of eight corners.
    pub(super) fn shard(&mut self, r: &mut Renderer, clip: [i32; 4], f: &[&str]) {
        if f.len() < 15 {
            return;
        }
        const FACES: [[usize; 4]; 6] = [[1, 2, 3, 4], [3, 2, 7, 6], [1, 4, 5, 8], [2, 1, 8, 7], [4, 3, 6, 5], [5, 6, 7, 8]];
        let a = |i: usize| pnum(f[i]);
        let points: [[f32; 3]; 8] = std::array::from_fn(|i| {
            let (x, rest) = f[7 + i].split_once(',').unwrap_or((f[7 + i], ""));
            let (y, z) = pair(rest);
            let v = rot([pnum(x), y, z], a(4), a(5), a(6));
            [v[0].wrapping_add(a(1)), v[1].wrapping_add(a(2)), a(3).wrapping_sub(v[2])].map(|c| c as f32 / 65536.0)
        });
        let faces = FACES.map(|c| {
            let c = c.map(|i| points[i - 1]);
            (c.map(|[x, y, z]| [128.0 + x, 32.0 + z - y / 2.0]), facing([c[0], c[1], c[2]]))
        });
        let flat = f[0].strip_prefix('#').or_else(|| f[0].strip_prefix("%23")).map(|s| pnum(s) as u8);
        let p = if flat.is_none() { r.picture(f[0]) } else { None };
        let made = f[0].starts_with('@') || f[0].starts_with('?');
        self.faces(&faces, clip, flat, p.as_ref().map(|p| (p, made)));
    }
}
