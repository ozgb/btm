//! The 3D items: model, cargo, projectile, debris and shard.

use crate::formats::{Model, Picture};
use crate::raster::*;
use std::rc::Rc;

pub const K_TURN: f64 = f64::from_bits(0x3F1921FB54442C5A);

#[inline]
pub fn whole(v: i32) -> i32 {
    (v >> 16) as i16 as i32
}

fn rot2(u: i32, w: i32, a: i32) -> (i32, i32) {
    if a == 0 {
        return (u, w);
    }
    let t = (a as i16 as f64) * K_TURN;
    let (s, c) = (t.sin(), t.cos());
    let (uf, wf) = (u as f64, w as f64);
    let r0 = (uf * c - wf * s).round_ties_even();
    let r1 = (uf * s + wf * c).round_ties_even();
    (r0 as i32, r1 as i32)
}

/// The sine and cosine of the three turns of a rotation step, taken once for many vertices.
type Trig = [(f64, f64); 3];

fn trig(a: [i32; 3]) -> Trig {
    let mut r = [(0.0, 1.0); 3];
    for i in 0..3 {
        let t = (a[i] as i16 as f64) * K_TURN;
        r[i] = (t.sin(), t.cos());
    }
    r
}

fn rot2t(u: i32, w: i32, a: i32, sc: (f64, f64)) -> (i32, i32) {
    if a == 0 {
        return (u, w);
    }
    let (s, c) = sc;
    let (uf, wf) = (u as f64, w as f64);
    let r0 = (uf * c - wf * s).round_ties_even();
    let r1 = (uf * s + wf * c).round_ties_even();
    (r0 as i32, r1 as i32)
}

fn rot_t(v: [i32; 3], a: [i32; 3], tr: &Trig) -> [i32; 3] {
    let (x1, y1) = rot2t(v[0], v[1], a[0], tr[0]);
    let (y2, z2) = rot2t(y1, v[2], a[2], tr[2]);
    let (x3, z3) = rot2t(x1, z2, a[1], tr[1]);
    [x3, y2, z3]
}

pub fn rot(v: [i32; 3], a0: i32, a1: i32, a2: i32) -> [i32; 3] {
    let (x1, y1) = rot2(v[0], v[1], a0);
    let (y2, z2) = rot2(y1, v[2], a2);
    let (x3, z3) = rot2(x1, z2, a1);
    [x3, y2, z3]
}

pub struct Pic2 {
    pub w: i32,
    pub h: i32,
    pub xo: i32,
    pub yo: i32,
    pub c: Vec<u8>,
    pub d: Vec<u8>,
    /// Each pixel's owner, as `Owners` has them; empty until something that has one is drawn.
    pub own: Vec<u8>,
}

impl Pic2 {
    fn new(w: i32, h: i32, xo: i32, yo: i32, fill: u8) -> Pic2 {
        let (w, h) = if (w.max(0) as i64) * (h.max(0) as i64) > (1 << 26) { (0, 0) } else { (w, h) };
        let n = (w.max(0) * h.max(0)) as usize;
        Pic2 { w, h, xo, yo, c: vec![fill; n], d: vec![0u8; n], own: Vec::new() }
    }
    /// Has room for owners from here on, if something with `any` is drawn.
    fn owning(&mut self, any: bool) {
        if any && self.own.is_empty() {
            self.own = vec![0; self.c.len()];
        }
    }
    /// The pixel was drawn in no player's colour.
    #[inline]
    fn free(&mut self, i: usize) {
        if let Some(o) = self.own.get_mut(i) {
            *o = 0;
        }
    }
    /// The owners, none if no pixel has one.
    fn owners(&mut self) -> Vec<u8> {
        if self.own.iter().all(|&o| o == 0) { Vec::new() } else { std::mem::take(&mut self.own) }
    }
}

#[derive(Clone, PartialEq)]
pub struct PField {
    pub name: String,
    pub flags: i32,
    pub t: [i32; 3],
    pub m: [i32; 3],
}

#[derive(Clone)]
pub struct MItem {
    pub model: String,
    pub x: i32,
    pub y: i32,
    pub w: [i32; 3],
    pub a: [i32; 3],
    pub colour: i32,
    pub build: f32,
    pub cloak: bool,
    pub light: [f32; 3],
    pub key: String,
    pub cache: u8,
    pub draw: String,
    pub pieces: Vec<PField>,
}

impl MItem {
    pub fn has(&self, c: char) -> bool {
        self.draw.contains(c)
    }
    pub fn id(&self) -> u32 {
        if self.key.starts_with('f') {
            0
        } else {
            self.key.parse::<i64>().map(|v| v as u32).unwrap_or(0)
        }
    }
}

/// `name_str` of `decode_name`, which for nearly every name is the name as it is.
fn spelled_name(s: &str) -> String {
    if s.is_ascii() && !s.contains('%') { s.to_string() } else { name_str(&decode_name(s)) }
}

/// A piece of an item: its name and seven numbers, with commas between. They are most of what a battle's frame has to be read.
fn pfield(p: &str) -> Option<PField> {
    let (name, rest) = p.split_once(',')?;
    let b = rest.as_bytes();
    let (mut n, mut from) = ([0; 7], 0);
    for (k, n) in n.iter_mut().enumerate() {
        let below = b.get(from) == Some(&b'-');
        let first = from + below as usize;
        let (mut at, mut v) = (first, 0);
        while let Some(d @ b'0'..=b'9') = b.get(at).filter(|_| at < first + 9) {
            v = v * 10 + (d - b'0') as i32;
            at += 1;
        }
        if at > first && matches!(b.get(at), None | Some(b',')) {
            *n = if below { -v } else { v };
        } else {
            // a long one, or none
            at = rest[from..].find(',').map_or(b.len(), |i| from + i);
            *n = pnum(&rest[from..at]);
        }
        if at == b.len() && k < 6 {
            return None;
        }
        from = at + 1;
    }
    let [flags, tx, ty, tz, mx, my, mz] = n;
    Some(PField { name: spelled_name(name), flags, t: [tx, ty, tz], m: [mx, my, mz] })
}

pub fn parse_mitem(f: &[&str]) -> Option<MItem> {
    if f.len() < 17 {
        return None;
    }
    let hex = |s: &str| u32::from_str_radix(s, 16).unwrap_or(0);
    let mut light = f[13].split(',').map(|s| f32::from_bits(hex(s)));
    let light = [light.next()?, light.next()?, light.next()?];
    // no list is made of an item's fields: there are some hundred models a frame, of a dozen pieces each
    let mut pieces = Vec::with_capacity(f.len() - 17);
    pieces.extend(f[17..].iter().filter_map(|p| pfield(p)));
    Some(MItem {
        model: name_str(&decode_name(f[1])).to_ascii_lowercase(),
        x: pnum(f[2]),
        y: pnum(f[3]),
        w: [pnum(f[4]), pnum(f[5]), pnum(f[6])],
        a: [pnum(f[7]), pnum(f[8]), pnum(f[9])],
        colour: pnum(f[10]),
        build: f32::from_bits(hex(f[11])),
        cloak: f[12] == "1",
        light,
        key: f[14].to_string(),
        cache: f[15].bytes().next().unwrap_or(b'n'),
        draw: f[16].to_string(),
        pieces,
    })
}

/// A piece of the item, in drawing order (last field first).
#[derive(Clone, Copy)]
pub struct PI {
    pub mi: usize,
    pub flags: i32,
}

impl PI {
    fn visible(&self) -> bool {
        self.flags & 1 != 0
    }
    fn kept(&self) -> bool {
        self.flags & 2 != 0
    }
}

pub struct Posed {
    pub verts: Vec<Vec<[i32; 3]>>,
    pub order: Vec<PI>,
}

pub fn pose(m: &Model, it: &MItem) -> Posed {
    let n = m.pieces.len();
    let mut fld: Vec<Option<&PField>> = vec![None; n];
    for f in &it.pieces {
        if let Some(i) = m.find(&f.name) {
            if fld[i].is_none() {
                fld[i] = Some(f);
            }
        }
    }
    // per piece: the three angles of its step and their sines and cosines
    let steps: Vec<([i32; 3], Trig)> = (0..n)
        .map(|qi| {
            let (t, _) = match fld[qi] {
                Some(f) => (f.t, f.m),
                None => ([0; 3], [0; 3]),
            };
            let (mut a0, mut a1, mut a2) = (t[2], t[1], t[0]);
            if m.pieces[qi].parent.is_none() {
                a0 = (a0.wrapping_add(it.a[0])) as i16 as i32;
                a1 = (a1.wrapping_add(it.a[1])) as i16 as i32;
                a2 = (a2.wrapping_add(it.a[2])) as i16 as i32;
            }
            ([a0, a1, a2], trig([a0, a1, a2]))
        })
        .collect();
    let mut verts = Vec::with_capacity(n);
    for p in 0..n {
        let mut out = Vec::with_capacity(m.pieces[p].verts.len());
        for v in &m.pieces[p].verts {
            let mut cur = *v;
            let mut q = Some(p);
            while let Some(qi) = q {
                let piece = &m.pieces[qi];
                if piece.parent.is_none() && qi != 0 {
                    // the siblings of the root are not stepped
                    break;
                }
                let mv = match fld[qi] {
                    Some(f) => f.m,
                    None => [0; 3],
                };
                let r = rot_t(cur, steps[qi].0, &steps[qi].1);
                cur = [
                    r[0].wrapping_add(mv[0]).wrapping_add(piece.offset[0]),
                    r[1].wrapping_add(mv[1]).wrapping_add(piece.offset[1]),
                    r[2].wrapping_add(mv[2]).wrapping_add(piece.offset[2]),
                ];
                q = piece.parent;
            }
            out.push(cur);
        }
        verts.push(out);
    }
    let mut order = Vec::new();
    for f in it.pieces.iter().rev() {
        if let Some(i) = m.find(&f.name) {
            order.push(PI { mi: i, flags: f.flags });
        }
    }
    Posed { verts, order }
}

