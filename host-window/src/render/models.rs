//! The operations that draw models.

use btm_raster::formats::Model;
use btm_raster::items::pair;
use btm_raster::model::{parse_mitem, pose, rot, whole, BuildBands, MItem, PField};
use btm_raster::raster::{decode_name, name_str, pnum, Renderer};
use std::rc::Rc;

use super::heights::{facing, Over};
use super::looks::{bent, height_of, Look, Paint};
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

/// The bytes of an entry of the shader's `items`.
const ITEM: usize = 128;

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
    paint: Painted,
}

/// What a script gives of an item's colours, as the shader has it.
#[derive(Clone, Copy)]
struct Painted {
    tint: u32,
    above_tint: u32,
    above_alpha: f32,
    split: f32,
    /// What gives the part of its height that a point has. 0 where the model stands as the game has it and has no split.
    up: [f32; 3],
    /// How far the top goes, and by it what is lower.
    bend: [f32; 2],
    /// The shades of the two tints, a byte each, and the two flags below.
    more: u32,
}

/// The model has a height where it lets the world through too.
const SOLID: u32 = 1 << 16;
/// The item draws no colour: it gives the heights of a solid model where the model's alpha is 0.
const UNSEEN: u32 = 1 << 17;
/// Only what lets nothing through is drawn of the item.
const DENSE: u32 = 1 << 18;

impl Painted {
    const NOT: Painted = Painted { tint: 0, above_tint: 0, above_alpha: 1.0, split: f32::MAX, up: [0.0; 3], bend: [0.0; 2], more: 0 };

    /// The model is `top` high and turned by `place`, and all of it is thinned by `alpha`.
    fn new(look: &Look, place: Option<&Place>, top: f32, alpha: f32) -> Painted {
        let tint = look.paint.code();
        let up = if look.split.is_some() || place.is_some() || look.bend != [0.0; 2] { height_of(place, top) } else { [0.0; 3] };
        let shade = |p: &Paint| (p.shade * 255.0).round() as u32;
        let more = shade(&look.paint) | if look.solid { SOLID } else { 0 };
        let all = Painted { tint, up, bend: look.bend, more, ..Painted::NOT };
        // above a split of 1 there is nothing, not even a flat roof or a piece that an animation raises over the model at rest
        match look.split.filter(|s| s.0 < 1.0) {
            None => all,
            Some((split, above)) => Painted { above_tint: above.code(), above_alpha: above.alpha * alpha, split, more: more | shade(&above) << 8, ..all },
        }
    }
}

impl Item {
    /// Some of it lets through what is behind.
    fn see_through(&self) -> bool {
        self.alpha < 1.0 || self.paint.above_alpha < 1.0
    }

    /// It lets nothing through and has nothing out of the ordinary, `Kind::ModelPlain`.
    fn plain(&self) -> bool {
        let p = &self.paint;
        self.alpha == 1.0 && self.bits & (BUILDING | HOVER) == 0 && p.tint == 0 && p.split == f32::MAX && p.more & (UNSEEN | DENSE) == 0
    }

    fn hidden(&self) -> bool {
        self.alpha == 0.0 && (self.paint.split == f32::MAX || self.paint.above_alpha == 0.0)
    }

    /// A part of it, or all of it, has such an alpha.
    fn any(&self, alpha: impl Fn(f32) -> bool) -> bool {
        alpha(self.alpha) || self.paint.split != f32::MAX && alpha(self.paint.above_alpha)
    }
}

/// Where an item is, if not where its words say: its place, its turn, and the turn and the place of each of its fields. The rest of it is
/// as they say.
#[derive(Clone, Debug, PartialEq)]
pub struct Moved {
    pub w: [i32; 3],
    pub a: [i32; 3],
    pub pieces: Vec<[[i32; 3]; 2]>,
}

/// The light on a structure's vertices, and what it was made from. It stays the same from picture to picture until a piece moves.
pub(super) struct Lit {
    model: Rc<Model>,
    light: [f32; 3],
    a: [i32; 3],
    pieces: Vec<PField>,
    rows: Vec<f32>,
}

/// The most structures whose light is kept.
const MOST_LIT: usize = 4096;

