//! Draws a frame's operations with the gate host's rasteriser.
use btm_raster::formats::Picture;
use btm_raster::owners::Owners;
use btm_raster::raster::{player_palette, Renderer, Target, COLOURS};
use btm_raster::run::make_renderer;
#[cfg(feature = "gpu-renderer")]
use host_window::render::{Frame, GpuRenderer};
use engine_core::play::present::display::LiveOp;
use engine_core::play::session::live::Packet;
use host_window::display::{Owned, Players, Under};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

/// A frame as it was drawn.
pub enum Shown {
    /// In the drawer's palette.
    Indexes(Vec<u8>),
    #[cfg(feature = "gpu-renderer")]
    Drawn(Frame),
}

/// How a frame is to be drawn on the graphics adapter.
#[cfg(feature = "gpu-renderer")]
#[derive(Default)]
pub struct OnGpu {
    /// With sharp units, how many times its size the frame is to be shown: it is drawn at the whole number of times that is no
    /// smaller. `None` draws it, and a scaled view, at their own sizes.
    pub scale: Option<f32>,
    /// A picture on this frame alone, and its place.
    pub overlay: Option<([i32; 2], Rc<Picture>)>,
}

/// A scaled battle view of the frame last drawn (`specs/client-lua.md`, section 4.14).
pub struct View {
    size: (u32, u32),
    pix: Vec<u8>,
    /// Where the frame shows it: x, y, width and height.
    rect: (u32, u32, u32, u32),
    /// The frame's pixels there as the view alone made them.
    alone: Vec<u8>,
    /// The owned pixels of the view, and those of the frame's pixels there as the view alone made them.
    own: Owned,
    own_alone: Owned,
}

/// What is drawn over a view can differ from it in the owners alone. `clear` is 0 in those pixels then.
fn covered(alone: &Owned, frame: &Owned, (x, y, w, h): (u32, u32, u32, u32), clear: &mut [u8]) {
    // the frame's owners in the view's rectangle, until the view's are found to be the same
    let mut other = vec![0u8; clear.len()];
    for ([l, t, aw, _], cells) in frame.parts() {
        for (row, cells) in (t..).zip(cells.chunks_exact(aw as usize)).filter(|(r, _)| (y..y + h).contains(r)) {
            let (from, to) = (l.max(x), (l + aw).min(x + w));
            if from < to {
                let at = ((row - y) * w + from - x) as usize;
                other[at..at + (to - from) as usize].copy_from_slice(&cells[(from - l) as usize..(to - l) as usize]);
            }
        }
    }
    for ([l, t, aw, _], cells) in alone.parts() {
        for (row, cells) in (t..).zip(cells.chunks_exact(aw as usize)) {
            let at = (row * w + l) as usize;
            for ((o, c), &a) in other[at..].iter_mut().zip(&mut clear[at..]).zip(cells) {
                *c &= (*o == a) as u8;
                *o = 0;
            }
        }
    }
    for ([l, t, aw, ah], _) in frame.parts() {
        for row in t.max(y)..(t + ah).min(y + h) {
            for col in l.max(x)..(l + aw).min(x + w) {
                let i = ((row - y) * w + col - x) as usize;
                clear[i] &= (other[i] == 0) as u8;
            }
        }
    }
}

/// The owned pixels of a picture made of `own`'s with these columns and rows of it.
fn stretched(own: &Owned, columns: &[usize], rows: &[usize]) -> Owned {
    let mut to = Owned::default();
    for ([l, t, w, h], cells) in own.parts() {
        let part = |of: &[usize], from: u32, n: u32| {
            let at = |v: u32| of.partition_point(|&c| c < v as usize) as u32;
            (at(from), at(from + n) - at(from))
        };
        let ((x, n), (y, m)) = (part(columns, l, w), part(rows, t, h));
        if n > 0 && m > 0 {
            to.areas.push([x, y, n, m]);
            for &row in &rows[y as usize..(y + m) as usize] {
                let row = &cells[(row - t as usize) * w as usize..][..w as usize];
                to.cells.extend(columns[x as usize..(x + n) as usize].iter().map(|&c| row[c - l as usize]));
            }
        }
    }
    to
}

