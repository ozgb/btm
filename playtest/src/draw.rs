//! Draws a frame's operations with the gate host's rasteriser.
use btm_raster::formats::Picture;
use btm_raster::raster::{Renderer, Target};
use btm_raster::run::make_renderer;
#[cfg(feature = "gpu-renderer")]
use host_window::render::{Became, Frame, GpuRenderer, Kept, ModEffects, ModShader, Shows, World};
#[cfg(feature = "gpu-renderer")]
use engine_core::play::scene::{Kind, Layer, Scene};
use engine_core::play::scene::ShaderState;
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
    /// How many times as large as the frame, at least 1.
    pub scale: u32,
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
    /// A match was loaded since it drew one.
    #[cfg(feature = "gpu-renderer")]
    new_match: bool,
    /// The operations of the last frame, if mods' shaders ran in it, and the first one after them.
    #[cfg(feature = "gpu-renderer")]
    over: Option<(Vec<LiveOp>, usize)>,
    /// The player was told that a mod's shaders don't run.
    told: bool,
}

impl Drawer {
    pub fn new(game: &str) -> Option<Drawer> {
        let r = make_renderer(game)?;
        let palette = r.tab.pal.to_vec();
        Some(Drawer {
            r,
            view: None,
            palette,
            map: String::new(),
            #[cfg(feature = "gpu-renderer")]
            gpu: None,
            #[cfg(feature = "gpu-renderer")]
            on_gpu: false,
            #[cfg(feature = "gpu-renderer")]
            new_match: false,
            #[cfg(feature = "gpu-renderer")]
            over: None,
            told: false,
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
        #[cfg(feature = "gpu-renderer")]
        let kept = if self.on_gpu && !for_gpu(&p.ops) { self.without_effects() } else { None };
        self.start(p);
        #[cfg(feature = "gpu-renderer")]
        if let Some(g) = &mut self.gpu {
            match (std::mem::replace(&mut self.on_gpu, for_gpu(&p.ops)), self.on_gpu) {
                (true, true) => g.begin(&mut self.r, how.scale),
                (false, true) => g.enter(&mut self.r, &self.palette, how.scale),
                (true, false) => g.leave(&mut self.r, kept),
                (false, false) => {}
            }
            if self.on_gpu {
                set_effects(g, p.scene.as_deref(), std::mem::take(&mut self.new_match));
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
        self.r.clock += p.steps as u64;
        self.r.tick = p.tick as i32;
        self.r.scroll = (0, 0);
        self.r.cur_map = None;
        self.view = None;
    }

    fn ops(&mut self, p: &mut Packet) {
        let mut ops = std::mem::take(&mut p.ops);
        #[cfg(feature = "gpu-renderer")]
        let mut world = p.scene.as_deref().filter(|_| self.on_gpu && self.gpu.as_ref().is_some_and(|g| g.has_effects())).map(Around::new);
        for i in 0..ops.len() {
            #[cfg(feature = "gpu-renderer")]
            if let (Some(w), Some(g)) = (&mut world, &mut self.gpu) {
                w.before(g, i, p.tick);
            }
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
                    self.r.resize_screen(w, h);
                    #[cfg(feature = "gpu-renderer")]
                    if let Some(g) = self.gpu.as_mut().filter(|_| self.on_gpu) {
                        g.resize(w, h);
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
        #[cfg(feature = "gpu-renderer")]
        if let (Some(w), Some(g)) = (&mut world, &mut self.gpu) {
            w.before(g, ops.len(), p.tick);
        }
        #[cfg(feature = "gpu-renderer")]
        {
            self.over = world.and_then(|w| w.ran).map(|i| (ops, i));
        }
    }

    /// The last frame with the world as it was before the mods' shaders, where they ran: what stays when the rasteriser goes on from it.
    #[cfg(feature = "gpu-renderer")]
    fn without_effects(&mut self) -> Option<Kept> {
        let (ops, from) = self.over.take()?;
        let kept = self.gpu.as_mut()?.without_effects()?;
        for i in from..ops.len() {
            // what is drawn on other targets is there already
            if let LiveOp::Line(l) = &ops[i] {
                if l.split(' ').nth(1) == Some("screen") {
                    self.line(l, self.r.tick, &ops[i + 1..]);
                }
            }
        }
        Some(kept)
    }

    /// The rasteriser is about to read this target.
    fn reads(&mut self, _target: &str) {
        #[cfg(feature = "gpu-renderer")]
        if let Some(g) = self.gpu.as_mut().filter(|_| self.on_gpu && _target == "screen") {
            g.read_screen(&mut self.r);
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

/// Gives the renderer the mods' shaders as they are set in this frame, and the player what it says of them.
#[cfg(feature = "gpu-renderer")]
fn set_effects(g: &mut GpuRenderer, scene: Option<&Scene>, new_match: bool) {
    let mods = scene.map_or(&[][..], |s| &s.shaders).iter().map(|m| ModEffects {
        name: &m.name,
        settings: &m.settings,
        shaders: m.shaders.iter().map(|s| ModShader { name: &s.name, text: &s.text, on: s.on, data: &s.data }).collect(),
    });
    g.set_effects(&mods.collect::<Vec<_>>(), new_match);
    for m in g.messages() {
        eprintln!("btm-playtest: warning: {m}");
    }
    for (k, m) in scene.map_or(&[][..], |s| &s.shaders).iter().enumerate() {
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

/// Tells the renderer, along a frame's operations, what they show, and runs the mods' shaders where the world is done.
#[cfg(feature = "gpu-renderer")]
struct Around<'a> {
    scene: &'a Scene,
    /// The first thing and the first layer that don't end before the operation.
    thing: usize,
    layer: usize,
    /// The end of the last layer that is not the interface's.
    end: Option<usize>,
    /// The operation before which the shaders ran.
    ran: Option<usize>,
}

#[cfg(feature = "gpu-renderer")]
impl<'a> Around<'a> {
    fn new(scene: &'a Scene) -> Around<'a> {
        let end = scene.layers.iter().rfind(|(l, _)| *l != Layer::Interface).map(|(_, r)| r.end);
        Around { scene, thing: 0, layer: 0, ran: None, end: end.filter(|_| scene.view.target == "screen") }
    }

    /// The operation `i` is next.
    fn before(&mut self, g: &mut GpuRenderer, i: usize, tick: u32) {
        if self.end == Some(i) {
            (self.end, self.ran) = (None, Some(i));
            g.run_effects(&World { rect: self.scene.view.rect, camera: self.scene.view.camera, time: tick as f32 / 30.0 });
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
            // what the game draws under the fog, or that has no place of its own, gives no height
            (Some(Layer::World), Some(t)) if t.seen && !t.shadow && solid(t.kind) => Shows::Thing(t.at[1] >> 16),
            _ => Shows::Other,
        }
    }
}

#[cfg(feature = "gpu-renderer")]
fn solid(k: Kind) -> bool {
    matches!(k, Kind::Unit | Kind::Feature | Kind::Shot | Kind::Blast | Kind::Shard | Kind::Piece | Kind::Flame)
}

/// Whether the GPU renderer draws the frame: one with the battle straight on the screen. The rasteriser draws the others, as the
/// end of a game changes the palette under a picture that stays, which only its indexes can follow, and a scaled battle view is
/// drawn on a target of its own.
#[cfg(feature = "gpu-renderer")]
fn for_gpu(ops: &[LiveOp]) -> bool {
    ops.iter().any(|o| matches!(o, LiveOp::Line(l) if l.starts_with("terrain screen ")))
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
    use btm_raster::formats::Tnt;
    use engine_core::play::scene::{ModShaders, Shader, Thing, View as Place};
    use std::sync::Arc;

    /// A frame of a flat map 40 high, `with` a blast under the fog that the player doesn't see. The shader is `text`.
    fn packet(text: &Arc<Vec<u8>>, with: bool) -> Packet {
        let mut lines = vec!["fill screen 0 0 640 480 9", "terrain screen 128 32 640 448 any 0 0", "fill screen 150 300 170 320 30", "line screen 128 32 640 448 160 310 200 310 7"];
        let thing = |ops, kind, seen, at| Thing { ops, kind, shadow: false, seen, id: 1, of: None, unit: None, at: [0, at << 16, 0], from: None };
        let mut things = vec![thing(2..3, Kind::Unit, true, 90), thing(3..4, Kind::Smoke, true, 200)];
        if with {
            lines.push("fill screen 210 330 230 350 30");
            things.push(thing(4..5, Kind::Blast, false, 222));
        }
        let fog = lines.len();
        lines.extend(["fill screen 200 280 300 380 0", "fill screen 400 300 420 320 77"]);
        let layers = vec![(Layer::Terrain, 1..2), (Layer::World, 2..fog), (Layer::Fog, fog..fog + 1), (Layer::Interface, fog + 1..fog + 2)];
        let shaders = vec![ModShaders { name: "Test".into(), shaders: vec![Shader { name: "a.wgsl".into(), text: text.clone(), on: true, data: vec![], shown: Default::default() }], settings: vec![] }];
        let view = Place { target: "screen".into(), rect: [128, 32, 640, 448], camera: (0, 0) };
        Packet {
            frame: 1,
            tick: 60,
            steps: 1,
            ops: lines.into_iter().map(|l| LiveOp::Line(l.into())).collect(),
            scene: Some(Box::new(Scene { view, layers, things, shaders })),
            cursor: String::new(),
            sounds: vec![],
            map: Some("flat".into()),
        }
    }

    #[test]
    fn the_scene_says_what_has_a_height() {
        let mut p = packet(&Arc::new(vec![]), true);
        let s = p.scene.as_mut().unwrap();
        let shows = |s: &Scene| (0..7).map({ let mut a = Around::new(s); move |i| a.shows(i) }).collect::<Vec<_>>();
        use Shows::*;
        assert_eq!(shows(s), [Other, Other, Thing(90), Other, Other, Fog, Other]);
        assert_eq!(Around::new(s).end, Some(6));
        s.things[0].shadow = true;
        s.things[2].seen = true;
        assert_eq!(shows(s)[2..5], [Other, Other, Thing(222)]);
        // the same thing among the marks has none, and a view on a target of its own has no effects
        s.layers[1].0 = Layer::Marks;
        s.view.target = "view".into();
        assert_eq!((shows(s)[4], Around::new(s).end), (Other, None));
    }

    #[test]
    fn a_blast_under_the_fog_changes_no_colour_and_no_height() {
        let dir = std::env::temp_dir().join(format!("btm-playtest-draw-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("palettes")).unwrap();
        std::fs::write(dir.join("palettes/PALETTE.PAL"), (0..=255u8).flat_map(|i| [i, i / 2, i / 3, 0]).collect::<Vec<_>>()).unwrap();
        let mut d = Drawer::new(dir.to_str().unwrap()).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let Ok((adapter, device, queue)) = host_window::render::windowless() else {
            eprintln!("no graphics adapter: not checked");
            return;
        };
        if let Some(why) = GpuRenderer::refusal(&adapter) {
            eprintln!("{why}: not checked");
            return;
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

        let shader = |of: &str| Arc::new(format!("fn effect(at: vec2<f32>) -> vec3<f32> {{ return {of}; }}").into_bytes());
        let mut draw = |text: &Arc<Vec<u8>>, with| {
            d.draw(&mut packet(text, with), OnGpu { scale: 1, overlay: None });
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
        p.ops.extend(["blit panel 0 0 600 10 panel 5 0", "blit screen 500 100 520 110 panel 0 0"].map(|l| LiveOp::Line(l.into())));
        d.draw(&mut p, OnGpu { scale: 1, overlay: None });
        assert!(at(&d.gpu.as_ref().unwrap().read_shown(), 160, 305).abs_diff(15) <= 1);
        let panel = d.r.targets["panel"].pix.clone();
        d.draw(&mut Packet { ops: vec![], scene: None, ..packet(&dark, false) }, OnGpu::default());
        assert!(d.r.targets["panel"].pix == panel);
        let left = &d.r.targets["screen"].pix;
        for (x, y, want) in [(160, 305, 30u8), (300, 200, 50), (250, 340, 0), (410, 310, 77), (5, 5, 9)] {
            assert_eq!(left[y * 640 + x], want, "{x} {y}");
        }
        assert_eq!(host_window::gpu::take_failure(), None);
    }
}
