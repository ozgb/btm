//! A frame's draw operations drawn on the graphics adapter, in the place of the rasteriser (`btm_raster`).
//!
//! The screen is drawn in true colour, larger than the frame when the window is, with the models as geometry: it looks close to
//! the rasteriser's picture and is not the same. So is the target of a scaled battle view, which the screen has a hole for: the
//! window shows the view through it at the window's own resolution. So is a target that takes a copy of one of these, as a
//! panel's does of the screen under it. The operations on every other target stay the rasteriser's, and what they draw is sent
//! up when the screen takes it. An operation of the rasteriser's that reads a target drawn here gets it as the palette's nearest
//! colours.

mod atlas;
mod bytes;
mod draw;
mod effects;
mod heights;
mod looks;
mod mesh;
mod models;
mod pictures;
mod pipelines;

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use btm_raster::formats::{Picture, Tnt};
use btm_raster::raster::{Renderer, Target};

use atlas::{Atlas, Slot};
use bytes::Bytes;
use mesh::Meshes;
use pipelines::{Kind, Pipelines};

pub use effects::{At, Became, Blend, Draws, Kept, ModEffects, ModShader, World};
pub use heights::{Is, Over, Shows};
pub use looks::{Look, Paint};
pub use models::Moved;
pub use pictures::{ModPicture, Size};

const COLOUR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Of the heights of what shows.
const HEIGHT: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;
/// Of which way it faces, what it is and the gray of the fog (`faces.wgsl`).
const FACES: wgpu::TextureFormat = wgpu::TextureFormat::Rgb10a2Unorm;
/// Of the number of the unit that shows, its higher byte first, and of what lies over it. No format of one 16-bit number can be blended on
/// every adapter, which leaving a pixel as it is needs, and be exact.
const UNITS: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The bytes of a quad.
const QUAD: u64 = 128;
/// More models than this in one pass would leave the depth buffer too coarse.
const SLICES: u32 = 2048;
/// The largest side of the picture drawn.
const LARGEST: u32 = 8192;

/// A step of a pass, in the order asked for.
enum Step {
    Quads(Kind, std::ops::Range<u32>),
    Mesh(Kind, std::ops::Range<u32>, u32),
    /// The heights of this many cells of the map.
    Ground(u32),
    /// What is drawn so far is copied, for the grays to read, which are in these areas.
    Copy(Vec<[i32; 4]>),
}

struct Screen {
    depth: wgpu::TextureView,
    /// The frame being drawn or given last.
    flat: Arc<wgpu::Texture>,
    /// The ones given before. The window may still show or wait to show them: one that only this list holds is free.
    given: Vec<Arc<wgpu::Texture>>,
    behind: wgpu::Texture,
}

/// The battle view that shows through the screen, where the screen's alpha is below 1.
struct Hole {
    view: Arc<wgpu::Texture>,
    /// The part of the view that shows, in the texture's pixels.
    part: [i32; 4],
    /// Where on the screen, in the frame's pixels.
    rect: [i32; 4],
    /// The areas of it that have the view drawn into the screen.
    filled: Vec<[i32; 4]>,
}

/// The most targets that are drawn here because the screen was copied to them. At 3840 by 2160 each takes 32 MB.
const MOST_TAKEN: usize = 4;

/// What the rasteriser goes on from when the adapter reports an error for the frame that is drawn: its targets as they were before.
struct Before {
    screen: ScreenBefore,
    /// Of the texture colours in this, and the replaced player colours' as in `GpuRenderer`.
    palette: Vec<u8>,
    players: Vec<u8>,
    /// The targets that were taken then, or have been since.
    taken: HashMap<String, TakenBefore>,
}

enum ScreenBefore {
    /// Its own pixels.
    Kept(Target),
    /// The frame given last, how many times its size it is drawn, and what its overlay lies on.
    Given { frame: Frame, scale: u32, overlaid: Option<Overlaid>, altered: bool },
}

enum TakenBefore {
    /// The rasteriser's own, if it had one.
    Kept(Option<Target>),
    /// The texture, how many times the target's size it is, and whether it is altered.
    Drawn(Arc<wgpu::Texture>, u32, bool),
}

/// Where a frame has an overlay, cut to the frame, and what is under it.
#[derive(Clone)]
struct Overlaid {
    area: [i32; 4],
    under: wgpu::Texture,
}

/// A target that is drawn here and not by the rasteriser.
struct Surface {
    name: String,
    /// It was the rasteriser's until the screen, or another of these, was copied to it.
    taken: bool,
    /// The area that something was drawn in. The rest of a taken target is index 0.
    used: [i32; 4],
    /// Mods' shaders gave some of its colours, which can be near a replaced player colour and be no player's.
    altered: bool,
    /// When it was last drawn on or shown, as `GpuRenderer::uses` counts.
    last_use: u64,
    size: (u32, u32),
    scale: u32,
    screen: Screen,
    /// The screen's contents are undefined until the first pass.
    fresh: bool,
    /// The frame has its texture, with what it keeps of the frame before.
    started: bool,
    /// An area drawn over before anything reads it: nothing of the frame before is needed there.
    covered: [i32; 4],
    /// The overlay of the last frame shown.
    overlaid: Option<Overlaid>,
    /// The rasteriser's target of this name holds what is drawn.
    read_back: bool,
    hole: Option<Hole>,
    /// All of it that shows, in its texture's pixels, once that is known and if nothing but the frame reads it: no more is drawn.
    shown: Option<[i32; 4]>,
    /// What is still to be drawn on it. The lists that this names parts of are the renderer's, for all the surfaces.
    steps: Vec<Step>,
    /// The areas drawn since the last `Step::Copy`; `None` when there was none in this pass.
    since_copy: Option<Vec<[i32; 4]>>,
    /// Black quads that wait for the grays around them.
    blacks: Vec<draw::Quad>,
}

impl Surface {
    /// Something is still to be drawn on it, if only that it is blank.
    fn waits(&self) -> bool {
        !self.steps.is_empty() || !self.blacks.is_empty() || self.fresh
    }

    fn drop_steps(&mut self) {
        self.steps.clear();
        self.since_copy = None;
        self.blacks.clear();
    }

    fn new(device: &wgpu::Device, name: &str, size: (u32, u32), scale: u32) -> Surface {
        Surface {
            name: name.to_string(),
            taken: false,
            used: [0; 4],
            altered: false,
            last_use: 0,
            size,
            scale,
            screen: Screen::new(device, size, scale),
            fresh: true,
            started: true,
            covered: [0; 4],
            overlaid: None,
            read_back: false,
            hole: None,
            shown: None,
            steps: Vec::new(),
            since_copy: None,
            blacks: Vec::new(),
        }
    }
}

struct Terrain {
    map: Rc<Tnt>,
    tile_map: wgpu::TextureView,
    tiles: wgpu::TextureView,
}

pub struct GpuRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipes: Pipelines,
    /// The surface that is drawn on, and the others: the screen, the target of a scaled battle view and the taken ones.
    on: Surface,
    aside: Vec<Surface>,
    uses: u64,
    /// The surface that the steps put on another one.
    source: Option<Arc<wgpu::Texture>>,
    /// The frame shows the view.
    shows_view: bool,
    /// How many times its size the view is drawn.
    view_scale: u32,
    palette: Vec<u8>,
    /// The entry each entry is under water.
    tint: Vec<u8>,
    /// The palettes of the replaced player colours, 1024 bytes a colour: empty when none is.
    players: Vec<u8>,
    /// `players` or what it goes by changed since it was sent.
    players_changed: bool,
    before: Option<Before>,
    kept: Atlas,
    frame: Atlas,
    kept_slots: HashMap<*const Picture, (Rc<Picture>, Option<Slot>)>,
    glyphs: HashMap<(String, u8), Option<Slot>>,
    frame_slots: HashMap<*const Picture, (Rc<Picture>, Option<Slot>)>,
    /// The layers of the layered pictures.
    layers: HashMap<*const Picture, (Rc<Picture>, Vec<Rc<Picture>>)>,
    target_slots: HashMap<String, ([i32; 4], Option<Slot>)>,
    meshes: Meshes,
    mesh_buffers: Option<(wgpu::Buffer, wgpu::Buffer)>,
    no_terrain: wgpu::TextureView,
    terrain: Option<Terrain>,
    quads: Bytes,
    pieces: Bytes,
    items: Bytes,
    lights: Bytes,
    slices: u32,
    /// Whether an item's picture kept by its key has a depth plane, as the rasteriser's `kept` says.
    has_depth: HashMap<String, bool>,
    /// The index nearest to a colour, and the owner of the palette that is of. Per colour, and whether it is of an altered surface.
    nearest: HashMap<([u8; 3], bool), (u8, u8)>,
    buffers: Vec<(wgpu::Buffer, wgpu::BufferUsages)>,
    /// What the buffers hold that are nearly always sent again as they are: the globals, the rectangles and the textures.
    sent: [Bytes; 3],
    /// The mods' shaders, when the player has them on.
    effects: Option<Box<effects::Effects>>,
    /// Made when a mod's shader first reads the heights or what comes with them.
    heights: Option<heights::Heights>,
    /// What this frame's shaders read of the world beside its picture.
    reads: heights::Reads,
    /// The target that the world is drawn on, and that the shaders run on.
    world_on: String,
    shows: Shows,
    /// The numbers of the units that the next operation shows (`GpuRenderer::units`).
    units: Vec<u16>,
    /// How the next operation is drawn.
    looks: looks::Looks,
    /// How far what is drawn goes from its place, all of it, and what of that where it is cut doesn't go (`move_by`).
    by: [f32; 2],
    own_by: [f32; 2],
    posed: Vec<Option<Moved>>,
    placing: mesh::Placing,
    /// The light on the structures drawn, by their items' keys.
    lit: HashMap<String, models::Lit>,
}