#[inline]
fn proj(v: &[i32; 3]) -> (i32, i32, i32) {
    let px = whole(v[0]);
    let py = whole(v[1]);
    let pz = whole(v[2].wrapping_neg());
    (px, py, pz)
}

fn bounds(p: &Posed, pred: impl Fn(&PI) -> bool, f: impl Fn(i32, i32, i32) -> (i32, i32)) -> (i32, i32, i32, i32) {
    let (mut x0, mut x1, mut y0, mut y1) = (0, 0, 0, 0);
    for pi in &p.order {
        if !pred(pi) {
            continue;
        }
        for v in &p.verts[pi.mi] {
            let (px, py, pz) = proj(v);
            let (qx, qy) = f(px, py, pz);
            x0 = x0.min(qx);
            x1 = x1.max(qx);
            y0 = y0.min(qy);
            y1 = y1.max(qy);
        }
    }
    (x0, y0, x1, y1)
}

#[derive(Clone)]
enum Mode {
    Flat(u8),
    Shaded(u8),
    Tex(Rc<Picture>),
    LitTex(Rc<Picture>),
}

#[derive(Clone, Copy)]
struct FV {
    x: i32,
    y: i32,
    z: i32,
    s: i32,
}

fn tex_index(tw: i32, u: i32, v: i32) -> i64 {
    let t = match tw {
        8 | 16 | 32 | 64 | 128 => {
            let lg = tw.trailing_zeros() as i32;
            (v >> (16 - lg)) & !(tw - 1)
        }
        _ => (v >> 16).wrapping_mul(tw),
    };
    ((u >> 16).wrapping_add(t)) as i64
}

/// `ev` is a buffer for the face's corners, kept by the caller from face to face.
fn fill_face(pic: &mut Pic2, ev: &mut Vec<EV>, fv: &[FV], mode: &Mode, shade: &[u8], nodepth: bool) {
    let owned = matches!(mode, Mode::Tex(t) | Mode::LitTex(t) if !t.owners.is_empty());
    pic.owning(owned);
    match (pic.own.is_empty(), owned) {
        (true, _) => fill_face_in::<false, false>(pic, ev, fv, mode, shade, nodepth),
        (_, false) => fill_face_in::<true, false>(pic, ev, fv, mode, shade, nodepth),
        _ => fill_face_in::<true, true>(pic, ev, fv, mode, shade, nodepth),
    }
}

/// `OWN`: the picture has owners. `TEX`: so has the texture, and each pixel drawn takes the one of its texel.
fn fill_face_in<const OWN: bool, const TEX: bool>(pic: &mut Pic2, ev: &mut Vec<EV>, fv: &[FV], mode: &Mode, shade: &[u8], nodepth: bool) {
    let tex = match mode {
        Mode::Tex(t) | Mode::LitTex(t) => Some(&**t),
        _ => None,
    };
    ev.clear();
    for (i, v) in fv.iter().enumerate() {
        let (u, w) = match tex {
            Some(t) => match i & 3 {
                0 => (0, 0),
                1 => (t.w - 1, 0),
                2 => (t.w - 1, t.h - 1),
                _ => (0, t.h - 1),
            },
            None => (0, 0),
        };
        ev.push(EV { x: v.x, y: v.y, a: [v.z, v.s, u, w] });
    }
    // a texture 128 wide into a picture with no depth plane: every span twice, the second time 64 wide (Q5.6)
    let passes: &[i32] = match tex {
        Some(t) if nodepth && t.w == 128 => &[128, 64],
        _ => &[0],
    };
    for &tw_over in passes {
        let width = |t: &Picture| if tw_over != 0 { tw_over } else { t.w };
        match mode {
            Mode::Flat(col) => face_spans::<OWN, _>(pic, ev, nodepth, |_| (*col, 0)),
            Mode::Shaded(col) => face_spans::<OWN, _>(pic, ev, nodepth, |a| (shade[((((a[1] >> 16) << 8) + *col as i32) as usize) & 8191], 0)),
            Mode::Tex(t) => {
                let tw = width(t);
                face_spans::<OWN, _>(pic, ev, nodepth, |a| {
                    let i = tex_index(tw, a[2], a[3]);
                    let owner = if TEX && i >= 0 { t.owner(i as usize) } else { 0 };
                    (if i >= 0 { t.pix.get(i as usize).copied().unwrap_or(0) } else { 0 }, owner)
                })
            }
            Mode::LitTex(t) => {
                let tw = width(t);
                face_spans::<OWN, _>(pic, ev, nodepth, |a| {
                    let i = tex_index(tw, a[2], a[3]);
                    let owner = if TEX && i >= 0 { t.owner(i as usize) } else { 0 };
                    let texel = if i >= 0 { t.pix.get(i as usize).copied().unwrap_or(0) } else { 0 };
                    (if nodepth { texel } else { shade[(texel as i32 + (a[1] >> 16) * 256) as usize & 8191] }, owner)
                })
            }
        }
    }
}

/// The face's pixels that are not behind what the picture has, each the colour and owner that `texel` gives for its attributes.
#[inline]
fn face_spans<const OWN: bool, F: Fn(&[i32; 4]) -> (u8, u8)>(pic: &mut Pic2, ev: &[EV], nodepth: bool, texel: F) {
    let clip = Clip { l: 0, t: 0, r: pic.w - 1, b: pic.h - 1 };
    let w = pic.w;
    spans(ev, &clip, clip.l, clip.r, |y, x0, x1, mut a, step| {
        let row = (y * w + x0) as usize..(y * w + x1) as usize;
        let colors = &mut pic.c[row.clone()];
        let depths = &mut pic.d[row.clone()];
        let owners: &mut [u8] = if OWN { &mut pic.own[row] } else { &mut [] };
        for (i, (c, d)) in colors.iter_mut().zip(depths).enumerate() {
            let zb = (a[0] >> 16) as u8;
            if nodepth || zb >= *d {
                if !nodepth {
                    *d = zb;
                }
                let (color, owner) = texel(&a);
                *c = color;
                if OWN {
                    owners[i] = owner;
                }
            }
            for k in 0..4 {
                a[k] = a[k].wrapping_add(step[k]);
            }
        }
    });
}

fn trunc_i32(v: f64) -> i32 {
    if v.is_nan() || v >= 2147483648.0 || v <= -2147483649.0 {
        i32::MIN
    } else {
        v as i32
    }
}

fn face_normal(p: &[[i32; 3]], own: &[u16], ext: &[u16]) -> [f32; 3] {
    let mut it = own.iter().chain(ext.iter()).copied();
    let (Some(w0), Some(w1), Some(w2)) = (it.next(), it.next(), it.next()) else {
        return [0.0, 1.0, 0.0];
    };
    let (i0, i1, i2) = (w0 as usize, w1 as usize, w2 as usize);
    if i0 == i1 || i0 == i2 || i1 == i2 || i0 >= p.len() || i1 >= p.len() || i2 >= p.len() {
        return [0.0, 1.0, 0.0];
    }
    let mut a = [0f32; 3];
    let mut b = [0f32; 3];
    for k in 0..3 {
        a[k] = p[i0][k].wrapping_sub(p[i1][k]) as f32;
        b[k] = p[i2][k].wrapping_sub(p[i1][k]) as f32;
    }
    let m = |x: f32, y: f32, z: f32, w: f32| -> f32 { ((x as f64) * (y as f64) - (z as f64) * (w as f64)) as f32 };
    let c = [m(a[1], b[2], a[2], b[1]), m(a[2], b[0], a[0], b[2]), m(a[0], b[1], a[1], b[0])];
    let len = ((c[0] as f64) * (c[0] as f64) + (c[1] as f64) * (c[1] as f64) + (c[2] as f64) * (c[2] as f64)).sqrt();
    [(c[0] as f64 / len) as f32, (c[1] as f64 / len) as f32, (c[2] as f64 / len) as f32]
}

/// What a build effect draws at each height of a model (`-2` nothing, `-1` the model's own colour), and its outline's colour.
pub struct BuildBands {
    pub level: u8,
    pub low: u8,
    pub above: i32,
    pub below: i32,
    pub between: i32,
    pub outline: u8,
}

