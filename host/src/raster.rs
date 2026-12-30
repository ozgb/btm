//! Targets, the 2D drawing rules, pictures, text and terrain.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::rc::Rc;
use std::sync::Arc;

use crate::formats::{Font, Gaf, Model, Picture, Tnt};
use crate::owners::{Owners, Rect};
use crate::tables::Tables;
use crate::vfs::Vfs;

#[derive(Clone, Copy, Debug)]
pub struct Clip {
    pub l: i32,
    pub t: i32,
    pub r: i32, // inclusive
    pub b: i32, // inclusive
}

#[derive(Clone)]
pub struct Target {
    pub w: i32,
    pub h: i32,
    pub pix: Vec<u8>,
    /// Extent of the one `pixels` item that wrote the target from 0,0.
    pub ext: Option<(i32, i32)>,
    /// The pixels in a player's colour that is replaced; `None` until one is drawn. What draws a pixel says its owner too: `set` and
    /// `free` give it none, `put` one, and the others go by areas.
    pub own: Option<Box<Owners>>,
}

impl Target {
    pub fn new(w: i32, h: i32) -> Target {
        Target { w, h, pix: vec![0u8; (w * h) as usize], ext: None, own: None }
    }
    #[inline]
    pub fn set(&mut self, x: i32, y: i32, c: u8) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            let i = (y * self.w + x) as usize;
            self.pix[i] = c;
            self.free(i);
        }
    }
    /// `set` in a player's colour.
    #[inline]
    pub fn put(&mut self, x: i32, y: i32, c: u8, owner: u8) {
        self.set(x, y, c);
        if owner != 0 && x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.own([x, y, x + 1, y + 1]).row(x, y, 1)[0] = owner;
        }
    }
    /// The pixel of cell `i` was drawn in no player's colour.
    #[inline]
    pub fn free(&mut self, i: usize) {
        if let Some(o) = &mut self.own {
            o.free(i);
        }
    }
    /// The owners, to put some in this area.
    pub fn own(&mut self, a: Rect) -> &mut Owners {
        let (w, h) = (self.w, self.h);
        let o = self.own.get_or_insert_with(|| Box::new(Owners::new(w, h)));
        o.mark(a);
        o
    }
    /// The whole of this area was drawn in no player's colour.
    pub fn wipe(&mut self, a: Rect) {
        if let Some(o) = &mut self.own {
            o.wipe(a);
        }
    }
    /// The owners of an area's pixels, a byte each, or nothing when it is clear that none has one.
    pub fn owners(&self, a: Rect) -> Vec<u8> {
        self.own.as_ref().map(|o| o.of(a)).unwrap_or_default()
    }
    /// This area was drawn as a copy of what `from` has `(dx, dy)` before it, or of nothing.
    pub fn own_as(&mut self, a: Rect, from: Option<&Owners>, (dx, dy): (i32, i32)) {
        self.wipe(a);
        let [l, t, r, b] = [a[0].saturating_sub(dx), a[1].saturating_sub(dy), a[2].saturating_sub(dx), a[3].saturating_sub(dy)];
        if let Some(from) = from.filter(|o| o.any([l, t, r, b])) {
            self.own([0; 4]).take(from, [l, t, r, b], (dx, dy));
        }
    }
    #[inline]
    pub fn get(&self, x: i32, y: i32) -> u8 {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.pix[(y * self.w + x) as usize]
        } else {
            0
        }
    }
}

// ---------------------------------------------------------------- lines

pub fn clip_line(ax: i32, ay: i32, bx: i32, by: i32, c: &Clip) -> Option<(i32, i32, i32, i32)> {
    let to_right = ax <= bx;
    let down = ay <= by;
    let dx = bx.wrapping_sub(ax);
    let dy = by.wrapping_sub(ay);
    let (mut x0, mut y0, mut x1, mut y1) = (ax, ay, bx, by);
    let mul = |a: i32, b: i32| a.wrapping_mul(b);
    if x0 < c.l {
        if !to_right || dx == 0 {
            return None;
        }
        y0 = y0.wrapping_add(mul(c.l.wrapping_sub(x0), dy).wrapping_div(dx));
        x0 = c.l;
    }
    if y0 < c.t {
        if !down || dy == 0 {
            return None;
        }
        x0 = x0.wrapping_add(mul(c.t.wrapping_sub(y0), dx).wrapping_div(dy));
        y0 = c.t;
    }
    if x0 > c.r {
        if to_right || dx == 0 {
            return None;
        }
        y0 = y0.wrapping_add(mul(c.r.wrapping_sub(x0), dy).wrapping_div(dx));
        x0 = c.r;
    }
    if y0 > c.b {
        if down || dy == 0 {
            return None;
        }
        x0 = x0.wrapping_add(mul(c.b.wrapping_sub(y0), dx).wrapping_div(dy));
        y0 = c.b;
    }
    if x1 < c.l {
        if to_right || dx == 0 {
            return None;
        }
        y1 = y1.wrapping_add(mul(c.l.wrapping_sub(x1), dy).wrapping_div(dx));
        x1 = c.l;
    }
    if y1 < c.t {
        if down || dy == 0 {
            return None;
        }
        x1 = x1.wrapping_add(mul(c.t.wrapping_sub(y1), dx).wrapping_div(dy));
        y1 = c.t;
    }
    if x1 > c.r {
        if !to_right || dx == 0 {
            return None;
        }
        y1 = y1.wrapping_add(mul(c.r.wrapping_sub(x1), dy).wrapping_div(dx));
        x1 = c.r;
    }
    if y1 > c.b {
        if !down || dy == 0 {
            return None;
        }
        x1 = x1.wrapping_add(mul(c.b.wrapping_sub(y1), dx).wrapping_div(dy));
        y1 = c.b;
    }
    // an end still outside the clip is not defined: draw nothing
    for &(x, y) in &[(x0, y0), (x1, y1)] {
        if x < c.l || x > c.r || y < c.t || y > c.b {
            return None;
        }
    }
    Some((x0, y0, x1, y1))
}

