//! Draws a frame's operations with the gate host's rasteriser.
use btm_raster::formats::Picture;
use btm_raster::raster::{Renderer, Target};
use btm_raster::run::make_renderer;
#[cfg(feature = "gpu-renderer")]
use host_window::render::{Frame, GpuRenderer};
use engine_core::play::present::display::LiveOp;
use engine_core::play::session::live::Packet;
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
    /// How many times as large as the frame, at least 1.
    pub scale: u32,
    /// A picture on this frame alone, and its place.
    pub overlay: Option<([i32; 2], Rc<Picture>)>,
}

pub struct Drawer {
    pub r: Renderer,
    pub palette: Vec<u8>,
    /// The match's map file: a campaign's `terrain` items carry the settings' map name instead.
    map: String,
    /// Draws the screen in place of the rasteriser, which keeps the other targets.
    #[cfg(feature = "gpu-renderer")]
    pub gpu: Option<GpuRenderer>,
}

impl Drawer {
    pub fn new(game: &str) -> Option<Drawer> {
        let r = make_renderer(game)?;
        let palette = r.tab.pal.to_vec();
        Some(Drawer {
            r,
            palette,
            map: String::new(),
            #[cfg(feature = "gpu-renderer")]
            gpu: None,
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
            g.begin(&mut self.r, how.scale);
        }
        self.ops(p);
        #[cfg(feature = "gpu-renderer")]
        if let Some(g) = &mut self.gpu {
            return Shown::Drawn(g.finish(how.overlay));
        }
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
                    if let Some(g) = &mut self.gpu {
                        g.set_palette(&mut self.r, &b);
                    }
                    self.palette = b
                }
                LiveOp::Screen(w, h) => {
                    self.r.resize_screen(w, h);
                    #[cfg(feature = "gpu-renderer")]
                    if let Some(g) = &mut self.gpu {
                        g.resize(w, h);
                    }
                }
                LiveOp::Picture { keys, w, h, xo, yo, transparent, pix } => {
                    self.keep(keys, Picture { w, h, xo, yo, transparent: transparent as u8, pix, ..Default::default() })
                }
                LiveOp::FromTarget { keys, target, rect } => {
                    let [x0, y0, x1, y1] = rect;
                    self.reads(&target);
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

    /// The rasteriser is about to read this target.
    fn reads(&mut self, _target: &str) {
        #[cfg(feature = "gpu-renderer")]
        if let Some(g) = self.gpu.as_mut().filter(|_| _target == "screen") {
            g.read_screen(&mut self.r);
        }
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
        if let Some(g) = &mut self.gpu {
            let r = &mut self.r;
            if target == "screen" {
                let _ = catch_unwind(AssertUnwindSafe(|| match tk[0] {
                    "cargo" => {}
                    "model" => g.model(r, &tk, tick, &cargos(rest)),
                    _ => g.item(r, &tk),
                }));
                return;
            }
            if matches!(tk.get(6), Some(&"screen" | &"target:screen")) {
                g.read_screen(r);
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

/// The `cargo` lines of a `model` line, from the operations after it.
fn cargos(rest: &[LiveOp]) -> Vec<Vec<&str>> {
    rest.iter()
        .filter_map(|o| if let LiveOp::Line(l) = o { Some(l) } else { None })
        .take_while(|l| !l.starts_with("model "))
        .filter(|l| l.starts_with("cargo "))
        .map(|l| l.split(' ').collect())
        .collect()
}