impl BuildBands {
    pub fn new(it: &MItem, tick: i32) -> BuildBands {
        let (ticks, id) = (tick as u32, it.id());
        let a = (id ^ 5).wrapping_add(ticks.wrapping_mul(33) / 30);
        let b = (id ^ 9).wrapping_add(ticks.wrapping_mul(57) / 30);
        let cc = |v: u32| -> u8 {
            if v & 16 != 0 {
                (0xAF - (v & 15)) as u8
            } else {
                (0xA0 + (v & 15)) as u8
            }
        };
        let (c1, c2) = (cc(a), cc(b));
        let alpha = trunc_i32((it.build * 255.0f32) as f64);
        // actions: -2 key, -1 unchanged
        let (level, above, below, between): (u8, i32, i32, i32) = if alpha > 235 {
            ((((alpha - 235) * 255) / 20) as u8, -2, -2, c1 as i32)
        } else if alpha > 200 {
            ((((alpha - 200) * 255) / 35) as u8, -2, -2, c1 as i32)
        } else if alpha > 115 {
            (((((115 - alpha) * 255) / 85) - 1) as u8, -2, c1 as i32, c2 as i32)
        } else if alpha > 30 {
            (((((30 - alpha) * 255) / 85) - 1) as u8, c1 as i32, -1, c2 as i32)
        } else {
            (((alpha * 255) / 30) as u8, -1, -1, c1 as i32)
        };
        let low = if level < 4 { 0 } else { level - 4 };
        BuildBands { level, low, above, below, between, outline: c2 }
    }
}

impl Renderer {
    /// What a face's texture name stands for, kept by the name as the face gives it.
    pub fn tex_name(&mut self, name: &str) -> Option<&TexName> {
        if !self.tex_names.contains_key(name) {
            let t = self.tex_lookup(name).map(|(file, entry)| {
                let gaf = self.gaf(&file);
                let n = gaf.as_ref().map(|g| g.entries[entry].frames.len()).unwrap_or(0);
                TexName { file: file.into(), entry, gaf, frames: vec![None; if n == COLOURS { 2 * n } else { n }] }
            });
            self.tex_names.insert(name.to_string(), t);
        }
        self.tex_names.get(name)?.as_ref()
    }

    fn tex_lookup(&mut self, name: &str) -> Option<(String, usize)> {
        if self.tex_index.is_none() {
            let files = self.vfs.list_files("textures");
            let idx = crate::ahead::index(files, |path| self.gaf(path));
            self.tex_index = Some(idx);
        }
        self.tex_index.as_ref().unwrap().get(&name.to_ascii_lowercase()).cloned()
    }

    /// The frame of an animated texture at the clock; None once a non-looping entry has ended.
    pub fn anim_frame(&mut self, file: &str, entry: usize) -> Option<usize> {
        let g = self.gaf(file)?;
        let e = &g.entries[entry];
        let key = (file.to_string(), entry);
        let st = self.anim.entry(key.clone()).or_insert_with(|| AnimState {
            at: 0,
            frame: 0,
            left: e.frames.first().map(|f| f.1).unwrap_or(0),
            ended: false,
        });
        // advance to the clock lazily: `ended`/`frame`/`left` hold the state at `at`
        let cycle: u64 = e.frames.iter().map(|f| (f.1 as u64).max(1)).sum::<u64>().max(1);
        let mut rem = self.clock.saturating_sub(st.at);
        st.at = st.at.max(self.clock);
        while rem > 0 && !st.ended {
            let cost = (st.left as u64).max(1);
            if rem < cost {
                st.left -= rem as u16;
                break;
            }
            rem -= cost;
            if st.frame + 1 < e.frames.len() {
                st.frame += 1;
                st.left = e.frames[st.frame].1;
            } else if e.looping != 0 {
                st.frame = 0;
                st.left = e.frames[0].1;
                rem %= cycle;
            } else {
                st.ended = true;
            }
        }
        if st.ended {
            None
        } else {
            Some(st.frame)
        }
    }

    /// The texture picture of a face's texture name; None when the face is flat. `owned`: a player texture is in a player's
    /// colour, and not the one frame every projectile has.
    fn texture(&mut self, name: &str, colour: i32, live: bool, owned: bool) -> Option<Rc<Picture>> {
        if let Some(p) = self.kept_texture(name, colour, live, owned) {
            return p;
        }
        let t = self.tex_name(name)?;
        let (file, entry, g) = (t.file.clone(), t.entry, t.gaf.clone()?);
        let nf = g.entries[entry].frames.len();
        let mut replaced = false;
        let frame = if nf == 1 {
            0
        } else if nf == 10 && file.ends_with("/logos.gaf") {
            if colour < 0 || colour >= 10 {
                return None;
            }
            replaced = owned && self.replaces(colour);
            colour as usize
        } else if nf >= 2 {
            if live {
                self.anim_frame(&file, entry)?
            } else {
                0
            }
        } else {
            return None;
        };
        let slot = if replaced { nf + frame } else { frame };
        if let Some(Some(p)) = self.tex_names.get(name).and_then(|t| t.as_ref()?.frames.get(slot)) {
            return p.clone();
        }
        let own = if replaced { self.replaced_frame(&file, entry, frame, false) } else { None };
        let p = own.or_else(|| self.gaf_frame(&file, &g.entries[entry].name, frame, None));
        if let Some(Some(t)) = self.tex_names.get_mut(name) {
            if let Some(kept) = t.frames.get_mut(slot) {
                *kept = Some(p.clone());
            }
        }
        p
    }

    /// `texture`'s answer with one look up, for the frame of a name that it has kept and that does not move with the clock.
    fn kept_texture(&self, name: &str, colour: i32, live: bool, owned: bool) -> Option<Option<Rc<Picture>>> {
        let t = self.tex_names.get(name)?.as_ref()?;
        let nf = t.gaf.as_ref()?.entries[t.entry].frames.len();
        let slot = if nf == 1 {
            0
        } else if nf == 10 && t.file.ends_with("/logos.gaf") {
            let c = usize::try_from(colour).ok().filter(|&c| c < 10)?;
            c + if owned && self.replaces(colour) { nf } else { 0 }
        } else if nf >= 2 && !live {
            0
        } else {
            return None;
        };
        t.frames.get(slot)?.clone()
    }

    fn face_mode(&mut self, tex: &Option<String>, colour_word: i32, colour: i32, live: bool) -> Result<(Mode, bool), ()> {
        // Ok((mode, flat)); Err: draws nothing (a textured face whose frame is missing)
        match tex {
            None => Ok((Mode::Flat(colour_word as u8), true)),
            Some(name) => {
                if let Some(Some(p)) = self.kept_texture(name, colour, live, true) {
                    return Ok((Mode::Tex(p), false));
                }
                if self.tex_name(name).is_none() {
                    return Ok((Mode::Flat(209), true));
                }
                match self.texture(name, colour, live, true) {
                    Some(p) => Ok((Mode::Tex(p), false)),
                    None => Err(()),
                }
            }
        }
    }

    /// Draw faces of the selected pieces, plain mode, into `pic` (origin taken from the picture).
    fn draw_plain(&mut self, pic: &mut Pic2, m: &Model, ps: &Posed, sel: &dyn Fn(&PI) -> bool, bias: i32, colour: i32, live: bool, nodepth: bool) {
        let (xo, yo) = (pic.xo, pic.yo);
        let (mut fv, mut ev) = (Vec::new(), Vec::new());
        for pi in ps.order.iter() {
            if !sel(pi) {
                continue;
            }
            let piece = &m.pieces[pi.mi];
            let start = if piece.selection != -1 { 1 } else { 0 };
            for prim in piece.prims.iter().skip(start) {
                let (mode, flat) = match self.face_mode(&prim.tex, prim.colour, colour, live) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                if !flat && prim.idx.len() != 4 {
                    continue;
                }
                let pv = &ps.verts[pi.mi];
                fv.clear();
                for &i in &prim.idx {
                    let v = match pv.get(i as usize) {
                        Some(v) => v,
                        None => continue,
                    };
                    let (px, py, pz) = proj(v);
                    fv.push(FV { x: px + xo, y: pz - (py >> 1) + yo, z: py + bias, s: 0 });
                }
                fill_face(pic, &mut ev, &fv, &mode, &self.tab.shade, nodepth);
            }
        }
    }

    pub fn shade_rows(&self, m: &Model, ps: &Posed, pi: &PI, light: [f32; 3]) -> Vec<u8> {
        let piece = &m.pieces[pi.mi];
        let nv = piece.verts.len();
        if pi.flags & 4 == 0 {
            return vec![15u8; nv];
        }
        let start = if piece.selection != -1 { 1 } else { 0 };
        let pv = &ps.verts[pi.mi];
        let mut sum = vec![[0f32; 3]; nv];
        let mut cnt = vec![0u32; nv];
        for prim in piece.prims.iter().skip(start) {
            let n = face_normal(pv, &prim.idx, &prim.ext);
            for &i in &prim.idx {
                let i = i as usize;
                if i < nv {
                    for k in 0..3 {
                        sum[i][k] += n[k];
                    }
                    cnt[i] += 1;
                }
            }
        }
        let mut rows = vec![0u8; nv];
        for i in 0..nv {
            let nrm = if cnt[i] > 0 {
                let c = cnt[i] as f32;
                [sum[i][0] / c, sum[i][1] / c, sum[i][2] / c]
            } else {
                [0.0; 3]
            };
            let d = (nrm[0] as f64 * light[0] as f64 + nrm[1] as f64 * light[1] as f64) + nrm[2] as f64 * light[2] as f64;
            rows[i] = (trunc_i32(5.0 * d) & 31) as u8;
        }
        rows
    }

