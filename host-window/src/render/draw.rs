//! The flat operations on the screen as quads.

use std::rc::Rc;

use btm_raster::formats::{Picture, Tnt};
use btm_raster::items::pair;
use btm_raster::raster::{circ_cos, circ_sin, decode_name, draw_line, fill_spans_x, name_str, pnum, Clip, Renderer, Target, EV};

use super::atlas::{Slot, PAGE};
use super::heights::GRAY;
use super::looks::{parts, Look};
use super::pipelines::Kind;
use super::{texture, GpuRenderer, Step, Terrain};

const FLAT: u32 = 0;
const PICTURE: u32 = 1;
const GLYPH: u32 = 2;
const TERRAIN: u32 = 3;
const DARKEN: u32 = 4;
const LIGHTEN_ROWS: u32 = 5;
const HOLE: u32 = 6;
const VIEW: u32 = 7;
const SURFACE: u32 = 8;
const FRAME_PAGE: u32 = 0x100;
const WHOLE: u32 = 0x200;
const CHECKED: u32 = 0x400;
const BLACK: u32 = 0x800;

/// What a row of the shade table multiplies a colour by.
const SHADE_STEP: f32 = 0.06875;

type Area = [i32; 4];

pub(super) fn cut(a: Area, b: Area) -> Area {
    [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])]
}

fn empty(a: Area) -> bool {
    a[0] >= a[2] || a[1] >= a[3]
}

fn floats(a: Area) -> [f32; 4] {
    a.map(|v| v as f32)
}

/// The corners of an area, clockwise from the top left.
fn corners(a: Area) -> [[f32; 2]; 4] {
    let [l, t, r, b] = floats(a);
    [[l, t], [r, t], [r, b], [l, b]]
}

pub(super) struct Quad {
    at: [[f32; 2]; 4],
    from: [[f32; 2]; 4],
    clip: Area,
    /// The first and the last cell of the picture on its page.
    cells: [f32; 4],
    /// The kind and its bits, the page, the colour, and what it says of what it shows (`GpuRenderer::quad_height`).
    what: [u32; 4],
    /// By the kind. The last is the unit's number in one that says what it shows.
    how: [f32; 4],
}

/// How a picture's cells are put on the screen.
#[derive(Clone, Copy)]
enum Way {
    Copy,
    Whole,
    Blend,
    Gray,
    /// Lightened by the rows its cells name, less this; cells of the second number are left out.
    Rows(i32, i32),
    /// In its own colours, lightened by this row.
    Lit(i32),
    Erase(i32),
}

/// The corners go round clockwise. The rasteriser's spans have nothing between them on a face that goes the other way.
fn faces_viewer(at: &[[f32; 2]; 4]) -> bool {
    let turn = |i: usize| at[i][0] * at[(i + 1) % 4][1] - at[(i + 1) % 4][0] * at[i][1];
    (0..4).map(turn).sum::<f32>() > 0.0
}

impl GpuRenderer {
    fn quad(&mut self, kind: Kind, mut q: Quad) {
        self.place(&mut q);
        self.say(kind, &mut q);
        if kind == Kind::Lighten {
            self.fill_hole(q.clip);
        }
        if kind == Kind::Gray {
            // the gray of a gray is the same, so a later gray may still read the copy
            self.on.read_back = false;
        } else {
            self.put_blacks();
            self.drew_at(q.clip);
        }
        self.push(kind, q);
    }

    /// Takes the quad to where it is drawn on the target.
    fn place(&self, q: &mut Quad) {
        if self.by != [0.0; 2] {
            q.at.iter_mut().for_each(|c| *c = [c[0] + self.by[0], c[1] + self.by[1]]);
            q.clip = self.placed(q.clip);
        }
    }

    /// Has the quad say what it shows. Which way it faces is there already, if it is a face's.
    fn say(&mut self, kind: Kind, q: &mut Quad) {
        q.what[3] = q.what[3] << 20 | self.quad_height(kind, q.how[1]);
        let number = self.unit_number(0);
        if number != 0 && q.what[3] & 0xffff != 0 {
            q.how[3] = number as f32;
        }
        if q.what[0] & CHECKED != 0 && self.dots_are_gray() {
            q.what[3] |= GRAY << 16;
            // the gray is between the dots too, where nothing is drawn
            let clear = Quad { what: [q.what[0] & !CHECKED, q.what[1], 0, GRAY << 16], how: [1.0, 0.0, 0.0, 0.0], ..*q };
            self.push(Kind::Over, clear);
        }
    }