/// The owned pixels of an area of a target, for the window.
fn owned(o: Option<&Owners>, [l, t, r, b]: [i32; 4]) -> Owned {
    let Some(o) = o else { return Owned::default() };
    let areas: Vec<_> = o.areas().map(|a| [a[0].max(l), a[1].max(t), a[2].min(r), a[3].min(b)]).filter(|a| a[0] < a[2] && a[1] < a[3]).collect();
    let mut cells = Vec::with_capacity(areas.iter().map(|a| ((a[2] - a[0]) * (a[3] - a[1])) as usize).sum());
    for &[x0, y0, x1, y1] in &areas {
        (y0..y1).for_each(|y| cells.extend_from_slice(o.run(x0, y, (x1 - x0) as usize)));
    }
    Owned { areas: areas.iter().map(|a| [a[0] - l, a[1] - t, a[2] - a[0], a[3] - a[1]].map(|c| c as u32)).collect(), cells }
}

impl View {
    /// The view for the window, which shows it at the screen's own resolution where nothing is drawn over it in `pix`. `players`
    /// takes its owned pixels.
    pub fn under(self, pix: &[u8], players: Option<&mut Players>, (w, _): (u32, u32)) -> Under {
        let (x, y, rw, _) = self.rect;
        let rows = pix.chunks_exact(w as usize).skip(y as usize).map(|r| &r[x as usize..(x + rw) as usize]);
        let mut clear: Vec<u8> = self.alone.chunks_exact(rw as usize).zip(rows).flat_map(|(a, b)| a.iter().zip(b).map(|(a, b)| (a == b) as u8)).collect();
        if let Some(p) = players {
            covered(&self.own_alone, &p.frame, self.rect, &mut clear);
            p.under = self.own;
        }
        Under { size: self.size, pixels: self.pix, rect: self.rect, clear }
    }
}

pub struct Drawer {
    pub r: Renderer,
    pub view: Option<View>,
    pub palette: Vec<u8>,
    /// The replaced player colours of the frame last drawn, for the window: `None` when there are none.
    pub players: Option<Players>,
    /// The colours that replace the players', by colour, with the palette they were made with and their own palettes.
    colours: ([Option<[u8; 3]>; COLOURS], Vec<u8>, Vec<u8>),
    /// The match's map file: a campaign's `terrain` items carry the settings' map name instead.
    map: String,
    /// Draws the screen in place of the rasteriser, which keeps the other targets.
    #[cfg(feature = "gpu-renderer")]
    pub gpu: Option<GpuRenderer>,
    /// It drew the last frame.
    #[cfg(feature = "gpu-renderer")]
    on_gpu: bool,
}

/// The red, green and blue of each pixel.
pub fn rgb(pix: &[u8], w: u32, palette: &[u8], players: Option<&Players>) -> Vec<u8> {
    let of = |p: &[u8], i: u8| [p[i as usize * 4], p[i as usize * 4 + 1], p[i as usize * 4 + 2]];
    let mut out: Vec<u8> = pix.iter().flat_map(|&i| of(palette, i)).collect();
    for ([l, t, aw, _], cells) in players.iter().flat_map(|p| p.frame.parts()) {
        for (k, &o) in cells.iter().enumerate().filter(|(_, o)| **o != 0) {
            let i = (t as usize + k / aw as usize) * w as usize + l as usize + k % aw as usize;
            let own = players.map_or(palette, |p| &p.palettes[(o as usize - 1) * 1024..]);
            out[i * 3..i * 3 + 3].copy_from_slice(&of(own, pix[i]));
        }
    }
    out
}

impl Drawer {
    pub fn new(game: &str) -> Option<Drawer> {
        let r = make_renderer(game)?;
        let palette = r.tab.pal.to_vec();
        Some(Drawer {
            r,
            view: None,
            palette,
            players: None,
            colours: Default::default(),
            map: String::new(),
            #[cfg(feature = "gpu-renderer")]
            gpu: None,
            #[cfg(feature = "gpu-renderer")]
            on_gpu: false,
        })
    }

    /// The size of the frame last drawn.
    pub fn size(&self) -> (u32, u32) {
        (self.r.frame.0 as u32, self.r.frame.1 as u32)
    }