    /// The kept picture of an item: lit or plain fills (`l`), doubled and shrunk or at its own size (`a`).
    fn build_kept(&mut self, m: &Model, ps: &Posed, it: &MItem, bias: i32, only_kept: bool, nodepth: bool) -> Pic2 {
        let b = bounds(ps, |p| p.visible(), |px, py, pz| (px, pz - (py >> 1)));
        let (x0, y0) = (b.0 - 2, b.1 - 2);
        let w = b.2 - x0 + 2;
        let h = b.3 - y0 + 2;
        let (xo, yo) = (-x0, -y0);
        let structure = it.has('s');
        let lit = structure && !it.has('l');
        let doubled = structure && !it.has('a');
        // a picture over the plane limit (a doubled picture is built four times as large) is empty
        let scale = if doubled { 4 } else { 1 };
        if (w.max(0) as i64) * (h.max(0) as i64) * scale > (1 << 26) {
            return Pic2::new(0, 0, 0, 0, 1);
        }
        let sel = move |p: &PI| p.visible() && (!only_kept || p.kept());
        if !lit && !doubled {
            let mut pic = Pic2::new(w, h, xo, yo, 1);
            self.draw_plain(&mut pic, m, ps, &sel, bias, it.colour, false, nodepth);
            return pic;
        }
        // the fills are lit or plain (`l`), the picture is built at twice the size and shrunk or at its own size (`a`)
        let f = if doubled { 2 } else { 1 };
        let mut big = Pic2::new(f * w, f * h, f * xo, f * yo, 1);
        let (mut fv, mut ev) = (Vec::new(), Vec::new());
        for pi in ps.order.iter() {
            if !sel(pi) {
                continue;
            }
            let piece = &m.pieces[pi.mi];
            let rows = if lit { self.shade_rows(m, ps, pi, it.light) } else { Vec::new() };
            let start = if piece.selection != -1 { 1 } else { 0 };
            let pv = &ps.verts[pi.mi];
            for prim in piece.prims.iter().skip(start) {
                let (mode, flat) = match self.face_mode(&prim.tex, prim.colour, it.colour, false) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                if !flat && prim.idx.len() != 4 {
                    continue;
                }
                fv.clear();
                for &i in &prim.idx {
                    let v = match pv.get(i as usize) {
                        Some(v) => v,
                        None => continue,
                    };
                    let (px, py, pz) = proj(v);
                    let s = rows.get(i as usize).copied().unwrap_or(15) as i32;
                    fv.push(FV {
                        x: f * px + f * xo,
                        y: f * pz - ((f * py) >> 1) + f * yo,
                        z: py + bias,
                        s,
                    });
                }
                let mode = match mode {
                    Mode::Flat(c) if lit => Mode::Shaded(c),
                    Mode::Tex(t) if lit => Mode::LitTex(t),
                    o => o,
                };
                // an own-size picture without a depth plane is filled with no depth test
                fill_face(&mut big, &mut ev, &fv, &mode, &self.tab.shade, nodepth && !doubled);
            }
        }
        if !doubled {
            return big;
        }
        let mut pic = Pic2::new(w, h, xo, yo, 1);
        pic.owning(!big.own.is_empty());
        let bw = big.w;
        for y in 0..h {
            for x in 0..w {
                let a = big.c[((2 * y) * bw + 2 * x) as usize] as usize;
                let b2 = big.c[((2 * y) * bw + 2 * x + 1) as usize] as usize;
                let c = big.c[((2 * y + 1) * bw + 2 * x) as usize] as usize;
                let d = big.c[((2 * y + 1) * bw + 2 * x + 1) as usize] as usize;
                let p1 = self.tab.blend[256 * a + b2] as usize;
                let p2 = self.tab.blend[256 * c + d] as usize;
                pic.c[(y * w + x) as usize] = self.tab.blend[256 * p1 + p2];
                pic.d[(y * w + x) as usize] = big.d[((2 * y) * bw + 2 * x) as usize];
            }
        }
        // the blends leave the first owner of the four
        for (i, o) in pic.own.iter_mut().enumerate() {
            let at = |dx, dy| big.own[((2 * (i as i32 / w) + dy) * bw + 2 * (i as i32 % w) + dx) as usize];
            *o = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)].into_iter().find(|&o| o != 0).unwrap_or(0);
        }
        pic
    }

    fn make_shadow(m: &Model, ps: &Posed, kept: &Kept) -> Shadow {
        let b = bounds(ps, |p| p.visible(), |px, py, pz| (px + (py >> 2), pz - (py >> 2)));
        let (x0, y0) = (b.0 - 2, b.1 - 2);
        let w = b.2 - x0 + 2;
        let h = b.3 - y0 + 2;
        let (xo, yo) = (-x0, -y0);
        let mut pic = Pic2::new(w, h, xo, yo, 1);
        let (w, h) = (pic.w, pic.h);
        let (mut fv, mut ev) = (Vec::new(), Vec::new());
        for pi in ps.order.iter() {
            if !(pi.visible() && pi.kept()) {
                continue;
            }
            let piece = &m.pieces[pi.mi];
            let start = if piece.selection != -1 { 1 } else { 0 };
            let pv = &ps.verts[pi.mi];
            for prim in piece.prims.iter().skip(start) {
                fv.clear();
                for &i in &prim.idx {
                    if let Some(v) = pv.get(i as usize) {
                        let (px, py, pz) = proj(v);
                        fv.push(FV { x: px + (py >> 2) + xo, y: pz - (py >> 2) + yo, z: py + 25, s: 0 });
                    }
                }
                fill_face(&mut pic, &mut ev, &fv, &Mode::Flat(0), &[], false);
            }
        }
        // the kept picture cuts the shadow out
        let dx = 5 + kept.xo - xo;
        let dy = yo - kept.yo;
        let (sr, dr) = if dy < 0 { (-dy, 0) } else { (0, dy) };
        let (sc, dc) = if dx > 0 { (dx, 0) } else { (0, -dx) };
        let n = (kept.w - sc).min(w);
        let mut row = dr;
        let mut r = sr;
        while r < kept.h && row < h {
            for i in 0..n.max(0) {
                if r >= 0 && sc + i >= 0 && sc + i < kept.w {
                    if kept.color[(r * kept.w + sc + i) as usize] != 1 {
                        let lin = row as i64 * w as i64 + dc as i64 + i as i64;
                        if lin >= 0 && (lin as usize) < pic.c.len() {
                            pic.c[lin as usize] = 1;
                        }
                    }
                }
            }
            row += 1;
            r += 1;
        }
        Shadow { w, h, xo, yo, color: pic.c }
    }

    fn build_effect(&self, pic: &mut Pic2, m: &Model, ps: &Posed, it: &MItem, bias: i32) {
        let BuildBands { level, low, above, below, between, outline: c2 } = BuildBands::new(it, self.tick);
        for i in 0..pic.c.len() {
            if pic.c[i] == 1 {
                continue;
            }
            let dp = pic.d[i];
            let act = if dp < low {
                below
            } else if dp >= level {
                above
            } else {
                between
            };
            if act == -2 {
                pic.c[i] = 1;
                pic.free(i);
            } else if act >= 0 {
                pic.c[i] = act as u8;
                pic.free(i);
            }
        }
        // the outline
        let (xo, yo) = (pic.xo, pic.yo);
        for pi in ps.order.iter() {
            if !pi.visible() {
                continue;
            }
            let piece = &m.pieces[pi.mi];
            let start = if piece.selection != -1 { 1 } else { 0 };
            let pv = &ps.verts[pi.mi];
            for prim in piece.prims.iter().skip(start) {
                let mut ev: Vec<EV> = Vec::new();
                for &i in prim.idx.iter() {
                    if let Some(v) = pv.get(i as usize) {
                        let (px, py, pz) = proj(v);
                        ev.push(EV { x: px + xo, y: pz - (py >> 1) + yo, a: [py + bias, 0, 0, 0] });
                    }
                }
                if ev.is_empty() {
                    continue;
                }
                let first = ev[0];
                ev.push(first);
                edge_walk(&ev, |y, lx, lz, rx, rz| {
                    if lx < rx {
                        for &(x, z) in &[(lx, lz), (rx, rz)] {
                            if x >= 0 && x < pic.w && y >= 0 && y < pic.h {
                                let idx = (y * pic.w + x) as usize;
                                let zb = (z >> 16) as u8;
                                if pic.d[idx] <= zb {
                                    pic.c[idx] = c2;
                                    pic.free(idx);
                                    pic.d[idx] = zb;
                                }
                            }
                        }
                    }
                });
            }
        }
    }

    pub fn model_item(&mut self, tname: &str, clip: &Clip, f: &[&str], tick: i32, cargos: &[Vec<&str>]) {
        let it = match parse_mitem(f) {
            Some(i) => i,
            None => return,
        };
        let m = match self.model(&it.model) {
            Some(m) => m,
            None => {
                self.fake_fill(tname, it.x.wrapping_sub(90), it.y.wrapping_sub(90), it.x.wrapping_add(90), it.y.wrapping_add(90));
                return;
            }
        };
        self.tick = tick;
        let bias = if it.has('h') { 125 } else { 50 };
        let ps = pose(&m, &it);
        let structure = it.has('s');
        let build = it.build.to_bits() != 0;
        // `cache` `-` with neither `s` nor `z`: no picture, so no shadow, and every visible piece of the item is drawn live
        let nokept = it.cache == b'-' && !structure && !it.has('z');
        let own_noz = (!it.has('z') && !build) || nokept;
        // a `k` item, or one with `p`, takes the path of the picture the key holds before it
        let noz = match self.kept.get(&it.key) {
            Some(k) if !nokept && it.cache != b'n' && it.cache != b'-' => !k.has_depth,
            _ => own_noz,
        };
        let key = if it.cache == b'-' { "\u{0}-".to_string() } else { it.key.clone() };
        if !nokept && (it.cache == b'n' || it.cache == b'-' || !self.kept.contains_key(&key)) {
            let mut pic = self.build_kept(&m, &ps, &it, bias, !build, noz);
            self.kept.insert(
                key.clone(),
                Kept { w: pic.w, h: pic.h, xo: pic.xo, yo: pic.yo, player: it.colour, own: pic.owners(), color: pic.c, depth: pic.d, has_depth: !noz, shadow: None },
            );
        }
        let wy = whole(it.w[1]);
        let sea = match self.cur_map.clone() {
            Some(mn) => self.map(&mn).map(|mp| mp.sea).unwrap_or(0),
            None => 0,
        };
        let tab = self.tab.clone();
        let (blend, tint) = (&tab.blend, &tab.tint);
        self.with_target(tname, |this, mut t| {
        // 1. the shadow
        if !it.has('n') && !nokept {
            let g = match &this.cur_map {
                Some(mn) => {
                    let mn = mn.clone();
                    this.map(&mn).map(|mp| mp.ground(it.w[0], it.w[2])).unwrap_or(-1)
                }
                // no `terrain` item: the stored frames of the made lists put the shadow as if `G >> 1` were 0, not -1 (SPEC-QUESTIONS.md)
                None => 0,
            };
            let sx = it.x.wrapping_add(5);
            let sy = it.y.wrapping_add(wy >> 1).wrapping_sub(g >> 1);
            if it.has('h') && !noz {
                let k = &this.kept[&key];
                blit_shadow(&mut t, clip, blend, k, Some(125), sx, sy);
            } else if structure && !(noz && it.has('h')) {
                if it.has('u') || wy >= sea {
                    if it.has('r') || this.kept[&key].shadow.is_none() {
                        let sh = {
                            let k = &this.kept[&key];
                            Self::make_shadow(&m, &ps, k)
                        };
                        this.kept.get_mut(&key).unwrap().shadow = Some(sh);
                    }
                    let k = &this.kept[&key];
                    let sh = k.shadow.as_ref().unwrap();
                    blit_plane_blend(&mut t, clip, blend, &sh.color, sh.w, sh.h, sh.xo, sh.yo, sx, sy);
                }
            } else if !it.has('v') {
                let d = sea - wy;
                // what is under water casts none
                let under = (!noz && d > 0).then(|| (d + bias) as u8);
                blit_shadow(&mut t, clip, blend, &this.kept[&key], under, sx, sy);
            }
        }
        // `p`: the kept picture of the key is made again from this item, the shadow picture is kept
        if it.has('p') && !nokept {
            let mut pic = this.build_kept(&m, &ps, &it, bias, !build, noz);
            let shadow = this.kept.get_mut(&key).and_then(|k| k.shadow.take());
            this.kept.insert(
                key.clone(),
                Kept { w: pic.w, h: pic.h, xo: pic.xo, yo: pic.yo, player: it.colour, own: pic.owners(), color: pic.c, depth: pic.d, has_depth: !noz, shadow },
            );
        }
        // cargo items
        struct Cg {
            it: MItem,
            ps: Posed,
            m: Rc<Model>,
        }
        let mut cgs: Vec<Cg> = Vec::new();
        for c in cargos {
            if c.len() < 6 {
                continue;
            }
            if nokept {
                continue;
            }
            if let Some(ci) = parse_mitem(&c[6..]) {
                if let Some(cm) = this.model(&ci.model) {
                    let cps = pose(&cm, &ci);
                    cgs.push(Cg { it: ci, ps: cps, m: cm });
                }
            }
        }
        if noz {
            // a model without `z` and with `build` 00000000: the kept picture, then the live pieces straight on the target
            if !nokept {
                let k = &this.kept[&key];
                if it.cloak {
                    blit_plane_blend(&mut t, clip, blend, &k.color, k.w, k.h, k.xo, k.yo, it.x, it.y);
                } else {
                    blit_plane_copy(&mut t, clip, &k.color, k.w, k.h, k.xo, k.yo, it.x, it.y);
                }
                own_plane(t, clip, &k.color, &k.own, k.w, k.h, k.xo, k.yo, it.x, it.y, it.cloak);
            }
            let (sx, sy) = this.scroll;
            this.draw_live_noz(&mut t, clip, &m, &ps, &it, sx, sy, nokept);
            for cg in &cgs {
                this.draw_live_noz(&mut t, clip, &cg.m, &cg.ps, &cg.it, sx, sy, true);
            }
            return;
        }
        // 2. the composite
        let k = &this.kept[&key];
        let mb = bounds(&ps, |p| p.visible(), |px, py, pz| (px, pz - (py >> 1)));
        let mut rect = (-k.xo, -k.yo, -k.xo + k.w, -k.yo + k.h);
        let mrect = (mb.0 - 2, mb.1 - 2, mb.2 + 2, mb.3 + 2);
        rect = (rect.0.min(mrect.0), rect.1.min(mrect.1), rect.2.max(mrect.2), rect.3.max(mrect.3));
        for cg in &cgs {
            let cb = bounds(&cg.ps, |p| p.visible(), |px, py, pz| (px, pz - (py >> 1)));
            let d = [cg.it.w[0].wrapping_sub(it.w[0]), cg.it.w[1].wrapping_sub(it.w[1]), cg.it.w[2].wrapping_sub(it.w[2])];
            let (mx, my) = (whole(d[0]), whole(d[2]) - (whole(d[1]) >> 1));
            let r = (cb.0 - 2 + mx, cb.1 - 2 + my, cb.2 + 2 + mx, cb.3 + 2 + my);
            rect = (rect.0.min(r.0), rect.1.min(r.1), rect.2.max(r.2), rect.3.max(r.3));
        }
        let cw = rect.2 - rect.0;
        let ch = rect.3 - rect.1;
        if (cw.max(0) as i64) * (ch.max(0) as i64) > (1 << 26) {
            return;
        }
        let mut comp = Pic2::new(cw, ch, -rect.0, -rect.1, 1);
        comp.owning(!k.own.is_empty());
        {
            let (kx, ky) = (comp.xo - k.xo, comp.yo - k.yo);
            if cw == k.w && ch == k.h {
                comp.c.copy_from_slice(&k.color);
                comp.d.copy_from_slice(&k.depth);
                if !k.own.is_empty() {
                    comp.own.copy_from_slice(&k.own);
                }
            } else {
                for y in 0..k.h {
                    for x in 0..k.w {
                        let (dx, dy) = (x + kx, y + ky);
                        if dx < 0 || dy < 0 || dx >= cw || dy >= ch {
                            continue;
                        }
                        let (si, di) = ((y * k.w + x) as usize, (dy * cw + dx) as usize);
                        if k.color[si] != 1 {
                            comp.c[di] = k.color[si];
                        }
                        if k.depth[si] != 1 {
                            comp.d[di] = k.depth[si];
                        }
                    }
                }
                let (l, r) = ((-kx).max(0), k.w.min(cw - kx));
                for y in if k.own.is_empty() || l >= r { 0..0 } else { (-ky).max(0)..k.h.min(ch - ky) } {
                    let (si, di) = ((y * k.w + l) as usize, ((y + ky) * cw + l + kx) as usize);
                    let n = (r - l) as usize;
                    let cells = k.color[si..si + n].iter().zip(&k.own[si..si + n]);
                    comp.own[di..di + n].iter_mut().zip(cells).for_each(|(d, (&c, &o))| *d = if c != 1 { o } else { *d });
                }
            }
        }
        // 3. the build effect
        if build {
            this.build_effect(&mut comp, &m, &ps, &it, bias);
        }
        // 4. the live pieces
        if !structure || !build {
            let sel = move |p: &PI| p.visible() && (build || !p.kept());
            this.draw_plain(&mut comp, &m, &ps, &sel, bias, it.colour, true, false);
        }
        // 5. the cargo
        for cg in &cgs {
            let cb = bounds(&cg.ps, |p| p.visible(), |px, py, pz| (px, pz - (py >> 1)));
            let (x0, y0) = (cb.0 - 2, cb.1 - 2);
            let (w, h) = (cb.2 - x0 + 2, cb.3 - y0 + 2);
            if (w.max(0) as i64) * (h.max(0) as i64) > (1 << 26) {
                // over the plane limit the picture is empty, and still replaces the one of its key (Q5.2)
                let e = Pic2::new(0, 0, 0, 0, 1);
                this.kept.insert(
                    cg.it.key.clone(),
                    Kept { w: 0, h: 0, xo: 0, yo: 0, player: cg.it.colour, own: Vec::new(), color: e.c, depth: e.d, has_depth: true, shadow: None },
                );
                continue;
            }
            let mut cp = Pic2::new(w, h, -x0, -y0, 1);
            let sel = |p: &PI| p.visible();
            let cbias = if cg.it.has('h') { 125 } else { 50 };
            this.draw_plain(&mut cp, &cg.m, &cg.ps, &sel, cbias, cg.it.colour, false, false);
            if cg.it.build.to_bits() != 0 {
                this.build_effect(&mut cp, &cg.m, &cg.ps, &cg.it, cbias);
            }
            let d = [cg.it.w[0].wrapping_sub(it.w[0]), cg.it.w[1].wrapping_sub(it.w[1]), cg.it.w[2].wrapping_sub(it.w[2])];
            let (ddx, ddy, ddz) = (whole(d[0]), whole(d[1]), whole(d[2]));
            let ex = comp.xo - cp.xo + ddx;
            let ey = comp.yo - cp.yo + (ddz - (ddy >> 1));
            let skip = ex < 0 || ey < 0;
            comp.owning(!cp.own.is_empty());
            for j in 0..if skip { 0 } else { cp.h } {
                for i in 0..cp.w {
                    let si = (j * cp.w + i) as usize;
                    if cp.c[si] == 1 {
                        continue;
                    }
                    let (dx, dy) = (i + ex, j + ey);
                    if dx >= comp.w || dy >= comp.h {
                        continue;
                    }
                    let di = (dy * comp.w + dx) as usize;
                    let sum = cp.d[si] as i32 + ddy;
                    if comp.d[di] as i32 <= sum {
                        comp.c[di] = cp.c[si];
                        if let Some(o) = comp.own.get_mut(di) {
                            *o = cp.own.get(si).copied().unwrap_or(0);
                        }
                        comp.d[di] = sum as u8;
                    }
                }
            }
            // the cargo's picture becomes the kept picture of its key, drawn or not (Q5.2)
            this.kept.insert(
                cg.it.key.clone(),
                Kept { w: cp.w, h: cp.h, xo: cp.xo, yo: cp.yo, player: cg.it.colour, own: cp.owners(), color: cp.c, depth: cp.d, has_depth: true, shadow: None },
            );
        }
        // 6. the water
        let d = sea - wy;
        if d > 0 {
            let level = (d + bias) as u8;
            for i in 0..comp.c.len() {
                if comp.d[i] <= level {
                    if it.has('t') {
                        if comp.c[i] != 1 {
                            comp.c[i] = tint[comp.c[i] as usize];
                        }
                    } else {
                        comp.c[i] = 1;
                    }
                }
            }
        }
        if it.has('h') {
            for i in 0..comp.c.len() {
                if comp.d[i] <= 125 {
                    comp.c[i] = 1;
                }
            }
        }
        // 7. the picture is drawn
        if it.cloak {
            blit_plane_blend(&mut t, clip, blend, &comp.c, comp.w, comp.h, comp.xo, comp.yo, it.x, it.y);
        } else {
            blit_plane_copy(&mut t, clip, &comp.c, comp.w, comp.h, comp.xo, comp.yo, it.x, it.y);
        }
        own_plane(t, clip, &comp.c, &comp.own, comp.w, comp.h, comp.xo, comp.yo, it.x, it.y, it.cloak);
        });
    }

    /// The visible live pieces (all visible pieces of a cargo) of a model without `z`, drawn on the target.
    fn draw_live_noz(&mut self, t: &mut Target, clip: &Clip, m: &Model, ps: &Posed, it: &MItem, sx: i32, sy: i32, all: bool) {
        let (wx, wy, wz) = (it.w[0], it.w[1], it.w[2]);
        let live = it.has('m');
        for pi in ps.order.iter() {
            if !pi.visible() || (!all && pi.kept()) {
                continue;
            }
            let piece = &m.pieces[pi.mi];
            let start = if piece.selection != -1 { 1 } else { 0 };
            let pv = &ps.verts[pi.mi];
            for prim in piece.prims.iter().skip(start) {
                let pts: Vec<(i32, i32)> = prim
                    .idx
                    .iter()
                    .filter_map(|&i| pv.get(i as usize))
                    .map(|v| {
                        (
                            128 + whole(v[0].wrapping_add(wx).wrapping_sub(sx.wrapping_shl(16))),
                            32 + whole(wz.wrapping_sub(v[2]).wrapping_sub(sy.wrapping_shl(16)))
                                - (whole(v[1].wrapping_add(wy)) >> 1),
                        )
                    })
                    .collect();
                let (flat, tex) = match &prim.tex {
                    None => (Some(prim.colour as u8), None),
                    Some(name) => {
                        if self.tex_name(name).is_none() {
                            (Some(209u8), None)
                        } else {
                            match self.texture(name, it.colour, live, true) {
                                Some(p) => (None, Some(p)),
                                None => continue,
                            }
                        }
                    }
                };
                if flat.is_none() && pts.len() != 4 {
                    continue;
                }
                draw_screen_face(t, clip, &pts, flat, tex.as_deref());
            }
        }
    }

    pub fn fly_item(&mut self, kind: &str, tname: &str, clip: &Clip, f: &[&str]) {
        let a = |i: usize| -> i32 { f.get(i).map(|s| pnum(s)).unwrap_or(0) };
        // returns (piece spec, colour, offset, turn, extra start)
        let (pspec, colour, o, turn, vstart) = match kind {
            "projectile" => {
                if f.len() < 7 || f[4] == "-" {
                    return;
                }
                (f[0], 0, [a(1), a(2), a(3)], [a(4), a(5), a(6)], 7)
            }
            "debris" => {
                if f.len() < 8 {
                    return;
                }
                (f[0], a(1), [a(2), a(3), a(4)], [a(5), a(6), a(7)], 8)
            }
            _ => {
                if f.len() < 7 + 8 {
                    return;
                }
                (f[0], 0, [a(1), a(2), a(3)], [a(4), a(5), a(6)], 7)
            }
        };
        let point = |v: [i32; 3]| -> (i32, i32) {
            let r = rot(v, turn[0], turn[1], turn[2]);
            (
                whole(r[0].wrapping_add(o[0])) + 128,
                whole(o[2].wrapping_sub(r[2])) - (whole(r[1].wrapping_add(o[1])) >> 1) + 32,
            )
        };
        self.with_target(tname, |this, mut t| {
        if kind == "shard" {
            let verts: Vec<[i32; 3]> = (0..8)
                .map(|i| {
                    let p: Vec<i32> = f[vstart + i].split(',').map(pnum).collect();
                    [p.get(0).copied().unwrap_or(0), p.get(1).copied().unwrap_or(0), p.get(2).copied().unwrap_or(0)]
                })
                .collect();
            let faces: [[usize; 4]; 6] = [[1, 2, 3, 4], [3, 2, 7, 6], [1, 4, 5, 8], [2, 1, 8, 7], [4, 3, 6, 5], [5, 6, 7, 8]];
            let flat = pspec.strip_prefix('#').or_else(|| pspec.strip_prefix("%23")).map(|s| pnum(s) as u8);
            let tex = if flat.is_none() { this.picture(pspec) } else { None };
            #[cfg(feature = "testhooks")]
            let flat = if flat.is_none() && tex.is_none() && this.fake.is_some() {
                Some(std::env::var("RASTER_MARK").ok().and_then(|s| s.parse().ok()).unwrap_or(254u8))
            } else {
                flat
            };
            if flat.is_none() && tex.is_none() {
                return;
            }
            for fc in faces.iter() {
                let pts: Vec<(i32, i32)> = fc.iter().map(|&i| point(verts[i - 1])).collect();
                #[cfg(feature = "testhooks")]
                if std::env::var_os("RASTER_SHARDDBG").is_some() {
                    eprintln!("shard {} face {:?} pts {:?}", pspec, fc, pts);
                }
                draw_screen_face(&mut t, clip, &pts, flat, tex.as_deref());
            }
            return;
        }
        // projectile / debris: <model>:<piece>
        let (mname, pname) = match pspec.rsplit_once(':') {
            Some(v) => v,
            None => {
                return;
            }
        };
        let mname = name_str(&decode_name(mname)).to_ascii_lowercase();
        let pname = name_str(&decode_name(pname));
        let model = match this.model(&mname) {
            Some(m) => m,
            None => {
                return;
            }
        };
        let pi = match model.find(&pname) {
            Some(i) => i,
            None => {
                return;
            }
        };
        let piece = &model.pieces[pi];
        let start = if piece.selection != -1 { 1 } else { 0 };
        for prim in piece.prims.iter().skip(start) {
            let pts: Vec<(i32, i32)> = prim
                .idx
                .iter()
                .filter_map(|&i| piece.verts.get(i as usize))
                .map(|v| point(*v))
                .collect();
            let (flat, tex) = match &prim.tex {
                None => (Some(prim.colour as u8), None),
                Some(name) => {
                    if this.tex_name(name).is_none() {
                        (Some(209u8), None)
                    } else {
                        match this.texture(name, colour, true, kind == "debris") {
                            Some(p) => (None, Some(p)),
                            None => continue,
                        }
                    }
                }
            };
            if flat.is_none() && pts.len() != 4 {
                continue;
            }
            draw_screen_face(&mut t, clip, &pts, flat, tex.as_deref());
        }
        });
    }
}