    fn push(&mut self, kind: Kind, q: Quad) {
        // what only lies over the world leaves its height, though it hides its colour
        let lies = q.what[3] & 0xffff == 0 && !matches!(q.what[3] >> 16 & 15, 0 | GRAY);
        let kind = match kind {
            Kind::Over if !lies && q.what[0] & 0xff == TERRAIN => Kind::Terrain,
            Kind::Over if !lies && q.how[1] == 1.0 => Kind::Opaque,
            // it has a height
            Kind::Over if q.what[3] & 0xffff != 0 => Kind::Through,
            _ => kind,
        };
        let n = (self.quads.len() as u64 / super::QUAD) as u32;
        let [a, b, c, d] = q.at;
        let [e, f, g, h] = q.from;
        let (clip, bits) = (floats(q.clip), |v: [f32; 4]| v.map(f32::to_bits));
        let two = |[x, y]: [f32; 2], [z, w]: [f32; 2]| bits([x, y, z, w]);
        self.quads.u32s([two(a, b), two(c, d), two(e, f), two(g, h), bits(clip), bits(q.cells), q.what, bits(q.how)].as_flattened());
        match self.on.steps.last_mut() {
            // the ones between may be another surface's
            Some(Step::Quads(k, r)) if *k == kind && r.end == n => r.end = n + 1,
            _ => self.on.steps.push(Step::Quads(kind, n..n + 1)),
        }
    }

    /// Leaves nothing of the screen in this area, for the view to show.
    pub(super) fn punch(&mut self, a: Area) {
        self.shape(Kind::Over, a, [HOLE, 0, 0, 0], [1.0, 1.0, 0.0, 0.0]);
    }

    /// Draws the view behind what is in this area of its hole. What is drawn there next changes the colours that are there, and
    /// has none in a hole.
    pub(super) fn fill_hole(&mut self, a: Area) {
        let Some(h) = &mut self.on.hole else { return };
        let a = cut(a, h.rect);
        if empty(a) || h.filled.iter().any(|f| cut(*f, a) == a) {
            return;
        }
        h.filled.push(a);
        let ([l, t, r, b], [pl, pt, pr, pb]) = (floats(h.rect), floats(h.part));
        let pace = [(pr - pl) / (r - l), (pb - pt) / (b - t)];
        let from = corners(a).map(|[x, y]| [pl + (x - l) * pace[0], pt + (y - t) * pace[1]]);
        let cells = [pl, pt, pr - 1.0, pb - 1.0];
        let s = self.on.scale as f32;
        self.quad(Kind::Fill, Quad { at: corners(a), from, clip: a, cells, what: [VIEW, 0, 0, 0], how: [pace[0] / s, pace[1] / s, 0.0, 0.0] });
    }

    /// A quad of black cells. Black over gray is black and so is the gray of black, so among grays it waits for the last of them:
    /// the fog has a black edge beside every few grays, and each would have the next gray copy the screen again.
    fn black(&mut self, mut q: Quad) {
        if self.on.since_copy.is_none() {
            return self.quad(Kind::Over, q);
        }
        self.place(&mut q);
        self.say(Kind::Over, &mut q);
        self.on.read_back = false;
        self.on.blacks.push(q);
    }

    /// Draws the blacks that wait.
    pub(super) fn put_blacks(&mut self) {
        for q in std::mem::take(&mut self.on.blacks) {
            self.drew_at(q.clip);
            self.push(Kind::Over, q);
        }
    }

    /// The screen changed in this area.
    pub(super) fn drew(&mut self, a: Area) {
        self.drew_at(self.placed(a));
    }

    fn drew_at(&mut self, a: Area) {
        self.on.read_back = false;
        let [l, t, r, b] = self.on.used;
        self.on.used = if empty(self.on.used) { a } else { [l.min(a[0]), t.min(a[1]), r.max(a[2]), b.max(a[3])] };
        if let Some(s) = &mut self.on.since_copy {
            s.push(a);
        }
    }

    /// Makes what is drawn so far in this area readable to a gray. The fog's grays are apart from one another, so that one copy
    /// serves them all.
    fn copy_for(&mut self, a: Area) {
        self.fill_hole(a);
        let a = cut(self.placed(a), [0, 0, self.on.size.0 as i32, self.on.size.1 as i32]);
        // past this many areas a copy costs less than the search
        const MANY: usize = 4096;
        let clear = self.on.since_copy.as_ref().is_some_and(|s| s.len() < MANY && s.iter().all(|b| empty(cut(a, *b))));
        if !clear {
            self.put_blacks();
            self.on.steps.push(Step::Copy(Vec::new()));
            self.on.since_copy = Some(Vec::new());
        }
        if let Some(Step::Copy(areas)) = self.on.steps.iter_mut().rev().find(|s| matches!(s, Step::Copy(_))) {
            areas.push(a);
        }
    }

    fn flat(&mut self, a: Area, colour: u8) {
        let a = cut(a, self.all());
        if empty(a) {
            return;
        }
        let q = Quad { at: corners(a), from: [[0.0; 2]; 4], clip: a, cells: [0.0; 4], what: [FLAT, 0, colour as u32, 0], how: [1.0, 1.0, 0.0, 0.0] };
        if colour == 0 {
            self.black(q);
        } else {
            self.quad(Kind::Over, q);
        }
    }

