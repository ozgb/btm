//! Draws a frame's operations with the gate host's rasteriser.
use btm_raster::formats::Picture;
use btm_raster::raster::{index, owner, player_palette, Px, Renderer, Target, COLOURS};
use btm_raster::run::make_renderer;
use engine_core::play::present::display::LiveOp;
use engine_core::play::session::live::Packet;
use host_window::display::{Players, Under};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

/// A scaled battle view of the frame last drawn (`specs/client-lua.md`, section 4.14).
pub struct View {
    size: (u32, u32),
    pix: Vec<Px>,
    /// Where the frame shows it: x, y, width and height.
    rect: (u32, u32, u32, u32),
    /// The frame's pixels there as the view alone made them.
    alone: Vec<Px>,
}

impl View {
    /// The view for the window and its pixels' owners. The window shows it at the screen's own resolution where nothing is drawn over it in `pix`.
    pub fn under(self, pix: &[Px], (w, _): (u32, u32), owned: bool) -> (Under, Vec<u8>) {
        let (x, y, rw, _) = self.rect;
        let rows = pix.chunks_exact(w as usize).skip(y as usize).map(|r| &r[x as usize..(x + rw) as usize]);
        let clear = self.alone.chunks_exact(rw as usize).zip(rows).flat_map(|(a, b)| a.iter().zip(b).map(|(a, b)| (a == b) as u8)).collect();
        let owners = if owned { owners(&self.pix) } else { Vec::new() };
        (Under { size: self.size, pixels: indices(&self.pix), rect: self.rect, clear }, owners)
    }
}

pub fn indices(pix: &[Px]) -> Vec<u8> {
    pix.iter().map(|&p| p as u8).collect()
}

fn owners(pix: &[Px]) -> Vec<u8> {
    pix.iter().map(|&p| owner(p)).collect()
}

/// What the window needs of a frame drawn with replaced player colours. `under`: the owners of the picture under it.
pub fn players(palettes: Vec<u8>, pix: &[Px], under: Vec<u8>) -> Players {
    Players { owners: owners(pix), under, palettes }
}

pub struct Drawer {
    pub r: Renderer,
    pub view: Option<View>,
    pub palette: Vec<u8>,
    /// The colours that replace the players', by colour.
    colours: [Option<[u8; 3]>; COLOURS],
    /// The match's map file: a campaign's `terrain` items carry the settings' map name instead.
    map: String,
}

impl Drawer {
    pub fn new(game: &str) -> Option<Drawer> {
        let r = make_renderer(game)?;
        let palette = r.tab.pal.to_vec();
        Some(Drawer { r, view: None, palette, colours: [None; COLOURS], map: String::new() })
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

    /// The palettes of the replaced player colours, one after the other by colour; empty when none is replaced.
    pub fn player_palettes(&mut self) -> Vec<u8> {
        if self.colours.iter().all(Option::is_none) {
            return Vec::new();
        }
        let own = self.r.logo_index().unwrap_or(0);
        self.colours.iter().flat_map(|c| c.map_or_else(|| self.palette.clone(), |rgb| player_palette(&self.palette, own, rgb))).collect()
    }

    /// The red, green and blue of each pixel of a frame.
    pub fn rgb(&mut self, pix: &[Px]) -> Vec<u8> {
        let palettes = [self.palette.clone(), self.player_palettes()].concat();
        pix.iter().flat_map(|&p| palettes[(owner(p) as usize * 256 + index(p)) * 4..][..3].to_vec()).collect()
    }

    pub fn draw(&mut self, p: &mut Packet) -> Vec<Px> {
        self.colours = p.player_colors;
        self.r.replace_colours(self.colours.map(|c| c.is_some()));
        if let Some(m) = &p.map {
            self.map = m.replace('%', "%25").replace(' ', "%20");
        }
        self.r.clock += p.steps as u64;
        self.r.tick = p.tick as i32;
        self.r.scroll = (0, 0);
        self.r.cur_map = None;
        self.view = None;
        let mut ops = std::mem::take(&mut p.ops);
        for i in 0..ops.len() {
            if let LiveOp::Line(l) = &ops[i] {
                self.line(l, p.tick as i32, &ops[i + 1..]);
                continue;
            }
            // the operation is taken out: a line looks only at the operations after it
            match std::mem::replace(&mut ops[i], LiveOp::Screen(0, 0)) {
                LiveOp::Line(_) => {}
                LiveOp::Palette(b) => self.palette = b,
                LiveOp::Screen(w, h) => self.r.resize_screen(w, h),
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
                    let t = self.r.target_mut(&target);
                    let mut pix = Vec::new();
                    for y in y0..=y1 {
                        for x in x0..=x1 {
                            pix.push(t.get(x, y));
                        }
                    }
                    self.keep(keys, Picture::of_pixels(x1 - x0 + 1, y1 - y0 + 1, &pix))
                }
            }
        }
        self.r.targets["screen"].pix.clone()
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
                Target { w: p.width as i32, h: p.height as i32, pix: p.pixels.iter().map(|&v| v as Px).collect(), ext: None }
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
        let r = &mut self.r;
        let drawn = match tk[0] {
            "cargo" => return,
            "model" => {
                let cargos: Vec<Vec<&str>> = rest
                    .iter()
                    .filter_map(|o| if let LiveOp::Line(l) = o { Some(l) } else { None })
                    .take_while(|l| !l.starts_with("model "))
                    .filter(|l| l.starts_with("cargo "))
                    .map(|l| l.split(' ').collect())
                    .collect();
                catch_unwind(AssertUnwindSafe(|| r.item_with_cargo(&tk, tick, &cargos)))
            }
            _ => catch_unwind(AssertUnwindSafe(|| r.item(&tk))),
        };
        let target = tk.get(1).copied().unwrap_or("screen");
        if drawn.is_err() && !self.r.targets.contains_key(target) {
            self.r.targets.insert(target.to_string(), Target::new(self.r.frame.0, self.r.frame.1));
        }
    }
}