fn draw_screen_face(t: &mut Target, clip: &Clip, pts: &[(i32, i32)], flat: Option<u8>, tex: Option<&Picture>) {
    // Pixels off the plane are not in the frame: cut the area to it only to bound the work.
    let rows = clip.b.wrapping_sub(clip.t);
    let full = clip;
    let clip = &Clip { l: clip.l.max(0), t: clip.t.max(0), r: clip.r.min(t.w), b: clip.b.min(t.h) };
    match (flat, tex) {
        (Some(c), _) => {
            let ev: Vec<EV> = pts.iter().map(|&(x, y)| EV { x, y, a: [0; 4] }).collect();
            fill_spans_x(&ev, if (0..=1 << 16).contains(&rows) { full } else { clip }, clip.l, clip.r, |x, y, _| t.set(x, y, c));
        }
        (None, Some(p)) => {
            let ev: Vec<EV> = pts
                .iter()
                .enumerate()
                .map(|(i, &(x, y))| {
                    let (u, v) = match i & 3 {
                        0 => (0, 0),
                        1 => (p.w - 1, 0),
                        2 => (p.w - 1, p.h - 1),
                        _ => (0, p.h - 1),
                    };
                    EV { x, y, a: [0, 0, u, v] }
                })
                .collect();
            fill_spans_x(&ev, if (0..=1 << 16).contains(&rows) { full } else { clip }, clip.l, clip.r, |x, y, a| {
                let i = tex_index(p.w, a[2], a[3]);
                if i >= 0 {
                    if let Some(&b) = p.pix.get(i as usize) {
                        t.put(x, y, b, p.owner(i as usize));
                    }
                }
            });
        }
        _ => {}
    }
}