    fn shape(&mut self, kind: Kind, a: Area, what: [u32; 4], how: [f32; 4]) {
        let a = cut(a, self.all());
        if !empty(a) {
            self.quad(kind, Quad { at: corners(a), from: [[0.0; 2]; 4], clip: a, cells: [0.0; 4], what, how });
        }
    }

    fn kept_slot(&mut self, p: &Rc<Picture>) -> Option<Slot> {
        let key = Rc::as_ptr(p);
        if let Some((_, s)) = self.kept_slots.get(&key) {
            return *s;
        }
        let s = self.kept.add(&self.device, &self.queue, p);
        self.kept_slots.insert(key, (p.clone(), s));
        s
    }

    pub(super) fn frame_slot(&mut self, p: &Rc<Picture>) -> Option<Slot> {
        let key = Rc::as_ptr(p);
        if let Some((_, s)) = self.frame_slots.get(&key) {
            return *s;
        }
        let s = self.frame.add(&self.device, &self.queue, p);
        self.frame_slots.insert(key, (p.clone(), s));
        s
    }

    /// The cells of a part of a target, as the rasteriser holds them now. A target is as large as the frame however little of it
    /// is used, so only the part shown is sent.
    fn target_slot(&mut self, r: &mut Renderer, name: &str, part: Area) -> Option<Slot> {
        if let Some((sent, s)) = self.target_slots.get(name) {
            if *sent == part {
                return *s;
            }
        }
        let t = r.targets.get(name)?;
        let [w, h] = [part[2] - part[0], part[3] - part[1]];
        let slot = if w <= PAGE as i32 && h <= PAGE as i32 {
            let row = |y: i32| (y * t.w + part[0]) as usize..(y * t.w + part[2]) as usize;
            let pix = (part[1]..part[3]).flat_map(|y| &t.pix[row(y)]).copied().collect();
            self.frame.add(&self.device, &self.queue, &Picture { w, h, pix, owners: t.owners(part), ..Default::default() })
        } else {
            None
        };
        self.target_slots.insert(name.to_string(), (part, slot));
        slot
    }

    /// The rasteriser drew on a target: what was sent of it is stale.
    pub fn target_changed(&mut self, name: &str) {
        self.target_slots.remove(name);
    }

    /// A picture's cells with its top left at `at`'s.
    pub(super) fn put_picture(&mut self, s: Slot, in_frame: bool, whole: bool, at: Area, clip: Area, how: [f32; 4]) {
        let what = PICTURE | if in_frame { FRAME_PAGE } else { 0 } | if whole { WHOLE } else { 0 };
        self.put_cells(Kind::Over, s, at, clip, [what, s.page, 0, 0], how);
    }

    fn put_cells(&mut self, kind: Kind, s: Slot, at: Area, clip: Area, what: [u32; 4], how: [f32; 4]) {
        let clip = cut(cut(at, clip), self.all());
        if empty(clip) {
            return;
        }
        if kind == Kind::Gray {
            self.copy_for(clip);
        }
        let from = [s.x as i32, s.y as i32, (s.x + s.w) as i32, (s.y + s.h) as i32];
        let cells = floats([from[0], from[1], from[2] - 1, from[3] - 1]);
        let q = Quad { at: corners(at), from: corners(from), clip, cells, what, how };
        if s.black && kind == Kind::Over && what[0] & 0xff == PICTURE && how[1] == 1.0 {
            self.black(q);
        } else {
            self.quad(kind, q);
        }
    }

    /// The cells of a target with its top left at `(x, y)`, and black around it, over the area.
    pub(super) fn blit(&mut self, r: &mut Renderer, a: Area, source: &str, x: i32, y: i32) {
        if self.on.name != source && self.holds(source) {
            return self.blit_surface(a, source, x, y);
        }
        // what is put on a surface from itself is put there from a copy
        self.read(r, source);
        let on = cut(a, self.all());
        let at = r.targets.get(source).map_or([0; 4], |t| cut(on, [x, y, x.saturating_add(t.w), y.saturating_add(t.h)]));
        let slot = if empty(at) { None } else { self.target_slot(r, source, [at[0] - x, at[1] - y, at[2] - x, at[3] - y]) };
        if slot.is_none() || at != on {
            self.flat(a, 0);
        }
        if let Some(s) = slot {
            self.put_picture(s, true, true, at, a, [1.0, 1.0, 0.0, 0.0]);
        }
    }

