//! Draws a frame's operations with the gate host's rasteriser.
use btm_raster::formats::Picture;
#[cfg(feature = "gpu-renderer")]
use btm_raster::model::{parse_mitem, MItem};
use btm_raster::owners::Owners;
#[cfg(feature = "gpu-renderer")]
use btm_raster::raster::pnum;
use btm_raster::raster::{player_palette, Renderer, Target, COLOURS};
use btm_raster::run::make_renderer;
#[cfg(feature = "gpu-renderer")]
use host_window::render::{At, Became, Blend, Draws, Frame, GpuRenderer, Is, Kept, Look, ModEffects, ModPicture, ModShader, Over, Paint, Shows, Size, World};
#[cfg(feature = "gpu-renderer")]
use engine_core::play::scene::{self, Kind, Layer, PictureSize, Scene, ShaderAt, ShaderBlend, Thing};
use engine_core::play::scene::ShaderState;
use engine_core::play::present::display::LiveOp;
use engine_core::play::session::live::Packet;
use host_window::display::{Owned, Players, Under};
#[cfg(feature = "gpu-renderer")]
use std::collections::HashSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;
#[cfg(feature = "gpu-renderer")]
use crate::smooth::{self, Past};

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
    /// How much of the way from the frame before is still to go, 0 to 1, in a battle that is shown at more pictures than the game's.
    pub left: f64,
    /// Where the pointer is now, in the frame's pixels.
    pub pointer: Option<(i32, i32)>,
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
    game: String,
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
    /// A match was loaded since it drew one.
    #[cfg(feature = "gpu-renderer")]
    new_match: bool,
    /// The operations of the last frame, if mods' shaders ran in it, and the first one of its scene.
    #[cfg(feature = "gpu-renderer")]
    over: Option<Again>,
    /// What the pictures between two frames need of the ones drawn last, and the scroll that the last picture shows.
    #[cfg(feature = "gpu-renderer")]
    past: Past,
    #[cfg(feature = "gpu-renderer")]
    again: Option<Replay>,
    #[cfg(feature = "gpu-renderer")]
    pub scroll: Option<(i32, i32)>,
    /// The player was told that a mod's shaders don't run.
    told: bool,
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
        let mut r = make_renderer(game)?;
        r.read_ahead();
        let palette = r.tab.pal.to_vec();
        Some(Drawer {
            game: game.to_string(),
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
            #[cfg(feature = "gpu-renderer")]
            new_match: false,
            #[cfg(feature = "gpu-renderer")]
            over: None,
            #[cfg(feature = "gpu-renderer")]
            past: Past::default(),
            #[cfg(feature = "gpu-renderer")]
            again: None,
            #[cfg(feature = "gpu-renderer")]
            scroll: None,
            told: false,
        })
    }

    /// The size of the frame last drawn.
    pub fn size(&self) -> (u32, u32) {
        (self.r.frame.0 as u32, self.r.frame.1 as u32)
    }

    /// The mods' files are other ones (`btm_raster::vfs::set_mod_files`): what was read of files is read anew. What was drawn stays.
    fn read_anew(&mut self, colours: [Option<[u8; 3]>; COLOURS]) {
        let Some(new) = make_renderer(&self.game) else { return };
        #[cfg(feature = "gpu-renderer")]
        self.gpu_anew();
        // what was drawn with the logos of before is given back with them
        self.r.replace_colours(colours.map(|c| c.is_some()));
        let old = std::mem::replace(&mut self.r, new);
        // the palettes of the replaced colours are made anew, as the logos may be other ones
        self.colours.1.clear();
        self.r.frame = old.frame;
        self.r.targets = old.targets;
        self.r.pics = old.pics;
        self.r.clock = old.clock;
    }

    /// The rasteriser takes what the GPU renderer has drawn, and another one that has read no file draws from here on.
    #[cfg(feature = "gpu-renderer")]
    fn gpu_anew(&mut self) {
        let drew = self.on_gpu;
        let (new, error) = host_window::gpu::own_errors(|| {
            if let Some(g) = self.gpu.as_mut().filter(|_| drew) {
                g.keep_given(|_| true)?;
                let kept = self.without_effects();
                if let Some(g) = &mut self.gpu {
                    g.leave(&mut self.r, kept);
                }
            }
            Ok(self.gpu.as_ref().map(|g| g.anew(&self.palette)))
        });
        match (new, error) {
            (Ok(new), None) => (self.gpu, self.on_gpu) = (new, false),
            (Err(why), _) | (_, Some(why)) => self.gpu_stopped(&why, drew),
        }
    }

    /// The adapter reported an error: the rasteriser draws from here on, on what there was before the frame if the renderer had `begun` one.
    #[cfg(feature = "gpu-renderer")]
    fn gpu_stopped(&mut self, why: &str, begun: bool) {
        eprintln!("btm-playtest: warning: the GPU renderer stopped, and the software renderer draws from here on: {why}");
        (self.on_gpu, self.over, self.again) = (false, None, None);
        let whole = self.gpu.take().is_none_or(|g| !begun || g.fall_back(&mut self.r));
        if !whole {
            eprintln!("btm-playtest: warning: the last picture is lost: parts of the screen stay black until the game draws them again");
        }
    }

    fn keep(&mut self, keys: &[String], p: Picture) {
        let p = Rc::new(p);
        for k in keys {
            self.r.pics.insert(k.clone(), p.clone());
        }
    }

    pub fn draw(&mut self, p: &mut Packet, #[cfg(feature = "gpu-renderer")] how: OnGpu) -> Shown {
        if p.new_files {
            self.read_anew(p.player_colors);
        }
        #[cfg(feature = "gpu-renderer")]
        let ops = {
            let items = if self.gpu.is_some() && for_gpu(&p.ops) { items(&p.ops) } else { Vec::new() };
            self.past.follow(p, &items);
            Rc::new(Ops { list: std::mem::take(&mut p.ops), items })
        };
        #[cfg(not(feature = "gpu-renderer"))]
        let ops = Rc::new(Ops { list: std::mem::take(&mut p.ops) });
        #[cfg(feature = "gpu-renderer")]
        if self.gpu.is_some() && (self.on_gpu || for_gpu(&ops.list)) {
            let before = self.colours.0;
            let twice = not_drawn_twice(&ops.list);
            let held = |name: &str| self.gpu.as_ref().is_some_and(|g| g.holds(name));
            let now = |name: &str| self.r.targets.get(name).cloned();
            let others: Vec<_> = twice.iter().filter(|name| !held(name)).map(|name| (name.to_string(), now(name))).collect();
            let (shown, error) = host_window::gpu::own_errors(|| {
                if let Some(g) = self.gpu.as_mut().filter(|_| self.on_gpu) {
                    if let Err(why) = g.keep_given(|name| twice.contains(name)) {
                        self.start(p);
                        return Err(why);
                    }
                }
                // before `start`: what stays has the colours it was drawn in
                if self.on_gpu && !for_gpu(&ops.list) {
                    let kept = self.without_effects();
                    if let Some(g) = &mut self.gpu {
                        g.leave(&mut self.r, kept);
                    }
                } else if let Some(g) = self.gpu.as_mut().filter(|_| p.player_colors != before) {
                    // the copies of the screen that it keeps are in the colours of before, and show the new ones once they are drawn anew
                    g.give_all_back(&mut self.r);
                }
                self.start(p);
                Ok(self.draw_ops(p, &ops, how))
            });
            let why = match (shown, error) {
                (Ok(shown), None) => return shown,
                (Err(why), _) | (_, Some(why)) => why,
            };
            // what the adapter gives is in the colours of before too, and a colour that is no longer replaced is given up after that
            let now = p.player_colors.map(|c| c.is_some());
            self.r.replace_colours(std::array::from_fn(|c| now[c] || before[c].is_some()));
            self.gpu_stopped(&why, true);
            for (name, t) in others {
                match t {
                    Some(t) => self.r.targets.insert(name, t),
                    None => self.r.targets.remove(&name),
                };
            }
            self.r.replace_colours(now);
            // the whole frame again, as the game counts on all of it being drawn
            self.start_ops();
            return self.draw_ops(p, &ops, OnGpu::default());
        }
        self.start(p);
        self.draw_ops(
            p,
            &ops,
            #[cfg(feature = "gpu-renderer")]
            how,
        )
    }

    fn draw_ops(&mut self, p: &Packet, ops: &Rc<Ops>, #[cfg(feature = "gpu-renderer")] how: OnGpu) -> Shown {
        #[cfg(feature = "gpu-renderer")]
        if let Some(g) = &mut self.gpu {
            let was = std::mem::replace(&mut self.on_gpu, for_gpu(&ops.list));
            let (scale, view_scale) = scales(&ops.list, how.scale);
            match (was, self.on_gpu) {
                (true, true) => g.begin(&mut self.r, scale, view_scale),
                (false, true) => g.enter(&mut self.r, &self.palette, scale, view_scale),
                (_, false) => {}
            }
            // only now: the frame before has the colours it was drawn in
            g.set_players(&self.colours.2);
            if self.on_gpu {
                set_effects(g, p.scene.as_deref(), std::mem::take(&mut self.new_match));
            }
        }
        self.ops(
            p,
            ops,
            #[cfg(feature = "gpu-renderer")]
            &how,
        );
        #[cfg(feature = "gpu-renderer")]
        if let Some(g) = self.gpu.as_mut().filter(|_| self.on_gpu) {
            for (k, m) in p.scene.as_deref().map_or(&[][..], |s| &s.shaders).iter().enumerate() {
                m.pictures.iter().enumerate().for_each(|(i, p)| p.made.add(g.take_made(k, i)));
            }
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
            #[cfg(feature = "gpu-renderer")]
            {
                self.new_match = true;
            }
        }
        let shaders = p.scene.as_ref().map_or(&[][..], |s| &s.shaders);
        if !shaders.is_empty() {
            #[cfg(feature = "gpu-renderer")]
            let why = (!self.gpu.as_ref().is_some_and(|g| g.runs_shaders())).then_some("they need the GPU renderer and --mod-shaders");
            #[cfg(not(feature = "gpu-renderer"))]
            let why = Some("this btm is built without the GPU renderer");
            if let Some(why) = why {
                if !std::mem::replace(&mut self.told, true) {
                    eprintln!("btm-playtest: the loaded mods' shaders are off: {why}");
                }
                shaders.iter().flat_map(|m| &m.shaders).for_each(|s| s.shown.set(ShaderState::Unavailable));
            }
        }
        if let Some(s) = &p.scene {
            #[cfg(feature = "gpu-renderer")]
            let draws = self.gpu.is_some();
            #[cfg(not(feature = "gpu-renderer"))]
            let draws = false;
            s.looked.set(if draws { ShaderState::On } else { ShaderState::Unavailable });
        }
        self.r.clock += p.steps as u64;
        self.r.tick = p.tick as i32;
        self.r.replace_colours(p.player_colors.map(|c| c.is_some()));
        self.replaced(p.player_colors);
        self.start_ops();
    }

    fn start_ops(&mut self) {
        self.r.scroll = (0, 0);
        self.r.cur_map = None;
        self.r.take_ahead();
        self.view = None;
    }

    fn ops(&mut self, p: &Packet, all: &Rc<Ops>, #[cfg(feature = "gpu-renderer")] how: &OnGpu) {
        let ops = &all.list;
        #[cfg(feature = "gpu-renderer")]
        let past = std::mem::take(&mut self.past);
        #[cfg(feature = "gpu-renderer")]
        let mut moves = p.scene.as_deref().filter(|s| self.on_gpu && s.view.margin > 0).map(|s| Moves::new(s, &past, how, ops, &p.cursor));
        #[cfg(feature = "gpu-renderer")]
        let time = moves.as_ref().filter(|_| p.rate > 0).map_or(p.tick as f64, |m| m.between.time) as f32 / 30.0;
        #[cfg(feature = "gpu-renderer")]
        let mut world = {
            let effects = self.gpu.as_ref().is_some_and(|g| g.has_effects());
            p.scene.as_deref().filter(|s| self.on_gpu && self.gpu.is_some() && (effects || !s.looks.is_empty() || !s.shadows)).map(|s| Around::new(s, effects))
        };
        for (i, op) in ops.iter().enumerate() {
            #[cfg(feature = "gpu-renderer")]
            if let (Some(w), Some(g)) = (&mut world, &mut self.gpu) {
                g.move_by([0.0; 2], [0.0; 2]);
                w.before(g, i, time);
                if g.wants_units() {
                    g.units(w.units(ops, i));
                }
                w.looks(g, i, ops);
            }
            #[cfg(feature = "gpu-renderer")]
            let other = moves.as_mut().zip(self.gpu.as_mut()).and_then(|(m, g)| m.next(g, i, ops));
            #[cfg(not(feature = "gpu-renderer"))]
            let other: Option<String> = None;
            #[cfg(feature = "gpu-renderer")]
            if let (LiveOp::ShowView { view, from, to }, Some(g)) = (op, self.gpu.as_mut().filter(|_| self.on_gpu)) {
                let alone = !ops[i + 1..].iter().any(|o| reads(o, view));
                g.show_view_by(view, *from, *to, moves.as_ref().map_or([0.0; 2], |m| m.camera()), alone);
                continue;
            }
            match op {
                LiveOp::Line(l) => self.line(other.as_deref().unwrap_or(l), p.tick as i32, all, i),
                LiveOp::Palette(b) => {
                    self.palette.clone_from(b);
                    self.replaced(p.player_colors);
                    #[cfg(feature = "gpu-renderer")]
                    if let Some(g) = self.gpu.as_mut().filter(|_| self.on_gpu) {
                        g.set_palette(&mut self.r, &self.palette, &self.colours.2);
                    }
                }
                &LiveOp::Screen(w, h) => {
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
                        g.view(name, *w, *h);
                    }
                }
                &LiveOp::View(ref name, w, h) => {
                    if self.r.targets.get(name).is_none_or(|t| (t.w, t.h) != (w, h)) {
                        self.r.targets.insert(name.clone(), Target::new(w, h));
                    }
                }
                LiveOp::ShowView { view, from, to } => self.show_view(view, *from, *to),
                &LiveOp::Picture { ref keys, w, h, xo, yo, transparent, ref pix } => {
                    self.keep(keys, Picture { w, h, xo, yo, transparent: transparent as u8, pix: pix.clone(), ..Default::default() })
                }
                LiveOp::FromTarget { keys, target, rect } => {
                    let [x0, y0, x1, y1] = *rect;
                    #[cfg(feature = "gpu-renderer")]
                    if let Some(g) = self.gpu.as_mut().filter(|_| self.on_gpu) {
                        g.read_part(&mut self.r, target, [x0, y0, x1.saturating_add(1), y1.saturating_add(1)]);
                    }
                    let t = self.r.target_mut(target);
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
        #[cfg(feature = "gpu-renderer")]
        if let (Some(w), Some(g)) = (&mut world, &mut self.gpu) {
            w.before(g, ops.len(), time);
            w.looks(g, ops.len(), ops);
        }
        #[cfg(feature = "gpu-renderer")]
        {
            if let Some(g) = self.gpu.as_mut().filter(|_| moves.is_some()) {
                g.move_by([0.0; 2], [0.0; 2]);
            }
            // they don't run in a scene without a layer
            self.over = world.and_then(|w| Some(Again { ops: all.clone(), from: w.scene.layers.first()?.1.start, view: w.scene.view.rect, looked: w.looked }));
            self.scroll = moves.as_ref().filter(|_| p.rate > 0).map(|m| smooth::scroll(m.scene, m.camera()));
            self.past = past;
            self.again = p.scene.as_ref().filter(|s| self.on_gpu && s.view.margin > 0).and_then(|s| Replay::new(all.clone(), s.clone(), p));
        }
    }

    /// The last frame with the world drawn again without the mods' shaders, where they ran: what stays when the rasteriser goes on from it.
    /// The terrain covers what they left, and the fog the rest.
    #[cfg(feature = "gpu-renderer")]
    fn without_effects(&mut self) -> Option<Kept> {
        let Again { ops, from, view, looked } = self.over.take()?;
        let kept = self.gpu.as_mut()?.without_effects()?;
        let (again, none) = (self.again.take(), Past::default());
        let mut moves = again.as_ref().map(|a| Moves::new(&a.scene, &none, &OnGpu::default(), &a.ops.list, &a.cursor));
        // what is drawn on other targets is there already, but for those that got a copy of the picture
        let mut copies = Vec::new();
        let mut looked = looked.into_iter().peekable();
        let all = &ops;
        let ops = &all.list;
        for i in from..ops.len() {
            if let Some(g) = &mut self.gpu {
                let (own, shadow, cargo) = looked.next_if(|(k, _)| *k == i).map(|(_, l)| l).unwrap_or_default();
                g.looks(view, own, shadow, cargo);
                if let Some(m) = &mut moves {
                    m.next(g, i, ops);
                }
            }
            match (&ops[i], &mut self.gpu) {
                (LiveOp::Line(l), Some(g)) => {
                    let mut words = l.split(' ').skip(1);
                    let (on, source) = (words.next().unwrap_or(""), words.nth(4).unwrap_or(""));
                    let source = source.strip_prefix("target:").unwrap_or(source);
                    if !g.is_shown(on) && !copies.contains(&on) {
                        if !g.is_shown(source) && !copies.contains(&source) {
                            continue;
                        }
                        copies.push(on);
                    }
                    self.line(l, self.r.tick, all, i);
                }
                (LiveOp::ShowView { view, from, to }, Some(g)) => g.show_view(view, *from, *to),
                _ => {}
            }
        }
        Some(kept)
    }

    /// Another picture of the last frame, with `left` of the way from the one before it to go. None: it has no view that can be drawn by
    /// itself.
    #[cfg(feature = "gpu-renderer")]
    pub fn again(&mut self, left: f64, pointer: Option<(i32, i32)>) -> Option<Shown> {
        let re = self.again.take().filter(|_| self.on_gpu && self.gpu.is_some())?;
        let past = std::mem::take(&mut self.past);
        let how = OnGpu { left, pointer, ..OnGpu::default() };
        let (shown, error) = host_window::gpu::own_errors(|| self.view_again(&re, &past, &how));
        self.past = past;
        if let Some(why) = error {
            // the next frame is drawn whole, and finds out whether the adapter still works
            eprintln!("btm-playtest: warning: no picture between two frames: {why}");
            return None;
        }
        self.again = Some(re);
        shown.map(Shown::Drawn)
    }

    #[cfg(feature = "gpu-renderer")]
    fn view_again(&mut self, re: &Replay, past: &Past, how: &OnGpu) -> Option<Frame> {
        let g = self.gpu.as_mut()?;
        if !g.view_again(&re.view) {
            return None;
        }
        let effects = g.effects_again();
        let mut world = (effects || !re.scene.looks.is_empty() || !re.scene.shadows).then(|| Around::new(&re.scene, effects));
        let moves = Moves::new(&re.scene, past, how, &re.ops.list, &re.cursor);
        let time = moves.between.time as f32 / 30.0;
        self.r.cur_map = None;
        for i in re.first..re.end {
            let g = self.gpu.as_mut()?;
            if let Some(w) = &mut world {
                g.move_by([0.0; 2], [0.0; 2]);
                w.before(g, i, time);
            }
            let LiveOp::Line(l) = &re.ops.list[i] else { continue };
            let mut words = l.split(' ');
            let (kind, on, source) = (words.next().unwrap_or(""), words.next().unwrap_or(""), words.nth(4).unwrap_or(""));
            // what is drawn elsewhere is there already
            if on != re.view || matches!(kind, "blit" | "copy") && g.holds(source) {
                continue;
            }
            if let Some(w) = &mut world {
                if g.wants_units() {
                    g.units(w.units(&re.ops.list, i));
                }
                w.looks(g, i, &re.ops.list);
            }
            let other = moves.next(g, i, &re.ops.list);
            self.line(other.as_deref().unwrap_or(l), re.tick, &re.ops, i);
        }
        let g = self.gpu.as_mut()?;
        g.move_by([0.0; 2], [0.0; 2]);
        if let Some(w) = &mut world {
            w.before(g, re.end, time);
        }
        self.scroll = Some(smooth::scroll(&re.scene, moves.camera()));
        Some(g.finish_view(re.from, moves.camera()))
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

    /// The line `l`, which is the operation `i` or what is drawn in its place.
    fn line(&mut self, l: &str, tick: i32, ops: &Ops, i: usize) {
        let rest = &ops.list[i + 1..];
        if l.starts_with("blit ") {
            if let Some(source) = l.split(' ').nth(6) {
                self.backing(source);
            }
        }
        #[cfg(feature = "gpu-renderer")]
        if let Some(g) = self.gpu.as_mut().filter(|_| self.on_gpu && l.starts_with("model ")) {
            // its item is read already
            let mut words = l.splitn(7, ' ').skip(1);
            let target = words.next().unwrap_or("screen");
            if g.holds(target) {
                let area = [(); 4].map(|_| words.next().map_or(0, pnum));
                if let Some(Some(item)) = ops.items.get(i) {
                    let cargos: Vec<_> = cargos_at(rest).map(|(k, _)| ops.items[i + 1 + k].as_deref()).collect();
                    g.draw_on(target);
                    let _ = catch_unwind(AssertUnwindSafe(|| g.model_item(&mut self.r, area, item, tick, &cargos)));
                }
                return;
            }
        }
        // room for the words of nearly every line
        let mut tk: Vec<&str> = Vec::with_capacity(16);
        tk.extend(l.split(' '));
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

/// A frame's operations. They stay as they are for the pictures after it, and to draw it again if the adapter fails.
struct Ops {
    list: Vec<LiveOp>,
    /// By operation, the item of a `model` or a `cargo`, read once for all the pictures of the frame. None are here for the rasteriser.
    #[cfg(feature = "gpu-renderer")]
    items: Vec<Option<Rc<MItem>>>,
}

/// The items of the `model` and `cargo` lines, by operation.
#[cfg(feature = "gpu-renderer")]
pub(crate) fn items(ops: &[LiveOp]) -> Vec<Option<Rc<MItem>>> {
    // the list of the words is made once, not for each line
    let mut words = Vec::new();
    let mut items = Vec::with_capacity(ops.len());
    for o in ops {
        items.push(match o {
            LiveOp::Line(l) if l.starts_with("model ") || l.starts_with("cargo ") => {
                words.clear();
                words.extend(l.split(' ').skip(6));
                parse_mitem(&words).map(Rc::new)
            }
            _ => None,
        });
    }
    items
}

/// The targets but the screen that would not come out the same if these operations were drawn twice: those drawn on that an
/// operation changes by what is there, or takes a copy from.
#[cfg(feature = "gpu-renderer")]
fn not_drawn_twice(ops: &[LiveOp]) -> HashSet<&str> {
    // models have shadows, and a sprite's layers may blend
    const BY_WHAT_IS_THERE: [&str; 10] =
        ["gray", "fade", "outline_lit", "sprite_blend", "sprite_gray", "sprite_shadow", "sprite_lit", "model", "sprite", "sprite_opaque"];
    struct On<'a> {
        name: &'a str,
        needed: bool,
        on_screen: bool,
    }
    // Few targets are drawn on, often none but the screen and a view, and nearly all the names in the lines are pictures': these targets
    // are found first, and the rest of a line is read only when there is one.
    let mut drawn: Vec<On> = Vec::new();
    for o in ops {
        let LiveOp::Line(l) = o else { continue };
        let on = l.split(' ').nth(1).unwrap_or("screen");
        if on != "screen" && !drawn.iter().any(|d| d.name == on) {
            drawn.push(On { name: on, needed: false, on_screen: false });
        }
    }
    // a view is drawn whole in each frame
    drawn.retain(|d| !ops.iter().any(|o| matches!(o, LiveOp::View(name, ..) if name == d.name)));
    if drawn.is_empty() {
        return HashSet::new();
    }
    for o in ops {
        match o {
            LiveOp::Line(l) => {
                let mut words = l.split(' ');
                let (kind, on) = (words.next().unwrap_or(""), words.next().unwrap_or("screen"));
                let source = words.nth(4).map(|source| source.strip_prefix("target:").unwrap_or(source));
                for d in &mut drawn {
                    // the screen shows it as it was before this
                    d.needed |= d.name == on && (BY_WHAT_IS_THERE.contains(&kind) || d.on_screen);
                    if source == Some(d.name) {
                        if on == "screen" { d.on_screen = true } else { d.needed = true }
                    }
                }
            }
            LiveOp::FromTarget { target, .. } => drawn.iter_mut().filter(|d| d.name == target).for_each(|d| d.needed = true),
            _ => {}
        }
    }
    drawn.into_iter().filter(|d| d.needed).map(|d| d.name).collect()
}

/// A mod's shader as the renderer takes it.
#[cfg(feature = "gpu-renderer")]
fn shader(s: &engine_core::play::scene::Shader) -> ModShader<'_> {
    let at = match s.part.at {
        ShaderAt::Ground => At::Ground,
        ShaderAt::World => At::World,
        ShaderAt::End => At::End,
    };
    let draws = s.part.shapes.map_or(Draws::Effect, |(corners, blend)| {
        let blend = match blend {
            ShaderBlend::Over => Blend::Over,
            ShaderBlend::Add => Blend::Add,
            ShaderBlend::Max => Blend::Max,
            ShaderBlend::AddMax => Blend::AddMax,
            ShaderBlend::Set => Blend::Set,
            ShaderBlend::Solid => Blend::Solid,
        };
        Draws::Shapes(corners, blend)
    });
    ModShader { name: &s.name, text: &s.text, on: s.on, at, draws, into: s.part.into, from: s.part.reads, data: &s.sent.data, shapes: s.sent.shapes }
}

/// A mod's picture as the renderer takes it.
#[cfg(feature = "gpu-renderer")]
fn picture(p: &engine_core::play::scene::Picture) -> ModPicture<'_> {
    let size = match p.size {
        PictureSize::View(n) => Size::View(n),
        PictureSize::World(n) => Size::World(n),
        PictureSize::Fixed(w, h) => Size::Fixed(w, h),
    };
    ModPicture { name: &p.name, size, wide: p.wide, keep: p.keep, repeat: p.repeat, levels: p.levels }
}

/// Gives the renderer the mods' shaders as they are set in this frame, and the player what it says of them.
#[cfg(feature = "gpu-renderer")]
fn set_effects(g: &mut GpuRenderer, scene: Option<&Scene>, new_match: bool) {
    let mods = scene.map_or(&[][..], |s| &s.shaders).iter().map(|m| ModEffects {
        name: &m.name,
        settings: &m.settings,
        shaders: m.shaders.iter().map(shader).collect(),
        pictures: m.pictures.iter().map(picture).collect(),
    });
    g.set_effects(&mods.collect::<Vec<_>>(), new_match, scene.map_or("screen", |s| &s.view.target));
    for m in g.messages() {
        eprintln!("btm-playtest: warning: {m}");
    }
    for (k, m) in scene.map_or(&[][..], |s| &s.shaders).iter().enumerate() {
        m.took.set(g.took(k).map(|t| t.as_secs_f32() * 1e3));
        m.may_take.set(g.may_take(k).map(|t| t.as_secs_f32() * 1e3));
        for (i, s) in m.shaders.iter().enumerate() {
            match g.became(k, i) {
                Some(Became::Runs) => s.shown.set(ShaderState::On),
                Some(Became::Failed) => s.shown.set(ShaderState::Failed),
                Some(Became::Slow) => s.shown.set(ShaderState::Slow),
                None => {}
            }
        }
    }
}

/// Tells the renderer, along a frame's operations, what they show, and runs the mods' shaders where each place in the frame is.
#[cfg(feature = "gpu-renderer")]
struct Around<'a> {
    scene: &'a Scene,
    /// The first thing and the first layer that don't end before the operation.
    thing: usize,
    layer: usize,
    /// The places that are still to come, each before an operation. A scene without a layer has none, and one without shaders either.
    places: Vec<(usize, At)>,
    looked: Vec<(usize, Looked)>,
}

