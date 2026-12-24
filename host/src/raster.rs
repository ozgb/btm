//! Targets, the 2D drawing rules, pictures, text and terrain.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::rc::Rc;

use crate::formats::{Font, Gaf, Model, Picture, Tnt};
use crate::tables::Tables;
use crate::vfs::Vfs;

#[derive(Clone, Copy, Debug)]
pub struct Clip {
    pub l: i32,
    pub t: i32,
    pub r: i32, // inclusive
    pub b: i32, // inclusive
}

/// A pixel of a target: its palette index, and with room for it (`OWNED`), 1 + the player's colour it is in when that colour is
/// replaced (`specs/host-display.md`, "Replaced player colours"), else 0. The index alone is what the display list's rules give.
///
/// The drawing is made for both kinds: `u8`, the index alone, while no colour is replaced, and `u16`, the owner in the high byte.
pub trait Pixel: Copy + Default + PartialEq + std::fmt::Debug + 'static {
    /// Whether it has an owner.
    const OWNED: bool;
    fn new(index: u8, owner: u8) -> Self;
    fn index(self) -> u8;
    fn owner(self) -> u8;
    /// The pixels of `indices`, with no owner.
    fn copy(out: &mut [Self], indices: &[u8]);
    /// The indices of a frame, and its owners: empty for pixels that have none.
    fn split(pix: &[Self]) -> (Vec<u8>, Vec<u8>);
}

impl Pixel for u8 {
    const OWNED: bool = false;
    #[inline]
    fn new(index: u8, _: u8) -> u8 {
        index
    }
    #[inline]
    fn index(self) -> u8 {
        self
    }
    #[inline]
    fn owner(self) -> u8 {
        0
    }
    #[inline]
    fn copy(out: &mut [u8], indices: &[u8]) {
        out.copy_from_slice(indices);
    }
    fn split(pix: &[u8]) -> (Vec<u8>, Vec<u8>) {
        (pix.to_vec(), Vec::new())
    }
}

impl Pixel for u16 {
    const OWNED: bool = true;
    #[inline]
    fn new(index: u8, owner: u8) -> u16 {
        index as u16 | (owner as u16) << 8
    }
    #[inline]
    fn index(self) -> u8 {
        self as u8
    }
    #[inline]
    fn owner(self) -> u8 {
        (self >> 8) as u8
    }
    #[inline]
    fn copy(out: &mut [u16], indices: &[u8]) {
        out.iter_mut().zip(indices).for_each(|(o, &v)| *o = v as u16);
    }
    fn split(pix: &[u16]) -> (Vec<u8>, Vec<u8>) {
        (pix.iter().map(|p| p.index()).collect(), pix.iter().map(|p| p.owner()).collect())
    }
}

/// The index `v` as a pixel with no owner.
#[inline]
pub fn px<P: Pixel>(v: u8) -> P {
    P::new(v, 0)
}
#[inline]
pub fn index<P: Pixel>(p: P) -> usize {
    p.index() as usize
}
/// The index `v` in the player's colour that `p` is in.
#[inline]
pub fn owned<P: Pixel>(v: u8, p: P) -> P {
    P::new(v, p.owner())
}
/// The blend of `s` over `d`: in the player's colour of either, that of `s` first.
#[inline]
pub fn blended<P: Pixel>(blend: &[u8], s: P, d: P) -> P {
    owned(blend[index(s) * 256 + index(d)], if s.owner() != 0 { s } else { d })
}

pub struct Target<P = u8> {
    pub w: i32,
    pub h: i32,
    pub pix: Vec<P>,
    /// Extent of the one `pixels` item that wrote the target from 0,0.
    pub ext: Option<(i32, i32)>,
}