fn texture(device: &wgpu::Device, label: &str, (w, h): (u32, u32), format: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// A pass's target.
fn onto(view: &wgpu::TextureView, load: wgpu::LoadOp<wgpu::Color>) -> Option<wgpu::RenderPassColorAttachment<'_>> {
    Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })
}

impl Screen {
    fn frame(device: &wgpu::Device, size: (u32, u32)) -> Arc<wgpu::Texture> {
        use wgpu::TextureUsages as U;
        Arc::new(texture(device, "frame", size, COLOUR, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING | U::COPY_SRC | U::COPY_DST))
    }

    /// Takes a free frame for the next, and gives the one before it.
    fn next(&mut self, device: &wgpu::Device) -> Arc<wgpu::Texture> {
        let free = self.given.iter().position(|t| Arc::strong_count(t) == 1).map(|i| self.given.swap_remove(i));
        let next = free.unwrap_or_else(|| Screen::frame(device, (self.flat.width(), self.flat.height())));
        let old = std::mem::replace(&mut self.flat, next);
        self.given.push(old.clone());
        old
    }

    fn new(device: &wgpu::Device, (w, h): (u32, u32), scale: u32) -> Screen {
        use wgpu::TextureUsages as U;
        let size = (w * scale, h * scale);
        Screen {
            depth: texture(device, "depth", size, DEPTH, U::RENDER_ATTACHMENT).create_view(&Default::default()),
            flat: Screen::frame(device, size),
            given: Vec::new(),
            behind: texture(device, "behind", size, COLOUR, U::TEXTURE_BINDING | U::COPY_SRC | U::COPY_DST),
        }
    }
}

impl GpuRenderer {
    /// Why this adapter cannot draw the frames, if it cannot.
    pub fn refusal(adapter: &wgpu::Adapter) -> Option<String> {
        use wgpu::DownlevelFlags as Has;
        let need = Has::VERTEX_STORAGE | Has::LINEAR_INTERPOLATION | Has::ARBITRARY_BINDING_VIEW_DIMENSIONS;
        let missing = need - adapter.get_downlevel_capabilities().flags;
        (!missing.is_empty()).then(|| format!("the graphics adapter {} lacks {missing:?}", adapter.get_info().name))
    }

    /// Takes the device of the window that shows the frames, so that it can sample what is drawn.
    pub fn new(device: wgpu::Device, queue: wgpu::Queue, palette: &[u8]) -> GpuRenderer {
        let size = (640, 480);
        let no_terrain = texture(&device, "no terrain", (32, 32), wgpu::TextureFormat::R16Uint, wgpu::TextureUsages::TEXTURE_BINDING);
        GpuRenderer {
            pipes: Pipelines::new(&device),
            on: Surface::new(&device, "screen", size, 1),
            aside: Vec::new(),
            uses: 0,
            source: None,
            shows_view: false,
            view_scale: 1,
            kept: Atlas::new(&device, "kept pictures", 16),
            frame: Atlas::new(&device, "frame pictures", 8),
            no_terrain: no_terrain.create_view(&Default::default()),
            device,
            queue,
            palette: palette.to_vec(),
            tint: (0..=255).collect(),
            players: Vec::new(),
            players_changed: false,
            before: None,
            kept_slots: HashMap::new(),
            glyphs: HashMap::new(),
            frame_slots: HashMap::new(),
            layers: HashMap::new(),
            target_slots: HashMap::new(),
            meshes: Meshes::default(),
            mesh_buffers: None,
            terrain: None,
            quads: Bytes::default(),
            pieces: Bytes::default(),
            items: Bytes::default(),
            lights: Bytes::default(),
            slices: 0,
            has_depth: HashMap::new(),
            nearest: HashMap::new(),
            buffers: Vec::new(),
            effects: None,
            heights: None,
            reads: heights::Reads::default(),
            world_on: "screen".to_string(),
            shows: Shows::Other,
            units: Vec::new(),
            looks: Default::default(),
            by: [0.0; 2],
            own_by: [0.0; 2],
            posed: Vec::new(),
            placing: Default::default(),
            lit: HashMap::new(),
            sent: Default::default(),
        }
    }

    /// The largest scale up to this one that the adapter's textures can hold a surface of that size at.
    fn scale_for(&self, size: (u32, u32), scale: u32) -> u32 {
        let most = LARGEST.min(self.device.limits().max_texture_dimension_2d) / size.0.max(size.1);
        scale.clamp(1, most.max(1))
    }

    /// Whether this target is drawn here.
    pub fn holds(&self, name: &str) -> bool {
        self.on.name == name || self.aside.iter().any(|s| s.name == name)
    }

    /// Whether this target is drawn here in each frame anew: the screen, or a scaled view. The taken ones keep what is on them.
    pub fn is_shown(&self, name: &str) -> bool {
        [&self.on].into_iter().chain(&self.aside).any(|s| s.name == name && !s.taken)
    }

    /// What is drawn from here on goes on this target, one that `holds` is true of.
    pub fn draw_on(&mut self, name: &str) {
        if self.on.name == name {
            return;
        }
        if let Some(i) = self.aside.iter().position(|s| s.name == name) {
            // What is on the screen and on a view so far can wait: they are drawn on by turns, and neither shows what is still to be
            // drawn on the other. A copy of a surface is made before anything else is drawn on that.
            if self.source.is_some() || self.on.taken || self.aside[i].taken {
                self.flush();
            }
            std::mem::swap(&mut self.on, &mut self.aside[i]);
            self.uses += 1;
            self.on.last_use = self.uses;
        }
    }

    /// A target of the rasteriser's is drawn here from here on, with what is on it, as what comes next on it is a copy of a surface.
    /// To give the rasteriser that copy would wait for the adapter.
    pub fn take(&mut self, r: &mut Renderer, name: &str) {
        let (w, h) = r.targets.get(name).map_or(r.frame, |t| (t.w, t.h));
        // a larger one can't be sent with what is on it
        let most = self.device.limits().max_texture_dimension_2d.min(atlas::PAGE) as i32;
        if self.holds(name) || w < 1 || h < 1 || w > most || h > most {
            return;
        }
        if let Some(b) = &mut self.before {
            b.taken.entry(name.to_string()).or_insert_with(|| TakenBefore::Kept(r.targets.get(name).cloned()));
        }
        let was = self.on.name.clone();
        self.draw_on("screen");
        while self.aside.iter().filter(|s| s.taken).count() >= MOST_TAKEN {
            let Some(oldest) = self.aside.iter().filter(|s| s.taken).min_by_key(|s| s.last_use).map(|s| s.name.clone()) else { break };
            self.give_back(r, &oldest);
        }
        let size = (w as u32, h as u32);
        let scale = self.scale_for(size, self.on.scale);
        let mut s = Surface { taken: true, read_back: true, ..Surface::new(&self.device, name, (1, 1), 1) };
        (s.size, s.scale) = (size, scale);
        let own = &self.on.screen;
        s.screen = if (own.flat.width(), own.flat.height()) == (size.0 * scale, size.1 * scale) {
            // neither holds anything from one pass on the screen to the next, once its frame is started
            Screen { depth: own.depth.clone(), flat: Screen::frame(&self.device, (size.0 * scale, size.1 * scale)), given: Vec::new(), behind: own.behind.clone() }
        } else {
            Screen::new(&self.device, size, scale)
        };
        self.aside.push(s);
        self.draw_on(name);
        if let Some(a) = r.targets.get(name).and_then(drawn_part) {
            self.target_slots.remove(name);
            self.blit(r, a, name, 0, 0);
            if self.make_room() {
                // the rasteriser's target still has what found no room
                self.on.read_back = true;
                self.blit(r, a, name, 0, 0);
            }
            self.target_slots.remove(name);
        }
        self.draw_on(&was);
    }

    /// The rasteriser draws a taken target from here on, on what is on it.
    fn give_back(&mut self, r: &mut Renderer, name: &str) {
        let was = if self.on.name == name { "screen".to_string() } else { self.on.name.clone() };
        self.read(r, name);
        self.draw_on(&was);
        self.aside.retain(|s| s.name != name);
    }

    /// The rasteriser draws every taken target from here on.
    pub fn give_all_back(&mut self, r: &mut Renderer) {
        let taken: Vec<String> = self.aside.iter().chain([&self.on]).filter(|s| s.taken).map(|s| s.name.clone()).collect();
        for name in taken {
            self.give_back(r, &name);
        }
    }

    /// The target of a scaled battle view, of this size, is drawn on from here on.
    pub fn view(&mut self, name: &str, w: i32, h: i32) {
        self.draw_on("screen");
        let size = (w.max(1) as u32, h.max(1) as u32);
        let scale = self.scale_for(size, self.view_scale);
        if !self.aside.iter().any(|s| !s.taken && (s.name.as_str(), s.size, s.scale) == (name, size, scale)) {
            self.aside.retain(|s| s.taken && s.name != name);
            self.aside.push(Surface::new(&self.device, name, size, scale));
        }
        self.draw_on(name);
    }

    /// The rect `to` of the screen shows the rect `from` of the view, and the screen is drawn on from here on.
    pub fn show_view(&mut self, name: &str, from: [i32; 4], to: [i32; 4]) {
        self.show_view_by(name, from, to, [0.0; 2], false);
    }