/// The left/right edge walk of the outline: all rows from the least y to the greatest y exclusive, no clipping.
fn edge_walk<F: FnMut(i32, i32, i32, i32, i32)>(v: &[EV], mut f: F) {
    if v.len() < 2 {
        return;
    }
    let (mut ymin, mut ymax) = (v[0].y, v[0].y);
    let (mut imin, mut imax) = (0, 0);
    for (i, p) in v.iter().enumerate() {
        if p.y < ymin {
            ymin = p.y;
            imin = i;
        }
        if p.y > ymax {
            ymax = p.y;
            imax = i;
        }
    }
    if ymax <= ymin {
        return;
    }
    // the rows are bounded: a polygon taller than this is not a thing the frame can show
    let n = (ymax.checked_sub(ymin).unwrap_or(1 << 20) as usize).min(1 << 20);
    let mut left: Vec<Option<(i32, i32)>> = vec![None; n];
    let mut right: Vec<Option<(i32, i32)>> = vec![None; n];
    for side in 0..2 {
        let rows = if side == 0 { &mut left } else { &mut right };
        let step: isize = if side == 0 { -1 } else { 1 };
        let mut i = imin;
        let mut cnt = 0usize;
        while i != imax {
            let j = ((i as isize + step).rem_euclid(v.len() as isize)) as usize;
            let (p, q) = (&v[i], &v[j]);
            if p.y < q.y {
                let dy = q.y.wrapping_sub(p.y);
                let dx = (q.x.wrapping_sub(p.x).wrapping_shl(16)).wrapping_div(dy);
                let dz = (q.a[0].wrapping_shl(16).wrapping_sub(p.a[0].wrapping_shl(16))).wrapping_div(dy);
                for k in 0..q.y.wrapping_sub(p.y) {
                    if cnt >= n {
                        break;
                    }
                    let x = (p.x.wrapping_shl(16).wrapping_add(0xFFFF).wrapping_add(k.wrapping_mul(dx))) >> 16;
                    let z = p.a[0].wrapping_shl(16).wrapping_add(k.wrapping_mul(dz));
                    rows[cnt] = Some((x, z));
                    cnt += 1;
                }
            }
            if cnt >= n {
                break;
            }
            i = j;
        }
    }
    for r in 0..n {
        if let (Some((lx, lz)), Some((rx, rz))) = (left[r], right[r]) {
            f(ymin + r as i32, lx, lz, rx, rz);
        }
    }
}