    fn keep(&mut self, keys: Vec<String>, p: Picture) {
        let p = Rc::new(p);
        for k in keys {
            self.r.pics.insert(k, p.clone());
        }
    }

    pub fn draw(&mut self, p: &mut Packet, #[cfg(feature = "gpu-renderer")] how: OnGpu) -> Shown {
        self.start(p);
        #[cfg(feature = "gpu-renderer")]
        if let Some(g) = &mut self.gpu {
            let was = std::mem::replace(&mut self.on_gpu, for_gpu(&p.ops));
            let (scale, view_scale) = scales(&p.ops, how.scale);
            match (was, self.on_gpu) {
                (true, true) => g.begin(&mut self.r, scale, view_scale),
                (false, true) => g.enter(&mut self.r, &self.palette, scale, view_scale),
                (true, false) => {
                    g.set_players(&self.colours.2);
                    g.leave(&mut self.r);
                }
                (false, false) => {}
            }
            // only now: the frame before has the colours it was drawn in
            g.set_players(&self.colours.2);
        }
        self.ops(p);
        #[cfg(feature = "gpu-renderer")]
        if let Some(g) = self.gpu.as_mut().filter(|_| self.on_gpu) {
            self.players = None;
            return Shown::Drawn(g.finish(how.overlay));
        }
        self.players = (!self.colours.2.is_empty()).then(|| {
            let s = &self.r.targets["screen"];
            Players { frame: owned(s.own.as_deref(), [0, 0, s.w, s.h]), under: Owned::default(), palettes: self.colours.2.clone() }
        });
        Shown::Indexes(self.r.targets["screen"].pix.clone())
    }

    fn start(&mut self, p: &Packet) {
        if let Some(m) = &p.map {
            self.map = m.replace('%', "%25").replace(' ', "%20");
        }
        self.r.clock += p.steps as u64;
        self.r.tick = p.tick as i32;
        self.r.scroll = (0, 0);
        self.r.cur_map = None;
        self.view = None;
        #[cfg(feature = "gpu-renderer")]
        if let Some(g) = self.gpu.as_mut().filter(|_| p.player_colors != self.colours.0) {
            // the copies of the screen that it keeps are in the colours of before, and show the new ones once they are drawn anew
            g.give_all_back(&mut self.r);
        }
        self.r.replace_colours(p.player_colors.map(|c| c.is_some()));
        self.replaced(p.player_colors);
    }

    fn ops(&mut self, p: &mut Packet) {
        let mut ops = std::mem::take(&mut p.ops);
        for i in 0..ops.len() {
            if let LiveOp::Line(l) = &ops[i] {
                self.line(l, p.tick as i32, &ops[i + 1..]);
                continue;
            }
            // the operation is taken out: a line looks only at the operations after it
            match std::mem::replace(&mut ops[i], LiveOp::Screen(0, 0)) {
                LiveOp::Line(_) => {}
                LiveOp::Palette(b) => {
                    self.palette = b;
                    self.replaced(p.player_colors);
                    #[cfg(feature = "gpu-renderer")]
                    if let Some(g) = self.gpu.as_mut().filter(|_| self.on_gpu) {
                        g.set_palette(&mut self.r, &self.palette, &self.colours.2);
                    }
                }
                LiveOp::Screen(w, h) => {
                    #[cfg(feature = "gpu-renderer")]
                    if let Some(g) = self.gpu.as_mut().filter(|_| self.on_gpu) {
                        g.give_all_back(&mut self.r);
                    }
                    self.r.resize_screen(w, h);
                    #[cfg(feature = "gpu-renderer")]
                    if let Some(g) = self.gpu.as_mut().filter(|_| self.on_gpu) {
                        g.resize(w, h);
                    }
                }
                #[cfg(feature = "gpu-renderer")]
                LiveOp::View(name, w, h) if self.on_gpu && self.gpu.is_some() => {
                    if let Some(g) = &mut self.gpu {
                        g.view(&name, w, h);
                    }
                }
                #[cfg(feature = "gpu-renderer")]
                LiveOp::ShowView { view, from, to } if self.on_gpu && self.gpu.is_some() => {
                    if let Some(g) = &mut self.gpu {
                        g.show_view(&view, from, to);
                    }
                }
                LiveOp::View(name, w, h) => {
                    if self.r.targets.get(&name).is_none_or(|t| (t.w, t.h) != (w, h)) {
                        self.r.targets.insert(name, Target::new(w, h));
                    }
                }
                LiveOp::ShowView { view, from, to } => self.show_view(&view, from, to),
                LiveOp::Picture { keys, w, h, xo, yo, transparent, pix } => {
                    self.keep(keys, Picture { w, h, xo, yo, transparent: transparent as u8, pix, ..Default::default() })
                }
                LiveOp::FromTarget { keys, target, rect } => {
                    let [x0, y0, x1, y1] = rect;
                    #[cfg(feature = "gpu-renderer")]
                    if let Some(g) = self.gpu.as_mut().filter(|_| self.on_gpu) {
                        g.read_part(&mut self.r, &target, [x0, y0, x1.saturating_add(1), y1.saturating_add(1)]);
                    }
                    let t = self.r.target_mut(&target);
                    let mut pix = Vec::new();
                    for y in y0..=y1 {
                        for x in x0..=x1 {
                            pix.push(t.get(x, y));
                        }
                    }
                    let owners = t.owners([x0, y0, x1 + 1, y1 + 1]);
                    self.keep(keys, Picture { w: x1 - x0 + 1, h: y1 - y0 + 1, pix, owners, ..Default::default() })
                }
            }
        }
    }