pub fn draw_line<F: FnMut(&mut Target, i32, i32)>(t: &mut Target, c: &Clip, ax: i32, ay: i32, bx: i32, by: i32, mut f: F) {
    let (x0, y0, x1, y1) = match clip_line(ax, ay, bx, by, c) {
        Some(v) => v,
        None => return,
    };
    let (ax, ay, bx, by) = if x0 > x1 { (x1, y1, x0, y0) } else { (x0, y0, x1, y1) };
    let dx = bx.wrapping_sub(ax);
    let dy = by.wrapping_sub(ay);
    if dx == 0 {
        if ax >= 0 && ax < t.w {
            for y in ay.min(by).max(0)..=ay.max(by).min(t.h - 1) {
                f(t, ax, y);
            }
        }
    } else if dy == 0 {
        if ay >= 0 && ay < t.h {
            for x in ax.max(0)..=bx.min(t.w - 1) {
                f(t, x, ay);
            }
        }
    } else {
        let sy = if dy > 0 { 1 } else { -1 };
        let m = dy.wrapping_abs();
        let (mut x, mut y) = (ax, ay);
        if m <= dx {
            let mut e = m.wrapping_mul(2).wrapping_sub(dx);
            for _ in 0..=dx {
                f(t, x, y);
                x = x.wrapping_add(1);
                if e < 0 {
                    e = e.wrapping_add(m.wrapping_mul(2));
                } else {
                    e = e.wrapping_add(m.wrapping_mul(2).wrapping_sub(dx.wrapping_mul(2)));
                    y = y.wrapping_add(sy);
                }
            }
        } else {
            let mut e = dx.wrapping_mul(2).wrapping_sub(m);
            for _ in 0..=m {
                f(t, x, y);
                y = y.wrapping_add(sy);
                if e < 0 {
                    e = e.wrapping_add(dx.wrapping_mul(2));
                } else {
                    e = e.wrapping_add(dx.wrapping_mul(2).wrapping_sub(m.wrapping_mul(2)));
                    x = x.wrapping_add(1);
                }
            }
        }
    }
}

pub fn sin_table() -> Vec<i32> {
    (0..512).map(|k| (8192.0 * (2.0 * std::f64::consts::PI * k as f64 / 512.0).sin()).round() as i32).collect()
}

pub fn circ_sin(st: &[i32], angle: i32, scale: i32) -> i32 {
    ((st[(((angle.wrapping_add(32)) >> 7) & 511) as usize] as i64 * scale as i64 + 4096) >> 13) as i32
}
pub fn circ_cos(st: &[i32], angle: i32, scale: i32) -> i32 {
    ((st[(((angle.wrapping_add(16416)) >> 7) & 511) as usize] as i64 * scale as i64 + 4096) >> 13) as i32
}

// ---------------------------------------------------------------- polygon scan conversion

#[derive(Clone, Copy)]
pub struct EV {
    pub x: i32,
    pub y: i32,
    pub a: [i32; 4],
}

#[derive(Clone, Copy)]
struct Side {
    x: i32,
    a: [i32; 4],
    ok: bool,
}

const NOSIDE: Side = Side { x: 0, a: [0; 4], ok: false };

fn walk_side(v: &[EV], imin: usize, imax: usize, step: isize, ys: i32, ye: i32, rows: &mut [Side]) {
    let n = v.len();
    let mut i = imin;
    let mut cnt = 0usize;
    while i != imax {
        let j = ((i as isize + step).rem_euclid(n as isize)) as usize;
        let (p, q) = (&v[i], &v[j]);
        if p.y < q.y {
            let dy = q.y.wrapping_sub(p.y);
            let dx = (q.x.wrapping_sub(p.x).wrapping_shl(16)).wrapping_div(dy);
            let mut da = [0i32; 4];
            for k in 0..4 {
                da[k] = (q.a[k].wrapping_shl(16).wrapping_sub(p.a[k].wrapping_shl(16))).wrapping_div(dy);
            }
            let r0 = p.y.max(ys);
            let r1 = q.y.min(ye);
            for r in r0..r1 {
                if cnt >= rows.len() {
                    return;
                }
                let k = r.wrapping_sub(p.y);
                let x = (p.x.wrapping_shl(16).wrapping_add(0xFFFF).wrapping_add(k.wrapping_mul(dx))) >> 16;
                let mut a = [0i32; 4];
                for m in 0..4 {
                    a[m] = p.a[m].wrapping_shl(16).wrapping_add(k.wrapping_mul(da[m]));
                }
                rows[cnt] = Side { x, a, ok: true };
                cnt += 1;
            }
        }
        i = j;
    }
}

/// Fill the rows of a convex polygon; `f(x, y, attrs)` is called for each pixel (attributes interpolated, 16.16).
pub fn fill_spans<F: FnMut(i32, i32, &[i32; 4])>(v: &[EV], c: &Clip, f: F) {
    fill_spans_x(v, c, c.l, c.r, f)
}

/// As `fill_spans`; the rows are cut by `c`, the columns drawn only from `xl` (inclusive) to `xr` (exclusive end bound as `c.r`).
pub fn fill_spans_x<F: FnMut(i32, i32, &[i32; 4])>(v: &[EV], c: &Clip, xl: i32, xr: i32, mut f: F) {
    spans(v, c, xl, xr, |y, x0, x1, mut a, step| {
        for x in x0..x1 {
            f(x, y, &a);
            for k in 0..4 {
                a[k] = a[k].wrapping_add(step[k]);
            }
        }
    });
}

thread_local! {
    /// The two sides' rows, kept between polygons: a model's faces are thousands a frame.
    static SIDES: std::cell::Cell<Vec<Side>> = const { std::cell::Cell::new(Vec::new()) };
}