    /// `show_view` of what is this much further to the right and down than `from`. `alone`: nothing after it in the frame reads the view,
    /// so that what doesn't show of it need not be drawn.
    pub fn show_view_by(&mut self, name: &str, from: [i32; 4], to: [i32; 4], by: [f32; 2], alone: bool) {
        if !self.holds(name) {
            return;
        }
        self.move_by([0.0; 2], [0.0; 2]);
        self.draw_on(name);
        let inside = |a: [i32; 4], (w, h): (u32, u32)| a[0] >= 0 && a[1] >= 0 && a[2] <= w as i32 && a[3] <= h as i32 && a[0] < a[2] && a[1] < a[3];
        let (part, fits) = (self.part_of(from, by), inside(from, self.on.size));
        let alone = alone && fits && !self.has_effects();
        self.on.shown = alone.then_some(part);
        let altered = self.on.altered;
        self.draw_on("screen");
        let fits = fits && inside(to, self.on.size);
        if fits && self.on.hole.as_ref().is_none_or(|h| h.filled.is_empty()) {
            if !self.on.started && self.on.since_copy.is_none() {
                // nothing read what the frame before has there
                self.on.covered = to;
            }
            // with the view, so that the screen too is drawn on once in most frames
            self.punch(to);
        }
        self.flush();
        // A drawing on it after this goes on another texture. Set once it is aside: leaving a surface that is not started copies it.
        let Some(s) = self.aside.iter_mut().find(|s| s.name == name) else { return };
        (s.started, s.shown) = (false, None);
        let view = s.screen.flat.clone();
        if !fits {
            return;
        }
        self.on.altered |= altered;
        let punched = self.on.hole.as_ref().is_none_or(|h| h.filled.is_empty());
        self.on.hole = Some(Hole { view, part, rect: to, filled: Vec::new() });
        self.shows_view = true;
        if !punched {
            self.punch(to);
        }
    }

    /// The part of the surface's texture that `from` is, moved by `by` where there is room for that.
    fn part_of(&self, from: [i32; 4], by: [f32; 2]) -> [i32; 4] {
        let s = self.on.scale as i32;
        let part = from.map(|v| v.saturating_mul(s));
        let all = [self.on.size.0 as i32 * s, self.on.size.1 as i32 * s];
        let by = [0, 1].map(|k| ((by[k] * s as f32).round() as i32).min(all[k] - part[k + 2]).max(-part[k]));
        [part[0] + by[0], part[1] + by[1], part[2] + by[0], part[3] + by[1]]
    }

    /// The battle view of the frame given last is drawn on again from here on, for another picture of it; the screen stays as it is. False
    /// when that frame has no view.
    pub fn view_again(&mut self, name: &str) -> bool {
        if self.on.name != "screen" || !self.on.steps.is_empty() || !self.on.blacks.is_empty() || !self.on.hole.as_ref().is_some_and(|h| h.filled.is_empty()) {
            return false;
        }
        let Some(i) = self.aside.iter().position(|s| s.name == name && !s.taken) else { return false };
        // not `draw_on`, which would give the screen another texture
        std::mem::swap(&mut self.on, &mut self.aside[i]);
        true
    }

    /// Ends what `view_again` began: that frame with the view as it is drawn now, and the part of it that shows.
    pub fn finish_view(&mut self, from: [i32; 4], by: [f32; 2]) -> Frame {
        self.move_by([0.0; 2], [0.0; 2]);
        self.on.shown = (!self.has_effects()).then(|| self.part_of(from, by));
        self.flush();
        self.on.shown = None;
        if let Some(fx) = &self.effects {
            fx.end_frame();
        }
        let (view, part) = (self.on.screen.flat.clone(), self.part_of(from, by));
        self.on.started = false;
        if let Some(i) = self.aside.iter().position(|s| s.name == "screen") {
            std::mem::swap(&mut self.on, &mut self.aside[i]);
        }
        if let Some(h) = &mut self.on.hole {
            (h.view, h.part) = (view, part);
        }
        self.given()
    }

    /// Lets the adapter say what it has finished; or waits for all that it was given.
    pub fn poll(&self, wait: bool) {
        let _ = self.device.poll(if wait { wgpu::PollType::wait_indefinitely() } else { wgpu::PollType::Poll });
    }