    /// Makes the palettes of the colours that replace the players', where these or the palette changed.
    fn replaced(&mut self, colours: [Option<[u8; 3]>; COLOURS]) {
        if colours.iter().all(Option::is_none) {
            self.colours = Default::default();
        } else if (colours, &self.palette) != (self.colours.0, &self.colours.1) {
            let own = self.r.logo_index().unwrap_or(0);
            let palettes = colours.iter().flat_map(|c| c.map_or_else(|| self.palette.clone(), |rgb| player_palette(&self.palette, own, rgb))).collect();
            self.colours = (colours, self.palette.clone(), palettes);
        }
    }

    fn show_view(&mut self, view: &str, from: [i32; 4], to: [i32; 4]) {
        let Some(v) = self.r.targets.get(view) else { return };
        let (v_w, v_h, vw, vh) = (v.w, v.h, from[2] - from[0], from[3] - from[1]);
        let s = &self.r.targets["screen"];
        let (w, h) = (to[2] - to[0], to[3] - to[1]);
        if from[0] < 0 || from[1] < 0 || from[2] > v_w || from[3] > v_h || vw <= 0 || vh <= 0 || to[0] < 0 || to[1] < 0 || to[2] > s.w || to[3] > s.h || w <= 0 || h <= 0 {
            return;
        }
        let mut pix = Vec::with_capacity((vw * vh) as usize);
        for y in from[1]..from[3] {
            let at = (y * v_w + from[0]) as usize;
            pix.extend_from_slice(&v.pix[at..at + vw as usize]);
        }
        // the middle of each pixel, as the module maps the pointer
        let nearest = |i: i32, of: i32, n: i32| ((i as i64 * 2 + 1) * of as i64 / (2 * n as i64)) as usize;
        let columns: Vec<usize> = (0..w).map(|x| nearest(x, vw, w)).collect();
        let mut alone = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            let row = &pix[nearest(y, vh, h) * vw as usize..][..vw as usize];
            alone.extend(columns.iter().map(|&x| row[x]));
        }
        let own = owned(v.own.as_deref(), from);
        let rows: Vec<usize> = (0..h).map(|y| nearest(y, vh, h)).collect();
        let own_alone = stretched(&own, &columns, &rows);
        let s = self.r.target_mut("screen");
        for (y, row) in alone.chunks_exact(w as usize).enumerate() {
            let at = (to[1] as usize + y) * s.w as usize + to[0] as usize;
            s.pix[at..at + w as usize].copy_from_slice(row);
        }
        s.wipe(to);
        for (a, cells) in own_alone.parts() {
            let [x, y, n, m] = a.map(|c| c as i32);
            let (x, y) = (to[0] + x, to[1] + y);
            let o = s.own([x, y, x + n, y + m]);
            for (y, row) in (y..).zip(cells.chunks_exact(n as usize)) {
                o.row(x, y, n as usize).copy_from_slice(row);
            }
        }
        self.view = Some(View { size: (vw as u32, vh as u32), pix, rect: (to[0] as u32, to[1] as u32, w as u32, h as u32), alone, own, own_alone });
    }

    /// A backing picture that the module makes a target for and sends no pixels of (`bitmaps\Skirmsetup4x.PCX`,
    /// `bitmaps\DSELECTMAP2.PCX`: specs/presentation-frontend.md, C-Q1): the host fills the target from the game's file,
    /// with the file's colour numbers as they are (its palette is not used).
    fn backing(&mut self, target: &str) {
        let low = target.to_ascii_lowercase();
        if !low.starts_with("bitmaps\\") || !low.ends_with(".pcx") || self.r.targets.contains_key(target) {
            return;
        }
        let file = target.replace("%20", " ").replace("%25", "%").replace('\\', "/");
        let t = match self.r.vfs.read(&file).and_then(|d| files::pcx::Pcx::parse(&d).ok()) {
            Some(p) if p.pixels.len() == p.width as usize * p.height as usize => {
                Target { w: p.width as i32, h: p.height as i32, pix: p.pixels, ext: None, own: None }
            }
            // Asked for once: a picture that cannot be read stays blank.
            _ => Target::new(640, 480),
        };
        self.r.targets.insert(target.to_string(), t);
    }

    fn line(&mut self, l: &str, tick: i32, rest: &[LiveOp]) {
        if l.starts_with("blit ") {
            if let Some(source) = l.split(' ').nth(6) {
                self.backing(source);
            }
        }
        let mut tk: Vec<&str> = l.split(' ').collect();
        if tk[0] == "terrain" && tk.len() > 6 && !self.map.is_empty() {
            tk[6] = &self.map;
        }
        let target = tk.get(1).copied().unwrap_or("screen");
        #[cfg(feature = "gpu-renderer")]
        if let Some(g) = self.gpu.as_mut().filter(|_| self.on_gpu) {
            let r = &mut self.r;
            if matches!(tk[0], "blit" | "copy") && tk.get(6).is_some_and(|source| g.holds(source)) {
                g.take(r, target);
            }
            if g.holds(target) {
                g.draw_on(target);
                let _ = catch_unwind(AssertUnwindSafe(|| match tk[0] {
                    "cargo" => {}
                    "model" => g.model(r, &tk, tick, &cargos(rest)),
                    _ => g.item(r, &tk),
                }));
                return;
            }
            if let Some(source) = tk.get(6) {
                g.read(r, source.strip_prefix("target:").unwrap_or(source));
            }
            g.target_changed(target);
        }
        let r = &mut self.r;
        let drawn = match tk[0] {
            "cargo" => return,
            "model" => {
                let cargos = cargos(rest);
                catch_unwind(AssertUnwindSafe(|| r.item_with_cargo(&tk, tick, &cargos)))
            }
            _ => catch_unwind(AssertUnwindSafe(|| r.item(&tk))),
        };
        if drawn.is_err() && !self.r.targets.contains_key(target) {
            self.r.targets.insert(target.to_string(), Target::new(self.r.frame.0, self.r.frame.1));
        }
    }
}