/// The rows of `fill_spans_x` a row at a time: `f(y, x0, x1, at, step)` draws `x0..x1`, which is not empty, with the attributes `at`
/// at `x0` and `step` more at each pixel after it (16.16, wrapping).
pub fn spans<F: FnMut(i32, i32, i32, [i32; 4], [i32; 4])>(v: &[EV], c: &Clip, xl: i32, xr: i32, mut f: F) {
    if v.len() < 2 {
        return;
    }
    let mut ymin = v[0].y;
    let mut ymax = v[0].y;
    let mut xmin = v[0].x;
    let mut xmax = v[0].x;
    let mut imin = 0;
    let mut imax = 0;
    for (i, p) in v.iter().enumerate() {
        if p.y < ymin {
            ymin = p.y;
            imin = i;
        }
        if p.y > ymax {
            ymax = p.y;
            imax = i;
        }
        xmin = xmin.min(p.x);
        xmax = xmax.max(p.x);
    }
    if xmax < c.l || xmin > c.r || ymax < c.t || ymin > c.b {
        return;
    }
    let ys = ymin.max(c.t);
    let ye = ymax.min(c.b);
    if ys >= ye {
        return;
    }
    let nrows = (ye - ys) as usize;
    let mut sides = SIDES.take();
    sides.clear();
    sides.resize(2 * nrows, NOSIDE);
    let (left, right) = sides.split_at_mut(nrows);
    walk_side(v, imin, imax, -1, ys, ye, left);
    walk_side(v, imin, imax, 1, ys, ye, right);
    for (r, (l, rr)) in left.iter().zip(right.iter()).enumerate() {
        if !l.ok || !rr.ok {
            continue;
        }
        let n0 = rr.x.wrapping_sub(l.x);
        if n0 <= 0 {
            continue;
        }
        let mut step = [0i32; 4];
        for k in 0..4 {
            let d = rr.a[k].wrapping_sub(l.a[k]);
            // most attributes of most faces are the same on both sides, and a division costs
            if d != 0 {
                step[k] = d.wrapping_div(n0);
            }
        }
        let mut start = l.a;
        let mut lx = l.x;
        if lx < xl {
            let m = xl.wrapping_sub(lx);
            for k in 0..4 {
                start[k] = start[k].wrapping_add(step[k].wrapping_mul(m));
            }
            lx = xl;
        }
        let rx = rr.x.min(xr);
        if lx < rx {
            f(ys + r as i32, lx, rx, start, step);
        }
    }
    SIDES.set(sides);
}

// ---------------------------------------------------------------- the renderer

/// A quick hash for the maps an item looks its names up in a few times (FxHash: not proof against chosen keys, which the
/// names of a display list need not be).
#[derive(Default, Clone, Copy)]
pub struct NameHasher(u64);

impl NameHasher {
    #[inline]
    fn add(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}

impl Hasher for NameHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let mut c = bytes.chunks_exact(8);
        for w in &mut c {
            self.add(u64::from_le_bytes(w.try_into().unwrap_or_default()));
        }
        let mut last = [0u8; 8];
        let rest = c.remainder();
        last[..rest.len()].copy_from_slice(rest);
        self.add(u64::from_le_bytes(last) ^ ((rest.len() as u64) << 56));
    }
    #[inline]
    fn write_u8(&mut self, v: u8) {
        self.add(v as u64);
    }
    #[inline]
    fn write_usize(&mut self, v: usize) {
        self.add(v as u64);
    }
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }
}

/// A map by name with the quick hash.
pub type NameMap<V> = HashMap<String, V, BuildHasherDefault<NameHasher>>;

pub struct Kept {
    pub w: i32,
    pub h: i32,
    pub xo: i32,
    pub yo: i32,
    /// The item's `colour`.
    pub player: i32,
    pub color: Vec<u8>,
    /// Each pixel's owner, as `Owners` has them; empty for none.
    pub own: Vec<u8>,
    pub depth: Vec<u8>,
    /// The picture was made on the depth-plane path (a `cargo` picture always was).
    pub has_depth: bool,
    pub shadow: Option<Shadow>,
}

pub struct Shadow {
    pub w: i32,
    pub h: i32,
    pub xo: i32,
    pub yo: i32,
    pub color: Vec<u8>,
}

#[cfg(feature = "testhooks")]
fn fake_seed() -> Option<u64> {
    std::env::var("RASTER_FAKE").ok().and_then(|s| s.parse().ok())
}
#[cfg(not(feature = "testhooks"))]
fn fake_seed() -> Option<u64> {
    None
}

/// The players' colours.
pub const COLOURS: usize = 10;
/// The file whose entries of ten frames are the players' textures, and the entry of it that is their logo.
const LOGOS: (&str, &str) = ("textures/logos.gaf", "32xlogos");
/// The other entries with a frame for each player's colour: the dots of the minimap.
const DOTS: (&str, [&str; 2]) = ("anims/fx.gaf", ["radlogo", "nuclogo"]);

pub struct Renderer {
    /// The size of the screen, and of a target that an item names first.
    pub frame: (i32, i32),
    pub tab: Rc<Tables>,
    pub cur_map: Option<String>,
    pub vfs: Vfs,
    pub targets: NameMap<Target>,
    pub pics: NameMap<Rc<Picture>>,
    pub gafs: HashMap<String, Option<Arc<Gaf>>>,
    pub gaf_pics: HashMap<String, Option<Rc<Picture>>>,
    /// `picture` by the name as the item gives it (a GAF frame's name: a name of a made picture is not kept here).
    pub named_pics: NameMap<Option<Rc<Picture>>>,
    /// By colour, whether it is replaced: its pictures then carry their owner.
    replaced: [bool; COLOURS],
    /// The pictures of the replaced colours, by file, entry and colour.
    player_pics: HashMap<(String, usize, usize), Option<Rc<Picture>>>,
    pub fonts: HashMap<String, Option<Rc<Font>>>,
    pub maps: HashMap<String, Option<Rc<Tnt>>>,
    pub models: HashMap<String, Option<Rc<Model>>>,
    pub(crate) ahead: Option<std::sync::mpsc::Receiver<crate::ahead::Loaded>>,
    pub tex_index: Option<crate::ahead::TexIndex>,
    /// A face's texture name as `tex_index` resolves it, by the name as the face gives it.
    pub tex_names: NameMap<Option<TexName>>,
    pub kept: HashMap<String, Kept>,
    pub sin_t: Vec<i32>,
    pub fake: Option<u64>,
    pub clock: u64,
    pub tick: i32,
    pub scroll: (i32, i32),
    pub anim: HashMap<(String, usize), AnimState>,
}

/// A texture name of a model's face: its GAF file and entry, and the frames of the entry as `gaf_frame` gives them by the
/// entry's name (filled as they are asked for). An entry of a frame a colour has the replaced colours' after them.
pub struct TexName {
    pub file: Rc<str>,
    pub entry: usize,
    pub gaf: Option<Arc<Gaf>>,
    pub frames: Vec<Option<Option<Rc<Picture>>>>,
}

#[derive(Clone)]
pub struct AnimState {
    pub at: u64,
    pub frame: usize,
    pub left: u16,
    pub ended: bool,
}