impl<P: Pixel> Target<P> {
    pub fn new(w: i32, h: i32) -> Self {
        Target { w, h, pix: vec![P::default(); (w * h) as usize], ext: None }
    }
    #[inline]
    pub fn set(&mut self, x: i32, y: i32, c: P) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.pix[(y * self.w + x) as usize] = c;
        }
    }
    #[inline]
    pub fn get(&self, x: i32, y: i32) -> P {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.pix[(y * self.w + x) as usize]
        } else {
            P::default()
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

pub fn draw_line<P: Pixel, F: FnMut(&mut Target<P>, i32, i32)>(t: &mut Target<P>, c: &Clip, ax: i32, ay: i32, bx: i32, by: i32, mut f: F) {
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
    let mut left = vec![NOSIDE; nrows];
    let mut right = vec![NOSIDE; nrows];
    walk_side(v, imin, imax, -1, ys, ye, &mut left);
    walk_side(v, imin, imax, 1, ys, ye, &mut right);
    for r in 0..nrows {
        let (l, rr) = (left[r], right[r]);
        if !l.ok || !rr.ok {
            continue;
        }
        let n0 = rr.x.wrapping_sub(l.x);
        if n0 <= 0 {
            continue;
        }
        let mut step = [0i32; 4];
        for k in 0..4 {
            step[k] = rr.a[k].wrapping_sub(l.a[k]).wrapping_div(n0);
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
        let y = ys + r as i32;
        let mut cur = start;
        let mut x = lx;
        while x < rx {
            f(x, y, &cur);
            for k in 0..4 {
                cur[k] = cur[k].wrapping_add(step[k]);
            }
            x += 1;
        }
    }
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

pub struct Kept<P = u8> {
    pub w: i32,
    pub h: i32,
    pub xo: i32,
    pub yo: i32,
    /// The item's `colour`.
    pub player: i32,
    pub color: Vec<P>,
    pub depth: Vec<u8>,
    /// The picture was made on the depth-plane path (a `cargo` picture always was).
    pub has_depth: bool,
    pub shadow: Option<Shadow<P>>,
}

pub struct Shadow<P = u8> {
    pub w: i32,
    pub h: i32,
    pub xo: i32,
    pub yo: i32,
    pub color: Vec<P>,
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

pub struct Renderer<P = u8> {
    /// The size of the screen, and of a target that an item names first.
    pub frame: (i32, i32),
    pub tab: Rc<Tables>,
    pub cur_map: Option<String>,
    pub vfs: Vfs,
    pub targets: NameMap<Target<P>>,
    pub pics: NameMap<Rc<Picture>>,
    pub gafs: HashMap<String, Option<Rc<Gaf>>>,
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
    pub tex_index: Option<HashMap<String, (String, usize)>>,
    /// A face's texture name as `tex_index` resolves it, by the name as the face gives it.
    pub tex_names: NameMap<Option<TexName>>,
    pub kept: HashMap<String, Kept<P>>,
    pub sin_t: Vec<i32>,
    pub fake: Option<u64>,
    pub clock: u64,
    pub tick: i32,
    pub scroll: (i32, i32),
    pub anim: HashMap<(String, usize), AnimState>,
}

/// A texture name of a model's face: its GAF file and entry, and the frames of the entry as `gaf_frame` gives them by the
/// entry's name (filled as they are asked for).
pub struct TexName {
    pub file: Rc<str>,
    pub entry: usize,
    pub gaf: Option<Rc<Gaf>>,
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
    s.parse::<i64>().map(|v| v as i32).unwrap_or(0)
}

impl<P: Pixel> Renderer<P> {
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
            *t = n;
        }
        self.targets.insert("screen".to_string(), Target::new(w, h));
    }

    pub fn new(vfs: Vfs, tab: Tables) -> Self {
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
    pub fn with_target<F: FnOnce(&mut Self, &mut Target<P>)>(&mut self, tname: &str, f: F) {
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
                let v = px(self.rnd());
                t.pix[(y * t.w + x) as usize] = v;
            }
        }
        self.targets.insert(tname.to_string(), t);
    }

    pub fn gaf(&mut self, file: &str) -> Option<Rc<Gaf>> {
        if let Some(g) = self.gafs.get(file) {
            return g.clone();
        }
        let g = self.vfs.read(file).and_then(Gaf::parse).map(Rc::new);
        self.gafs.insert(file.to_string(), g.clone());
        g
    }

    /// A GAF frame by file, entry and frame, with the offsets of the name when given.
    pub fn gaf_frame(&mut self, file: &str, entry: &str, frame: usize, offs: Option<(i32, i32)>) -> Option<Rc<Picture>> {
        let key = format!("{}\u{1}{}\u{1}{}\u{1}{:?}", file, entry, frame, offs);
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

    /// The renderer with all it holds, for targets of `Q`: an owner that `Q` has no room for is left out.
    pub fn with_pixels<Q: Pixel>(self) -> Renderer<Q> {
        let all = |v: Vec<P>| -> Vec<Q> { v.into_iter().map(|p| Q::new(p.index(), p.owner())).collect() };
        let shadow = |s: Shadow<P>| Shadow { w: s.w, h: s.h, xo: s.xo, yo: s.yo, color: all(s.color) };
        let kept = |k: Kept<P>| Kept {
            w: k.w,
            h: k.h,
            xo: k.xo,
            yo: k.yo,
            player: k.player,
            color: all(k.color),
            depth: k.depth,
            has_depth: k.has_depth,
            shadow: k.shadow.map(shadow),
        };
        Renderer {
            frame: self.frame,
            tab: self.tab,
            cur_map: self.cur_map,
            vfs: self.vfs,
            targets: self.targets.into_iter().map(|(n, t)| (n, Target { w: t.w, h: t.h, pix: all(t.pix), ext: t.ext })).collect(),
            pics: self.pics,
            gafs: self.gafs,
            gaf_pics: self.gaf_pics,
            named_pics: self.named_pics,
            replaced: self.replaced,
            player_pics: self.player_pics,
            fonts: self.fonts,
            maps: self.maps,
            models: self.models,
            tex_index: self.tex_index,
            tex_names: self.tex_names,
            kept: self.kept.into_iter().map(|(n, k)| (n, kept(k))).collect(),
            sin_t: self.sin_t,
            fake: self.fake,
            clock: self.clock,
            tick: self.tick,
            scroll: self.scroll,
            anim: self.anim,
        }
    }

    /// Which colours are replaced from here on, for pixels with an owner. The kept pictures of a colour that changes are made anew.
    pub fn replace_colours(&mut self, replaced: [bool; COLOURS]) {
        let was = std::mem::replace(&mut self.replaced, replaced);
        if was != replaced {
            self.kept.retain(|_, k| usize::try_from(k.player).ok().filter(|&c| c < COLOURS).is_none_or(|c| was[c] == replaced[c]));
            self.named_pics.clear();
        }
    }

    /// Frame `colour` of an entry of a frame a colour, as it is shown while that colour is replaced: None while it isn't, or
    /// when the entry isn't one.
    ///
    /// Its shades are the first colour's, whichever the colour: the darkest colours' frames have too few. `keyed`: it is drawn as a
    /// sprite, whose transparent cells stay so; a texture has none.
    pub fn replaced_frame(&mut self, file: &str, entry: usize, colour: usize, keyed: bool) -> Option<Rc<Picture>> {
        if !P::OWNED || !*self.replaced.get(colour)? {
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

    pub fn target_mut(&mut self, name: &str) -> &mut Target<P> {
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
pub fn draw_cells<P: Pixel, F: FnMut(&mut P, P)>(t: &mut Target<P>, c: &Clip, p: &Picture, x: i32, y: i32, mut f: F) {
    let tr = p.transparent;
    let rows = cell_rows(t, c, p, x, y, |dst, src, mask| match mask {
        Some(mask) => {
            for ((d, &s), &m) in dst.iter_mut().zip(src).zip(mask) {
                if m != 0 {
                    f(d, px(s));
                }
            }
        }
        None => {
            for (d, &s) in dst.iter_mut().zip(src) {
                if s != tr {
                    f(d, px(s));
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
                    f(&mut t.pix[(ty * t.w + tx) as usize], p.px(i));
                }
            }
        }
    }
}

/// `draw_cells` with `*dst = src`, which the rows take as a whole.
pub fn copy_cells<P: Pixel>(t: &mut Target<P>, c: &Clip, p: &Picture, x: i32, y: i32) {
    let tr = p.transparent;
    let rows = cell_rows(t, c, p, x, y, |dst, src, mask| match mask {
        Some(mask) => {
            for ((d, &s), &m) in dst.iter_mut().zip(src).zip(mask) {
                *d = if m != 0 { px(s) } else { *d };
            }
        }
        None => {
            for (d, &s) in dst.iter_mut().zip(src) {
                *d = if s != tr { px(s) } else { *d };
            }
        }
    });
    if rows.is_some() {
        draw_cells(t, c, p, x, y, |d, s| *d = s);
    }
}

/// The rows of a picture inside the clip, each as `row(target cells, picture cells, present mask of a compressed picture)`.
/// A picture or target that holds fewer cells than its size, and a picture with owners on a target that has them, is not drawn: its bounds are given back (x0, x1, y0, y1, and the
/// picture's origin on the target) for a drawing a cell at a time.
fn cell_rows<P: Pixel, F: FnMut(&mut [P], &[u8], Option<&[u8]>)>(t: &mut Target<P>, c: &Clip, p: &Picture, x: i32, y: i32, mut row: F) -> Option<(i32, i32, i32, i32, i32, i32)> {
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
    let whole = (!P::OWNED || p.owners.is_empty()) && (p.pix.len() as i64) >= cells && (p.compressed == 0 || p.mask.len() as i64 >= cells) && t.pix.len() as i64 >= t.w as i64 * t.h as i64;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_renderer_keeps_what_it_holds_when_its_pixels_change() {
        let mut r: Renderer = Renderer::new(Vfs::mount(std::path::Path::new("no such directory")), Tables::new(vec![0; 1024]));
        r.resize_screen(2, 1);
        r.target_mut("screen").pix = vec![7, 8];
        let kept = |player, c: u8| Kept { w: 1, h: 1, xo: 0, yo: 0, player, color: vec![c], depth: vec![3], has_depth: true, shadow: Some(Shadow { w: 1, h: 1, xo: 0, yo: 0, color: vec![c] }) };
        r.kept.insert("a".into(), kept(0, 5));
        r.kept.insert("b".into(), kept(1, 6));
        let mut r = r.with_pixels::<u16>();
        assert_eq!((r.frame, &r.targets["screen"].pix), ((2, 1), &vec![7, 8]));
        // only the picture in the colour that is replaced is made anew
        let mut replaced = [false; COLOURS];
        replaced[1] = true;
        r.replace_colours(replaced);
        assert_eq!(r.kept.keys().collect::<Vec<_>>(), ["a"]);
        r.target_mut("screen").set(1, 0, 8 | 2 << 8);
        r.replace_colours([false; COLOURS]);
        let r = r.with_pixels::<u8>();
        assert_eq!(r.targets["screen"].pix, [7, 8]);
        assert_eq!((&r.kept["a"].color, &r.kept["a"].shadow.as_ref().unwrap().color), (&vec![5], &vec![5]));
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
    fn the_index_is_the_same_with_an_owner_and_without() {
        let blend: Vec<u8> = (0..65536).map(|i| (i * 7 % 251) as u8).collect();
        let red = 3u16 << 8;
        assert_eq!(blended(&blend, 20 | red, 40), blend[20 * 256 + 40] as u16 | red);
        assert_eq!(blended(&blend, 20, 40 | red), blend[20 * 256 + 40] as u16 | red);
        assert_eq!(blended(&blend, 20u16, 40), blend[20 * 256 + 40] as u16);
        assert_eq!(blended(&blend, 20u8, 40), blend[20 * 256 + 40]);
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

    #[test]
    fn a_picture_with_owners_is_drawn_with_them() {
        let p = Picture { transparent: 5, ..Picture::of_pixels(2, 1, &[5u16, 6 | 2 << 8]) };
        let clip = Clip { l: 0, t: 0, r: 1, b: 0 };
        let mut t = Target::<u16>::new(2, 1);
        copy_cells(&mut t, &clip, &p, 0, 0);
        assert_eq!(t.pix, [0, 6 | 2 << 8]);
        assert_eq!(u16::split(&t.pix), (vec![0, 6], vec![0, 2]));
        // on a target that has none, the same index
        let mut t = Target::<u8>::new(2, 1);
        copy_cells(&mut t, &clip, &p, 0, 0);
        assert_eq!(t.pix, [0, 6]);
        assert_eq!(u8::split(&t.pix), (vec![0, 6], vec![]));
    }
}