/// How an operation was drawn: its own look, whether it is a shadow, and the looks of a model's cargo.
#[cfg(feature = "gpu-renderer")]
type Looked = (Look, bool, Vec<Look>);

/// What draws the world of a frame again without the mods' shaders.
#[cfg(feature = "gpu-renderer")]
struct Again {
    ops: Rc<Ops>,
    /// The first operation of the world.
    from: usize,
    /// The battle's rect, and by operation what a script had drawn otherwise than the game's way.
    view: [i32; 4],
    looked: Vec<(usize, Looked)>,
}

/// The operations before which the shaders of each place run, in the order of the places, which is theirs too.
#[cfg(feature = "gpu-renderer")]
fn places(layers: &[(Layer, std::ops::Range<usize>)]) -> Vec<(usize, At)> {
    let world: Vec<_> = layers.iter().filter(|(l, _)| *l != Layer::Interface).collect();
    let (Some((_, first)), Some((_, last))) = (world.first(), world.last()) else { return Vec::new() };
    let end_of = |of: &[&(Layer, std::ops::Range<usize>)], which: &[Layer]| of.iter().rfind(|(l, _)| which.contains(l)).map(|(_, r)| r.end);
    let before = |which: Layer| &world[..world.iter().position(|(l, _)| *l == which).unwrap_or(world.len())];
    let ground = end_of(before(Layer::World), &[Layer::Terrain, Layer::Ground]).unwrap_or(first.start);
    // never after the fog, which hides what isn't to be told
    let things = end_of(before(Layer::Fog), &[Layer::World]).unwrap_or(ground).max(ground);
    vec![(ground, At::Ground), (things, At::World), (last.end, At::End)]
}