    /// Something that waits, on any thread and no longer than it is told, until the adapter has finished what it was given so far, and gives
    /// the time at which it had.
    pub fn until_done(&self) -> impl FnOnce(std::time::Duration) -> std::time::Instant + Send + 'static {
        use std::time::{Duration, Instant};
        let done = Arc::new(std::sync::OnceLock::new());
        let (device, at) = (self.device.clone(), done.clone());
        self.queue.on_submitted_work_done(move || {
            let _ = at.set(Instant::now());
        });
        move |most| {
            let from = Instant::now();
            loop {
                let _ = device.poll(wgpu::PollType::Poll);
                match done.get() {
                    Some(at) => return *at,
                    None if from.elapsed() > most => return Instant::now(),
                    None => std::thread::sleep(Duration::from_micros(300)),
                }
            }
        }
    }

    /// How many times its size the surface of this name is.
    pub fn scale_of(&self, name: &str) -> u32 {
        [&self.on].into_iter().chain(&self.aside).find(|s| s.name == name).map_or(1, |s| s.scale)
    }

    /// Starts a frame, drawn `scale` times its size where the adapter's textures can be that large, and its battle view, when it is
    /// scaled, `view_scale` times its own.
    pub fn begin(&mut self, r: &mut Renderer, scale: u32, view_scale: u32) {
        self.make_ready(r, scale, view_scale);
    }

    /// Holds on to the frame given last and the taken targets, for `fall_back`: the renderer is still in use, so they had no error.
    /// Called before each frame after one drawn here. A taken target is drawn on in place, so one that `by_what_is_there` is true of,
    /// which would not come out the same if the frame were drawn on it twice, is copied. When the adapter can't, that error is given,
    /// and nothing is to be drawn before `fall_back`.
    pub fn keep_given(&mut self, by_what_is_there: impl Fn(&str) -> bool) -> Result<(), String> {
        self.draw_on("screen");
        let (mut taken, mut failed) = (HashMap::new(), None);
        for s in self.aside.iter().filter(|s| s.taken) {
            let mut kept = s.screen.flat.clone();
            if by_what_is_there(&s.name) {
                let (copy, error) = crate::gpu::own_errors(|| {
                    let copy = Screen::frame(&self.device, (kept.width(), kept.height()));
                    let mut enc = self.device.create_command_encoder(&Default::default());
                    enc.copy_texture_to_texture(kept.as_image_copy(), copy.as_image_copy(), kept.size());
                    self.queue.submit([enc.finish()]);
                    copy
                });
                match error {
                    None => kept = copy,
                    why => failed = failed.or(why),
                }
            }
            taken.insert(s.name.clone(), TakenBefore::Drawn(kept, s.scale, s.altered));
        }
        let screen = ScreenBefore::Given { frame: self.given(), scale: self.on.scale, overlaid: self.on.overlaid.clone(), altered: self.on.altered };
        self.before = Some(Before { screen, palette: self.palette.clone(), players: self.players.clone(), taken });
        failed.map_or(Ok(()), Err)
    }

    fn given(&self) -> Frame {
        let area = |a: [i32; 4]| (a[0] as u32, a[1] as u32, (a[2] - a[0]) as u32, (a[3] - a[1]) as u32);
        let view = self.on.hole.as_ref().map(|h| crate::gpu::FrameView { texture: h.view.clone(), part: area(h.part), rect: area(h.rect) });
        Frame { texture: self.on.screen.flat.clone(), view }
    }

    fn make_ready(&mut self, r: &mut Renderer, scale: u32, view_scale: u32) {
        self.draw_on("screen");
        self.shows_view = false;
        self.view_scale = view_scale;
        if self.tint != r.tab.tint {
            self.tint.clone_from(&r.tab.tint);
            self.players_changed = true;
        }
        self.frame.clear();
        self.frame_slots.clear();
        self.target_slots.clear();
        if self.kept.full {
            self.clear_kept();
        }
        let scale = self.scale_for(self.on.size, scale);
        if scale != self.on.scale {
            self.read_screen(r);
            self.on.scale = scale;
            self.on.screen = Screen::new(&self.device, self.on.size, scale);
            self.on.fresh = true;
            self.on.overlaid = None;
            self.put_screen_back(r);
        }
        self.meshes.animate(r);
        self.meshes.replace(r, &mut |p| self.kept.add(&self.device, &self.queue, p));
    }

    /// The palettes of the replaced player colours from here on, `btm_raster::raster::player_palette`'s for each of the ten colours,
    /// or nothing when none is replaced.
    pub fn set_players(&mut self, palettes: &[u8]) {
        if palettes != self.players {
            self.players = palettes.to_vec();
            self.players_changed = true;
            self.nearest.clear();
        }
    }

    /// A renderer on the same adapter that has kept nothing of the game's files or of the mods' shaders, which it runs if this one does.
    pub fn anew(&self, palette: &[u8]) -> GpuRenderer {
        let mut g = GpuRenderer::new(self.device.clone(), self.queue.clone(), palette);
        if self.runs_shaders() {
            g.allow_shaders();
        }
        g
    }

    fn clear_kept(&mut self) {
        self.kept.clear();
        self.kept_slots.clear();
        self.glyphs.clear();
        self.meshes = Meshes::default();
    }

    /// Whether an atlas was full, and has room now.
    fn make_room(&mut self) -> bool {
        if !self.kept.full && !self.frame.full {
            return false;
        }
        self.flush();
        if self.kept.full {
            self.clear_kept();
        }
        if self.frame.full {
            self.frame.clear();
            self.frame_slots.clear();
            self.target_slots.clear();
        }
        true
    }

    /// The first frame after ones the rasteriser drew, on what it left on its screen.
    pub fn enter(&mut self, r: &mut Renderer, palette: &[u8], scale: u32, view_scale: u32) {
        self.before = r.targets.get("screen").map(|t| Before { screen: ScreenBefore::Kept(t.clone()), palette: Vec::new(), players: Vec::new(), taken: HashMap::new() });
        self.resize(r.frame.0, r.frame.1);
        self.palette = palette.to_vec();
        self.nearest.clear();
        self.has_depth.clear();
        self.on.read_back = true;
        self.make_ready(r, scale, view_scale);
        self.put_screen_back(r);
    }

    /// The rasteriser draws from here on, on what is drawn so far; where mods' shaders ran in the last frame, on what is `kept` of
    /// it outside the world.
    pub fn leave(&mut self, r: &mut Renderer, kept: Option<Kept>) {
        self.draw_on("screen");
        if let Some(Kept { mut shown, rect }) = kept {
            self.flush();
            let now = self.read_shown();
            // a scaled view shows the world in another place
            let rect = self.on.hole.as_ref().map_or(rect, |h| h.rect);
            let [x0, y0, x1, y1] = rect.map(|v| v as usize * self.on.scale as usize);
            let across = self.on.screen.flat.width() as usize;
            for y in y0..y1 {
                let row = 4 * (y * across + x0)..4 * (y * across + x1);
                shown[row.clone()].copy_from_slice(&now[row]);
            }
            let all = [0, 0, self.on.size.0 as i32, self.on.size.1 as i32];
            self.give_area(r, &shown, all, all);
            self.on.read_back = true;
        } else {
            self.read_screen(r);
        }
        self.give_all_back(r);
        // the models' pictures are of before this one drew them
        r.kept.clear();
    }

    /// The adapter reported an error for the frame begun last: the rasteriser's screen and the taken targets are as they were before
    /// that frame, to draw it again. False when one cannot be read, which leaves it blank.
    pub fn fall_back(self, r: &mut Renderer) -> bool {
        // the models' pictures are of before this one drew them
        r.kept.clear();
        let GpuRenderer { device, queue, before, .. } = self;
        let Some(Before { screen, palette, players, taken }) = before else { return false };
        let mut whole = true;
        let mut read = |frame: &Frame, scale, overlaid, altered| {
            let index = |c| nearest_index(&palette, &players, c, altered);
            let (t, error) = crate::gpu::own_errors(|| given_indexes(&device, &queue, frame, scale, overlaid, index));
            if error.is_none() {
                return t;
            }
            whole = false;
            Target::new(t.w, t.h)
        };
        for (name, t) in taken {
            let t = match t {
                TakenBefore::Kept(None) => {
                    r.targets.remove(&name);
                    continue;
                }
                TakenBefore::Kept(Some(t)) => t,
                TakenBefore::Drawn(texture, scale, altered) => {
                    let ext = r.targets.get(&name).and_then(|t| t.ext);
                    Target { ext, ..read(&Frame { texture, view: None }, scale, None, altered) }
                }
            };
            r.targets.insert(name, t);
        }
        let screen = match screen {
            ScreenBefore::Kept(t) => t,
            ScreenBefore::Given { frame, scale, overlaid, altered } => read(&frame, scale, overlaid, altered),
        };
        r.targets.insert("screen".to_string(), screen);
        whole
    }

    /// The screen takes another size and is blank.
    pub fn resize(&mut self, w: i32, h: i32) {
        self.draw_on("screen");
        let size = (w.max(1) as u32, h.max(1) as u32);
        self.on.drop_steps();
        if size != self.on.size {
            self.on.size = size;
            self.on.scale = self.scale_for(size, self.on.scale);
            self.on.screen = Screen::new(&self.device, size, self.on.scale);
        }
        self.on.fresh = true;
        self.on.covered = [0; 4];
        self.on.overlaid = None;
        self.on.read_back = false;
        self.on.hole = None;
    }

    pub fn size(&self) -> (u32, u32) {
        self.on.size
    }

    /// The colours of the indexes change, those of the screen's too, and with them the palettes of the replaced player colours.
    pub fn set_palette(&mut self, r: &mut Renderer, palette: &[u8], players: &[u8]) {
        if palette == self.palette || palette.len() < 1024 {
            return;
        }
        self.give_all_back(r);
        let was = self.on.name.clone();
        self.draw_on("screen");
        if self.aside.iter().any(Surface::waits) {
            // in the colours of before
            self.flush();
        }
        self.recolour(r, palette, players);
        self.draw_on(&was);
    }

    fn recolour(&mut self, r: &mut Renderer, palette: &[u8], players: &[u8]) {
        let blank = self.on.fresh && self.on.steps.is_empty();
        if !blank {
            self.read_screen(r);
        }
        self.palette = palette.to_vec();
        self.nearest.clear();
        self.set_players(players);
        if !blank {
            self.put_screen_back(r);
        }
    }

    /// Draws the rasteriser's screen over the whole of this one.
    fn put_screen_back(&mut self, r: &mut Renderer) {
        let all = [0, 0, self.on.size.0 as i32, self.on.size.1 as i32];
        let name = self.on.name.clone();
        self.target_slots.remove(&name);
        self.blit(r, all, &name, 0, 0);
        self.target_slots.remove(&name);
        self.on.read_back = true;
        self.on.hole = None;
    }

    fn drop_steps(&mut self) {
        self.source = None;
        [&mut self.on].into_iter().chain(&mut self.aside).for_each(Surface::drop_steps);
        self.quads.clear();
        self.pieces.clear();
        self.items.clear();
        self.lights.clear();
        self.slices = 0;
    }

    /// What `finish` gave last, 4 bytes a pixel, with the view in its place at the screen's resolution.
    pub fn read_shown(&self) -> Vec<u8> {
        let mut rgba = read_texture(&self.device, &self.queue, &self.on.screen.flat);
        let Some(h) = &self.on.hole else { return rgba };
        let view = read_texture(&self.device, &self.queue, &h.view);
        let s = self.on.scale as i32;
        let [l, t, right, b] = h.rect.map(|v| v * s);
        // the middle of each pixel, as the module maps the pointer
        let nearest = |i: i32, of: i32, n: i32| ((i as i64 * 2 + 1) * of as i64 / (2 * n as i64)) as i32;
        for y in t..b {
            let from_y = h.part[1] + nearest(y - t, h.part[3] - h.part[1], b - t);
            for x in l..right {
                let at = (y as usize * self.on.screen.flat.width() as usize + x as usize) * 4;
                let through = 255 - rgba[at + 3] as u32;
                if through != 0 {
                    let from_x = h.part[0] + nearest(x - l, h.part[2] - h.part[0], right - l);
                    let from = (from_y as usize * h.view.width() as usize + from_x as usize) * 4;
                    for k in 0..3 {
                        rgba[at + k] = (rgba[at + k] as u32 + (view[from + k] as u32 * through + 127) / 255).min(255) as u8;
                    }
                    rgba[at + 3] = 255;
                }
            }
        }
        rgba
    }

    /// Ends the frame: the picture to show, with `overlay` (its place, its size and its indexes) on it alone.
    pub fn finish(&mut self, overlay: Option<([i32; 2], Rc<Picture>)>) -> Frame {
        self.draw_on("screen");
        if !self.shows_view && self.on.hole.is_some() {
            self.fill_hole([0, 0, self.on.size.0 as i32, self.on.size.1 as i32]);
        }
        self.flush();
        if let Some(fx) = &self.effects {
            fx.end_frame();
        }
        if !self.shows_view {
            self.on.hole = None;
        }
        if let Some(([x, y], p)) = overlay {
            if let Some(slot) = self.frame_slot(&p) {
                let mut enc = self.device.create_command_encoder(&Default::default());
                let area = draw::cut([x, y, x + p.w, y + p.h], [0, 0, self.on.size.0 as i32, self.on.size.1 as i32]);
                if area[0] < area[2] && area[1] < area[3] {
                    let usage = wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST;
                    let size = ((area[2] - area[0]) as u32 * self.on.scale, (area[3] - area[1]) as u32 * self.on.scale);
                    let under = texture(&self.device, "under the overlay", size, COLOUR, usage);
                    enc.copy_texture_to_texture(self.corner(&self.on.screen.flat, area), under.as_image_copy(), under.size());
                    self.on.overlaid = Some(Overlaid { area, under });
                }
                self.put_picture(slot, true, true, [x, y, x + p.w, y + p.h], [x, y, x + p.w, y + p.h], [1.0, 1.0, 0.0, 0.0]);
                let steps = std::mem::take(&mut self.on.steps);
                self.send();
                let group = self.group();
                let target = self.on.screen.flat.create_view(&Default::default());
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("overlay"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &target,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                    })],
                    ..Default::default()
                });
                pass.set_pipeline(&self.pipes.overlay);
                pass.set_bind_group(0, &group, &[]);
                pass.set_vertex_buffer(0, self.buffers[0].0.slice(..));
                for s in &steps {
                    if let Step::Quads(_, n) = s {
                        pass.draw(0..6, n.clone());
                    }
                }
                drop(pass);
                self.queue.submit([enc.finish()]);
                self.drop_steps();
            }
        }
        self.on.started = false;
        self.given()
    }

    /// Where an area of the frame begins on a texture of it.
    fn corner<'a>(&self, texture: &'a wgpu::Texture, a: [i32; 4]) -> wgpu::TexelCopyTextureInfo<'a> {
        wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x: a[0] as u32 * self.on.scale, y: a[1] as u32 * self.on.scale, z: 0 }, ..texture.as_image_copy() }
    }

    /// Copies an area of the frame, which is cut to it.
    fn copy(&self, enc: &mut wgpu::CommandEncoder, from: &wgpu::Texture, to: &wgpu::Texture, a: [i32; 4]) {
        let [x0, y0, x1, y1] = draw::cut(a, [0, 0, self.on.size.0 as i32, self.on.size.1 as i32]).map(|c| c as u32 * self.on.scale);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let part = |texture| wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d { x: x0, y: y0, z: 0 }, aspect: wgpu::TextureAspect::All };
        enc.copy_texture_to_texture(part(from), part(to), wgpu::Extent3d { width: x1 - x0, height: y1 - y0, depth_or_array_layers: 1 });
    }

    /// Gives the frame its texture, with what it keeps of the frame before.
    fn start(&mut self, enc: &mut wgpu::CommandEncoder) {
        if self.on.started {
            return;
        }
        self.on.started = true;
        let old = self.on.screen.next(&self.device);
        let (covered, over) = (std::mem::take(&mut self.on.covered), self.on.overlaid.take());
        let whole = covered.map(|v| v.saturating_mul(self.on.scale as i32));
        if self.on.fresh || self.on.shown.is_some_and(|a| draw::cut(a, whole) == a) {
            return;
        }
        let [l, t, r, b] = covered;
        let (w, h) = (self.on.size.0 as i32, self.on.size.1 as i32);
        let new = &self.on.screen.flat;
        for a in [[0, 0, w, t], [0, b, w, h], [0, t, l, b], [r, t, w, b]] {
            self.copy(enc, &old, new, a);
        }
        if let Some(o) = over {
            enc.copy_texture_to_texture(o.under.as_image_copy(), self.corner(new, o.area), o.under.size());
        }
    }

    /// Copies the parts of the frame these areas are in.
    fn copy_behind(&self, enc: &mut wgpu::CommandEncoder, areas: &[[i32; 4]]) {
        const PART: i32 = 128;
        let (w, h) = (self.on.size.0.div_ceil(PART as u32) as i32, self.on.size.1.div_ceil(PART as u32) as i32);
        let mut parts = vec![false; (w * h) as usize];
        for &[x0, y0, x1, y1] in areas {
            for y in y0 / PART..=(y1 - 1) / PART {
                for x in x0 / PART..=(x1 - 1) / PART {
                    parts[(y * w + x) as usize] = true;
                }
            }
        }
        // no more of it than shows, in the surface's own pixels
        let s = self.on.scale as i32;
        let shown = self.on.shown.map_or([0, 0, i32::MAX, i32::MAX], |[l, t, r, b]| [l / s, t / s, (r + s - 1) / s, (b + s - 1) / s]);
        for (y, row) in parts.chunks(w as usize).enumerate() {
            let (y, mut x) = (y as i32 * PART, 0);
            for run in row.chunk_by(|a, b| a == b) {
                let end = x + run.len() as i32 * PART;
                if run[0] {
                    self.copy(enc, &self.on.screen.flat, &self.on.screen.behind, draw::cut([x, y, end, y + PART], shown));
                }
                x = end;
            }
        }
    }

    /// Sends a buffer's bytes, in a larger buffer when they do not fit.
    fn fill(device: &wgpu::Device, queue: &wgpu::Queue, slot: &mut (wgpu::Buffer, wgpu::BufferUsages), bytes: &[u8]) {
        if slot.0.size() < bytes.len() as u64 {
            slot.0 = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frame data"),
                size: (bytes.len() as u64).next_power_of_two(),
                usage: slot.1 | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if !bytes.is_empty() {
            queue.write_buffer(&slot.0, 0, bytes);
        }
    }

    /// Sends the lists.
    fn send(&mut self) {
        use wgpu::BufferUsages as U;
        if self.buffers.is_empty() {
            for usage in [U::VERTEX, U::UNIFORM, U::STORAGE, U::STORAGE, U::STORAGE, U::STORAGE, U::STORAGE, U::STORAGE] {
                let b = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("frame data"),
                    size: 8192,
                    usage: usage | U::COPY_DST,
                    mapped_at_creation: false,
                });
                self.buffers.push((b, usage));
            }
        }
        let mut texrefs = Bytes::default();
        for t in &self.meshes.texrefs {
            texrefs.u32s(t);
        }
        for (i, bytes) in [(0, &self.quads), (2, &self.pieces), (3, &self.items), (6, &self.lights)] {
            Self::fill(&self.device, &self.queue, &mut self.buffers[i], &bytes.0);
        }
        // these are nearly always as they were
        for (i, bytes, sent) in [(4, &self.meshes.rects, 1), (5, &texrefs, 2)] {
            if self.sent[sent].0 != bytes.0 {
                self.sent[sent].0.clone_from(&bytes.0);
                Self::fill(&self.device, &self.queue, &mut self.buffers[i], &bytes.0);
            }
        }
        if std::mem::take(&mut self.players_changed) {
            let mut players = Bytes::default();
            for of in self.players.as_chunks::<1024>().0 {
                let of = of.as_chunks::<4>().0;
                for c in of.iter().chain(self.tint.iter().map(|&i| &of[i as usize])) {
                    players.f32s(&[c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0]);
                }
            }
            Self::fill(&self.device, &self.queue, &mut self.buffers[7], &players.0);
        }
        if self.meshes.changed {
            let make = |usage, b: &Bytes| {
                let mut slot = (self.device.create_buffer(&wgpu::BufferDescriptor { label: Some("models"), size: 16, usage: usage | U::COPY_DST, mapped_at_creation: false }), usage);
                Self::fill(&self.device, &self.queue, &mut slot, &b.0);
                slot.0
            };
            self.mesh_buffers = Some((make(U::VERTEX, &self.meshes.vertices), make(U::INDEX, &self.meshes.indices)));
            self.meshes.changed = false;
        }
    }

    /// Sends what the shaders are to know of the surface that is drawn on, and gives the group that binds this and the lists.
    fn group(&mut self) -> wgpu::BindGroup {
        let mut globals = Bytes::default();
        globals.f32s(&[self.on.size.0 as f32, self.on.size.1 as f32, self.on.scale as f32, 1.0 / (self.slices + 1) as f32]);
        let colours = self.palette.as_chunks::<4>().0;
        for c in colours.iter().take(256).chain(self.tint.iter().map(|&i| &colours[i as usize])) {
            globals.f32s(&[c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0]);
        }
        if self.sent[0].0 != globals.0 {
            Self::fill(&self.device, &self.queue, &mut self.buffers[1], &globals.0);
            self.sent[0] = globals;
        }
        let (kept, frame, behind) = (self.kept.view(), self.frame.view(), self.on.screen.behind.create_view(&Default::default()));
        // any texture serves where there is no hole: nothing reads it
        let view = self.on.hole.as_ref().map_or(&self.on.screen.behind, |h| &*h.view).create_view(&Default::default());
        let source = self.source.as_ref().map_or(&self.on.screen.behind, |s| &**s).create_view(&Default::default());
        let (tile_map, tiles) = self.terrain.as_ref().map_or((&self.no_terrain, &self.no_terrain), |t| (&t.tile_map, &t.tiles));
        let v = wgpu::BindingResource::TextureView;
        let b = |i: usize| self.buffers[i].0.as_entire_binding();
        let all = [b(1), v(&kept), v(&frame), v(tile_map), v(tiles), v(&behind), b(2), b(3), b(4), b(5), b(6), v(&view), v(&source), b(7)];
        let entries: Vec<_> = all.into_iter().enumerate().map(|(i, resource)| wgpu::BindGroupEntry { binding: i as u32, resource }).collect();
        self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("frame"), layout: &self.pipes.layout, entries: &entries })
    }

    /// Draws what was asked for so far, on every surface.
    fn flush(&mut self) {
        self.put_blacks();
        for i in 0..self.aside.len() {
            if !self.aside[i].blacks.is_empty() {
                self.with_aside(i, Self::put_blacks);
            }
        }
        let own = !self.on.steps.is_empty() || self.on.fresh || !self.on.started;
        if !own && !self.aside.iter().any(Surface::waits) {
            return;
        }
        self.send();
        for i in 0..self.aside.len() {
            if self.aside[i].waits() {
                self.with_aside(i, Self::draw_steps);
            }
        }
        if own {
            self.draw_steps();
        }
        self.drop_steps();
    }

    /// Does something with another surface as the one that is drawn on.
    fn with_aside(&mut self, i: usize, what: fn(&mut Self)) {
        std::mem::swap(&mut self.on, &mut self.aside[i]);
        what(self);
        std::mem::swap(&mut self.on, &mut self.aside[i]);
    }

    /// Draws what waits on the surface that is drawn on. The lists are sent.
    fn draw_steps(&mut self) {
        let group = self.group();
        let steps = std::mem::take(&mut self.on.steps);
        let mut enc = self.device.create_command_encoder(&Default::default());
        self.start(&mut enc);
        let flat = self.on.screen.flat.create_view(&Default::default());
        let size = (self.on.screen.flat.width(), self.on.screen.flat.height());
        let with_heights = self.has_heights();
        let reads = self.reads;
        let mut blank = match self.heights.as_mut().filter(|_| with_heights).map(|h| h.fit(&self.device, size, reads)) {
            Some(Err(e)) => {
                self.drop_heights(&e);
                false
            }
            fits => fits.is_some_and(|b| b == Ok(true)),
        };
        let heights = self.heights.as_ref().filter(|_| with_heights).map(|h| (h, h.views(reads)));
        if let Some((h, [_, _, Some(alone), _])) = &heights {
            let cells = steps.iter().find_map(|s| if let Step::Ground(n) = s { Some(*n) } else { None });
            if blank || cells.is_some() {
                h.draw_alone(&mut enc, &group, alone, cells.unwrap_or(0));
            }
        }
        let more = heights.as_ref().and_then(|(h, _)| h.pipes(reads));
        let mut rest = &steps[..];
        loop {
            let n = rest.iter().position(|s| matches!(s, Step::Copy(_))).unwrap_or(rest.len());
            let colour = wgpu::Color {
                r: self.palette[0] as f64 / 255.0,
                g: self.palette[1] as f64 / 255.0,
                b: self.palette[2] as f64 / 255.0,
                a: 1.0,
            };
            let load = if std::mem::take(&mut self.on.fresh) { wgpu::LoadOp::Clear(colour) } else { wgpu::LoadOp::Load };
            let mut targets = vec![onto(&flat, load)];
            if let Some((_, [height, face, _, unit])) = &heights {
                let load = if std::mem::take(&mut blank) { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load };
                targets.extend([height, face, unit].map(|v| v.as_ref().and_then(|v| onto(v, load))));
                targets.truncate(reads.targets());
            }
            let pipe = |k: Kind| more.map_or_else(|| self.pipes.of(k), |m| m.of(k));
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frame"),
                color_attachments: &targets,
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.on.screen.depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &group, &[]);
            if let Some([l, t, r, b]) = self.on.shown.map(|a| draw::cut(a, [0, 0, size.0 as i32, size.1 as i32]).map(|v| v as u32)).filter(|a| a[0] < a[2] && a[1] < a[3]) {
                pass.set_scissor_rect(l, t, r - l, b - t);
            }
            let mut mesh_bound = None;
            for s in &rest[..n] {
                match s {
                    Step::Quads(k, n) => {
                        pass.set_pipeline(pipe(*k));
                        if mesh_bound != Some(false) {
                            pass.set_vertex_buffer(0, self.buffers[0].0.slice(..));
                            mesh_bound = Some(false);
                        }
                        pass.draw(0..6, n.clone());
                    }
                    Step::Mesh(k, faces, item) => {
                        let Some((vertices, indices)) = &self.mesh_buffers else { continue };
                        pass.set_pipeline(pipe(*k));
                        if mesh_bound != Some(true) {
                            pass.set_vertex_buffer(0, vertices.slice(..));
                            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                            mesh_bound = Some(true);
                        }
                        pass.draw_indexed(faces.clone(), 0, *item..*item + 1);
                    }
                    Step::Ground(cells) => {
                        if let (Some((h, _)), Some(m)) = (&heights, more) {
                            h.draw_ground(&mut pass, &m.ground, *cells);
                        }
                    }
                    Step::Copy(_) => {}
                }
            }
            drop(pass);
            let Some(Step::Copy(areas)) = rest.get(n) else { break };
            self.copy_behind(&mut enc, areas);
            rest = &rest[n + 1..];
        }
        self.queue.submit([enc.finish()]);
    }

    /// Gives the rasteriser's target of this name what is drawn on it here, if it is.
    pub fn read(&mut self, r: &mut Renderer, name: &str) {
        if self.holds(name) {
            let was = self.on.name.clone();
            self.draw_on(name);
            self.read_screen(r);
            self.draw_on(&was);
        }
    }

    /// `read` of a part, which is all that the rasteriser's target then has as it is here.
    pub fn read_part(&mut self, r: &mut Renderer, name: &str, part: [i32; 4]) {
        if self.holds(name) {
            let was = self.on.name.clone();
            self.draw_on(name);
            self.read_area(r, part);
            self.draw_on(&was);
        }
    }

    /// Gives the rasteriser's target what is drawn, as the palette's nearest colours.
    fn read_screen(&mut self, r: &mut Renderer) {
        self.read_area(r, if self.on.taken { self.on.used } else { [0, 0, self.on.size.0 as i32, self.on.size.1 as i32] });
        self.on.read_back = true;
    }

    fn read_area(&mut self, r: &mut Renderer, a: [i32; 4]) {
        self.flush();
        let (w, h) = (self.on.size.0 as i32, self.on.size.1 as i32);
        let name = self.on.name.clone();
        let t = r.target_mut(&name);
        if (t.w, t.h) != (w, h) {
            (t.w, t.h, t.pix, t.own) = (w, h, vec![0; w as usize * h as usize], None);
        } else if self.on.read_back {
            return;
        }
        self.target_slots.remove(&name);
        let a = draw::cut(a, [0, 0, w, h]);
        if a[0] >= a[2] || a[1] >= a[3] {
            return;
        }
        let s = self.on.scale as usize;
        // the part of the texture that is read
        let from = if self.on.hole.is_some() { [0, 0, w, h] } else { a };
        let rgba = if self.on.hole.is_some() { self.read_shown() } else { read_texture_part(&self.device, &self.queue, &self.on.screen.flat, a.map(|v| v as u32 * s as u32)) };
        self.give_area(r, &rgba, from, a);
    }

    /// Gives the rasteriser's target the part `a` of a picture of the part `from`.
    fn give_area(&mut self, r: &mut Renderer, rgba: &[u8], from: [i32; 4], a: [i32; 4]) {
        let (w, h, s) = (self.on.size.0 as i32, self.on.size.1 as i32, self.on.scale as usize);
        let name = self.on.name.clone();
        let row = (from[2] - from[0]) as usize * s;
        let altered = self.on.altered;
        let mut last = ([0; 3], self.index_of([0; 3], altered));
        let t = r.target_mut(&name);
        if (t.w, t.h) != (w, h) {
            (t.w, t.h, t.pix, t.own) = (w, h, vec![0; w as usize * h as usize], None);
        }
        t.wipe(a);
        for y in a[1]..a[3] {
            for x in a[0]..a[2] {
                let at = (((y - from[1]) as usize * s + s / 2) * row + (x - from[0]) as usize * s + s / 2) * 4;
                let c = [rgba[at], rgba[at + 1], rgba[at + 2]];
                if c != last.0 {
                    last = (c, self.index_of(c, altered));
                }
                let (index, owner) = last.1;
                if owner == 0 {
                    t.pix[(y * w + x) as usize] = index;
                } else {
                    t.put(x, y, index, owner);
                }
            }
        }
    }

    fn index_of(&mut self, c: [u8; 3], altered: bool) -> (u8, u8) {
        *self.nearest.entry((c, altered)).or_insert_with(|| nearest_index(&self.palette, &self.players, c, altered))
    }
}