/// Whether the GPU renderer draws the frame: one with the battle, on the screen or on the target of a scaled view. The rasteriser
/// draws the others, as the end of a game changes the palette under a picture that stays, which only its indexes can follow.
#[cfg(feature = "gpu-renderer")]
fn for_gpu(ops: &[LiveOp]) -> bool {
    let views: Vec<&str> = ops.iter().filter_map(|o| if let LiveOp::View(name, ..) = o { Some(name.as_str()) } else { None }).collect();
    ops.iter().any(|o| match o {
        LiveOp::Line(l) => l.strip_prefix("terrain ").and_then(|l| l.split(' ').next()).is_some_and(|t| t == "screen" || views.contains(&t)),
        _ => false,
    })
}

/// How many times their sizes the screen and the view are drawn for a frame of sharp units shown `shown` times its size. With a
/// scaled view the screen has no models, which are all that a larger drawing makes sharper.
#[cfg(feature = "gpu-renderer")]
fn scales(ops: &[LiveOp], shown: Option<f32>) -> (u32, u32) {
    let Some(shown) = shown else { return (1, 1) };
    // a scale that is whole but for its rounding is taken as whole
    let whole = |s: f32| (s - 0.001).ceil().max(1.0) as u32;
    let view = ops.iter().find_map(|o| if let LiveOp::ShowView { from, to, .. } = o { Some((from, to)) } else { None });
    view.map_or((whole(shown), 1), |(from, to)| {
        let larger = |i: usize| (to[i + 2] - to[i]) as f32 / (from[i + 2] - from[i]).max(1) as f32;
        (1, whole(shown * larger(0).max(larger(1))))
    })
}