#[cfg(feature = "gpu-renderer")]
impl<'a> Around<'a> {
    fn new(scene: &'a Scene, effects: bool) -> Around<'a> {
        Around { scene, thing: 0, layer: 0, places: if effects { places(&scene.layers) } else { Vec::new() }, looked: Vec::new() }
    }

    /// How the operation `i` is drawn, as the scripts have its thing. Asked for after `before`.
    fn looks(&mut self, g: &mut GpuRenderer, i: usize, ops: &[LiveOp]) {
        let shadow = self.scene.things.get(self.thing).is_some_and(|t| t.shadow && t.ops.contains(&i));
        let own = self.look(i);
        // a model is drawn with the cargo that follows it
        let cargo: Vec<Look> = match ops.get(i) {
            Some(LiveOp::Line(l)) if l.starts_with("model ") => cargos_at(&ops[i + 1..]).map(|(k, _)| self.look(i + 1 + k)).collect(),
            _ => Vec::new(),
        };
        if own != Look::default() || cargo.iter().any(|l| *l != Look::default()) {
            self.looked.push((i, (own, shadow, cargo.clone())));
        }
        g.looks(self.scene.view.rect, own, shadow, cargo);
    }

    /// The look of the thing that the operation `i` is of.
    fn look(&self, i: usize) -> Look {
        let s = self.scene;
        let t = s.things.partition_point(|t| t.ops.end <= i);
        if !s.things.get(t).is_some_and(|t| t.ops.contains(&i)) {
            return Look::default();
        }
        let look = s.looks.binary_search_by_key(&t, |(t, _)| *t).map_or(Look::default(), |k| look(&s.looks[k].1));
        Look { shadow: if s.shadows { look.shadow } else { 0.0 }, ..look }
    }

    /// The operation `i` is next.
    fn before(&mut self, g: &mut GpuRenderer, i: usize, time: f32) {
        let here = self.places.iter().take_while(|(p, _)| *p == i).count();
        for (_, at) in self.places.drain(..here) {
            g.run_effects(at, &World { rect: self.scene.view.rect, camera: self.scene.view.camera, time });
        }
        g.shows(self.shows(i));
    }

    /// What the operation shows. They are asked for in their order.
    fn shows(&mut self, i: usize) -> Shows {
        let (things, layers) = (&self.scene.things, &self.scene.layers);
        self.thing += things[self.thing..].iter().take_while(|t| t.ops.end <= i).count();
        self.layer += layers[self.layer..].iter().take_while(|(_, r)| r.end <= i).count();
        let layer = layers.get(self.layer).filter(|(_, r)| r.contains(&i)).map(|(l, _)| *l);
        match (layer, things.get(self.thing).filter(|t| t.ops.contains(&i))) {
            (Some(Layer::Fog), _) => Shows::Fog,
            // what the game draws under the fog, or that has no place of its own, gives nothing
            (Some(Layer::World), Some(t)) if t.seen => match over(t) {
                Some(what) => Shows::Over(what),
                None => solid(t.kind).map_or(Shows::Other, |is| Shows::Thing(t.at[1] >> 16, is)),
            },
            _ => Shows::Other,
        }
    }

    /// The numbers of the units that the operation shows, after `shows`: its own, and after a model's those of its `cargo` lines, each a
    /// thing of its own. 0 for one that the player doesn't see.
    fn units(&self, ops: &[LiveOp], i: usize) -> Vec<u16> {
        let things = &self.scene.things[self.thing..];
        let number = |i: usize| {
            let shown = things.iter().take_while(|t| t.ops.start <= i).find(|t| t.ops.contains(&i));
            shown.filter(|t| t.kind == Kind::Unit && t.seen && !t.shadow).and_then(|t| t.unit).unwrap_or(0)
        };
        let mut numbers = vec![number(i)];
        if matches!(&ops[i], LiveOp::Line(l) if l.starts_with("model ")) {
            numbers.extend(cargos_at(&ops[i + 1..]).map(|(k, _)| number(i + 1 + k)));
        }
        numbers
    }
}

/// The battle view of the last frame, to draw it again.
#[cfg(feature = "gpu-renderer")]
struct Replay {
    ops: Rc<Ops>,
    scene: Box<Scene>,
    tick: i32,
    cursor: String,
    /// Its operations are among these.
    first: usize,
    end: usize,
    /// The view's target, and the part of it that shows.
    view: String,
    from: [i32; 4],
}

#[cfg(feature = "gpu-renderer")]
impl Replay {
    fn new(ops: Rc<Ops>, scene: Box<Scene>, p: &Packet) -> Option<Replay> {
        let (end, view, from) = shown_view(&ops.list).map(|(i, v, from, _)| (i, v.to_string(), from))?;
        Some(Replay { first: scene.layers.first()?.1.start, end, view, from, tick: p.tick as i32, cursor: p.cursor.clone(), scene, ops })
    }
}

/// The operation that shows the view, its target, and the two parts.
#[cfg(feature = "gpu-renderer")]
fn shown_view(ops: &[LiveOp]) -> Option<(usize, &str, [i32; 4], [i32; 4])> {
    ops.iter().enumerate().find_map(|(i, o)| if let LiveOp::ShowView { view, from, to } = o { Some((i, view.as_str(), *from, *to)) } else { None })
}

/// Tells the renderer, along a frame's operations, how far from their places they are drawn.
#[cfg(feature = "gpu-renderer")]
struct Moves<'a> {
    scene: &'a Scene,
    between: smooth::Between<'a>,
    /// Where the pointer was on the view's surface as the frame was made, and how far its place on the map is from there now.
    then: [f32; 2],
    by: [f32; 2],
}