    /// `blit` from another surface.
    fn blit_surface(&mut self, a: Area, source: &str, x: i32, y: i32) {
        let on = cut(a, self.all());
        let Some(i) = self.aside.iter().position(|s| s.name == source) else { return };
        let (w, h) = (self.aside[i].size.0 as i32, self.aside[i].size.1 as i32);
        let at = cut(on, [x, y, x.saturating_add(w), y.saturating_add(h)]);
        if empty(at) || at != on {
            self.flat(a, 0);
        }
        if empty(at) {
            return;
        }
        let from = [at[0] - x, at[1] - y, at[2] - x, at[3] - y];
        if self.aside[i].hole.is_some() {
            let was = self.on.name.clone();
            self.draw_on(source);
            self.fill_hole(from);
            self.draw_on(&was);
        }
        if self.aside.iter().any(|s| s.name == source && s.waits()) {
            // a copy shows what is on it so far
            self.flush();
        }
        let Some(s) = self.aside.iter_mut().find(|s| s.name == source) else { return };
        self.uses += 1;
        s.last_use = self.uses;
        let (texture, altered, from) = (s.screen.flat.clone(), s.altered, from.map(|v| v * s.scale as i32));
        let all = at == [0, 0, self.on.size.0 as i32, self.on.size.1 as i32];
        self.on.altered = altered || self.on.altered && !all;
        if self.source.as_ref().is_some_and(|t| !std::sync::Arc::ptr_eq(t, &texture)) {
            self.flush();
        }
        self.source = Some(texture);
        let cells = floats([from[0], from[1], from[2] - 1, from[3] - 1]);
        self.quad(Kind::Over, Quad { at: corners(at), from: corners(from), clip: at, cells, what: [SURFACE, 0, 0, 0], how: [1.0, 1.0, 0.0, 0.0] });
    }

    #[allow(clippy::too_many_arguments)]
    fn put(&mut self, p: &Rc<Picture>, slot: Option<Slot>, in_frame: bool, x: i32, y: i32, clip: Area, way: Way) {
        let Some(s) = slot else { return };
        let (l, t) = (x.wrapping_sub(p.xo), y.wrapping_sub(p.yo));
        let at = [l, t, l.saturating_add(p.w), t.saturating_add(p.h)];
        let page = if in_frame { FRAME_PAGE } else { 0 };
        let pic = PICTURE | page;
        let plain = [1.0, 1.0, 0.0, 0.0];
        let (kind, what, how) = match way {
            Way::Copy => (Kind::Over, pic, plain),
            Way::Whole => (Kind::Over, pic | WHOLE, plain),
            Way::Blend => (Kind::Over, pic, [1.0, 0.5, 0.0, 0.0]),
            Way::Gray => (Kind::Gray, pic, plain),
            Way::Rows(less, not) => (Kind::Lighten, LIGHTEN_ROWS | page, [0.0, 0.0, less as f32, not as f32]),
            Way::Lit(row) => (Kind::Over, pic, [1.0 + (row & 31) as f32 / 30.0, 1.0, 0.0, 0.0]),
            Way::Erase(parity) => (Kind::Over, pic | CHECKED | BLACK, [1.0, 1.0, (parity & 1) as f32, 0.0]),
        };
        self.put_cells(kind, s, at, clip, [what, s.page, 0, 0], how);
    }