/// The index nearest to a colour and whose it is: a player's only where that is nearer than any in the palette, and `altered` only
/// where it is that very colour.
fn nearest_index(palette: &[u8], players: &[u8], c: [u8; 3], altered: bool) -> (u8, u8) {
    let far = |e: &[u8; 4]| (0..3).map(|k| (e[k] as i32 - c[k] as i32).pow(2)).sum::<i32>();
    let palettes = std::iter::once(palette).chain(players.as_chunks::<1024>().0.iter().map(|p| p.as_slice()));
    let entries = palettes.enumerate().flat_map(|(owner, p)| p.as_chunks::<4>().0.iter().take(256).enumerate().map(move |(i, e)| ((i as u8, owner as u8), e)));
    entries.filter(|((_, owner), e)| !altered || *owner == 0 || far(e) == 0).min_by_key(|(_, e)| far(e)).map_or((0, 0), |(of, _)| of)
}

/// A given frame with its view and without its overlay, as the index of each colour and whose it is.
fn given_indexes(device: &wgpu::Device, queue: &wgpu::Queue, frame: &Frame, scale: u32, overlaid: Option<Overlaid>, index: impl Fn([u8; 3]) -> (u8, u8)) -> Target {
    // a few rows at a time: the adapter may have little memory left
    const ROWS: u32 = 64;
    // the middle texel of each of the frame's pixels
    let texels = |t: &wgpu::Texture, y: u32, rows: u32| -> Vec<[u8; 4]> {
        let s = scale as usize;
        let rgba = read_texture_part(device, queue, t, [0, y * scale, t.width(), (y + rows) * scale]);
        rgba.as_chunks::<4>().0.chunks_exact(t.width() as usize).skip(s / 2).step_by(s).flat_map(|row| row.iter().skip(s / 2).step_by(s).copied()).collect()
    };
    let (w, h) = (frame.texture.width() / scale, frame.texture.height() / scale);
    let under = overlaid.map(|o| (o.area.map(|v| v as u32), texels(&o.under, 0, o.under.height() / scale)));
    let mut nearest = HashMap::new();
    let mut to = Target::new(w as i32, h as i32);
    for top in (0..h).step_by(ROWS as usize) {
        let end = h.min(top + ROWS);
        let mut part = texels(&frame.texture, top, end - top);
        let at = |x: u32, y: u32| ((y - top) * w + x) as usize;
        if let Some(([x0, y0, x1, y1], under)) = &under {
            for y in top.max(*y0)..end.min(*y1) {
                let row = ((y - y0) * (x1 - x0)) as usize;
                part[at(*x0, y)..at(*x1, y)].copy_from_slice(&under[row..row + (x1 - x0) as usize]);
            }
        }
        if let Some(v) = &frame.view {
            let ((px, py, pw, ph), (l, t, vw, vh)) = (v.part, v.rect);
            let (first, last) = (top.max(t), end.min(t + vh));
            if first < last {
                let from = |i: u32, of: u32, n: u32| ((i as u64 * 2 + 1) * of as u64 / (2 * n as u64)) as u32;
                let from_y = |y: u32| py + from(y - t, ph, vh);
                let view = read_texture_part(device, queue, &v.texture, [0, from_y(first), v.texture.width(), from_y(last - 1) + 1]);
                for (x, y) in (first..last).flat_map(|y| (l..l + vw).map(move |x| (x, y))) {
                    let c = &mut part[at(x, y)];
                    let through = 255 - c[3] as u32;
                    if through != 0 {
                        let i = ((from_y(y) - from_y(first)) * v.texture.width() + px + from(x - l, pw, vw)) as usize * 4;
                        for k in 0..3 {
                            c[k] = (c[k] as u32 + (view[i + k] as u32 * through + 127) / 255).min(255) as u8;
                        }
                    }
                }
            }
        }
        for (i, c) in part.iter().enumerate() {
            let (i, (of, owner)) = (i as u32 + top * w, *nearest.entry([c[0], c[1], c[2]]).or_insert_with_key(|&c| index(c)));
            if owner == 0 {
                to.pix[i as usize] = of;
            } else {
                to.put((i % w) as i32, (i / w) as i32, of, owner);
            }
        }
    }
    to
}