#[cfg(feature = "gpu-renderer")]
impl<'a> Moves<'a> {
    fn new(scene: &'a Scene, past: &'a Past, how: &OnGpu, ops: &[LiveOp], cursor: &str) -> Moves<'a> {
        let between = past.between(how.left);
        let (_, _, from, to) = shown_view(ops).unwrap_or((0, "", [0, 0, 1, 1], [0, 0, 1, 1]));
        let mut words = cursor.split(' ').skip(2).map(|v| v.parse().unwrap_or(0));
        let then = (words.next().unwrap_or(0), words.next().unwrap_or(0));
        // a place of the screen on the surface, as the box has it: without the room round the view, and in the view
        let place = |(x, y): (i32, i32)| {
            let of = |v: i32, k: usize| (v.clamp(to[k], to[k + 2] - 1) - to[k]) as f32 * (from[k + 2] - from[k]) as f32 / (to[k + 2] - to[k]) as f32;
            [128.0 + of(x, 0), 32.0 + of(y, 1)]
        };
        let (then, now, camera) = (place(then), place(how.pointer.unwrap_or(then)), between.camera(scene.view.margin));
        Moves { scene, by: [0, 1].map(|k| now[k] - then[k] + camera[k]), then, between }
    }

    fn camera(&self) -> [f32; 2] {
        self.between.camera(self.scene.view.margin)
    }

    fn thing(&self, i: usize) -> Option<&Thing> {
        let things = &self.scene.things;
        things.get(things.partition_point(|t| t.ops.end <= i)).filter(|t| t.ops.contains(&i))
    }

    /// The operation `i` is next. The line to draw in its place, if it is another one.
    fn next(&self, g: &mut GpuRenderer, i: usize, ops: &[LiveOp]) -> Option<String> {
        let view = &self.scene.view;
        let l = match &ops[i] {
            LiveOp::Line(l) if l.split(' ').nth(1) == Some(&view.target) => l,
            _ => {
                g.move_by([0.0; 2], [0.0; 2]);
                return None;
            }
        };
        let layers = &self.scene.layers;
        let layer = layers.get(layers.partition_point(|(_, r)| r.end <= i)).map(|(l, _)| *l);
        let (thing, scale) = (self.thing(i), g.scale_of(&view.target));
        let (own, item) = thing.filter(|_| matches!(layer, Some(Layer::World | Layer::Marks))).map_or(([0.0; 2], None), |t| self.between.thing(t, scale));
        g.move_by(self.between.layer(layer, thing, i, view.margin), own);
        if l.starts_with("model ") {
            let cargo = cargos_at(&ops[i + 1..]).map(|(k, _)| self.thing(i + 1 + k).and_then(|t| self.between.thing(t, scale).1));
            g.posed(std::iter::once(item).chain(cargo).collect());
        }
        thing.filter(|t| t.kind == Kind::Drag).and_then(|_| smooth::drag(l, self.then, self.by))
    }
}