impl Lit {
    fn is_of(&self, model: &Rc<Model>, it: &MItem, now: Option<&Moved>) -> bool {
        Rc::ptr_eq(&self.model, model)
            && self.light == it.light
            && self.a == now.map_or(it.a, |now| now.a)
            && match now {
                None => self.pieces == it.pieces,
                Some(now) => self.pieces.len() == it.pieces.len() && self.pieces.iter().zip(&it.pieces).zip(&now.pieces).all(|((l, f), at)| [l.t, l.m] == *at && l.flags == f.flags && l.name == f.name),
            }
    }
}

/// The item where it is now.
fn moved(it: &MItem, now: &Moved) -> MItem {
    let mut it = it.clone();
    (it.w, it.a) = (now.w, now.a);
    it.pieces.iter_mut().zip(&now.pieces).for_each(|(p, at)| [p.t, p.m] = *at);
    it
}

/// A cargo as it is drawn.
struct Carried {
    mesh: Rc<Mesh>,
    item: Item,
    /// It is under construction.
    bands: Option<BuildBands>,
    /// How much higher than its carrier's its depths are.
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
        // of one with a height that hides the world in a part of it alone, the rest is drawn as what only lies over the world
        let solid = it.paint.more & (SOLID | DENSE) != 0;
        if kind == Kind::ModelNearest && it.bits >> 16 != 0 && !solid && self.model_over(Over::Ghost) != 0 && it.any(|a| a > 0.0 && a < 1.0) {
            let dense = Item { paint: Painted { more: it.paint.more | DENSE, ..it.paint }, ..*it };
            self.mesh_step(kind, faces.clone(), &dense, slice);
            let rest = Item { bits: it.bits & 0xfff | self.model_over(Over::Ghost), unit: 0, ..*it };
            return self.mesh_step(kind, faces, &rest, slice);
        }
        // one that says what lies over the world, and has no height, leaves the rest
        let over = kind == Kind::ModelNearest && it.bits >> 16 == 0 && it.bits >> 12 != 0;
        let kind = if over { Kind::ModelOver } else { kind };
        let kind = if kind == Kind::Model && it.plain() { Kind::ModelPlain } else { kind };
        self.put_blacks();
        let n = (self.items.len() / ITEM) as u32;
        self.items.f32s(&[it.origin[0] + self.by[0], it.origin[1] + self.by[1], it.z_add, slice as f32]);
        self.items.f32s(&self.placed(it.clip).map(|c| c as f32));
        // no model has so many colours that this makes one of another
        self.items.u32s(&[it.pieces, it.light, it.colour.min(0xffff) | (it.unit as u32) << 16, it.bits]);
        self.items.f32s(&[it.water, it.faces as f32, it.alpha, it.level, it.low]);
        self.items.u32s(&[it.above as u32, it.below as u32, it.between as u32]);
        let p = &it.paint;
        self.items.u32s(&[p.tint, p.above_tint]);
        self.items.f32s(&[p.above_alpha, p.split, p.up[0], p.up[1], p.up[2]]);
        self.items.u32s(&[p.more]);
        self.items.f32s(&[p.bend[0], p.bend[1], 0.0, 0.0]);
        self.on.steps.push(Step::Mesh(kind, faces, n));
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
        let kept = self.has_depth.get_mut(&it.key);
        let no_depth = match &kept {
            Some(d) if uses => !**d,
            _ => own,
        };
        if !no_picture && it.cache != b'-' {
            match kept {
                Some(d) => *d = !no_depth,
                None => {
                    self.has_depth.insert(it.key.clone(), !no_depth);
                }
            }
        }
        Path { no_picture, no_depth }
    }

    fn lights_of(&mut self, r: &Renderer, model: &Rc<Model>, mesh: &Mesh, it: &MItem, now: Option<&Moved>, place: Option<&Place>) -> u32 {
        let start = (self.lights.len() / 4) as u32;
        if let Some(lit) = self.lit.get(&it.key).filter(|l| place.is_none() && l.is_of(model, it, now)) {
            self.lights.f32s(&lit.rows);
            return start;
        }
        let there = now.map(|now| moved(it, now));
        let it = there.as_ref().unwrap_or(it);
        let vertices: usize = model.pieces.iter().map(|p| p.verts.len()).sum();
        let mut rows = vec![15.0; vertices];
        let mut posed = pose(model, it);
        if let Some(place) = place {
            posed.verts.iter_mut().flatten().for_each(|v| *v = place.turned(*v));
        }
        for pi in &posed.order {
            for (k, row) in r.shade_rows(model, &posed, pi, it.light).into_iter().enumerate() {
                rows[mesh.first_vertex[pi.mi] as usize + k] = row as f32;
            }
        }
        self.lights.f32s(&rows);
        if place.is_none() {
            if self.lit.len() >= MOST_LIT {
                self.lit.clear();
            }
            self.lit.insert(it.key.clone(), Lit { model: model.clone(), light: it.light, a: it.a, pieces: it.pieces.clone(), rows });
        }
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

    /// A `model` operation on the screen, with the `cargo` ones that follow it, by their words.
    pub fn model(&mut self, r: &mut Renderer, tk: &[&str], tick: i32, cargos: &[Vec<&str>]) {
        if tk.len() < 6 {
            return;
        }
        let item = |tk: &[&str]| tk.get(6..).and_then(parse_mitem);
        let Some(it) = item(tk) else { return };
        let cargos: Vec<_> = cargos.iter().map(|c| item(c)).collect();
        self.model_item(r, std::array::from_fn(|i| pnum(tk[2 + i])), &it, tick, &cargos.iter().map(Option::as_ref).collect::<Vec<_>>());
    }

    /// The same, read already. A `cargo` that can't be read is `None`.
    pub fn model_item(&mut self, r: &mut Renderer, area: [i32; 4], it: &MItem, tick: i32, cargos: &[Option<&MItem>]) {
        let clip = self.cut_of(area);
        let posed = std::mem::take(&mut self.posed);
        let now = posed.first().and_then(Option::as_ref);
        let w = now.map_or(it.w, |now| now.w);
        let Some((model, mesh)) = self.mesh_of(r, &it.model) else { return };
        if self.slices + 3 + cargos.len() as u32 >= SLICES {
            self.flush();
        }
        let path = self.path(it);
        let (structure, build) = (it.has('s'), it.build.to_bits() != 0);
        let hover = it.has('h');
        let bias = if hover { 125 } else { 50 };
        let wy = whole(w[1]);
        let on = r.cur_map.take();
        let map = on.as_ref().and_then(|m| r.map(m));
        r.cur_map = on;
        let sea = map.as_ref().map_or(0, |m| m.sea);

        // as a script has it drawn: higher, turned and in other colours
        let own = self.looks.own;
        let place = own.place();
        let wy_up = wy.saturating_add(own.up.round() as i32);

        let pieces = (self.pieces.len() / 64) as u32;
        let faces = place_pieces(&mut self.pieces, &mut self.placing, (&model, &mesh), it, now, place.as_ref());
        let lit = structure && !it.has('l') && !path.no_picture;
        let light = if lit { self.lights_of(r, &model, &mesh, it, now, place.as_ref()) } else { NONE };
        // a thing on land gets no sea over it however low a script has it, nor does its shadow, which stays
        let still = if sea > wy && !path.no_depth { ((sea - wy + bias) as u8) as f32 } else { DRY };
        let water = match () {
            _ if wy_up == wy || still == DRY => still,
            _ if sea > wy_up => (sea - wy_up + bias).min(255) as f32,
            _ => DRY,
        };
        let by = self.moved(&own, own.up);
        let mut base = Item {
            origin: [it.x as f32 + by[0], it.y as f32 + by[1]],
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
            paint: Painted::NOT,
        };

        // On an effect's or a cloaked model only the nearest faces show: they are found first.
        let builds = structure && build && own.split.is_none();
        let veil = if it.cloak { 0.5 } else { 1.0 };
        let paint = Painted::new(&own, place.as_ref(), mesh.top, veil);
        let see_through = it.cloak || (builds && !path.no_depth) || Item { alpha: own.paint.alpha, paint, ..base }.see_through();
        let mut shadow = None;
        if !it.has('n') && !path.no_picture && own.shadow > 0.0 {
            // no `terrain` before the model: the ground counts as 0 (host/SPEC-QUESTIONS.md)
            let ground = map.as_ref().map_or(0, |m| m.ground(w[0], w[2]));
            let mut s = base;
            // however high a script has it drawn, its shadow is on the ground under its place
            let by = self.moved(&own, 0.0);
            s.origin = [(it.x + 5) as f32 + by[0], (it.y + (wy >> 1) - (ground >> 1)) as f32 + by[1]];
            s.alpha = own.shadow;
            s.paint = Painted { up: paint.up, bend: paint.bend, ..Painted::NOT };
            s.bits = SHADOW | self.model_over(Over::Shadow);
            let cast = if hover && !path.no_depth {
                s.bits |= HOVER;
                true
            } else if structure && !(path.no_depth && hover) {
                s.bits |= SKEWED | KEPT_ONLY;
                it.has('u') || wy >= sea
            } else {
                s.water = still;
                !it.has('v')
            };
            if !structure {
                s.bits |= if build { ALL_KEPT } else { KEPT_ONLY };
            }
            if cast {
                shadow = Some((s, self.next_slice()));
            }
        }

        // over the shadow, and under all that shows of it and of its cargo
        let unseen = (own.solid || self.looks.cargo.iter().any(|l| l.solid)).then(|| self.next_slice());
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
        base.alpha = veil * own.paint.alpha;
        base.paint = paint;
        self.say_of(&mut base, wy_up - bias, 0);
        // a structure has no shadow under it, which shows where the effect leaves the structure out
        let cuts = see_through && structure;
        let carried = if path.no_picture { Vec::new() } else { self.carried(r, tick, (it, w), base, (place.as_ref(), mesh.top), path.no_depth, cargos, &posed) };
        let hidden = base.hidden();
        if cuts && !hidden {
            self.mesh_step(Kind::ModelDepth, mesh.all_faces.clone(), &base, slice);
        }
        if let Some((s, slice)) = shadow {
            self.mesh_step(Kind::Shadow, mesh.all_faces.clone(), &s, slice);
        }
        if let Some(slice) = unseen {
            self.unseen(&mesh, &base, slice);
            for c in &carried {
                self.unseen(&c.mesh, &c.item, slice);
            }
        }
        if hidden {
            // its cargo is a thing of its own
        } else if !see_through {
            self.mesh_step(Kind::Model, mesh.all_faces.clone(), &base, slice);
        } else {
            if !cuts {
                self.mesh_step(Kind::ModelDepth, mesh.all_faces.clone(), &base, slice);
            }
            // the carrier shows through none of its cargo, nor the cargo through it
            for c in carried.iter().filter(|c| c.item.see_through() && !path.no_depth) {
                self.mesh_step(Kind::ModelDepth, c.mesh.all_faces.clone(), &c.item, slice);
            }
            if builds {
                self.built(&mesh, base, &BuildBands::new(it, tick), 0, slice);
            } else {
                self.mesh_step(Kind::ModelNearest, mesh.all_faces.clone(), &base, slice);
            }
        }

        for c in carried.iter().filter(|c| !c.item.hidden()) {
            // a carrier with no depth is covered by its cargo
            let slice = if path.no_depth { self.next_slice() } else { slice };
            if let Some(bands) = &c.bands {
                self.mesh_step(Kind::ModelDepth, c.mesh.all_faces.clone(), &c.item, slice);
                self.built(&c.mesh, c.item, bands, c.up, slice);
            } else {
                let kind = if c.item.see_through() { Kind::ModelNearest } else { Kind::Model };
                if kind == Kind::ModelNearest && (!see_through || hidden || path.no_depth) {
                    self.mesh_step(Kind::ModelDepth, c.mesh.all_faces.clone(), &c.item, slice);
                }
                self.mesh_step(kind, c.mesh.all_faces.clone(), &c.item, slice);
            }
        }
    }

    /// Has the item say what it shows, the `n`th of its operation: its height, by what is added to its pieces', and whose it is; or, if it
    /// lets the world through everywhere and isn't solid, that it lies over that.
    fn say_of(&self, item: &mut Item, add: i32, n: usize) {
        let shows = item.paint.more & SOLID != 0 || item.any(|a| a == 1.0);
        item.bits |= if shows { self.model_height(add) } else { self.model_over(Over::Ghost) };
        item.unit = if shows { self.unit_number(n) } else { 0 };
    }

    /// Gives the heights of the part of a solid item that has an alpha of 0, if it has one.
    fn unseen(&mut self, mesh: &Rc<Mesh>, item: &Item, slice: u32) {
        let p = item.paint;
        if p.more & SOLID != 0 && self.has_heights() && (item.alpha == 0.0 || p.split != f32::MAX && p.above_alpha == 0.0) {
            let item = Item { paint: Painted { more: p.more | UNSEEN, ..p }, ..*item };
            self.mesh_step(Kind::Model, mesh.all_faces.clone(), &item, slice);
        }
    }

    /// The cargo of a model that is drawn as `base`, `top` high, and turned by `place`. What a script has of the carrier's place goes for
    /// the cargo too, which has its own on top; the colours are each one's own.
    #[allow(clippy::too_many_arguments)]
    fn carried(&mut self, r: &mut Renderer, tick: i32, (it, at): (&MItem, [i32; 3]), base: Item, (place, top): (Option<&Place>, f32), no_depth: bool, cargos: &[Option<&MItem>], posed: &[Option<Moved>]) -> Vec<Carried> {
        let mut carried = Vec::new();
        let carrier = self.looks.own;
        for (k, ci) in cargos.iter().enumerate().filter_map(|(k, c)| Some((k, (*c)?))) {
            let own = self.looks.cargo.get(k).copied().unwrap_or_default();
            let now = posed.get(k + 1).and_then(Option::as_ref);
            let w = now.map_or(ci.w, |now| now.w);
            let Some((model, mesh)) = self.mesh_of(r, &ci.model) else { continue };
            let [dx, dy, dz] = std::array::from_fn(|k| whole(w[k].wrapping_sub(at[k])));
            let pieces = (self.pieces.len() / 64) as u32;
            let turned = own.place();
            let turned_by = place.map(|p| turned.unwrap_or(Place::HERE).within(p)).or(turned);
            let faces = place_pieces(&mut self.pieces, &mut self.placing, (&model, &mesh), ci, now, turned_by.as_ref());
            // where it is from its carrier: to the right, down the screen, and higher by
            let (mut right, mut down, rise) = match place {
                None => (dx as f32, (dz - (dy >> 1)) as f32, dy as f32),
                Some(p) => {
                    let [x, y, z] = p.0.map(|r| r[0] * dx as f32 + r[1] * dy as f32 - r[2] * dz as f32);
                    (x, -z - y / 2.0, y)
                }
            };
            if carrier.bend != [0.0; 2] {
                // as far as the carrier's own points where it is
                let far = bent(dy as f32 * height_of(None, top)[1]);
                (right, down) = (right + carrier.bend[0] * far, down + carrier.bend[1] * far);
            }
            let by = self.moved(&own, own.up);
            let mut item = base;
            item.origin = [base.origin[0] + right + by[0], base.origin[1] + down + by[1]];
            let up = (rise + own.up).round() as i32;
            let foot = if ci.has('h') { 125 } else { 50 };
            // the depths go from 0 to 255: one that a script has far up or down goes as far as its faces still have depths of their own
            let (in_game, highest) = (foot + rise.round() as i32, 255 - mesh.top.ceil() as i32);
            let deep = if own.up == 0.0 { in_game } else { (foot + up).clamp(in_game.min(16), in_game.max(highest)) };
            item.z_add = deep as f32;
            (item.pieces, item.faces, item.light, item.colour) = (pieces, faces, NONE, ci.colour as u32);
            item.bits = base.bits & 0xfff & !(ALL_KEPT | ALL_LIVE | SMOOTH | REPLACED) | replaced(r, ci.colour);
            let veil = if it.cloak && !no_depth { 0.5 } else { 1.0 };
            item.alpha = veil * own.paint.alpha;
            item.paint = Painted::new(&own, turned_by.as_ref(), mesh.top, veil);
            // its height: `up` has what a script moves it by over its carrier in it
            let moved = whole(w[1]) + carrier.up.round() as i32 + up - dy;
            self.say_of(&mut item, moved - deep, k + 1);
            self.has_depth.insert(ci.key.clone(), true);
            let bands = (!no_depth && ci.build.to_bits() != 0 && own.split.is_none()).then(|| BuildBands::new(ci, tick));
            carried.push(Carried { mesh, item, bands, up: deep - foot });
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
            paint: Painted::NOT,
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