pub use wgpu::{Adapter, Device, Queue};

pub use crate::gpu::Frame;

/// A device with no window, for frames that are only read back.
pub fn windowless() -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), String> {
    // test knobs of wgpu's: WGPU_BACKEND here, and WGPU_ADAPTER_NAME in `Gpu::new`
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let gpu = crate::gpu::Gpu::new(instance, None).map_err(|e| e.to_string())?;
    Ok((gpu.adapter.clone(), gpu.device.clone(), gpu.queue.clone()))
}

/// The part of a target that isn't index 0, if any is.
fn drawn_part(t: &Target) -> Option<[i32; 4]> {
    let mut part: Option<[i32; 4]> = None;
    for (y, row) in t.pix.chunks_exact(t.w.max(1) as usize).enumerate() {
        let Some(first) = row.iter().position(|&i| i != 0) else { continue };
        let end = row.iter().rposition(|&i| i != 0).map_or(first, |i| i + 1);
        let p = part.get_or_insert([first as i32, y as i32, end as i32, 0]);
        *p = [p[0].min(first as i32), p[1], p[2].max(end as i32), y as i32 + 1];
    }
    part
}

/// A texture's texels, 4 bytes each and no padding between the rows.
fn read_texture(device: &wgpu::Device, queue: &wgpu::Queue, t: &wgpu::Texture) -> Vec<u8> {
    read_texture_part(device, queue, t, [0, 0, t.width(), t.height()])
}