pub fn decode_name(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let h = |c: u8| -> Option<u8> {
                match c {
                    b'0'..=b'9' => Some(c - b'0'),
                    b'a'..=b'f' => Some(c - b'a' + 10),
                    b'A'..=b'F' => Some(c - b'A' + 10),
                    _ => None,
                }
            };
            if let (Some(x), Some(y)) = (h(b[i + 1]), h(b[i + 2])) {
                out.push(x * 16 + y);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

/// A name of raw bytes as a string of one char a byte (Latin-1), so that no byte is lost.
pub fn name_str(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

pub fn pnum(s: &str) -> i32 {
    // most of the numbers in a frame's operations are a 0 or a 1
    if let [c @ b'0'..=b'9'] = s.as_bytes() {
        return (c - b'0') as i32;
    }
    s.parse::<i64>().map(|v| v as i32).unwrap_or(0)
}

impl Renderer {
    /// The screen takes another size and is blank; a target made before holds at least a frame of that size.
    pub fn resize_screen(&mut self, w: i32, h: i32) {
        self.frame = (w, h);
        for t in self.targets.values_mut().filter(|t| t.w < w || t.h < h) {
            let mut n = Target::new(t.w.max(w), t.h.max(h));
            for y in 0..t.h {
                let (from, to) = ((y * t.w) as usize, (y * n.w) as usize);
                n.pix[to..to + t.w as usize].copy_from_slice(&t.pix[from..from + t.w as usize]);
            }
            n.ext = t.ext;
            n.own_as([0, 0, t.w, t.h], t.own.as_deref(), (0, 0));
            *t = n;
        }
        self.targets.insert("screen".to_string(), Target::new(w, h));
    }

    pub fn new(vfs: Vfs, tab: Tables) -> Renderer {
        let mut targets = NameMap::default();
        targets.insert("screen".to_string(), Target::new(640, 480));
        Renderer {
            tab: Rc::new(tab),
            cur_map: None,
            vfs,
            targets,
            frame: (640, 480),
            pics: NameMap::default(),
            gafs: HashMap::new(),
            gaf_pics: HashMap::new(),
            named_pics: NameMap::default(),
            replaced: [false; COLOURS],
            player_pics: HashMap::new(),
            fonts: HashMap::new(),
            maps: HashMap::new(),
            models: HashMap::new(),
            ahead: None,
            tex_index: None,
            tex_names: NameMap::default(),
            kept: HashMap::new(),
            sin_t: sin_table(),
            fake: fake_seed(),
            clock: 0,
            tick: 0,
            scroll: (0, 0),
            anim: HashMap::new(),
        }
    }

    #[cfg(feature = "testhooks")]
    pub fn rnd(&mut self) -> u8 {
        let s = self.fake.get_or_insert(1);
        *s ^= *s << 13;
        *s ^= *s >> 7;
        *s ^= *s << 17;
        (*s >> 24) as u8
    }

    /// Run `f` on the target `tname`, taken out of the map; it is put back also when `f` panics.
    pub fn with_target<F: FnOnce(&mut Renderer, &mut Target)>(&mut self, tname: &str, f: F) {
        let mut t = self.targets.remove(tname).unwrap_or_else(|| Target::new(self.frame.0, self.frame.1));
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(self, &mut t)));
        self.targets.insert(tname.to_string(), t);
        if let Err(e) = res {
            std::panic::resume_unwind(e);
        }
    }

    #[cfg(not(feature = "testhooks"))]
    pub fn fake_fill(&mut self, _tname: &str, _x0: i32, _y0: i32, _x1: i32, _y1: i32) {}

    /// Unknown content (a file the host could not read): only used by the tests that make the data up.
    #[cfg(feature = "testhooks")]
    pub fn fake_fill(&mut self, tname: &str, x0: i32, y0: i32, x1: i32, y1: i32) {
        if self.fake.is_none() {
            return;
        }
        let mut t = self.targets.remove(tname).unwrap_or_else(|| Target::new(self.frame.0, self.frame.1));
        for y in y0.max(0)..y1.min(t.h) {
            for x in x0.max(0)..x1.min(t.w) {
                let v = self.rnd();
                t.pix[(y * t.w + x) as usize] = v;
            }
        }
        self.targets.insert(tname.to_string(), t);
    }

    pub fn gaf(&mut self, file: &str) -> Option<Arc<Gaf>> {
        if let Some(g) = self.gafs.get(file) {
            return g.clone();
        }
        let g = self.vfs.read(file).and_then(Gaf::parse).map(Arc::new);
        self.gafs.insert(file.to_string(), g.clone());
        g
    }

    /// A GAF frame by file, entry and frame, with the offsets of the name when given.
    pub fn gaf_frame(&mut self, file: &str, entry: &str, frame: usize, offs: Option<(i32, i32)>) -> Option<Rc<Picture>> {
        let key = crate::ahead::frame_key(file, entry, frame, offs);
        if let Some(p) = self.gaf_pics.get(&key) {
            return p.clone();
        }
        let r = (|| {
            let g = self.gaf(file)?;
            let e = g.find(entry)?;
            let mut p = g.frame(e, frame)?;
            if let Some((xo, yo)) = offs {
                p.xo = xo;
                p.yo = yo;
            }
            Some(Rc::new(p))
        })();
        self.gaf_pics.insert(key, r.clone());
        r
    }

    /// Which colours are replaced from here on, as `specs/host-display.md` has it. The kept pictures of a colour that changes are made anew.
    pub fn replace_colours(&mut self, replaced: [bool; COLOURS]) {
        let was = std::mem::replace(&mut self.replaced, replaced);
        if was != replaced {
            self.kept.retain(|_, k| usize::try_from(k.player).ok().filter(|&c| c < COLOURS).is_none_or(|c| was[c] == replaced[c]));
            self.named_pics.clear();
            for c in (0..COLOURS).filter(|&c| was[c] && !replaced[c]) {
                self.give_back(c);
            }
            if replaced == [false; COLOURS] {
                self.targets.values_mut().for_each(|t| t.own = None);
            }
        }
    }

    /// The colour `c` is no longer replaced: what is drawn in it, and stays, is in the game's own colour again.
    fn give_back(&mut self, c: usize) {
        // the index that a logo of this colour has where the first colour's has the one
        let mut index: [u8; 256] = std::array::from_fn(|i| i as u8);
        for (file, entry) in [LOGOS, (DOTS.0, DOTS.1[1]), (DOTS.0, DOTS.1[0])] {
            if let (Some(from), Some(to)) = (self.gaf_frame(file, entry, 0, None), self.gaf_frame(file, entry, c, None)) {
                from.pix.iter().zip(&to.pix).for_each(|(&f, &t)| index[f as usize] = t);
            }
        }
        let owner = c as u8 + 1;
        for t in self.targets.values_mut() {
            let Some(o) = &mut t.own else { continue };
            for [l, top, r, b] in o.areas().collect::<Vec<_>>() {
                for y in top..b {
                    let at = (y * t.w + l) as usize;
                    let cells = o.row(l, y, (r - l) as usize);
                    for (o, p) in cells.iter_mut().zip(&mut t.pix[at..]).filter(|(o, _)| **o == owner) {
                        (*o, *p) = (0, index[*p as usize]);
                    }
                }
            }
        }
        for p in self.pics.values_mut().filter(|p| p.owners.contains(&owner)) {
            let p = Rc::make_mut(p);
            for (o, p) in p.owners.iter_mut().zip(&mut p.pix).filter(|(o, _)| **o == owner) {
                (*o, *p) = (0, index[*p as usize]);
            }
            if p.owners.iter().all(|&o| o == 0) {
                p.owners = Vec::new();
            }
        }
    }

    /// Frame `colour` of an entry of a frame a colour, as it is shown while that colour is replaced: None while it isn't, or
    /// when the entry isn't one.
    ///
    /// Its shades are the first colour's, whichever the colour: the darkest colours' frames have too few. `keyed`: it is drawn as a
    /// sprite, whose transparent cells stay so; a texture has none.
    pub fn replaced_frame(&mut self, file: &str, entry: usize, colour: usize, keyed: bool) -> Option<Rc<Picture>> {
        if !*self.replaced.get(colour)? {
            return None;
        }
        let key = (file.to_string(), entry, colour);
        if let Some(p) = self.player_pics.get(&key) {
            return p.clone();
        }
        let p = self.gaf(file).filter(|g| g.entries[entry].frames.len() == COLOURS).and_then(|g| {
            let frames: Vec<Picture> = (0..COLOURS).map(|c| g.frame(entry, c)).collect::<Option<_>>()?;
            replaced_picture(&frames, colour, keyed)
        });
        self.player_pics.insert(key, p.clone().map(Rc::new));
        p.map(Rc::new)
    }

    /// The palette index a player's logo of the first colour has most of: a replaced colour is shown as it is there.
    pub fn logo_index(&mut self) -> Option<u8> {
        let (file, entry) = LOGOS;
        let p = self.gaf_frame(file, entry, 0, None)?;
        let mut count = [0usize; 256];
        p.pix.iter().for_each(|&v| count[v as usize] += 1);
        (0..=255u8).max_by_key(|&i| (count[i as usize], std::cmp::Reverse(i))).filter(|_| !p.pix.is_empty())
    }

    /// Whether a colour is replaced.
    pub fn replaces(&self, colour: i32) -> bool {
        usize::try_from(colour).is_ok_and(|c| self.replaced.get(c) == Some(&true))
    }

    /// The picture a name stands for (not a target picture).
    pub fn picture(&mut self, raw: &str) -> Option<Rc<Picture>> {
        if raw.starts_with('@') || raw.starts_with('?') {
            return self.pics.get(raw).cloned();
        }
        if let Some(p) = self.named_pics.get(raw) {
            return p.clone();
        }
        let p = self.gaf_picture(raw);
        self.named_pics.insert(raw.to_string(), p.clone());
        p
    }

    fn gaf_picture(&mut self, raw: &str) -> Option<Rc<Picture>> {
        // <file>:<entry>:<frame>[:<xo>,<yo>] split from the right
        let mut parts: Vec<&str> = raw.rsplitn(2, ':').collect(); // [last, rest]
        if parts.len() < 2 {
            return None;
        }
        let mut offs = None;
        let mut rest = parts.pop().unwrap();
        let last = parts.pop().unwrap();
        let frame_s;
        if last.contains(',') {
            let mut it = last.splitn(2, ',');
            let xo = pnum(it.next()?);
            let yo = pnum(it.next()?);
            offs = Some((xo, yo));
            let mut p2: Vec<&str> = rest.rsplitn(2, ':').collect();
            if p2.len() < 2 {
                return None;
            }
            rest = p2.pop().unwrap();
            frame_s = p2.pop().unwrap();
        } else {
            frame_s = last;
        }
        let frame: usize = frame_s.parse().ok()?;
        let mut p3: Vec<&str> = rest.rsplitn(2, ':').collect();
        if p3.len() < 2 {
            return None;
        }
        let file = p3.pop().unwrap();
        let entry = p3.pop().unwrap();
        let file = name_str(&decode_name(file));
        let entry = name_str(&decode_name(entry));
        let texture = file.eq_ignore_ascii_case(LOGOS.0);
        if texture || file.eq_ignore_ascii_case(DOTS.0) && DOTS.1.iter().any(|e| entry.eq_ignore_ascii_case(e)) {
            let found = self.gaf(&file).and_then(|g| g.find(&entry));
            if let Some(p) = found.and_then(|e| self.replaced_frame(&file, e, frame, !texture)) {
                let (xo, yo) = offs.unwrap_or((p.xo, p.yo));
                return Some(if (xo, yo) == (p.xo, p.yo) { p } else { Rc::new(Picture { xo, yo, ..(*p).clone() }) });
            }
        }
        self.gaf_frame(&file, &entry, frame, offs)
    }

    pub fn target_mut(&mut self, name: &str) -> &mut Target {
        if !self.targets.contains_key(name) {
            let (w, h) = self.frame;
            self.targets.insert(name.to_string(), Target::new(w, h));
        }
        self.targets.get_mut(name).expect("the target was just made")
    }

    pub fn font(&mut self, name: &str) -> Option<Rc<Font>> {
        if let Some(f) = self.fonts.get(name) {
            return f.clone();
        }
        let lname = name.to_ascii_lowercase();
        let f = self.vfs.read(&format!("fonts/{}.fnt", lname)).and_then(Font::parse).map(Rc::new);
        self.fonts.insert(name.to_string(), f.clone());
        f
    }

    pub fn map(&mut self, name: &str) -> Option<Rc<Tnt>> {
        if let Some(f) = self.maps.get(name) {
            return f.clone();
        }
        let f = self.vfs.read(&format!("maps/{}.tnt", name)).and_then(Tnt::parse).map(Rc::new);
        self.maps.insert(name.to_string(), f.clone());
        f
    }

    pub fn model(&mut self, name: &str) -> Option<Rc<Model>> {
        if let Some(f) = self.models.get(name) {
            return f.clone();
        }
        let f = self.vfs.read(&format!("objects3d/{}.3do", name)).and_then(|d| Model::parse(&d)).map(Rc::new);
        self.models.insert(name.to_string(), f.clone());
        f
    }
}

/// The palette of the pixels a player's replaced colour owns: each entry of `pal` as the shade of `rgb` that is as bright beside it
/// as the entry is beside entry `own`.
pub fn player_palette(pal: &[u8], own: u8, rgb: [u8; 3]) -> Vec<u8> {
    const WHITE: i32 = 3 * 255;
    let sum = |e: &[u8]| e[..3].iter().map(|&v| v as i32).sum::<i32>();
    let full = pal.chunks_exact(4).nth(own as usize).map_or(0, sum).clamp(1, WHITE - 1);
    let shade = |v: i32, s: i32| if s <= full { (v * s + full / 2) / full } else { v + ((255 - v) * (s - full) + (WHITE - full) / 2) / (WHITE - full) };
    pal.chunks_exact(4).take(256).flat_map(|e| rgb.map(|v| shade(v as i32, sum(e)) as u8).into_iter().chain([0])).collect()
}

/// Frame `colour` of the frames of an entry, by colour, with the cells that are in the player's colour owned by it and taken from
/// the first frame. A cell that most frames have alike is the same for every player: an outline, or what is around a logo. Frames
/// can differ in size (`32XGouraud` of the game has some a row higher): beyond its edge, a frame has the cells of the edge. None
/// for frames that are empty or in layers.
fn replaced_picture(frames: &[Picture], colour: usize, keyed: bool) -> Option<Picture> {
    let first = frames.first()?;
    if frames.iter().any(|f| f.pix.is_empty() || !f.layers.is_empty()) {
        return None;
    }
    let mut p = frames.get(colour)?.clone();
    p.owners = vec![0; p.pix.len()];
    for i in 0..p.pix.len() {
        let (x, y) = (i as i32 % p.w, i as i32 / p.w);
        let at = |f: &Picture| (y.min(f.h - 1) * f.w + x.min(f.w - 1)) as usize;
        let j = at(first);
        let alike = frames.iter().filter(|f| f.pix[at(f)] == first.pix[j]).count();
        if 2 * alike <= frames.len() && (!keyed || first.present(j) && p.present(i)) {
            (p.pix[i], p.owners[i]) = (first.pix[j], colour as u8 + 1);
        }
    }
    Some(p)
}

// ---------------------------------------------------------------- picture drawing

/// Draw a one-piece picture: for each present cell inside the clip, `f(dst, src)`.
pub fn draw_cells<F: FnMut(&mut u8, u8)>(t: &mut Target, c: &Clip, p: &Picture, x: i32, y: i32, mut f: F) {
    let tr = p.transparent;
    let rows = cell_rows(t, c, p, x, y, |dst, src, mask| match mask {
        Some(mask) => {
            for ((d, &s), &m) in dst.iter_mut().zip(src).zip(mask) {
                if m != 0 {
                    f(d, s);
                }
            }
        }
        None => {
            for (d, &s) in dst.iter_mut().zip(src) {
                if s != tr {
                    f(d, s);
                }
            }
        }
    });
    if let Some((x0, x1, y0, y1, ox, oy)) = rows {
        for ty in y0..y1 {
            let py = (ty - oy) as usize;
            for tx in x0..x1 {
                let px = (tx - ox) as usize;
                let i = py * p.w as usize + px;
                if p.present(i) {
                    f(&mut t.pix[(ty * t.w + tx) as usize], p.pix[i]);
                }
            }
        }
    }
}

/// `draw_cells` with `*dst = src`, which the rows take as a whole.
pub fn copy_cells(t: &mut Target, c: &Clip, p: &Picture, x: i32, y: i32) {
    let tr = p.transparent;
    let rows = cell_rows(t, c, p, x, y, |dst, src, mask| match mask {
        Some(mask) => {
            for ((d, &s), &m) in dst.iter_mut().zip(src).zip(mask) {
                *d = if m != 0 { s } else { *d };
            }
        }
        None => {
            for (d, &s) in dst.iter_mut().zip(src) {
                *d = if s != tr { s } else { *d };
            }
        }
    });
    if rows.is_some() {
        draw_cells(t, c, p, x, y, |d, s| *d = s);
    }
}

/// The rows of a picture inside the clip, each as `row(target cells, picture cells, present mask of a compressed picture)`.
/// A picture or target that holds fewer cells than its size is not drawn: its bounds are given back (x0, x1, y0, y1, and the
/// picture's origin on the target) for a drawing a cell at a time.
fn cell_rows<F: FnMut(&mut [u8], &[u8], Option<&[u8]>)>(t: &mut Target, c: &Clip, p: &Picture, x: i32, y: i32, mut row: F) -> Option<(i32, i32, i32, i32, i32, i32)> {
    let ox = x.wrapping_sub(p.xo);
    let oy = y.wrapping_sub(p.yo);
    let x0 = c.l.max(ox).max(0);
    let x1 = (c.r.wrapping_add(1)).min(ox.wrapping_add(p.w)).min(t.w);
    let y0 = c.t.max(oy).max(0);
    let y1 = (c.b.wrapping_add(1)).min(oy.wrapping_add(p.h)).min(t.h);
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let cells = p.w as i64 * p.h as i64;
    let whole = (p.pix.len() as i64) >= cells && (p.compressed == 0 || p.mask.len() as i64 >= cells) && t.pix.len() as i64 >= t.w as i64 * t.h as i64;
    if !whole {
        return Some((x0, x1, y0, y1, ox, oy));
    }
    let n = (x1 - x0) as usize;
    for ty in y0..y1 {
        let from = (ty - oy) as usize * p.w as usize + (x0 - ox) as usize;
        let dst = &mut t.pix[(ty * t.w + x0) as usize..][..n];
        let mask = if p.compressed != 0 { Some(&p.mask[from..from + n]) } else { None };
        row(dst, &p.pix[from..from + n], mask);
    }
    None
}

/// How what a picture is drawn with goes to the pixels' owners.
#[derive(Clone, Copy, PartialEq)]
pub enum Owns {
    /// The present cells give theirs.
    Cells,
    /// `Cells` of every cell, present or not.
    Whole,
    /// `Cells`, but one with no owner leaves the pixel its own.
    Mixed,
    /// The present cells take the pixels' owners away.
    Nothing,
}

/// The owners of the pixels that a picture was drawn on, as `draw_cells` and `copy_cells` go over them.
pub fn own_cells(t: &mut Target, c: &Clip, p: &Picture, x: i32, y: i32, how: Owns) {
    let owned = !p.owners.is_empty() && how != Owns::Nothing;
    if t.own.is_none() && !owned {
        return;
    }
    let (ox, oy) = (x.wrapping_sub(p.xo), y.wrapping_sub(p.yo));
    let (tr, mix) = (p.transparent, how == Owns::Mixed);
    let area = [c.l.max(ox), c.t.max(oy), c.r.wrapping_add(1).min(ox.wrapping_add(p.w)), c.b.wrapping_add(1).min(oy.wrapping_add(p.h))];
    own_area(t, area, owned, mix, |x, y, d| {
        let from = (y - oy) as usize * p.w as usize + (x - ox) as usize;
        let to = from + d.len();
        match (p.pix.get(from..to), p.mask.get(from..to)) {
            _ if how == Owns::Whole => own_row(d, mix, |_| true, |k| p.owner(from + k)),
            (Some(s), _) if p.compressed == 0 && !owned => d.iter_mut().zip(s).for_each(|(d, &s)| *d = if s != tr { 0 } else { *d }),
            (_, Some(m)) if p.compressed != 0 && !owned => d.iter_mut().zip(m).for_each(|(d, &m)| *d = if m != 0 { 0 } else { *d }),
            _ => own_row(d, mix, |k| p.present(from + k), |k| if owned { p.owner(from + k) } else { 0 }),
        }
    });
}

#[inline]
fn own_row(d: &mut [u8], mix: bool, drawn: impl Fn(usize) -> bool, owner: impl Fn(usize) -> u8) {
    for (k, d) in d.iter_mut().enumerate() {
        let o = owner(k);
        if drawn(k) && !(mix && o == 0) {
            *d = o;
        }
    }
}

/// The rows of an area that something was drawn on, each as `row(its left, its top, the owners there)`. Nothing is asked for where
/// there is nothing to change: `owned` says that some of what was drawn has an owner, and `mix` that the rest leaves the pixels theirs.
pub fn own_area(t: &mut Target, a: Rect, owned: bool, mix: bool, mut row: impl FnMut(i32, i32, &mut [u8])) {
    let [l, top, r, b] = [a[0].max(0), a[1].max(0), a[2].min(t.w), a[3].min(t.h)];
    if l >= r || top >= b || !owned && (mix || !t.own.as_ref().is_some_and(|o| o.any([l, top, r, b]))) {
        return;
    }
    let o = t.own(if owned { [l, top, r, b] } else { [0; 4] });
    for y in top..b {
        row(l, y, o.row(l, y, (r - l) as usize));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn renderer() -> Renderer {
        let mut r = Renderer::new(Vfs::mount(std::path::Path::new("no such directory")), Tables::new(vec![0; 1024]));
        r.resize_screen(4, 2);
        r
    }

    #[test]
    fn a_colour_that_is_no_longer_replaced_leaves_no_owner() {
        let mut r = renderer();
        let kept = |player, c: u8| Kept { w: 1, h: 1, xo: 0, yo: 0, player, color: vec![c], own: vec![player as u8 + 1], depth: vec![3], has_depth: true, shadow: None };
        r.kept.insert("a".into(), kept(0, 5));
        r.kept.insert("b".into(), kept(1, 6));
        let mut replaced = [false; COLOURS];
        (replaced[0], replaced[1]) = (true, true);
        r.replace_colours(replaced);
        assert!(r.kept.is_empty() && r.replaces(1) && !r.replaces(2) && !r.replaces(-1) && !r.replaces(10));
        r.kept.insert("a".into(), kept(0, 5));
        r.kept.insert("b".into(), kept(1, 6));
        r.target_mut("screen").put(1, 0, 8, 2);
        r.target_mut("screen").put(2, 0, 8, 1);
        // the logos' index 8 is 33 in the second colour
        for (c, i) in [(0, 8), (1, 33)] {
            r.gaf_pics.insert(format!("anims/fx.gaf\u{1}radlogo\u{1}{c}\u{1}None"), Some(Rc::new(Picture { w: 1, h: 1, pix: vec![i], ..Default::default() })));
        }
        r.pics.insert("p".into(), Rc::new(Picture { w: 1, h: 1, pix: vec![7], owners: vec![1], ..Default::default() }));
        // only the picture in the colour that changes is made anew
        replaced[1] = false;
        r.replace_colours(replaced);
        assert_eq!(r.kept.keys().collect::<Vec<_>>(), ["a"]);
        assert_eq!((r.targets["screen"].owners([0, 0, 4, 1]), &r.targets["screen"].pix[..4]), (vec![0, 0, 1, 0], &[0, 33, 8, 0][..]));
        r.replace_colours([false; COLOURS]);
        assert!(r.kept.is_empty() && r.targets["screen"].own.is_none() && r.pics["p"].owners.is_empty());
        assert_eq!(r.targets["screen"].pix, [0, 33, 8, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn a_replaced_colour_owns_what_differs_between_the_players() {
        // an outline, one shade a colour, and an outline that only the last colour has otherwise
        let frames: Vec<Picture> = (0..10u8).map(|c| Picture { w: 3, h: 1, transparent: 9, pix: vec![50, 100 + c, if c == 9 { 61 } else { 60 }], ..Default::default() }).collect();
        let p = replaced_picture(&frames, 9, true).unwrap();
        assert_eq!((p.pix, p.owners), (vec![50, 100, 61], vec![0, 10, 0]));
        // the first colour's shade is the transparent index: a texture has it all the same
        let key: Vec<Picture> = frames.iter().map(|f| Picture { transparent: 100, ..f.clone() }).collect();
        let owners = |keyed| replaced_picture(&key, 3, keyed).unwrap().owners;
        assert_eq!((owners(true), owners(false)), (vec![0, 0, 0], vec![0, 4, 0]));
        let mut odd = frames;
        // a frame that is a row higher than the others is replaced too, and the others beside it
        odd[3].h = 2;
        odd[3].pix.extend([50, 103, 60]);
        let p = replaced_picture(&odd, 3, true).unwrap();
        assert_eq!((p.pix, p.owners), (vec![50, 100, 60, 50, 100, 60], vec![0, 4, 0, 0, 4, 0]));
        assert_eq!(replaced_picture(&odd, 0, true).unwrap().owners, [0, 1, 0]);
        odd[5].pix.clear();
        assert!(replaced_picture(&odd, 0, true).is_none());
    }

    #[test]
    fn a_player_palette_has_the_colour_itself_at_the_logos_index() {
        let pal: Vec<u8> = [[0, 0, 0], [20, 30, 50], [40, 60, 100], [255, 255, 255]].iter().flat_map(|c| [c[0], c[1], c[2], 0]).collect();
        let p = player_palette(&pal, 2, [212, 255, 30]);
        assert_eq!(p, [0, 0, 0, 0, 106, 128, 15, 0, 212, 255, 30, 0, 255, 255, 255, 0]);
        // a logo of black, or of white, has no shades to go by
        for own in [0, 3] {
            assert_eq!(player_palette(&pal, own, [10, 20, 30]).len(), pal.len());
        }
    }

    /// The owners after items on a screen of 4 by 2 whose top row is owned by 1, 1, 0 and 0, with the pictures `p` (its last cell
    /// is transparent, and its first owned by 2) and `q` (the same with no owner).
    fn owners(items: &[&str]) -> Vec<u8> {
        let mut r = renderer();
        r.replace_colours([true; COLOURS]);
        let p = Picture { w: 3, h: 1, transparent: 5, pix: vec![6, 7, 5], owners: vec![2, 0, 0], ..Default::default() };
        r.pics.insert("@q".into(), Rc::new(Picture { owners: Vec::new(), ..p.clone() }));
        r.pics.insert("@p".into(), Rc::new(p));
        for x in 0..2 {
            r.target_mut("screen").put(x, 0, 9, 1);
        }
        for i in items {
            r.item(&i.split(' ').collect::<Vec<_>>());
        }
        let mut o = r.targets["screen"].owners([0, 0, 4, 1]);
        o.resize(4, 0);
        o
    }

    #[test]
    fn an_item_says_whose_its_pixels_are() {
        let none = [0; 4];
        assert_eq!(owners(&[]), [1, 1, 0, 0]);
        // the cells give theirs, and a transparent one nothing
        assert_eq!(owners(&["sprite screen 0 0 4 2 @p 1 0"]), [1, 2, 0, 0]);
        assert_eq!(owners(&["sprite screen 0 0 4 2 @q 0 0"]), none);
        assert_eq!(owners(&["sprite screen 0 0 4 2 @q 1 0"]), [1, 0, 0, 0]);
        assert_eq!(owners(&["sprite screen 0 0 1 2 @q 0 0"]), [0, 1, 0, 0]);
        assert_eq!(owners(&["sprite_opaque screen 0 0 4 2 @p 0 0"]), [2, 0, 0, 0]);
        // of a blend, a cell with none leaves the pixel its own
        assert_eq!(owners(&["sprite_blend screen 0 0 4 2 @q 0 0"]), [1, 1, 0, 0]);
        assert_eq!(owners(&["sprite_blend screen 0 0 4 2 @p 0 0"]), [2, 1, 0, 0]);
        assert_eq!(owners(&["sprite_shadow screen 0 0 4 2 @q 0 0"]), [1, 1, 0, 0]);
        assert_eq!(owners(&["sprite_gray screen 0 0 4 2 @p 1 0"]), [1, 0, 0, 0]);
        assert_eq!(owners(&["sprite_erase screen 0 0 4 2 @p 0 0 0"]), [0, 1, 0, 0]);
        assert_eq!(owners(&["fade screen 0 0 4 2 -5"]), [1, 1, 0, 0]);
        assert_eq!(owners(&["gray screen 0 0 1 2"]), [0, 1, 0, 0]);
        assert_eq!(owners(&["fill screen 1 0 4 2 3"]), [1, 0, 0, 0]);
        assert_eq!(owners(&["line screen 0 0 4 2 1 0 1 1 3"]), [1, 0, 0, 0]);
        assert_eq!(owners(&["dither screen 0 0 4 2 0"]), [0, 1, 0, 0]);
        assert_eq!(owners(&["clear screen 0 0 4 2 3"]), none);
        // a copy of a pixel is owned as the pixel is
        assert_eq!(owners(&["blit other 0 0 4 2 screen 1 0", "clear screen 0 0 4 2 0", "copy screen 0 0 4 2 other 1 0 3 0 1 0"]), [0, 1, 1, 0]);
        assert_eq!(owners(&["blit screen 0 0 4 2 screen 1 0"]), [0, 1, 1, 0]);
        assert_eq!(owners(&["blit screen 1 0 4 2 nothing 0 0"]), [1, 0, 0, 0]);
        // the screen as a picture, when it was drawn as one
        assert_eq!(owners(&["pixels other 0 0 3 1 @p", "sprite screen 0 0 4 2 target:other 1 0"]), [1, 2, 0, 0]);
    }

    /// What the walk of a polygon's rows calls with, over polygons in no order, as one number. The number is the one the walk that
    /// drew a pixel at a time gave.
    #[test]
    fn polygons_are_walked_over_the_same_pixels_with_the_same_attributes() {
        let mut seed = 1u64;
        let mut below = |n: u64| {
            seed = seed.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(1);
            ((seed >> 33) % n) as i32
        };
        let (mut hash, mut pixels) = (0xcbf2_9ce4_8422_2325u64, 0);
        for _ in 0..3000 {
            let corners = 2 + below(5);
            let v: Vec<EV> = (0..corners).map(|_| EV { x: below(80) - 20, y: below(80) - 20, a: std::array::from_fn(|_| below(600) - 300) }).collect();
            let clip = Clip { l: below(20) - 5, t: below(20) - 5, r: below(60), b: below(60) };
            let (xl, xr) = (below(30) - 10, below(70));
            fill_spans_x(&v, &clip, xl, xr, |x, y, a| {
                pixels += 1;
                for w in [x, y, a[0], a[1], a[2], a[3]] {
                    hash = (hash ^ w as u32 as u64).wrapping_mul(0x100_0000_01b3);
                }
            });
        }
        assert_eq!((pixels, hash), (209_151, 6_702_195_947_262_077_834));
    }
}
