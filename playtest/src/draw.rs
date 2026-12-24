//! Draws a frame's operations with the gate host's rasteriser.
use btm_raster::formats::Picture;
use btm_raster::raster::{player_palette, Pixel, Renderer, Target, COLOURS};
use btm_raster::run::make_renderer;
use engine_core::play::present::display::LiveOp;
use engine_core::play::session::live::Packet;
use host_window::cursor::{cursor_sprite, FrameCounts};
use host_window::display::{Players, Under};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

/// The palette index of each pixel, and by pixel its owner (`btm_raster::raster::Pixel`) in a frame with replaced player colours:
/// empty in any other.
pub struct Pixels {
    pub indices: Vec<u8>,
    pub owners: Vec<u8>,
}

impl Pixels {
    fn of<P: Pixel>(pix: &[P]) -> Pixels {
        let (indices, owners) = P::split(pix);
        Pixels { indices, owners }
    }
}

/// A scaled battle view of the frame last drawn (`specs/client-lua.md`, section 4.14).
pub struct View {
    size: (u32, u32),
    pix: Pixels,
    /// Where the frame shows it: x, y, width and height.
    rect: (u32, u32, u32, u32),
    /// The frame's pixels there as the view alone made them.
    alone: Pixels,
}

impl View {
    /// The view for the window and its pixels' owners. The window shows it at the screen's own resolution where nothing is drawn over it in `frame`.
    pub fn under(self, frame: &Pixels, (w, _): (u32, u32)) -> (Under, Vec<u8>) {
        let (x, y, rw, _) = self.rect;
        let same = |alone: &[u8], frame: &[u8]| -> Vec<u8> {
            let rows = frame.chunks_exact(w as usize).skip(y as usize).map(|r| &r[x as usize..(x + rw) as usize]);
            alone.chunks_exact(rw as usize).zip(rows).flat_map(|(a, b)| a.iter().zip(b).map(|(a, b)| (a == b) as u8)).collect()
        };
        let mut clear = same(&self.alone.indices, &frame.indices);
        if !frame.owners.is_empty() {
            clear.iter_mut().zip(same(&self.alone.owners, &frame.owners)).for_each(|(c, o)| *c &= o);
        }
        (Under { size: self.size, pixels: self.pix.indices, rect: self.rect, clear }, self.pix.owners)
    }
}

/// A frame as drawn.
pub struct Frame {
    pub pix: Pixels,
    pub view: Option<View>,
    pub size: (u32, u32),
    pub palette: Vec<u8>,
    /// The palettes of the replaced player colours, one after the other by colour; empty when none is replaced.
    pub player_palettes: Vec<u8>,
}

impl Frame {
    /// The red, green and blue of each pixel.
    pub fn rgb(&self) -> Vec<u8> {
        let palettes = [&self.palette[..], &self.player_palettes].concat();
        let owner = |i: usize| self.pix.owners.get(i).copied().unwrap_or(0);
        self.pix.indices.iter().enumerate().flat_map(|(i, &p)| palettes[(owner(i) as usize * 256 + p as usize) * 4..][..3].to_vec()).collect()
    }

    /// The view under the frame, and what the window needs of the replaced player colours.
    pub fn parts(&mut self) -> (Option<Under>, Option<Players>) {
        let (under, owners) = self.view.take().map(|v| v.under(&self.pix, self.size)).unzip();
        let palettes = std::mem::take(&mut self.player_palettes);
        let players = (!palettes.is_empty()).then(|| Players { owners: std::mem::take(&mut self.pix.owners), under: owners.unwrap_or_default(), palettes });
        (under, players)
    }
}

/// Draws the frames: in pixels that are palette indices, and in ones that have an owner too while a player's colour is replaced.
/// The second kind takes longer to draw.
pub struct Drawer(Option<Kind>);

enum Kind {
    Plain(Of<u8>),
    Owned(Of<u16>),
}

impl Drawer {
    pub fn new(game: &str) -> Option<Drawer> {
        let r = make_renderer(game)?;
        let palette = r.tab.pal.to_vec();
        Some(Drawer(Some(Kind::Plain(Of { r, view: None, palette, colours: [None; COLOURS], map: String::new(), counts: FrameCounts::default() }))))
    }