fn read_texture_part(device: &wgpu::Device, queue: &wgpu::Queue, t: &wgpu::Texture, [x, y, right, bottom]: [u32; 4]) -> Vec<u8> {
    let (w, h) = (right - x, bottom - y);
    let row = (w * 4).div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: (row * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x, y, z: 0 }, ..t.as_image_copy() },
        wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    queue.submit([enc.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    match (rx.recv(), buffer.slice(..).get_mapped_range()) {
        (Ok(Ok(())), Ok(data)) => data.chunks_exact(row as usize).for_each(|r| out.extend_from_slice(&r[..w as usize * 4])),
        // the device is lost, which the window's code reports
        _ => out.resize((w * h * 4) as usize, 0),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use btm_raster::raster::COLOURS;
    use btm_raster::tables::Tables;
    use btm_raster::vfs::Vfs;

    #[test]
    fn a_replaced_colours_pixels_are_drawn_read_and_put_back_as_the_players() {
        let Ok((_, device, queue)) = windowless() else {
            eprintln!("no graphics adapter: not checked");
            return;
        };
        let grays = |by: u8| (0..=255u8).flat_map(|i| [i, i, i / by, 0]).collect::<Vec<u8>>();
        let mut r = Renderer::new(Vfs::mount(std::path::Path::new("no such directory")), Tables::new(grays(1)));
        r.resize_screen(4, 1);
        let mut g = GpuRenderer::new(device, queue, &grays(1));
        // the palette of the player of colour c has no red, and green for its indexes
        let players = |green: u8| (0..COLOURS as u8).flat_map(|c| (0..=255u8).flat_map(move |i| [0, i, green + c, 0])).collect::<Vec<u8>>();
        g.set_players(&players(100));
        g.enter(&mut r, &grays(1), 1, 1);
        let p = Picture { w: 4, h: 1, transparent: 9, pix: vec![50, 60, 9, 70], owners: vec![0, 3, 0, 1], ..Default::default() };
        r.pics.insert("@p".into(), Rc::new(p));
        g.item(&mut r, &["sprite_opaque", "screen", "0", "0", "4", "1", "@p", "0", "0"]);
        let shown = |g: &mut GpuRenderer| {
            g.finish(None);
            g.read_shown().chunks(4).map(|c| [c[0], c[1], c[2]]).collect::<Vec<_>>()
        };
        assert_eq!(shown(&mut g), [[50; 3], [0, 60, 102], [9; 3], [0, 70, 100]]);
        // what is read is owned as it was drawn, so that it follows a change of both palettes
        g.set_palette(&mut r, &grays(2), &players(150));
        let t = &r.targets["screen"];
        assert_eq!((t.pix.as_slice(), t.owners([0, 0, 4, 1])), (&[50, 60, 9, 70][..], vec![0, 3, 0, 1]));
        assert_eq!(shown(&mut g), [[50, 50, 25], [0, 60, 152], [9, 9, 4], [0, 70, 150]]);
        // so is a copy of the screen that stayed here, once it goes back, and it is shown in the new colours after that
        g.take(&mut r, "PANEL");
        g.draw_on("PANEL");
        g.item(&mut r, &["blit", "PANEL", "1", "0", "4", "1", "screen", "0", "0"]);
        g.draw_on("screen");
        g.item(&mut r, &["blit", "screen", "0", "0", "4", "1", "PANEL", "0", "0"]);
        assert_eq!(shown(&mut g), [[0; 3], [0, 60, 152], [9, 9, 4], [0, 70, 150]]);
        r.target_mut("PANEL").put(1, 0, 8, 5);
        g.give_all_back(&mut r);
        let t = &r.targets["PANEL"];
        assert_eq!((t.pix.as_slice(), t.owners([0, 0, 4, 1])), (&[0, 60, 9, 70][..], vec![0, 3, 0, 1]));
        g.set_players(&players(200));
        g.take(&mut r, "PANEL");
        g.item(&mut r, &["blit", "screen", "0", "0", "4", "1", "PANEL", "0", "0"]);
        assert_eq!(shown(&mut g), [[0; 3], [0, 60, 202], [9, 9, 4], [0, 70, 200]]);
        assert_eq!(crate::gpu::take_failure(), None);
    }

    #[test]
    fn a_scaled_view_shows_through_the_screen_and_under_what_changes_its_colours() {
        let Ok((adapter, device, queue)) = windowless() else {
            eprintln!("no graphics adapter: not checked");
            return;
        };
        if let Some(why) = GpuRenderer::refusal(&adapter) {
            eprintln!("{why}: not checked");
            return;
        }
        let mut palette = vec![0u8; 1024];
        palette[5 * 4..5 * 4 + 3].copy_from_slice(&[90, 30, 60]);
        palette[6 * 4..6 * 4 + 3].copy_from_slice(&[200, 10, 20]);
        palette[7 * 4..7 * 4 + 3].copy_from_slice(&[0, 0, 240]);
        let mut r = Renderer::new(Vfs::mount(std::path::Path::new("no such directory")), Tables::new(palette.clone()));
        r.resize_screen(32, 16);
        let mut g = GpuRenderer::new(device, queue, &palette);
        g.enter(&mut r, &palette, 1, 1);
        let mut item = |g: &mut GpuRenderer, s: &str| {
            let tk: Vec<&str> = s.split(' ').collect();
            g.draw_on(tk[1]);
            g.item(&mut r, &tk);
        };
        item(&mut g, "clear screen 0 0 32 16 6");
        // the view's left half is 5 and its right half 7, in a target with an edge that isn't shown
        g.view("V", 40, 20);
        item(&mut g, "clear V 0 0 40 20 6");
        item(&mut g, "fill V 8 4 24 20 5");
        item(&mut g, "fill V 24 4 40 20 7");
        g.show_view("V", [8, 4, 40, 20], [8, 4, 24, 12]);
        item(&mut g, "fill screen 8 4 10 6 6");
        item(&mut g, "gray screen 10 4 12 6");
        item(&mut g, "fade screen 12 4 14 6 15");
        item(&mut g, "fade screen 14 4 16 6 -32");
        let f = g.finish(None);
        let v = f.view.as_ref().expect("the frame has its view");
        assert_eq!((v.part, v.rect), ((8, 4, 32, 16), (8, 4, 16, 8)));
        let raw = read_texture(&g.device, &g.queue, &f.texture);
        let alpha = |x: usize, y: usize| raw[(y * 32 + x) * 4 + 3];
        // the hole is left open but where something is drawn
        assert_eq!([(0, 0), (8, 4), (10, 4), (12, 4), (14, 4), (16, 4), (23, 11), (24, 11)].map(|(x, y)| alpha(x, y)), [255, 255, 255, 255, 255, 0, 0, 255]);
        let shown = g.read_shown();
        let at = |x: usize, y: usize| <[u8; 3]>::try_from(&shown[(y * 32 + x) * 4..][..3]).unwrap();
        assert_eq!([at(0, 0), at(8, 4), at(10, 4), at(12, 4), at(14, 4)], [[200, 10, 20], [200, 10, 20], [60; 3], [135, 45, 90], [0; 3]]);
        assert_eq!([at(15, 8), at(16, 8), at(23, 11)], [[90, 30, 60], [0, 0, 240], [0, 0, 240]]);

        // the next frame keeps the screen's own pixels, and one with no view has none of the hole left
        g.begin(&mut r, 1, 1);
        let f = g.finish(None);
        assert!(f.view.is_none());
        let raw = read_texture(&g.device, &g.queue, &f.texture);
        assert!(raw.as_chunks::<4>().0.iter().all(|c| c[3] == 255));
        assert_eq!(raw[(8 * 32 + 20) * 4..][..3], [0, 0, 240]);
        assert_eq!(crate::gpu::take_failure(), None);
    }

    #[test]
    fn what_is_drawn_on_the_screen_and_the_view_by_turns_stays_on_its_own() {
        let Ok((adapter, device, queue)) = windowless() else {
            eprintln!("no graphics adapter: not checked");
            return;
        };
        if let Some(why) = GpuRenderer::refusal(&adapter) {
            eprintln!("{why}: not checked");
            return;
        }
        let palette: Vec<u8> = (0..=255u8).flat_map(|i| [i, i, i, 0]).collect();
        let mut r = Renderer::new(Vfs::mount(std::path::Path::new("no such directory")), Tables::new(palette.clone()));
        r.resize_screen(32, 16);
        let mut g = GpuRenderer::new(device, queue, &palette);
        g.enter(&mut r, &palette, 1, 1);
        let mut frame = |g: &mut GpuRenderer, part: &str, view: &str, alone: bool| {
            g.begin(&mut r, 1, 1);
            g.view("V", 40, 20);
            // all of one kind, so that a list's parts lie beside one another
            for s in [&format!("fill screen {part}"), "fill V 0 0 40 20 60", "fill screen 0 0 4 4 70", &format!("fill V 8 4 40 20 {view}"), "gray V 8 4 10 6", "fill screen 28 0 32 4 80", "fill V 38 4 40 20 90"] {
                let tk: Vec<&str> = s.split(' ').collect();
                g.draw_on(tk[1]);
                g.item(&mut r, &tk);
            }
            g.show_view_by("V", [8, 4, 24, 12], [8, 4, 24, 12], [2.0, 0.0], alone);
            g.finish(None);
            let shown = g.read_shown();
            [(0, 0), (5, 0), (29, 1), (20, 14), (30, 9), (8, 4), (23, 11)].map(|(x, y): (usize, usize)| shown[(y * 32 + x) * 4])
        };
        // whether or not the part of the view that doesn't show is left out
        for alone in [false, true] {
            assert_eq!(frame(&mut g, "0 0 32 16 20", "100", alone), [70, 20, 80, 20, 20, 100, 100], "{alone}");
            // the screen's own pixels stay from the frame before, also beside the view
            assert_eq!(frame(&mut g, "4 12 32 14 30", "110", alone), [70, 20, 80, 20, 20, 110, 110], "{alone}");
            // and a picture of the view alone leaves the screen as it is
            assert!(g.view_again("V"));
            g.item(&mut Renderer::new(Vfs::mount(std::path::Path::new("no such directory")), Tables::new(palette.clone())), &["fill", "V", "0", "0", "40", "20", "120"]);
            g.finish_view([8, 4, 24, 12], [0.0; 2]);
            let shown = g.read_shown();
            assert_eq!([(0, 0), (20, 13), (20, 14), (8, 4), (23, 11)].map(|(x, y): (usize, usize)| shown[(y * 32 + x) * 4]), [70, 30, 20, 120, 120], "{alone}");
        }
        assert_eq!(crate::gpu::take_failure(), None);
    }

    #[test]
    fn a_copy_of_the_screen_stays_here_until_the_rasteriser_needs_it() {
        let Ok((adapter, device, queue)) = windowless() else {
            eprintln!("no graphics adapter: not checked");
            return;
        };
        if let Some(why) = GpuRenderer::refusal(&adapter) {
            eprintln!("{why}: not checked");
            return;
        }
        let mut palette = vec![0u8; 1024];
        for i in 1..=9 {
            palette[i * 4..i * 4 + 3].copy_from_slice(&[i as u8 * 25, 255 - i as u8 * 25, 60]);
        }
        let mut r = Renderer::new(Vfs::mount(std::path::Path::new("no such directory")), Tables::new(palette.clone()));
        r.resize_screen(32, 16);
        let mut g = GpuRenderer::new(device, queue, &palette);
        g.enter(&mut r, &palette, 2, 1);
        let item = |g: &mut GpuRenderer, r: &mut Renderer, s: &str| {
            let tk: Vec<&str> = s.split(' ').collect();
            if tk[0] == "blit" {
                g.take(r, tk[1]);
            }
            g.draw_on(tk[1]);
            g.item(r, &tk);
        };
        item(&mut g, &mut r, "clear screen 0 0 32 16 6");
        item(&mut g, &mut r, "fill screen 4 8 8 12 5");
        // what the rasteriser drew on the target before is kept
        r.target_mut("PANEL").pix[15 * 32 + 31] = 9;
        item(&mut g, &mut r, "blit PANEL 0 0 8 8 screen 0 -8");
        item(&mut g, &mut r, "blit UNDER 0 0 8 8 PANEL 0 0");
        item(&mut g, &mut r, "fill PANEL 0 0 2 2 7");
        assert_eq!(r.targets["PANEL"].pix.iter().filter(|&&i| i != 0).count(), 1, "nothing was read back");
        // two surfaces in one frame, and the screen drawn on between them
        item(&mut g, &mut r, "fill screen 0 0 32 16 8");
        item(&mut g, &mut r, "blit screen 16 0 24 8 PANEL 16 0");
        item(&mut g, &mut r, "blit screen 24 0 32 8 UNDER 24 0");
        g.finish(None);
        let shown = g.read_shown();
        let at = |x: usize, y: usize| (shown[(y * 2 * 64 + x * 2) * 4] / 25) as i32;
        assert_eq!([at(0, 0), at(16, 0), at(18, 0), at(20, 0), at(20, 4)], [8, 7, 6, 5, 6]);
        assert_eq!([at(24, 0), at(28, 0), at(28, 4)], [6, 5, 6]);

        // a picture that finds no room is drawn all the same
        g.frame.fill_up();
        r.pics.insert("@P".to_string(), Rc::new(Picture { w: 2, h: 2, pix: vec![9; 4], ..Default::default() }));
        item(&mut g, &mut r, "pixels PANEL 6 0 8 2 @P");
        g.read_part(&mut r, "PANEL", [6, 0, 8, 2]);
        assert_eq!(r.targets["PANEL"].pix[6], 9);

        // so is what the rasteriser drew on a target before
        g.frame.fill_up();
        r.target_mut("LATE").pix[15 * 32 + 31] = 9;
        item(&mut g, &mut r, "blit LATE 0 0 2 2 PANEL 0 0");
        g.read_part(&mut r, "LATE", [31, 15, 32, 16]);
        assert_eq!(r.targets["LATE"].pix[15 * 32 + 31], 9);
        g.give_back(&mut r, "LATE");

        // a turned picture is of what is on the surface now
        r.target_mut("UNDER").ext = Some((32, 16));
        item(&mut g, &mut r, "fill UNDER 24 8 32 16 3");
        item(&mut g, &mut r, "quad screen 0 0 32 16 target:UNDER 0,0 31,0 31,15 0,15 -");
        g.read_part(&mut r, "screen", [28, 12, 29, 13]);
        assert_eq!(r.targets["screen"].pix[12 * 32 + 28], 3);

        // a part is read alone
        g.read_part(&mut r, "PANEL", [0, 0, 2, 2]);
        let pix = |r: &Renderer, name: &str, x: usize, y: usize| r.targets[name].pix[y * 32 + x];
        assert_eq!([pix(&r, "PANEL", 0, 0), pix(&r, "PANEL", 4, 0)], [7, 0]);

        // the one used longest ago goes back when there are too many, and all do when the rasteriser takes over
        for i in 0..MOST_TAKEN - 1 {
            item(&mut g, &mut r, &format!("blit MORE{i} 0 0 8 8 UNDER 0 0"));
        }
        assert!(!g.holds("PANEL") && g.holds("UNDER"));
        assert_eq!([pix(&r, "PANEL", 0, 0), pix(&r, "PANEL", 4, 0), pix(&r, "PANEL", 0, 7), pix(&r, "PANEL", 9, 0), pix(&r, "PANEL", 31, 15)], [7, 5, 6, 0, 9]);
        g.leave(&mut r, None);
        assert!(!g.holds("UNDER") && g.holds("screen"));
        assert_eq!([pix(&r, "UNDER", 0, 0), pix(&r, "UNDER", 4, 0), pix(&r, "MORE0", 4, 3)], [6, 5, 5]);
        assert_eq!(crate::gpu::take_failure(), None);
    }

    #[test]
    fn after_an_error_the_rasteriser_has_its_screen_as_it_was_before_the_frame() {
        let Ok((adapter, device, queue)) = windowless() else {
            eprintln!("no graphics adapter: not checked");
            return;
        };
        if let Some(why) = GpuRenderer::refusal(&adapter) {
            eprintln!("{why}: not checked");
            return;
        }
        let mut palette = vec![0u8; 1024];
        palette[5 * 4..5 * 4 + 3].copy_from_slice(&[90, 30, 60]);
        palette[6 * 4..6 * 4 + 3].copy_from_slice(&[200, 10, 20]);
        let mut r = Renderer::new(Vfs::mount(std::path::Path::new("no such directory")), Tables::new(palette.clone()));
        let mut start = |frames: &[&str], more: &dyn Fn(&mut GpuRenderer, &mut Renderer)| {
            r.resize_screen(8, 70);
            r.target_mut("screen").pix.fill(6);
            let mut g = GpuRenderer::new(device.clone(), queue.clone(), &palette);
            g.enter(&mut r, &palette, 2, 1);
            for (i, f) in frames.iter().enumerate() {
                if i > 0 {
                    g.keep_given(|_| false).unwrap();
                    g.begin(&mut r, 2, 1);
                }
                for item in f.split(';') {
                    let tk: Vec<&str> = item.split(' ').collect();
                    match tk[0] {
                        "view" => g.view("V", 16, 80),
                        "show" => g.show_view("V", [4, 4, 12, 76], [2, 1, 6, 69]),
                        _ => {
                            g.draw_on(tk[1]);
                            g.item(&mut r, &tk);
                        }
                    }
                }
                g.draw_on("screen");
                if i + 1 == frames.len() {
                    more(&mut g, &mut r);
                }
                g.finish(Some(([6, 0], Rc::new(Picture { w: 4, h: 2, pix: vec![0; 8], ..Default::default() }))));
            }
            assert!(g.fall_back(&mut r));
            r.targets["screen"].pix.clone()
        };
        // the frame reads the screen, takes another scale and another palette, which are all undone
        let more = |g: &mut GpuRenderer, r: &mut Renderer| {
            g.read_screen(r);
            g.make_ready(r, 1, 1);
            g.set_palette(r, &[9; 1024], &[]);
        };
        assert_eq!(start(&["fill screen 0 0 8 70 5"], &more), [6; 8 * 70]);
        let left_half: Vec<u8> = (0..8 * 70).map(|i| if i % 8 < 4 { 5 } else { 6 }).collect();
        assert_eq!(start(&["fill screen 0 0 4 70 5", "fill screen 0 0 8 70 5"], &more), left_half);
        // the view that shows through the frame before, on both sides of what is read at once, with what lies on it
        let pix = start(&["view;clear V 0 0 16 80 5;show;fill screen 3 65 4 66 6", "fill screen 0 0 8 70 5"], &more);
        let expected: Vec<u8> = (0..70).flat_map(|y| (0..8).map(move |x| if (2..6).contains(&x) && (1..69).contains(&y) && (x, y) != (3, 65) { 5 } else { 6 })).collect();
        assert_eq!(pix, expected);
        assert_eq!(crate::gpu::take_failure(), None);

        let bad = || texture(&device, "too large", (1 << 30, 1), COLOUR, wgpu::TextureUsages::COPY_DST);
        let (inner, outer) = crate::gpu::own_errors(|| crate::gpu::own_errors(bad).1);
        assert!(inner.is_some() && outer.is_none());
        assert_eq!(crate::gpu::take_failure(), None);
    }
}