/// The `cargo` lines of a `model` line, from the operations after it.
fn cargos(rest: &[LiveOp]) -> Vec<Vec<&str>> {
    rest.iter()
        .filter_map(|o| if let LiveOp::Line(l) = o { Some(l) } else { None })
        .take_while(|l| !l.starts_with("model "))
        .filter(|l| l.starts_with("cargo "))
        .map(|l| l.split(' ').collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned_at(area: [u32; 4], cells: &[u8]) -> Owned {
        Owned { areas: vec![area], cells: cells.to_vec() }
    }

    #[test]
    fn what_is_drawn_over_a_view_in_another_colour_alone_hides_it_too() {
        // a frame of 3 by 2 whose bottom right shows a view of 2 by 1, both pixels owned by 2; the last is drawn over in no colour
        let view = |own: Owned| View { size: (2, 1), pix: vec![3, 3], rect: (1, 1, 2, 1), alone: vec![3, 3], own: own.clone(), own_alone: own };
        let mut p = Players { frame: owned_at([0, 0, 3, 2], &[0, 0, 0, 0, 2, 0]), under: Owned::default(), palettes: [[0; 1024], [9; 1024]].concat() };
        let pix = [1, 2, 1, 4, 3, 3];
        assert_eq!(rgb(&pix, 3, &[4; 1024], Some(&p)), [[4; 3], [4; 3], [4; 3], [4; 3], [9; 3], [4; 3]].concat());
        assert_eq!(rgb(&pix, 3, &[4; 1024], None), [4; 18]);
        let under = view(owned_at([0, 0, 2, 1], &[2, 2])).under(&pix, Some(&mut p), (3, 2));
        assert_eq!((under.pixels, under.clear, p.under.cells.as_slice()), (vec![3, 3], vec![1, 0], &[2, 2][..]));
        // drawn over in a colour where the view has none, and with a view that no player owns any pixel of
        let under = view(Owned::default()).under(&pix, Some(&mut p), (3, 2));
        assert_eq!(under.clear, [0, 1]);
        assert_eq!(view(Owned::default()).under(&pix, None, (3, 2)).clear, [1, 1]);
    }

    #[test]
    fn a_stretched_view_keeps_whose_each_pixel_is() {
        let own = owned_at([1, 0, 2, 2], &[1, 2, 3, 4]);
        let same = stretched(&own, &[0, 1, 2, 3], &[0, 1]);
        assert_eq!((&same.areas, &same.cells), (&own.areas, &own.cells));
        let double = stretched(&own, &[0, 0, 1, 1, 2, 2], &[1, 1]);
        assert_eq!((double.areas, double.cells), (vec![[2, 0, 4, 2]], vec![3, 3, 4, 4, 3, 3, 4, 4]));
        assert!(stretched(&own, &[0, 3], &[0]).areas.is_empty());
    }

    #[cfg(feature = "gpu-renderer")]
    #[test]
    fn only_sharp_units_draw_a_frame_or_its_view_larger() {
        let zoomed = [LiveOp::ShowView { view: "BATTLEVIEW".into(), from: [0, 0, 100, 100], to: [128, 32, 303, 207] }];
        assert_eq!(scales(&zoomed, None), (1, 1));
        assert_eq!(scales(&zoomed, Some(1.0)), (1, 2));
        assert_eq!(scales(&zoomed, Some(2.5)), (1, 5));
        assert_eq!(scales(&[], None), (1, 1));
        assert_eq!(scales(&[], Some(1.5)), (2, 1));
    }
}