    /// A picture whose foot is at `at`, as the scripts have its thing drawn. `top` is how far the picture and its layers reach above it.
    #[allow(clippy::too_many_arguments)]
    fn put_posed(&mut self, p: &Picture, s: Slot, what: u32, alpha: f32, at: [i32; 2], top: i32) {
        let (look, shadow) = (self.looks.own, self.looks.shadow);
        let by = self.moved(&look, if shadow { 0.0 } else { look.up });
        let pose = look.pose(shadow, top as f32);
        let place = |u: i32, v: i32| {
            let [x, y] = pose([(u - p.xo) as f32, (v - p.yo) as f32]);
            [at[0] as f32 + by[0] + x, at[1] as f32 + by[1] + y]
        };
        // the rows above the first one that has the picture's own paint
        let row = |part: f32| p.yo.saturating_sub((part * top as f32).round() as i32).clamp(0, p.h);
        let (first, above) = look.split.filter(|_| !shadow).map_or((0, look.paint), |(part, above)| (row(part), above));
        let mut rows = vec![0, first, p.h];
        if look.bend != [0.0; 2] {
            let n = parts(if shadow { look.bend.map(|b| b / 2.0) } else { look.bend });
            rows.extend((0..n).map(|k| row(k as f32 / n as f32)));
            rows.sort_unstable();
        }
        for (t, b) in rows.iter().copied().zip(rows[1..].iter().copied()) {
            let paint = if t < first { above } else { look.paint };
            let (tint, alpha) = if shadow { (0, alpha * look.shadow) } else { (paint.code(), alpha * paint.alpha) };
            let at = [place(0, t), place(p.w, t), place(p.w, b), place(0, b)];
            let edge = |k: usize, of: fn(f32, f32) -> f32| at.iter().map(|c| c[k]).reduce(of).unwrap_or(0.0);
            let bounds = [edge(0, f32::min).floor(), edge(1, f32::min).floor(), edge(0, f32::max).ceil(), edge(1, f32::max).ceil()].map(|v| v as i32);
            let clip = cut(cut(bounds, self.cut_of(self.looks.view)), self.all());
            if t >= b || alpha == 0.0 && (shadow || !look.solid) || empty(clip) {
                continue;
            }
            let from = [s.x as i32, s.y as i32 + t, (s.x + s.w) as i32, s.y as i32 + b];
            let cells = floats([from[0], from[1], from[2] - 1, from[3] - 1]);
            self.quad(Kind::Over, Quad { at, from: corners(from), clip, cells, what: [what, s.page, tint, 0], how: [1.0, alpha, paint.shade, 0.0] });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn sprite(&mut self, r: &mut Renderer, kind: &str, name: &str, x: i32, y: i32, arg: i32, clip: Area) {
        // the pictures of the game's files stay sent; the ones made in play are sent in each frame that shows them
        let made = name.starts_with('@') || name.starts_with('?') || name.starts_with("target:");
        if let Some(target) = name.strip_prefix("target:") {
            self.read(r, target);
        }
        let Some(p) = r.picture_or_target(name) else { return };
        let layered = !p.layers.is_empty();
        let layers: Vec<Rc<Picture>> = if !layered {
            vec![p.clone()]
        } else if let Some(l) = self.layers.get(&Rc::as_ptr(&p)) {
            l.1.clone()
        } else {
            let l: Vec<_> = p.layers.iter().cloned().map(Rc::new).collect();
            self.layers.insert(Rc::as_ptr(&p), (p.clone(), l.clone()));
            l
        };
        let posed = matches!(kind, "sprite" | "sprite_opaque" | "sprite_blend") && self.looks.own != Look::default();
        let top = layers.iter().map(|l| l.yo).max().unwrap_or(0);
        for l in &layers {
            let own = if layered && l.blend != 0 { Way::Blend } else { Way::Copy };
            let way = match kind {
                "sprite" => own,
                "sprite_opaque" if !layered && p.compressed == 0 => Way::Whole,
                "sprite_opaque" => own,
                "sprite_blend" => Way::Blend,
                "sprite_gray" | "sprite_erase" if p.compressed != 0 || (layered && l.compressed != 0) => continue,
                "sprite_gray" => Way::Gray,
                "sprite_shadow" => Way::Rows(79, -1),
                "sprite_lit" if layered => Way::Blend,
                "sprite_lit" if p.compressed != 0 => Way::Lit(arg),
                "sprite_lit" => Way::Rows(0, arg),
                _ => Way::Erase(arg),
            };
            // these two read every cell of the picture but the ones the operation names
            let every = matches!(way, Way::Rows(0, _));
            let slot = if made { self.frame_slot(l) } else { self.kept_slot(l) };
            if every {
                let Some(s) = slot else { continue };
                let (left, top) = (x.wrapping_sub(l.xo), y.wrapping_sub(l.yo));
                let page = if made { FRAME_PAGE } else { 0 };
                let at = [left, top, left.saturating_add(l.w), top.saturating_add(l.h)];
                self.put_cells(Kind::Lighten, s, at, clip, [LIGHTEN_ROWS | page | WHOLE, s.page, 0, 0], [0.0, 0.0, 0.0, arg as f32]);
            } else if let (true, Some(s)) = (posed, slot) {
                let what = PICTURE | if made { FRAME_PAGE } else { 0 } | if matches!(way, Way::Whole) { WHOLE } else { 0 };
                self.put_posed(l, s, what, if matches!(way, Way::Blend) { 0.5 } else { 1.0 }, [x, y], top);
            } else {
                self.put(l, slot, made, x, y, clip, way);
            }
        }
    }

    fn text(&mut self, r: &mut Renderer, f: &[&str]) {
        if f.len() < 7 || f[6] == "-" {
            return;
        }
        let name = name_str(&decode_name(f[0]));
        let Some(font) = r.font(&name) else { return };
        let ink = |i: usize| pnum(f[i]) as u8 as u32;
        let colours = ink(1) | ink(2) << 8 | ink(3) << 16;
        let (mut pen, y) = (pnum(f[4]), pnum(f[5]) - font.rise);
        for c in decode_name(f[6]).into_iter().take_while(|&c| c != 0 && c != 10) {
            let Some((w, base)) = font.glyph(c) else { continue };
            let h = font.height;
            let key = (name.clone(), c);
            let slot = match self.glyphs.get(&key) {
                Some(s) => *s,
                None => {
                    let pix = (0..(w * h).max(0) as usize).map(|i| font.bit(base, i) as u8).collect();
                    let s = self.kept.add(&self.device, &self.queue, &Picture { w, h, pix, ..Default::default() });
                    self.glyphs.insert(key, s);
                    s
                }
            };
            if let Some(s) = slot {
                let at = [pen, y, pen + w, y + h];
                self.put_cells(Kind::Over, s, at, at, [GLYPH, s.page, colours, 0], [1.0, 1.0, 0.0, 0.0]);
            }
            pen += w;
        }
    }

    fn terrain(&mut self, r: &mut Renderer, a: Area, f: &[&str]) {
        if f.len() < 3 {
            return;
        }
        let name = name_str(&decode_name(f[0]));
        let (sx, sy) = (pnum(f[1]), pnum(f[2]));
        r.cur_map = Some(name.clone());
        r.scroll = (sx, sy);
        let Some(map) = r.map(&name) else { return };
        if !self.terrain.as_ref().is_some_and(|t| Rc::ptr_eq(&t.map, &map)) {
            // the steps so far may show the other map
            self.flush();
            let Some(t) = self.send_terrain(map.clone()) else { return };
            self.terrain = Some(t);
        }
        if !self.on.started && self.on.since_copy.is_none() && a[0].saturating_add(sx) >= 128 && a[1].saturating_add(sy) >= 32 {
            let a = cut(a, [0, 0, self.on.size.0 as i32, self.on.size.1 as i32]);
            self.on.covered = if empty(a) { [0; 4] } else { a };
        }
        let on = cut(a, self.all());
        if !empty(on) {
            let cells = [map.grid_w().max(1) as f32, map.grid_h().max(1) as f32, 0.0, 0.0];
            let how = [sx.wrapping_sub(128) as f32, sy.wrapping_sub(32) as f32, 0.0, 0.0];
            self.quad(Kind::Over, Quad { at: corners(on), from: [[0.0; 2]; 4], clip: on, cells, what: [TERRAIN, 0, 0, 0], how });
        }
        self.ground(a, sx.wrapping_sub(128), sy.wrapping_sub(32));
    }

    fn send_terrain(&self, map: Rc<Tnt>) -> Option<Terrain> {
        // the shader's TILES_ACROSS
        const WIDE: u32 = 256;
        let most = self.device.limits().max_texture_dimension_2d;
        let (w, h) = (map.grid_w().max(1) as u32, map.grid_h().max(1) as u32);
        let places: Vec<u16> = (0..h as i32).flat_map(|y| (0..w as i32).map(move |x| (x, y))).map(|(x, y)| map.tile_at(x, y) as u16).collect();
        let rows = (places.iter().copied().max().unwrap_or(0) as u32 + 1).div_ceil(WIDE);
        if w > most || h > most || rows * 32 > most || WIDE * 32 > most {
            return None;
        }
        let mut tiles = vec![0u8; (WIDE * 32 * rows * 32) as usize];
        for (i, row) in tiles.as_chunks_mut::<32>().0.iter_mut().enumerate() {
            let (i, line) = (i as u32 % WIDE, i as u32 / WIDE);
            map.tile_row((line / 32 * WIDE + i) as i32, (line % 32) as usize, 0, row);
        }
        let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        let send = |label, size: (u32, u32), format, bytes: &[u8], each: u32| {
            let t = texture(&self.device, label, size, format, usage);
            let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.0 * each), rows_per_image: Some(size.1) };
            self.queue.write_texture(t.as_image_copy(), bytes, layout, t.size());
            t.create_view(&Default::default())
        };
        let places: Vec<u8> = places.iter().flat_map(|t| t.to_le_bytes()).collect();
        Some(Terrain {
            tile_map: send("tile map", (w, h), wgpu::TextureFormat::R16Uint, &places, 2),
            tiles: send("tiles", (WIDE * 32, rows * 32), wgpu::TextureFormat::R8Uint, &tiles, 1),
            map,
        })
    }