/// The rows of a plane of `w` by `h` put at (`x`, `y`) less (`xo`, `yo`) that are in the clip and on the target: where each begins in
/// the plane and in the target, and its pixels.
fn plane_rows(t: &Target, clip: &Clip, w: i32, h: i32, xo: i32, yo: i32, x: i32, y: i32) -> impl Iterator<Item = (usize, usize, usize)> {
    let (ox, oy) = (x.wrapping_sub(xo), y.wrapping_sub(yo));
    let (l, r) = (clip.l.max(ox).max(0), clip.r.wrapping_add(1).min(ox.wrapping_add(w)).min(t.w));
    let (top, bottom) = (clip.t.max(oy).max(0), clip.b.wrapping_add(1).min(oy.wrapping_add(h)).min(t.h));
    let tw = t.w;
    (top..if l < r { bottom } else { top }).map(move |ty| (((ty - oy) * w + (l - ox)) as usize, (ty * tw + l) as usize, (r - l) as usize))
}

/// A plane drawn as a `sprite_blend` of key 1.
fn blit_plane_blend(t: &mut Target, clip: &Clip, blend: &[u8], c: &[u8], w: i32, h: i32, xo: i32, yo: i32, x: i32, y: i32) {
    for (from, to, n) in plane_rows(t, clip, w, h, xo, yo, x, y) {
        for (d, &s) in t.pix[to..to + n].iter_mut().zip(&c[from..from + n]) {
            if s != 1 {
                *d = blend[s as usize * 256 + *d as usize];
            }
        }
    }
}

/// A kept picture's shadow: what `blit_plane_blend` draws of a plane of colour 0 where the picture is drawn, and deeper than `under`.
fn blit_shadow(t: &mut Target, clip: &Clip, blend: &[u8], k: &Kept, under: Option<u8>, x: i32, y: i32) {
    for (from, to, n) in plane_rows(t, clip, k.w, k.h, k.xo, k.yo, x, y) {
        let cells = k.color[from..from + n].iter().zip(&k.depth[from..from + n]);
        for (d, (&c, &depth)) in t.pix[to..to + n].iter_mut().zip(cells) {
            if c != 1 && under.is_none_or(|u| depth > u) {
                *d = blend[*d as usize];
            }
        }
    }
}

/// A plane drawn as a `sprite` of key 1.
fn blit_plane_copy(t: &mut Target, clip: &Clip, c: &[u8], w: i32, h: i32, xo: i32, yo: i32, x: i32, y: i32) {
    for (from, to, n) in plane_rows(t, clip, w, h, xo, yo, x, y) {
        for (d, &s) in t.pix[to..to + n].iter_mut().zip(&c[from..from + n]) {
            *d = if s != 1 { s } else { *d };
        }
    }
}