/// What a thing is to a mod's shader, if it only lies over the world.
#[cfg(feature = "gpu-renderer")]
fn over(t: &Thing) -> Option<Over> {
    Some(match t.kind {
        // an explosion's shadow is the light it throws
        Kind::Blast if t.shadow => Over::Light,
        _ if t.shadow => Over::Shadow,
        Kind::Smoke => Over::Smoke,
        Kind::Nano => Over::Spark,
        Kind::Wake => Over::Foam,
        _ => return None,
    })
}

/// What a thing is to a mod's shader, if it hides what is behind it.
#[cfg(feature = "gpu-renderer")]
fn solid(k: Kind) -> Option<Is> {
    Some(match k {
        Kind::Unit => Is::Unit,
        Kind::Feature => Is::Feature,
        Kind::Shot => Is::Shot,
        Kind::Blast | Kind::Flame => Is::Blast,
        Kind::Shard | Kind::Piece => Is::Wreck,
        Kind::Selection | Kind::Smoke | Kind::Nano | Kind::Wake | Kind::Bar | Kind::Site | Kind::Drag => return None,
    })
}

/// Whether the operation names this target as anything: to draw on it, or what it takes from there.
#[cfg(feature = "gpu-renderer")]
fn reads(o: &LiveOp, name: &str) -> bool {
    match o {
        LiveOp::Line(l) => l.contains(name),
        LiveOp::FromTarget { target, .. } => target == name,
        LiveOp::View(on, ..) | LiveOp::ShowView { view: on, .. } => on == name,
        _ => false,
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

/// A script's look as the renderer takes it.
#[cfg(feature = "gpu-renderer")]
fn look(l: &scene::Look) -> Look {
    let paint = |colour, tint, shade, alpha| Paint { colour, tint, shade, alpha };
    Look {
        shift: l.shift,
        up: l.up,
        lean: l.lean,
        toward: l.toward,
        bend: l.bend,
        paint: paint(l.colour, l.tint, l.shade, l.alpha),
        split: l.split.map(|s| (s.at, paint(s.colour, s.tint, s.shade, s.alpha))),
        shadow: l.shadow,
        solid: l.solid,
    }
}

/// The `cargo` lines of a `model` line, from the operations after it.
fn cargos(rest: &[LiveOp]) -> Vec<Vec<&str>> {
    cargos_at(rest).map(|(_, l)| l.split(' ').collect()).collect()
}

/// The same, with their places among those operations.
fn cargos_at(rest: &[LiveOp]) -> impl Iterator<Item = (usize, &str)> {
    rest.iter()
        .enumerate()
        .filter_map(|(i, o)| if let LiveOp::Line(l) = o { Some((i, l.as_str())) } else { None })
        .take_while(|(_, l)| !l.starts_with("model "))
        .filter(|(_, l)| l.starts_with("cargo "))
}

#[cfg(test)]
mod colour_tests {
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
}

#[cfg(all(test, feature = "gpu-renderer"))]
mod tests {
    use super::*;
    use btm_raster::formats::Tnt;
    use engine_core::play::scene::{ModShaders, Shader, ShaderPart, View as Place};
    use std::sync::Arc;

    /// A frame of a flat map 40 high, `with` a blast under the fog that the player doesn't see. The shader is `text`.
    fn packet(text: &Arc<Vec<u8>>, with: bool) -> Packet {
        let mut lines = vec!["fill screen 0 0 640 480 9", "terrain screen 128 32 640 448 any 0 0", "fill screen 150 300 170 320 30", "line screen 128 32 640 448 160 310 200 310 7"];
        let thing = |ops, kind, seen, at| Thing { ops, script: 0..0, kind, shadow: false, seen, id: 1, of: None, unit: None, at: [0, at << 16, 0], from: None };
        let mut things = vec![thing(2..3, Kind::Unit, true, 90), thing(3..4, Kind::Smoke, true, 200)];
        if with {
            lines.push("fill screen 210 330 230 350 30");
            things.push(thing(4..5, Kind::Blast, false, 222));
        }
        let fog = lines.len();
        lines.extend(["fill screen 200 280 300 380 0", "fill screen 400 300 420 320 77"]);
        let layers = vec![(Layer::Terrain, 1..2), (Layer::World, 2..fog), (Layer::Fog, fog..fog + 1), (Layer::Interface, fog + 1..fog + 2)];
        let shaders = vec![ModShaders { name: "Test".into(), shaders: vec![Shader { name: "a.wgsl".into(), text: text.clone(), part: Default::default(), on: true, sent: Default::default(), shown: Default::default() }], pictures: vec![], settings: vec![], took: Default::default(), may_take: Default::default() }];
        let view = Place { target: "screen".into(), rect: [128, 32, 640, 448], camera: (0, 0), margin: 0 };
        Packet {
            frame: 1,
            tick: 60,
            steps: 1,
            ops: lines.into_iter().map(|l| LiveOp::Line(l.into())).collect(),
            scene: Some(Box::new(Scene { view, layers, things, shaders, looks: vec![], shadows: true, looked: Default::default() })),
            cursor: String::new(),
            sounds: vec![],
            player_colors: [None; COLOURS],
            map: Some("flat".into()),
            new_files: false,
            client_sounds: vec![],
            rate: 0,
            time: 60.0,
        }
    }

    #[test]
    fn the_scene_says_what_has_a_height() {
        let mut p = packet(&Arc::new(vec![]), true);
        let s = p.scene.as_mut().unwrap();
        let shows = |s: &Scene| (0..7).map({ let mut a = Around::new(s, true); move |i| a.shows(i) }).collect::<Vec<_>>();
        use host_window::render::Over as Lies;
        use Shows::*;
        assert_eq!(shows(s), [Other, Other, Thing(90, Is::Unit), Over(Lies::Smoke), Other, Fog, Other]);
        assert_eq!(Around::new(s, true).places, [(2, At::Ground), (5, At::World), (6, At::End)]);
        assert_eq!(Around::new(s, false).places, []);
        s.things[0].shadow = true;
        s.things[2].seen = true;
        assert_eq!(shows(s)[2..5], [Over(Lies::Shadow), Over(Lies::Smoke), Thing(222, Is::Blast)]);
        // an explosion's shadow is its light, and what the player doesn't see tells nothing
        s.things[2].shadow = true;
        (s.things[0].kind, s.things[1].kind) = (Kind::Selection, Kind::Nano);
        s.things[0].shadow = false;
        assert_eq!(shows(s)[2..5], [Other, Over(Lies::Spark), Over(Lies::Light)]);
        s.things[1].kind = Kind::Wake;
        assert_eq!(shows(s)[3], Over(Lies::Foam));
        s.things.iter_mut().for_each(|t| t.seen = false);
        assert_eq!(shows(s)[2..5], [Other, Other, Other]);
        s.things[2].seen = true;
        // the same thing among the marks has none
        s.layers[1].0 = Layer::Marks;
        assert_eq!(shows(s)[4], Other);
    }

    #[test]
    fn a_model_is_told_with_the_units_it_carries() {
        let mut p = packet(&Arc::new(vec![]), false);
        p.ops = ["fill screen 0 0 9 9 9", "model a", "cargo b", "fill screen 0 0 9 9 7", "cargo c", "model d", "cargo e", "fill screen 0 0 9 9 7"].map(|l| LiveOp::Line(l.into())).into();
        let s = p.scene.as_mut().unwrap();
        let first = s.things[0].clone();
        let unit = |ops, kind, seen, unit| Thing { ops, kind, seen, unit: Some(unit), ..first.clone() };
        // the second cargo is in no sight of the player's, and the last operation is of a selection box
        s.things = vec![unit(1..2, Kind::Unit, true, 7), unit(2..4, Kind::Unit, true, 8), unit(4..5, Kind::Unit, false, 9), unit(5..6, Kind::Unit, true, 10), unit(6..7, Kind::Unit, true, 11), unit(7..8, Kind::Selection, true, 10)];
        s.layers = vec![(Layer::World, 0..8)];
        let mut a = Around::new(s, true);
        let told: Vec<_> = (0..8).map(|i| { a.shows(i); a.units(&p.ops, i) }).collect();
        assert_eq!(told, [vec![0], vec![7, 8, 0], vec![8], vec![8], vec![0], vec![10, 11], vec![11], vec![0]]);
    }

    /// The game's folder of a test, with a palette alone.
    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("btm-playtest-draw-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("palettes")).unwrap();
        std::fs::write(dir.join("palettes/PALETTE.PAL"), (0..=255u8).flat_map(|i| [i, i / 2, i / 3, 0]).collect::<Vec<_>>()).unwrap();
        dir
    }

    /// With the GPU renderer, where there is an adapter for it, and the map "flat". `name` is the test's.
    fn drawer(name: &str) -> Option<Drawer> {
        let dir = folder(name);
        let mut d = Drawer::new(dir.to_str().unwrap()).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let Ok((adapter, device, queue)) = host_window::render::windowless() else {
            eprintln!("no graphics adapter: not checked");
            return None;
        };
        if let Some(why) = GpuRenderer::refusal(&adapter) {
            eprintln!("{why}: not checked");
            return None;
        }
        let mut g = GpuRenderer::new(device, queue, &d.palette);
        g.allow_shaders();
        d.gpu = Some(g);
        // 64 by 64 cells, 40 high, and one tile
        let mut m = vec![0u8; 64];
        for (i, v) in [0x2000, 64, 64, 64, 64 + 2048, 64 + 2048 + 4 * 4096].into_iter().enumerate() {
            m[4 * i..4 * i + 4].copy_from_slice(&i32::to_le_bytes(v));
        }
        m.extend([0; 2048]);
        m.extend([40, 0, 0, 0].repeat(4096));
        m.extend([50; 1024]);
        d.r.maps.insert("flat".into(), Tnt::parse(m).map(Rc::new));
        Some(d)
    }

    fn shader(of: &str) -> Arc<Vec<u8>> {
        Arc::new(format!("fn effect(at: vec2<f32>) -> vec3<f32> {{ return {of}; }}").into_bytes())
    }

    #[test]
    fn a_blast_under_the_fog_changes_no_colour_and_no_height() {
        let Some(mut d) = drawer("blast") else { return };
        let mut draw = |text: &Arc<Vec<u8>>, with| {
            d.draw(&mut packet(text, with), OnGpu::default());
            d.gpu.as_ref().unwrap().read_shown()
        };
        let at = |p: &[u8], x: usize, y: usize| p[(y * 640 + x) * 4];
        let heights = shader("vec3<f32>(btm_height(at) / 255.0)");
        let pic = draw(&heights, false);
        // the unit, the ground, the ground behind the smoke, the black, and the interface over all
        for (x, y, want) in [(160, 305, 90u8), (300, 200, 40), (190, 310, 40), (250, 340, 0), (410, 310, 77), (5, 5, 9)] {
            assert!(at(&pic, x, y).abs_diff(want) <= 1, "{x} {y}: {}", at(&pic, x, y));
        }
        assert!(draw(&heights, true) == pic);
        let colours = shader("btm_world(at)");
        assert!(draw(&colours, false) == draw(&colours, true));

        // when the rasteriser goes on, the world is as it was before the shader, under the interface
        let dark = shader("btm_world(at) * 0.5");
        let mut p = packet(&dark, false);
        // a panel that is shifted on itself, which is done once
        d.r.target_mut("panel").pix.iter_mut().enumerate().for_each(|(i, c)| *c = i as u8);
        // and a dialog on a copy of the world
        let more = ["blit panel 0 0 600 10 panel 5 0", "blit screen 500 100 520 110 panel 0 0", "blit dialog 0 0 640 480 screen 0 0", "blit screen 550 100 560 110 dialog 395 -205"];
        p.ops.extend(more.map(|l| LiveOp::Line(l.into())));
        // and a panel on a copy of the frame before, which the GPU keeps, shifted once too
        let mut before = packet(&dark, false);
        before.ops.push(LiveOp::Line("blit kept 0 0 640 480 screen 0 0".into()));
        d.draw(&mut before, OnGpu::default());
        p.ops.push(LiveOp::Line("blit kept 0 0 640 480 kept 5 0".into()));
        d.draw(&mut p, OnGpu::default());
        assert!(at(&d.gpu.as_ref().unwrap().read_shown(), 160, 305).abs_diff(15) <= 1);
        let panel = d.r.targets["panel"].pix.clone();
        assert!(d.gpu.as_ref().unwrap().holds("kept"));
        d.gpu.as_mut().unwrap().read(&mut d.r, "kept");
        let kept = d.r.targets["kept"].pix.clone();
        d.draw(&mut Packet { ops: vec![], scene: None, ..packet(&dark, false) }, OnGpu::default());
        assert!(d.r.targets["panel"].pix == panel);
        assert!(d.r.targets["kept"].pix == kept);
        let left = &d.r.targets["screen"].pix;
        for (x, y, want) in [(160, 305, 30u8), (555, 102, 30), (300, 200, 50), (250, 340, 0), (410, 310, 77), (5, 5, 9)] {
            assert_eq!(left[y * 640 + x], want, "{x} {y}");
        }
        assert_eq!(host_window::gpu::take_failure(), None);
    }

    /// `packet` with a tree at (300, 200) for its unit, after its shadow, and no shader. Each has an area as large as itself, as the game
    /// gives it. The fog is over it from 200 to 300 across and 280 to 380 down.
    fn tree(looks: &[scene::Look], shadows: bool) -> Packet {
        let mut p = packet(&Arc::new(vec![]), false);
        let line = |l: &str| LiveOp::Line(l.into());
        p.ops[2] = line("sprite_blend screen 300 190 310 200 @shade 300 200");
        p.ops[3] = line("sprite screen 295 180 305 200 @tree 300 200");
        let s = p.scene.as_mut().unwrap();
        s.shaders.clear();
        s.things[0] = Thing { kind: Kind::Feature, shadow: true, ..s.things[0].clone() };
        s.things[1] = Thing { kind: Kind::Feature, ..s.things[0].clone() };
        (s.things[1].shadow, s.things[1].ops) = (false, 3..4);
        s.looks = looks.iter().flat_map(|l| [(0, *l), (1, *l)]).collect();
        s.shadows = shadows;
        p
    }

    fn with_tree(d: &mut Drawer) {
        let picture = |w, h, xo, yo, c| Rc::new(Picture { w, h, xo, yo, transparent: 9, pix: vec![c; (w * h) as usize], ..Default::default() });
        d.r.pics.insert("@tree".into(), picture(10, 20, 5, 20, 200));
        d.r.pics.insert("@shade".into(), picture(10, 10, 0, 10, 0));
    }

    #[test]
    fn a_things_look_is_drawn_without_shaders_and_under_the_fog() {
        let Some(mut d) = drawer("looks") else { return };
        with_tree(&mut d);
        let mut draw = |looks: &[scene::Look], shadows| {
            let mut p = tree(looks, shadows);
            d.draw(&mut p, OnGpu::default());
            assert_eq!(p.scene.unwrap().looked.get(), ShaderState::On);
            d.gpu.as_ref().unwrap().read_shown()
        };
        // the red of a pixel, which is its index
        let at = |p: &[u8], x: usize, y: usize| p[(y * 640 + x) * 4];
        let plain = scene::Look::default();
        let own = draw(&[], true);
        assert_eq!([(296, 181), (307, 195), (200, 200)].map(|(x, y)| at(&own, x, y)), [200, 25, 50]);
        let up = draw(&[scene::Look { up: 40.0, ..plain }], true);
        assert_eq!([(296, 161), (296, 185), (302, 195)].map(|(x, y)| at(&up, x, y)), [200, 50, 25]);
        // a tree that is moved half under the black, and over the panel at the left, which it stays clear of
        let down = draw(&[scene::Look { shift: [-1.0, 100.0], ..plain }], true);
        assert_eq!([(301, 295), (298, 295), (301, 275)].map(|(x, y)| at(&down, x, y)), [200, 0, 50]);
        let left = draw(&[scene::Look { shift: [-172.0, 0.0], ..plain }], true);
        assert_eq!([(129, 190), (126, 190)].map(|(x, y)| at(&left, x, y)), [200, 9]);
        // no shadow at all, with a look and with none
        for looks in [&[][..], &[scene::Look { tint: 0.01, ..plain }]] {
            assert_eq!([(307, 195), (307, 185)].map(|(x, y)| at(&draw(looks, false), x, y)), [50, 50]);
        }
        // the look is of its frame alone
        assert!(draw(&[], true) == own);
        assert_eq!(host_window::gpu::take_failure(), None);

        // the software renderer takes the scene and draws the game's own picture
        let [soft, looked] = [vec![], vec![scene::Look { up: 40.0, ..plain }]].map(|looks| {
            let mut d = drawer("looks-soft").unwrap();
            d.gpu = None;
            with_tree(&mut d);
            let mut p = tree(&looks, looks.is_empty());
            let Shown::Indexes(pix) = d.draw(&mut p, OnGpu::default()) else { panic!("drawn on the adapter") };
            assert_eq!(p.scene.unwrap().looked.get(), ShaderState::Unavailable);
            pix
        });
        assert!(soft == looked && soft[181 * 640 + 296] == 200);
    }

    #[test]
    fn the_rasteriser_goes_on_from_the_looks_without_effects() {
        let Some(mut d) = drawer("looks-without") else { return };
        with_tree(&mut d);
        let mut left = |dark: bool, up: f32, shadows| {
            let looked = || tree(&[scene::Look { up, ..Default::default() }], shadows);
            let mut p = looked();
            if dark {
                p.scene.as_mut().unwrap().shaders = packet(&shader("btm_world(at) * 0.5"), false).scene.unwrap().shaders;
            }
            d.draw(&mut p, OnGpu::default());
            // the red of the tree where it is 40 higher
            let shown = d.gpu.as_ref().unwrap().read_shown()[(161 * 640 + 296) * 4];
            d.draw(&mut Packet { ops: vec![], scene: None, map: None, ..looked() }, OnGpu::default());
            (shown, d.r.targets["screen"].pix.clone())
        };
        for shadows in [true, false] {
            let (alone, dark, own) = (left(false, 40.0, shadows), left(true, 40.0, shadows), left(false, 0.0, shadows));
            assert_eq!((alone.0, dark.0, own.0), (200, 100, 50));
            assert!(dark.1 == alone.1 && dark.1 != own.1);
        }
        assert_eq!(host_window::gpu::take_failure(), None);
    }

    #[test]
    fn a_look_on_a_zoomed_view_is_in_the_views_pixels() {
        let Some(mut d) = drawer("looks-zoomed") else { return };
        with_tree(&mut d);
        // the battle on a view twice as large as the screen's, which shows it whole
        let mut p = tree(&[scene::Look { shift: [100.0, 0.0], ..Default::default() }], true);
        let line = |l: &str| LiveOp::Line(l.into());
        p.ops = vec![
            LiveOp::View("view".into(), 1152, 896),
            line("terrain view 128 32 1152 864 any 0 0"),
            line("sprite_blend view 600 390 610 400 @shade 600 400"),
            line("sprite view 595 380 605 400 @tree 600 400"),
            LiveOp::ShowView { view: "view".into(), from: [128, 32, 1152, 864], to: [128, 32, 640, 448] },
        ];
        let s = p.scene.as_mut().unwrap();
        (s.view.target, s.view.rect) = ("view".into(), [128, 32, 1152, 864]);
        s.layers = vec![(Layer::Terrain, 1..2), (Layer::World, 2..4), (Layer::Interface, 4..5)];
        d.draw(&mut p, OnGpu::default());
        let shown = d.gpu.as_ref().unwrap().read_shown();
        // from (700, 390) in the view
        let at = |x: usize, y: usize| shown[((32 + (y - 32) / 2) * 640 + 128 + (x - 128) / 2) * 4];
        assert_eq!([at(700, 390), at(600, 390), at(707, 396)], [200, 50, 25]);
        assert_eq!(host_window::gpu::take_failure(), None);
    }

    #[test]
    fn a_picture_that_stays_after_a_match_is_in_the_games_own_colours() {
        let Some(mut d) = drawer("colours") else { return };
        for of in ["btm_world(at)", "btm_world(at) * 0.5"] {
            d.r.pics.insert("@p".into(), Rc::new(Picture { w: 4, h: 4, pix: vec![60; 16], owners: vec![1; 16], ..Default::default() }));
            let mut p = packet(&shader(of), false);
            p.player_colors[0] = Some([0, 0, 200]);
            // over the interface too, where a shader leaves it alone
            p.ops.insert(4, LiveOp::Line("sprite_opaque screen 0 0 640 480 @p 300 200".into()));
            p.ops.push(LiveOp::Line("sprite_opaque screen 0 0 640 480 @p 600 460".into()));
            let s = p.scene.as_mut().unwrap();
            s.layers = vec![(Layer::Terrain, 1..2), (Layer::World, 2..5), (Layer::Fog, 5..6), (Layer::Interface, 6..8)];
            d.draw(&mut p, OnGpu::default());
            let shown = d.gpu.as_ref().unwrap().read_shown();
            let blue = |x: usize, y: usize| shown[(y * 640 + x) * 4 + 2] > 2 * shown[(y * 640 + x) * 4];
            assert!(blue(301, 201) && blue(601, 461), "{of}");
            d.draw(&mut Packet { ops: vec![], scene: None, ..packet(&shader(of), false) }, OnGpu::default());
            let left = &d.r.targets["screen"];
            assert_eq!([left.get(301, 201), left.get(601, 461), left.get(310, 201)], [60, 60, 50], "{of}");
            assert!(left.own.is_none() && d.players.is_none());
        }
        assert_eq!(host_window::gpu::take_failure(), None);
    }

    #[test]
    fn a_place_is_where_the_layers_put_it() {
        use Layer::*;
        // each layer of one operation, from the first on
        let of = |layers: &[Layer]| places(&layers.iter().enumerate().map(|(i, l)| (*l, i + 1..i + 2)).collect::<Vec<_>>()).iter().map(|p| p.0).collect::<Vec<_>>();
        assert_eq!(of(&[Terrain, Ground, World, Marks, Scripts, Fog, Interface]), [3, 4, 7]);
        // the last of the ground's before the things, and the last of the things' before the fog, whatever is between them
        assert_eq!(of(&[Terrain, World, Interface, World, Ground, World, Fog, World, Fog, Interface]), [2, 7, 10]);
        assert_eq!(of(&[Terrain, Interface, Ground, Interface, World]), [4, 6, 6]);
        // without things, without a ground, and with a fog before the things
        assert_eq!((of(&[Terrain, Fog]), of(&[World, Marks]), of(&[Marks]), of(&[Terrain, Fog, World])), (vec![2, 2, 3], vec![1, 2, 3], vec![1, 1, 2], vec![2, 2, 4]));
        assert_eq!((of(&[]), of(&[Interface])), (vec![], vec![]));
    }

    #[test]
    fn the_rasteriser_goes_on_from_a_zoomed_view_without_effects() {
        let Some(mut d) = drawer("zoomed") else { return };
        // the battle on a view twice as large as the screen's, which shows it whole
        // half black over all of it, as an effect and as a shape
        let half = shader("btm_world(at) * 0.5");
        let shape = "fn corner(shape: i32, corner: i32) -> BtmCorner { return BtmCorner(vec2<f32>(f32(corner % 2), f32(corner / 2)) * 9000.0, vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0)); }
            fn paint(p: BtmPoint) -> vec4<f32> { return vec4<f32>(0.0, 0.0, 0.0, 0.5); }";
        let shape = Arc::new(shape.as_bytes().to_vec());
        let zoomed = |on: Option<(ShaderAt, bool)>| {
            let shapes = on.is_some_and(|(_, shapes)| shapes);
            let mut p = packet(if shapes { &shape } else { &half }, false);
            let s = p.scene.as_mut().unwrap();
            (s.view.target, s.view.rect) = ("view".into(), [128, 32, 1152, 864]);
            s.shaders[0].shaders[0].on = on.is_some();
            s.shaders[0].shaders[0].part = ShaderPart { at: on.map_or(ShaderAt::End, |(at, _)| at), shapes: shapes.then_some((3, ShaderBlend::Over)), ..Default::default() };
            s.shaders[0].shaders[0].sent.shapes = 1;
            let line = |l: &str| LiveOp::Line(l.into());
            p.ops = vec![
                LiveOp::View("view".into(), 1152, 896),
                line("terrain view 128 32 1152 864 any 0 0"),
                line("fill view 150 300 170 320 30"),
                line("fill screen 0 0 128 480 9"),
                line("fill view 200 280 300 380 0"),
                // what a script draws, and the interface on the screen
                line("fill view 800 500 840 540 20"),
                LiveOp::ShowView { view: "view".into(), from: [128, 32, 1152, 864], to: [128, 32, 640, 448] },
                line("fill screen 400 300 420 320 77"),
            ];
            s.things.truncate(1);
            s.layers = vec![(Layer::Terrain, 1..2), (Layer::World, 2..3), (Layer::Interface, 3..4), (Layer::Fog, 4..5), (Layer::Interface, 5..8)];
            p
        };
        let all = [None, Some((ShaderAt::Ground, false)), Some((ShaderAt::Ground, true)), Some((ShaderAt::World, true)), Some((ShaderAt::End, false)), Some((ShaderAt::End, true))];
        let mut left = all.map(|on| {
            d.draw(&mut zoomed(on), OnGpu::default());
            let shown = d.gpu.as_ref().unwrap().read_shown();
            // the unit is at half its place in the view
            let unit = shown[((32 + (310 - 32) / 2) * 640 + 128 + (160 - 128) / 2) * 4];
            let drawn_on = matches!(on, Some((ShaderAt::World | ShaderAt::End, _)));
            assert!(unit.abs_diff(if drawn_on { 15 } else { 30 }) <= 1, "{on:?}: {unit}");
            let ground = shown[((32 + 300) * 640 + 128 + 300) * 4];
            assert!(ground.abs_diff(if on.is_some() { 25 } else { 50 }) <= 1, "{on:?}: {ground}");
            d.draw(&mut Packet { ops: vec![], scene: None, map: None, ..zoomed(on) }, OnGpu::default());
            d.r.targets["screen"].pix.clone()
        });
        assert!(left.iter().all(|l| *l == left[0]));
        assert_eq!([(144, 171), (474, 275), (410, 310), (5, 5)].map(|(x, y)| std::mem::take(&mut left[1][y * 640 + x])), [30, 20, 77, 9]);
        assert_eq!(host_window::gpu::take_failure(), None);
    }

    #[test]
    fn after_an_error_a_panel_on_the_adapter_is_as_the_rasteriser_draws_it() {
        let Some(mut d) = drawer("error") else { return };
        let Some(mut soft) = drawer("error-soft") else { return };
        soft.gpu = None;
        let line = |l: &str| LiveOp::Line(l.into());
        let frame = |more: &[&str], bad: bool| {
            let mut p = packet(&shader("btm_world(at) * 0.5"), false);
            p.ops.extend(more.iter().map(|l| line(l)));
            if bad {
                // too large for a texture
                p.ops.push(LiveOp::View("large".into(), 1 << 20, 1));
            }
            p
        };
        let same = |d: &Drawer, soft: &Drawer, names: &[&str]| names.iter().for_each(|n| assert!(d.r.targets[*n].pix == soft.r.targets[*n].pix, "{n}"));
        let both = |d: &mut Drawer, soft: &mut Drawer, more: &[&str], bad| {
            d.draw(&mut frame(more, bad), OnGpu::default());
            soft.draw(&mut frame(more, bad), OnGpu::default());
        };
        // the rasteriser's own picture under a part that is copied from the screen
        for d in [&mut d, &mut soft] {
            d.r.target_mut("late").pix.fill(9);
        }
        // no shader on the panels: they are copied before it runs
        let open = ["fill kept 0 0 640 480 3", "blit kept 0 0 300 200 kept 0 0"];
        both(&mut d, &mut soft, &open, false);
        let gpu = d.gpu.as_mut().unwrap();
        gpu.take(&mut d.r, "kept");
        gpu.take(&mut d.r, "still");
        // what is on them on the adapter alone
        for on in ["still", "kept"] {
            let fill = ["fill", on, "10", "10", "90", "90", "7"];
            gpu.draw_on(on);
            gpu.item(&mut d.r, &fill);
            soft.r.item(&fill);
        }
        gpu.draw_on("screen");
        // drawn on by what is there, drawn on after the screen got a copy, and taken in the frame of the error
        let more = ["fill kept 4 0 9 480 60", "blit kept 0 0 640 480 kept 5 0", "fill screen 0 0 640 480 6", "blit screen 0 0 100 100 still 0 0", "fill still 20 20 30 30 8", "blit late 0 0 20 20 screen 0 0"];
        both(&mut d, &mut soft, &more, true);
        assert!(d.gpu.is_none() && !d.on_gpu);
        same(&d, &soft, &["screen", "kept", "still", "late"]);
        assert_eq!(host_window::gpu::take_failure(), None);

        // the frame after goes on in software
        both(&mut d, &mut soft, &["blit kept 0 0 640 480 kept 5 0"], false);
        same(&d, &soft, &["screen", "kept", "still", "late"]);
    }

    #[test]
    fn after_an_error_a_panel_has_the_player_colours_of_the_frame() {
        let (Some(mut d), Some(mut soft)) = (drawer("error-colours"), drawer("error-colours-soft")) else { return };
        soft.gpu = None;
        let frame = |colours: [Option<[u8; 3]>; 3], bad: bool| {
            let mut p = packet(&shader("btm_world(at)"), false);
            p.player_colors[..3].copy_from_slice(&colours);
            if bad {
                p.ops.push(LiveOp::View("large".into(), 1 << 20, 1));
            }
            p
        };
        let first = [Some([0, 0, 200]), Some([10, 200, 90]), None];
        for d in [&mut d, &mut soft] {
            d.draw(&mut frame(first, false), OnGpu::default());
            for owner in 1..3 {
                d.r.pics.insert(format!("@{owner}"), Rc::new(Picture { w: 4, h: 4, pix: vec![60; 16], owners: vec![owner; 16], ..Default::default() }));
            }
            if let Some(g) = &mut d.gpu {
                g.take(&mut d.r, "still");
                g.draw_on("still");
            }
            for l in ["fill still 0 0 90 90 7", "sprite_opaque still 0 0 640 480 @1 20 20", "sprite_opaque still 0 0 640 480 @2 40 20"] {
                let l: Vec<&str> = l.split(' ').collect();
                match &mut d.gpu {
                    Some(g) => g.item(&mut d.r, &l),
                    None => d.r.item(&l),
                }
            }
            if let Some(g) = &mut d.gpu {
                g.draw_on("screen");
            }
            // the first colour changes, the second is given up and the third is new
            d.draw(&mut frame([Some([200, 0, 0]), None, Some([0, 99, 99])], true), OnGpu::default());
        }
        assert!(d.gpu.is_none());
        let of = |d: &Drawer| { let t = &d.r.targets["still"]; (t.pix.clone(), t.owners([0, 0, 90, 90])) };
        assert!(of(&d) == of(&soft) && d.colours == soft.colours);
        let t = &d.r.targets["still"];
        assert_eq!((t.get(21, 21), t.owners([21, 21, 22, 22]), t.get(41, 21), t.owners([41, 21, 42, 22])), (60, vec![1], 60, vec![0]));
        assert_eq!(host_window::gpu::take_failure(), None);
    }

    #[test]
    fn what_was_drawn_stays_when_the_files_are_read_anew() {
        let Some(mut d) = drawer("anew") else { return };
        let dark = shader("btm_world(at) * 0.5");
        let mut frame = packet(&dark, false);
        // a dialog on a copy of the world, and one the adapter alone has
        frame.ops.extend(["blit dialog 0 0 640 480 screen 0 0", "fill kept 0 0 640 480 3", "blit kept 0 0 300 200 kept 0 0"].map(|l| LiveOp::Line(l.into())));
        let maps = d.r.maps.clone();
        let left = [false, true].map(|new_files| {
            d.draw(&mut Packet { ops: frame.ops.clone(), ..packet(&dark, false) }, OnGpu::default());
            let g = d.gpu.as_mut().unwrap();
            g.take(&mut d.r, "kept");
            g.draw_on("kept");
            g.item(&mut d.r, &["fill", "kept", "10", "10", "90", "90", "7"]);
            g.draw_on("screen");
            let dir = folder("anew");
            d.draw(&mut Packet { ops: vec![], scene: None, new_files, ..packet(&dark, false) }, OnGpu::default());
            let _ = std::fs::remove_dir_all(&dir);
            assert!(!d.on_gpu && d.gpu.as_ref().is_some_and(|g| g.runs_shaders()));
            ["screen", "dialog", "kept"].map(|n| d.r.targets[n].pix.clone())
        });
        assert!(left[0] == left[1]);
        assert_eq!((left[1][0][305 * 640 + 160], left[1][2][50 * 640 + 50]), (30, 7));
        // the fresh renderer draws with the shader, also when the files change under a battle
        for new_files in [false, true] {
            d.r.maps = maps.clone();
            let dir = folder("anew");
            d.draw(&mut Packet { new_files, ..packet(&dark, false) }, OnGpu::default());
            let _ = std::fs::remove_dir_all(&dir);
            assert!(d.on_gpu && d.gpu.as_ref().unwrap().has_effects());
        }
        assert_eq!(host_window::gpu::take_failure(), None);
    }

    #[test]
    fn a_colour_given_up_as_the_files_are_read_anew_is_given_back() {
        let (Some(mut anew), Some(mut same)) = (drawer("anew-colours"), drawer("anew-colours-same")) else { return };
        for (d, new_files) in [(&mut anew, true), (&mut same, false)] {
            d.gpu = None;
            let frame = |colour, new_files| {
                let mut p = Packet { new_files, ..packet(&shader("btm_world(at)"), false) };
                p.player_colors[0] = colour;
                p
            };
            d.draw(&mut frame(Some([0, 0, 200]), false), OnGpu::default());
            d.r.pics.insert("@1".into(), Rc::new(Picture { w: 4, h: 4, pix: vec![60; 16], owners: vec![1; 16], ..Default::default() }));
            for l in ["fill still 0 0 90 90 7", "sprite_opaque still 0 0 640 480 @1 20 20"] {
                d.r.item(&l.split(' ').collect::<Vec<_>>());
            }
            assert_eq!(d.r.targets["still"].owners([21, 21, 22, 22]), vec![1]);
            // the colour is given up in the frame that reads the files anew
            let dir = folder(if new_files { "anew-colours" } else { "anew-colours-same" });
            d.draw(&mut frame(None, new_files), OnGpu::default());
            let _ = std::fs::remove_dir_all(&dir);
        }
        let of = |d: &Drawer| (d.r.targets["still"].pix.clone(), d.r.targets["still"].owners([0, 0, 90, 90]));
        assert!(of(&anew) == of(&same));
        assert!(of(&anew).1.iter().all(|&o| o == 0));
        assert!(anew.players.is_none());
    }

    #[test]
    fn what_would_not_come_out_the_same_twice_is_known() {
        let of = |lines: &[&str]| {
            let ops: Vec<_> = lines.iter().map(|l| LiveOp::Line((*l).into())).collect();
            let mut names: Vec<String> = not_drawn_twice(&ops).into_iter().map(String::from).collect();
            names.sort();
            names
        };
        assert_eq!(of(&["fill a 0 0 9 9 3", "blit screen 0 0 9 9 a 0 0", "blit b 0 0 9 9 screen 0 0"]), [""; 0]);
        assert_eq!(of(&["blit screen 0 0 9 9 a 0 0", "fill a 0 0 9 9 3"]), ["a"]);
        assert_eq!(of(&["gray a 0 0 9 9", "sprite b 0 0 x 0", "model c 0 0 x", "blit d 0 0 9 9 d 1 0", "fill e 0 0 9 9 3"]), ["a", "b", "c", "d"]);
    }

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