    /// The runs of pixels that `draw` gives one at a time, as `put` draws them.
    fn runs(&mut self, draw: impl FnOnce(&mut Target, [i32; 2], &mut dyn FnMut(i32, i32)), put: impl Fn(&mut GpuRenderer, Area)) {
        let mut runs: Vec<Area> = Vec::new();
        // the size alone bounds a line; no pixel is written
        let [l, u, r, b] = self.all();
        let mut t = Target { w: r - l, h: b - u, pix: Vec::new(), ext: None, own: None };
        draw(&mut t, [-l, -u], &mut |x, y| match runs.last_mut() {
            Some(r) if y == r[1] && r[3] == y + 1 && x == r[2] => r[2] += 1,
            Some(r) if x == r[0] && r[2] == x + 1 && y == r[3] => r[3] += 1,
            Some(r) if x == r[0] && r[2] == x + 1 && y == r[1] - 1 => r[1] -= 1,
            _ => runs.push([x, y, x + 1, y + 1]),
        });
        for [x0, y0, x1, y1] in runs {
            put(self, [x0 + l, y0 + u, x1 + l, y1 + u]);
        }
    }

    fn lines(&mut self, clip: Clip, lines: &[[i32; 4]], put: impl Fn(&mut GpuRenderer, Area)) {
        self.runs(
            |t, [x, y], dot| {
                let clip = Clip { l: clip.l + x, t: clip.t + y, r: clip.r + x, b: clip.b + y };
                for &[ax, ay, bx, by] in lines {
                    let at = [ax + x, ay + y, bx + x, by + y];
                    draw_line(t, &clip, at[0], at[1], at[2], at[3], |_, x, y| dot(x, y));
                }
            },
            put,
        );
    }