/// The owners of the pixels that `blit_plane_copy` drew on, or `blit_plane_blend` (`mix`), of a plane whose own are `own`.
fn own_plane(t: &mut Target, clip: &Clip, c: &[u8], own: &[u8], w: i32, h: i32, xo: i32, yo: i32, x: i32, y: i32, mix: bool) {
    let (ox, oy) = (x.wrapping_sub(xo), y.wrapping_sub(yo));
    let area = [clip.l.max(ox), clip.t.max(oy), clip.r.wrapping_add(1).min(ox.wrapping_add(w)), clip.b.wrapping_add(1).min(oy.wrapping_add(h))];
    own_area(t, area, !own.is_empty(), mix, |x, y, d| {
        let from = ((y - oy) * w + (x - ox)) as usize;
        let c = &c[from..from + d.len()];
        if own.is_empty() {
            return d.iter_mut().zip(c).for_each(|(d, &c)| *d = if c != 1 { 0 } else { *d });
        }
        for ((d, &c), &o) in d.iter_mut().zip(c).zip(&own[from..from + c.len()]) {
            *d = if (c != 1) & (!mix | (o != 0)) { o } else { *d };
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_is_read_as_its_words_are() {
        let by_words = |p: &str| {
            let f: Vec<&str> = p.split(',').collect();
            let n = |i: usize| pnum(f[i]);
            (f.len() >= 8).then(|| (name_str(&decode_name(f[0])), n(1), [n(2), n(3), n(4)], [n(5), n(6), n(7)]))
        };
        let numbers = ["0", "7", "-1", "65535", "-2147483648", "2147483647", "999999999", "1000000000", "4294967297", "-", "", "+5", "x", "1x", "-0", "007", "99999999999999999999"];
        let mut read = 0;
        for (i, a) in numbers.iter().enumerate() {
            for b in numbers {
                for p in [format!("base,{a},{b},{a},0,{b},1,{a}"), format!("a%20b,1,{b},2,3,4,{a},{b},9,{a}"), format!("gun,{a},1,2,3,4,{b}"), format!("{b},{a}"), format!("é,{a},0,0,0,0,{b},")] {
                    let got = pfield(&p).map(|f| (f.name, f.flags, f.t, f.m));
                    assert_eq!(got, by_words(&p), "{p}");
                    read += got.is_some() as usize;
                }
            }
            assert!(read > i);
        }
    }

    #[test]
    fn an_items_fields_and_pieces_are_read_as_they_are_spelled() {
        let text = "x a%20B 1 2 3 4 5 6 7 8 9 3f000000 1 3f800000,40000000,40400000 key n zs \
                    base,3,1,2,3,4,5,6 tur%25ret,1,0,0,0,0,0,9,more short,1,2 \u{e9},2,0,0,0,0,0,0";
        let f: Vec<&str> = text.split(' ').collect();
        let it = parse_mitem(&f).unwrap();
        assert_eq!((it.model.as_str(), it.light, it.cloak, it.cache), ("a b", [1.0, 2.0, 3.0], true, b'n'));
        let pieces: Vec<_> = it.pieces.iter().map(|p| (p.name.as_str(), p.flags, p.t, p.m)).collect();
        // a piece of under 8 fields is left out, one of more is read, and every byte of a name is a char
        assert_eq!(
            pieces,
            [("base", 3, [1, 2, 3], [4, 5, 6]), ("tur%ret", 1, [0; 3], [0, 0, 9]), ("\u{c3}\u{a9}", 2, [0; 3], [0; 3])]
        );
        // fewer than three parts of light, and there is no item
        let mut short = f.clone();
        short[13] = "3f800000,40000000";
        assert!(parse_mitem(&short).is_none());
    }

    /// Numbers that are the same in every run.
    struct Random(u64);

    impl Random {
        fn below(&mut self, n: u64) -> i32 {
            self.0 = self.0.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(1);
            ((self.0 >> 33) % n) as i32
        }
        fn bytes(&mut self, n: usize, most: u64) -> Vec<u8> {
            (0..n).map(|_| self.below(most) as u8).collect()
        }
    }

    /// What `fill_face` draws, a pixel at a time with every attribute (`fill_spans_x`).
    fn by_pixel(pic: &mut Pic2, fv: &[FV], mode: &Mode, shade: &[u8], nodepth: bool) {
        let tex = match mode {
            Mode::Tex(t) | Mode::LitTex(t) => Some(t.clone()),
            _ => None,
        };
        pic.owning(tex.as_ref().is_some_and(|t| !t.owners.is_empty()));
        let corner = |i: usize| tex.as_ref().map_or((0, 0), |t| [(0, 0), (t.w - 1, 0), (t.w - 1, t.h - 1), (0, t.h - 1)][i & 3]);
        let ev: Vec<EV> = fv.iter().enumerate().map(|(i, v)| EV { x: v.x, y: v.y, a: [v.z, v.s, corner(i).0, corner(i).1] }).collect();
        let clip = Clip { l: 0, t: 0, r: pic.w - 1, b: pic.h - 1 };
        let passes: &[i32] = match &tex {
            Some(t) if nodepth && t.w == 128 => &[128, 64],
            _ => &[0],
        };
        for &over in passes {
            fill_spans(&ev, &clip, |x, y, a| {
                let i = (y * pic.w + x) as usize;
                let zb = (a[0] >> 16) as u8;
                if !nodepth && zb < pic.d[i] {
                    return;
                }
                if !nodepth {
                    pic.d[i] = zb;
                }
                let texel = |t: &Picture| {
                    let at = tex_index(if over != 0 { over } else { t.w }, a[2], a[3]);
                    let at = usize::try_from(at).ok();
                    (at.and_then(|at| t.pix.get(at).copied()).unwrap_or(0), at.map_or(0, |at| t.owner(at)))
                };
                let lit = |c: u8| shade[((((a[1] >> 16) << 8) + c as i32) as usize) & 8191];
                let (c, owner) = match mode {
                    Mode::Flat(c) => (*c, 0),
                    Mode::Shaded(c) => (lit(*c), 0),
                    Mode::Tex(t) => texel(t),
                    Mode::LitTex(t) => (if nodepth { texel(t).0 } else { lit(texel(t).0) }, texel(t).1),
                };
                pic.c[i] = c;
                if let Some(o) = pic.own.get_mut(i) {
                    *o = owner;
                }
            });
        }
    }

    #[test]
    fn a_face_is_filled_as_its_pixels_one_at_a_time_say() {
        let mut r = Random(1);
        let shade = r.bytes(8192, 256);
        let mut ev = Vec::new();
        for n in 0..4000 {
            let (w, h) = (1 + r.below(40), 1 + r.below(40));
            let tw = [1, 7, 8, 16, 32, 64, 128][r.below(7) as usize];
            let th = 1 + r.below(20);
            let cells = (tw * th) as usize;
            let owners = if r.below(2) == 0 { Vec::new() } else { r.bytes(cells, 3) };
            let t = Rc::new(Picture { w: tw, h: th, pix: r.bytes(cells, 256), owners, ..Default::default() });
            let mode = match r.below(4) {
                0 => Mode::Flat(r.below(256) as u8),
                1 => Mode::Shaded(r.below(256) as u8),
                2 => Mode::Tex(t),
                _ => Mode::LitTex(t),
            };
            // corners in and around the picture, in no order, so that faces turned away and crossed ones are among them
            let corners = [3, 4, 5][r.below(3) as usize];
            let fv: Vec<FV> = (0..corners)
                .map(|_| FV { x: r.below(60) - 10, y: r.below(60) - 10, z: r.below(400) - 100, s: r.below(32) })
                .collect();
            let nodepth = r.below(2) == 0;
            let (color, depth) = (r.bytes((w * h) as usize, 4), r.bytes((w * h) as usize, 100));
            let own = if r.below(2) == 0 { Vec::new() } else { r.bytes((w * h) as usize, 3) };
            let start = || Pic2 { w, h, xo: 0, yo: 0, c: color.clone(), d: depth.clone(), own: own.clone() };
            let (mut got, mut want) = (start(), start());
            fill_face(&mut got, &mut ev, &fv, &mode, &shade, nodepth);
            by_pixel(&mut want, &fv, &mode, &shade, nodepth);
            assert_eq!((got.c, got.d, got.own), (want.c, want.d, want.own), "face {n}");
        }
    }

    #[test]
    fn a_shadow_and_a_copy_are_as_a_plane_of_their_own_gives_them() {
        let mut r = Random(2);
        let blend = r.bytes(1 << 16, 256);
        for n in 0..2000 {
            let (w, h) = (1 + r.below(30), 1 + r.below(30));
            let len = (w * h) as usize;
            let k = Kept { w, h, xo: r.below(20), yo: r.below(20), player: 0, color: r.bytes(len, 3), own: Vec::new(), depth: r.bytes(len, 256), has_depth: true, shadow: None };
            let clip = Clip { l: r.below(50) - 10, t: r.below(50) - 10, r: r.below(50), b: r.below(50) };
            let (x, y) = (r.below(70) - 20, r.below(70) - 20);
            let under = (r.below(2) == 0).then(|| r.below(256) as u8);
            let mut before = Target::new(40, 35);
            before.pix = r.bytes(before.pix.len(), 256);
            // every pixel by itself: what of the plane lands where
            let by_pixel = |of: &[u8], shadow: bool| {
                let mut pix = before.pix.clone();
                for (i, d) in pix.iter_mut().enumerate() {
                    let (tx, ty) = (i as i32 % before.w, i as i32 / before.w);
                    let (u, v) = (tx - (x - k.xo), ty - (y - k.yo));
                    if tx < clip.l || tx > clip.r || ty < clip.t || ty > clip.b || u < 0 || v < 0 || u >= w || v >= h {
                        continue;
                    }
                    let s = of[(v * w + u) as usize];
                    if s != 1 {
                        *d = if shadow { blend[s as usize * 256 + *d as usize] } else { s };
                    }
                }
                pix
            };
            let drawn = |f: &dyn Fn(&mut Target)| {
                let mut t = Target::new(before.w, before.h);
                t.pix.clone_from(&before.pix);
                f(&mut t);
                t.pix
            };
            let plane: Vec<u8> = k.color.iter().zip(&k.depth).map(|(&c, &d)| if c != 1 && under.is_none_or(|u| d > u) { 0 } else { 1 }).collect();
            assert_eq!(drawn(&|t| blit_shadow(t, &clip, &blend, &k, under, x, y)), by_pixel(&plane, true), "shadow {n}");
            assert_eq!(drawn(&|t| blit_plane_blend(t, &clip, &blend, &k.color, w, h, k.xo, k.yo, x, y)), by_pixel(&k.color, true), "blend {n}");
            assert_eq!(drawn(&|t| blit_plane_copy(t, &clip, &k.color, w, h, k.xo, k.yo, x, y)), by_pixel(&k.color, false), "copy {n}");
        }
    }
}