    pub fn draw(&mut self, p: &mut Packet) -> Frame {
        let replaced = p.player_colors.iter().any(Option::is_some);
        // it is taken out only here, and put back at once
        self.0 = self.0.take().map(|k| match k {
            Kind::Plain(d) if replaced => Kind::Owned(d.with_pixels()),
            Kind::Owned(mut d) if !replaced => {
                d.r.replace_colours([false; COLOURS]);
                Kind::Plain(d.with_pixels())
            }
            k => k,
        });
        match self.0.as_mut().expect("the drawer was put back") {
            Kind::Plain(d) => d.draw(p),
            Kind::Owned(d) => d.draw(p),
        }
    }

    /// The pixels of a cursor picture at `t_ms` relative to its origin.
    pub fn cursor(&mut self, picture: &str, t_ms: u32) -> Vec<(i32, i32, u8)> {
        match self.0.as_mut().expect("the drawer was put back") {
            Kind::Plain(d) => cursor_sprite(&mut d.r, &mut d.counts, picture, t_ms),
            Kind::Owned(d) => cursor_sprite(&mut d.r, &mut d.counts, picture, t_ms),
        }
    }
}

/// The drawer for one kind of pixel.
struct Of<P> {
    r: Renderer<P>,
    view: Option<View>,
    palette: Vec<u8>,
    /// The colours that replace the players', by colour.
    colours: [Option<[u8; 3]>; COLOURS],
    /// The match's map file: a campaign's `terrain` items carry the settings' map name instead.
    map: String,
    counts: FrameCounts<P>,
}

impl<P: Pixel> Of<P> {
    fn with_pixels<Q: Pixel>(self) -> Of<Q> {
        Of { r: self.r.with_pixels(), view: None, palette: self.palette, colours: self.colours, map: self.map, counts: FrameCounts::default() }
    }

    fn keep(&mut self, keys: Vec<String>, p: Picture) {
        let p = Rc::new(p);
        for k in keys {
            self.r.pics.insert(k, p.clone());
        }
    }

    fn player_palettes(&mut self) -> Vec<u8> {
        if self.colours.iter().all(Option::is_none) {
            return Vec::new();
        }
        let own = self.r.logo_index().unwrap_or(0);
        self.colours.iter().flat_map(|c| c.map_or_else(|| self.palette.clone(), |rgb| player_palette(&self.palette, own, rgb))).collect()
    }

    fn draw(&mut self, p: &mut Packet) -> Frame {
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
        Frame {
            pix: Pixels::of(&self.r.targets["screen"].pix),
            view: self.view.take(),
            size: (self.r.frame.0 as u32, self.r.frame.1 as u32),
            palette: self.palette.clone(),
            player_palettes: self.player_palettes(),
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
        self.view = Some(View { size: (vw as u32, vh as u32), pix: Pixels::of(&pix), rect: (to[0] as u32, to[1] as u32, w as u32, h as u32), alone: Pixels::of(&alone) });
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
                let mut t = Target::new(p.width as i32, p.height as i32);
                P::copy(&mut t.pix, &p.pixels);
                t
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame of 2 by 2 whose bottom row shows a view, with something drawn over its last pixel.
    fn frame<P: Pixel>(own: u8, over: P) -> Frame {
        let own = |i| P::new(i, own);
        let view = View { size: (2, 1), pix: Pixels::of(&[own(3), own(3)]), rect: (0, 1, 2, 1), alone: Pixels::of(&[own(3), own(3)]) };
        let palettes = if P::OWNED { [vec![0; 1024], vec![9; 1024]].concat() } else { Vec::new() };
        Frame { pix: Pixels::of(&[P::new(1, 0), P::new(2, 0), own(3), over]), view: Some(view), size: (2, 2), palette: vec![4; 1024], player_palettes: palettes }
    }

    #[test]
    fn a_frame_with_replaced_colours_has_their_owners_and_any_other_none() {
        let mut f = frame(0, 5u8);
        assert_eq!(f.rgb(), [4; 12]);
        let (under, players) = f.parts();
        let under = under.unwrap();
        assert_eq!((under.pixels, under.clear, players), (vec![3, 3], vec![1, 0], None));

        // the same index drawn over the view in no player's colour hides it too
        let mut f = frame(2, 3u16);
        assert_eq!(f.rgb(), [4, 4, 4, 4, 4, 4, 9, 9, 9, 4, 4, 4]);
        let (under, players) = f.parts();
        let (under, players) = (under.unwrap(), players.unwrap());
        assert_eq!((under.pixels, under.clear), (vec![3, 3], vec![1, 0]));
        assert_eq!((players.owners, players.under, players.palettes.len()), (vec![0, 0, 2, 0], vec![2, 2], 2048));
        assert_eq!(f.pix.indices, [1, 2, 3, 3]);
    }
}