    /// Whole faces of a picture or one colour, on four corners each, with which way they face (`heights::facing`).
    pub(super) fn faces(&mut self, faces: &[([[f32; 2]; 4], u32)], clip: Area, flat: Option<u8>, p: Option<(&Rc<Picture>, bool)>) {
        let clip = cut(clip, self.all());
        let slot = p.and_then(|(p, made)| if made { self.frame_slot(p) } else { self.kept_slot(p) });
        for (at, facing) in faces.iter().filter(|f| faces_viewer(&f.0)) {
            let how = [1.0, 1.0, 0.0, 0.0];
            if let Some(c) = flat {
                self.quad(Kind::Over, Quad { at: *at, from: [[0.0; 2]; 4], clip, cells: [0.0; 4], what: [FLAT, 0, c as u32, *facing], how });
            } else if let Some(s) = slot {
                let from = [s.x as i32, s.y as i32, (s.x + s.w) as i32, (s.y + s.h) as i32];
                let cells = floats([from[0], from[1], from[2] - 1, from[3] - 1]);
                let page = if p.is_some_and(|p| p.1) { FRAME_PAGE } else { 0 };
                // the rasteriser's last row and column have no width
                let from = corners([from[0], from[1], from[2] - 1, from[3] - 1]);
                self.quad(Kind::Over, Quad { at: *at, from, clip, cells, what: [PICTURE | WHOLE | page, s.page, 0, *facing], how });
            }
        }
    }

    fn turned_picture(&mut self, r: &mut Renderer, a: Area, f: &[&str]) {
        if f.len() < 6 {
            return;
        }
        let made = f[0].starts_with('@') || f[0].starts_with('?') || f[0].starts_with("target:");
        if let Some(target) = f[0].strip_prefix("target:") {
            self.read(r, target);
        }
        let Some(p) = r.picture_or_target(f[0]) else { return };
        let slot = if made { self.frame_slot(&p) } else { self.kept_slot(&p) };
        let Some(s) = slot else { return };
        let at: [[f32; 2]; 4] = std::array::from_fn(|i| pair(f[1 + i])).map(|(x, y)| [x as f32, y as f32]);
        let mut from = [[0, 0], [p.w - 1, 0], [p.w - 1, p.h - 1], [0, p.h - 1]];
        if f[5] != "-" {
            let n: Vec<i32> = f[5].split(',').map(pnum).collect();
            if n.len() < 8 {
                return;
            }
            from = std::array::from_fn(|i| [n[2 * i], n[2 * i + 1]]);
        }
        // the corners name cells, and the far ones' own width counts too
        let far: [i32; 2] = std::array::from_fn(|k| from.iter().map(|c| c[k]).max().unwrap_or(0));
        let from = from.map(|c| [(s.x as i32 + c[0] + (c[0] == far[0]) as i32) as f32, (s.y as i32 + c[1] + (c[1] == far[1]) as i32) as f32]);
        let cells = [s.x as f32, s.y as f32, (s.x + s.w - 1) as f32, (s.y + s.h - 1) as f32];
        let clip = cut(a, self.all());
        if !empty(clip) && faces_viewer(&at) {
            self.quad(Kind::Over, Quad { at, from, clip, cells, what: [PICTURE | WHOLE | if made { FRAME_PAGE } else { 0 }, s.page, 0, 0], how: [1.0, 1.0, 0.0, 0.0] });
        }
    }

    /// An operation on the surface that is drawn on, by its words.
    pub fn item(&mut self, r: &mut Renderer, tk: &[&str]) {
        if self.on.taken {
            self.make_room();
        }
        self.draw_item(r, tk);
        // the screen has in its next frame what found no room in this one, but nothing draws this target again
        if self.on.taken && self.make_room() {
            self.draw_item(r, tk);
        }
    }

