//! Draws a frame's operations with the gate host's rasteriser.
use btm_raster::formats::Picture;
use btm_raster::raster::{Renderer, Target};
use btm_raster::run::make_renderer;
#[cfg(feature = "gpu-renderer")]
use host_window::render::{Frame, GpuRenderer};
use engine_core::play::present::display::LiveOp;
use engine_core::play::session::live::Packet;
use host_window::display::Under;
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
}

impl View {
    /// The view for the window, which shows it at the screen's own resolution where nothing is drawn over it in `pix`.
    pub fn under(self, pix: &[u8], (w, _): (u32, u32)) -> Under {
        let (x, y, rw, _) = self.rect;
        let rows = pix.chunks_exact(w as usize).skip(y as usize).map(|r| &r[x as usize..(x + rw) as usize]);
        let clear = self.alone.chunks_exact(rw as usize).zip(rows).flat_map(|(a, b)| a.iter().zip(b).map(|(a, b)| (a == b) as u8)).collect();
        Under { size: self.size, pixels: self.pix, rect: self.rect, clear }
    }
}

pub struct Drawer {
    game: String,
    pub r: Renderer,
    pub view: Option<View>,
    pub palette: Vec<u8>,
    /// The match's map file: a campaign's `terrain` items carry the settings' map name instead.
    map: String,
    /// Draws the screen in place of the rasteriser, which keeps the other targets.
    #[cfg(feature = "gpu-renderer")]
    pub gpu: Option<GpuRenderer>,
    /// It drew the last frame.
    #[cfg(feature = "gpu-renderer")]
    on_gpu: bool,
}

impl Drawer {
    pub fn new(game: &str) -> Option<Drawer> {
        let r = make_renderer(game)?;
        let palette = r.tab.pal.to_vec();
        Some(Drawer {
            game: game.to_string(),
            r,
            view: None,
            palette,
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

    /// The mods' files are other ones (`btm_raster::vfs::set_mod_files`): what was read of files is read anew. What was drawn stays.
    fn read_anew(&mut self) {
        let Some(new) = make_renderer(&self.game) else { return };
        #[cfg(feature = "gpu-renderer")]
        if let Some(mut g) = self.gpu.take() {
            if std::mem::take(&mut self.on_gpu) {
                g.leave(&mut self.r);
            }
            self.gpu = Some(g.anew(&self.palette));
        }
        let old = std::mem::replace(&mut self.r, new);
        self.r.frame = old.frame;
        self.r.targets = old.targets;
        self.r.pics = old.pics;
        self.r.clock = old.clock;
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
                (true, false) => g.leave(&mut self.r),
                (false, false) => {}
            }
        }
        self.ops(p);
        #[cfg(feature = "gpu-renderer")]
        if let Some(g) = self.gpu.as_mut().filter(|_| self.on_gpu) {
            return Shown::Drawn(g.finish(how.overlay));
        }
        Shown::Indexes(self.r.targets["screen"].pix.clone())
    }

    fn start(&mut self, p: &Packet) {
        if p.new_files {
            self.read_anew();
        }
        if let Some(m) = &p.map {
            self.map = m.replace('%', "%25").replace(' ', "%20");
        }
        self.r.clock += p.steps as u64;
        self.r.tick = p.tick as i32;
        self.r.scroll = (0, 0);
        self.r.cur_map = None;
        self.view = None;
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
                    #[cfg(feature = "gpu-renderer")]
                    if let Some(g) = self.gpu.as_mut().filter(|_| self.on_gpu) {
                        g.set_palette(&mut self.r, &b);
                    }
                    self.palette = b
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
                    self.keep(keys, Picture { w: x1 - x0 + 1, h: y1 - y0 + 1, pix, ..Default::default() })
                }
            }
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
        let s = self.r.target_mut("screen");
        for (y, row) in alone.chunks_exact(w as usize).enumerate() {
            let at = (to[1] as usize + y) * s.w as usize + to[0] as usize;
            s.pix[at..at + w as usize].copy_from_slice(row);
        }
        self.view = Some(View { size: (vw as u32, vh as u32), pix, rect: (to[0] as u32, to[1] as u32, w as u32, h as u32), alone });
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
                Target { w: p.width as i32, h: p.height as i32, pix: p.pixels, ext: None }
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

#[cfg(all(test, feature = "gpu-renderer"))]
mod tests {
    use super::*;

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