    fn draw_item(&mut self, r: &mut Renderer, tk: &[&str]) {
        if tk.len() < 6 {
            return;
        }
        if self.looks.shadow && self.looks.own.shadow == 0.0 {
            return;
        }
        let a: Area = self.cut_of(std::array::from_fn(|i| pnum(tk[2 + i])));
        let clip = Clip { l: a[0], t: a[1], r: a[2].wrapping_sub(1), b: a[3].wrapping_sub(1) };
        let f = &tk[6..];
        let arg = |i: usize| f.get(i).map_or(0, |s| pnum(s));
        let screen = self.all();
        let lighten = |g: &mut GpuRenderer, a: Area, row: i32| g.shape(Kind::Lighten, a, [FLAT, 0, 0, 0], [row as f32 / 30.0, 0.0, 0.0, 0.0]);
        match tk[0] {
            "clear" => self.flat(screen, arg(0) as u8),
            "fill" => self.flat(a, arg(0) as u8),
            "pixel" => self.flat(cut(a, [arg(0), arg(1), arg(0).saturating_add(1), arg(1).saturating_add(1)]), arg(2) as u8),
            "gray" => {
                let a = cut(a, screen);
                if !empty(a) {
                    self.copy_for(a);
                    self.shape(Kind::Gray, a, [FLAT, 0, 0, 0], [0.0; 4]);
                }
            }
            "fade" => {
                let level = arg(0);
                let by = (level.max(-32) + 32) as f32 * SHADE_STEP;
                if level >= 0 {
                    lighten(self, a, level.min(31));
                } else if by > 1.0 {
                    lighten(self, a, ((by - 1.0) * 30.0) as i32);
                } else {
                    self.shape(Kind::Over, a, [DARKEN, 0, 0, 0], [0.0, 1.0 - by, 0.0, 0.0]);
                }
            }
            "dither" => self.shape(Kind::Over, a, [FLAT | CHECKED, 0, 0, 0], [1.0, 1.0, (arg(0) & 1) as f32, 0.0]),
            "outline" | "outline_lit" => {
                let (l, t, rr, b, c) = (arg(0), arg(1), arg(2), arg(3), arg(4));
                let sides = [[l, t, rr, t], [rr, t, rr, b], [l, b, rr, b], [l, t, l, b]];
                if tk[0] == "outline" {
                    self.lines(clip, &sides, |g, a| g.flat(a, c as u8));
                } else {
                    self.lines(clip, &sides, |g, a| lighten(g, a, c & 31));
                }
            }
            "line" => self.lines(clip, &[[arg(0), arg(1), arg(2), arg(3)]], |g, a| g.flat(a, arg(4) as u8)),
            "circle" | "circle_dashed" => {
                let (cx, cy, radius, c) = (arg(0), arg(1), arg(2), arg(3) as u8);
                let dashed = tk[0] == "circle_dashed";
                let (count, first) = if dashed { (arg(4).min(65536), arg(5)) } else { (32, 1) };
                if count < 1 {
                    return;
                }
                let step = 65536 / count;
                let at = |k: i32| {
                    let angle = k * step;
                    (circ_cos(&r.sin_t, angle, radius).wrapping_add(cx), circ_sin(&r.sin_t, angle, radius).wrapping_add(cy))
                };
                let mut from = (cx.wrapping_add(radius), cy);
                let mut sides = Vec::new();
                for k in 1..=65536 / step {
                    let to = at(k);
                    if !dashed || first.wrapping_add(k - 1) & 1 != 0 {
                        sides.push([from.0, from.1, to.0, to.1]);
                    }
                    from = to;
                }
                self.lines(clip, &sides, |g, a| g.flat(a, c));
            }
            "polygon" => {
                let v: Vec<EV> = f.iter().skip(1).map(|s| pair(s)).map(|(x, y)| EV { x, y, a: [0; 4] }).collect();
                let c = cut(a, screen);
                self.runs(
                    |_, [x, y], dot| {
                        let v: Vec<EV> = v.iter().map(|p| EV { x: p.x + x, y: p.y + y, a: [0; 4] }).collect();
                        let c = Clip { l: c[0] + x, t: c[1] + y, r: c[2] + x, b: c[3] + y };
                        fill_spans_x(&v, &c, c.l, c.r, |x, y, _| dot(x, y))
                    },
                    |g, a| g.flat(a, arg(0) as u8),
                );
            }
            "blit" => self.blit(r, a, f.first().copied().unwrap_or(""), arg(1), arg(2)),
            "copy" => {
                let [sx0, sy0, sx1, sy1, dx, dy]: [i32; 6] = std::array::from_fn(|i| arg(1 + i));
                let to = [dx, dy, dx.wrapping_add(sx1.wrapping_sub(sx0)).wrapping_add(1), dy.wrapping_add(sy1.wrapping_sub(sy0)).wrapping_add(1)];
                self.blit(r, cut(a, to), f.first().copied().unwrap_or(""), dx.wrapping_sub(sx0), dy.wrapping_sub(sy0));
            }
            "pixels" => {
                let Some(p) = r.pics.get(f.first().copied().unwrap_or("")).cloned() else { return };
                if let Some(s) = self.frame_slot(&p) {
                    let at = [a[0], a[1], a[0].saturating_add(p.w), a[1].saturating_add(p.h)];
                    self.put_picture(s, true, true, at, a, [1.0, 1.0, 0.0, 0.0]);
                }
                if self.on.taken && (a[0], a[1]) == (0, 0) {
                    // the size of the target as a picture, once the rasteriser has it again
                    r.target_mut(&self.on.name).ext = Some((p.w, p.h));
                }
            }
            "quad" => self.turned_picture(r, a, f),
            "text" => self.text(r, f),
            "terrain" => self.terrain(r, a, f),
            "projectile" | "debris" => self.piece(r, tk[0], a, f),
            "shard" => self.shard(r, a, f),
            kind if kind.starts_with("sprite") => self.sprite(r, kind, f.first().copied().unwrap_or(""), arg(1), arg(2), arg(3), a),
            _ => {}
        }
    }
}
