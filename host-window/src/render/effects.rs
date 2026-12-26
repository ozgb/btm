//! The shaders of client mods on the world (`specs/client-lua.md`, section 4.16): effects, which give the whole picture anew, and shapes,
//! which are drawn on it.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use wgpu::naga;

use super::bytes::Bytes;
use super::draw::cut;
use super::heights::{Heights, Reads};
use super::pipelines::keep_by_alpha;
use super::{onto, texture, GpuRenderer, COLOUR, FACES, HEIGHT, UNITS};

/// The largest shader file, and the largest value in one, in bytes.
const LARGEST_FILE: usize = 65536;
const LARGEST_VALUE: u32 = 65536;
/// The settings a shader can read: all that a mod can have.
const SETTINGS: usize = 64;
/// The most a script gives an effect for a frame, in bytes: 256 `vec4<f32>`; and shapes: 65536.
const SENT: usize = 4096;
const SENT_SHAPES: usize = 1 << 20;
/// The most shapes that a shader draws in a frame, and the most corners of one.
const SHAPES: u32 = 65536;
const CORNERS: u32 = 36;
/// A mod whose shaders take longer than this in a frame is slow, and is switched off once it was slow for this much longer than not.
const SLOW: Duration = Duration::from_millis(10);
const SUSTAINED: Duration = Duration::from_secs(3);

const INPUTS: &str = concat!(include_str!("inputs.wgsl"), include_str!("normals.wgsl"));
/// What an effect has besides, and what calls it.
const EFFECT: [&str; 2] = [include_str!("effect.wgsl"), include_str!("effect_entry.wgsl")];
/// The same of shapes, and of solid ones.
const BLENDED: [&str; 2] = [include_str!("shapes.wgsl"), concat!(include_str!("shapes_entry.wgsl"), include_str!("blended_entry.wgsl"))];
const SOLID: [&str; 2] = [include_str!("shapes.wgsl"), concat!(include_str!("shapes_entry.wgsl"), include_str!("solid_entry.wgsl"))];

/// A mod's shaders in a frame.
pub struct ModEffects<'a> {
    pub name: &'a str,
    pub settings: &'a [i32],
    pub shaders: Vec<ModShader<'a>>,
}

pub struct ModShader<'a> {
    pub name: &'a str,
    /// The same `Arc` in each frame.
    pub text: &'a Arc<Vec<u8>>,
    pub on: bool,
    pub at: At,
    pub draws: Draws,
    /// What the mod's script gives it for this frame: `vec4<f32>`s.
    pub data: &'a [u8],
    /// How many shapes it draws in this frame.
    pub shapes: u32,
}

/// Where in a frame a shader runs. They come in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    /// On the terrain, before what stands on it.
    Ground,
    /// On the world's things, before the interface's marks and the fog. A shader can't read the picture here.
    World,
    End,
}

/// What a shader's file draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draws {
    /// The whole picture anew: `fn effect`.
    Effect,
    /// Shapes of this many corners on the picture: `fn corner` and `fn paint`.
    Shapes(u32, Blend),
}

/// How shapes are put on the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend {
    Over,
    Add,
    Max,
    /// Over it, and the heights take theirs.
    Solid,
}

/// What became of a shader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Became {
    Runs,
    Failed,
    Slow,
}

/// What a frame shows of the world.
pub struct World {
    /// x0, y0, x1, y1 in the frame, the last two exclusive.
    pub rect: [i32; 4],
    /// The map's point at the rectangle's corner.
    pub camera: (i32, i32),
    /// The match's time in seconds.
    pub time: f32,
}

/// A frame with effects as it was shown, and where the world was in it.
pub struct Kept {
    pub(super) shown: Vec<u8>,
    pub(super) rect: [i32; 4],
}

/// A file that may run: with btm's part, and what it reads.
#[derive(Debug)]
struct Checked {
    text: String,
    reads: Reads,
}

/// What the shaders of a frame are given beside the world's picture. What none of them reads need not be there.
#[derive(Default)]
pub(super) struct Given<'a> {
    /// `Heights::drawn`.
    pub drawn: [Option<&'a wgpu::Texture>; 4],
    pub cells: Option<&'a wgpu::TextureView>,
    /// The map's size in its pixels, its tiles' places and the tiles.
    pub map: Option<([f32; 2], [&'a wgpu::TextureView; 2])>,
    /// 4 bytes a colour.
    pub palette: &'a [u8],
}

/// A function's name, the names and types of what it takes, and the type of what it gives.
type Signature = (&'static str, &'static [(&'static str, &'static str)], &'static str);

/// Why a mod's file is not one that btm runs, if it is not.
fn check(file: &[u8], place: At, draws: Draws) -> Result<Checked, String> {
    if file.len() > LARGEST_FILE {
        return Err(format!("the file is larger than {LARGEST_FILE} bytes"));
    }
    let own = std::str::from_utf8(file).map_err(|_| "the file is not UTF-8 text".to_string())?;
    let own = own.strip_prefix('\u{feff}').unwrap_or(own);
    let lines = own.lines().count() as u32;
    // the mod's text comes first, so a line is the file's unless it is past its end
    let at = |line: Option<u32>, what: String| match line {
        Some(l) if l <= lines => format!("line {l}: {what}"),
        Some(_) => format!("after its last line: {what}"),
        None => what,
    };
    let parse = |text: &str| naga::front::wgsl::parse_str(text).map_err(|e| at(e.location(text).map(|l| l.line_number), e.message().to_string()));

    let [more, entry] = match draws {
        Draws::Effect => EFFECT,
        Draws::Shapes(corners, _) if corners == 0 || corners > CORNERS || corners % 3 != 0 => return Err(format!("a shape has 3 to {CORNERS} corners, by threes")),
        Draws::Shapes(_, Blend::Solid) => SOLID,
        Draws::Shapes(..) => BLENDED,
    };
    let module = parse(&format!("{own}\n{INPUTS}{more}"))?;
    // the type as a file spells it, of those that the functions have
    let spelled = |ty: naga::Handle<naga::Type>| match (&module.types[ty].inner, &module.types[ty].name) {
        (naga::TypeInner::Scalar(naga::Scalar::I32), _) => "i32",
        (naga::TypeInner::Vector { size, scalar: naga::Scalar::F32 }, _) => match size {
            naga::VectorSize::Bi => "vec2<f32>",
            naga::VectorSize::Tri => "vec3<f32>",
            naga::VectorSize::Quad => "vec4<f32>",
        },
        (naga::TypeInner::Struct { .. }, Some(name)) => name,
        _ => "",
    };
    let functions: &[Signature] = match draws {
        Draws::Effect => &[("effect", &[("at", "vec2<f32>")], "vec3<f32>")],
        Draws::Shapes(_, blend) => &[
            ("corner", &[("shape", "i32"), ("corner", "i32")], "BtmCorner"),
            ("paint", &[("p", "BtmPoint")], if blend == Blend::Solid { "BtmSolid" } else { "vec4<f32>" }),
        ],
    };
    for (name, takes, gives) in functions {
        let fits = |f: &naga::Function| f.arguments.iter().map(|a| spelled(a.ty)).eq(takes.iter().map(|t| t.1)) && f.result.as_ref().is_some_and(|r| spelled(r.ty) == *gives);
        if !module.functions.iter().any(|(_, f)| f.name.as_deref() == Some(name) && fits(f)) {
            let takes: Vec<String> = takes.iter().map(|(name, ty)| format!("{name}: {ty}")).collect();
            return Err(format!("it has no fn {name}({}) -> {gives}", takes.join(", ")));
        }
    }

    let text = format!("{own}\n{INPUTS}{more}{entry}");
    let module = parse(&text)?;
    let big = |(_, t): (_, &naga::Type)| t.inner.try_size(module.to_ctx()).is_some_and(|s| s > LARGEST_VALUE);
    if module.types.iter().any(big) {
        return Err(format!("it has a type larger than {LARGEST_VALUE} bytes"));
    }
    let mut validator = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty());
    let info = validator.validate(&module).map_err(|e| {
        let inner: &dyn std::error::Error = e.as_inner();
        let causes = std::iter::successors(Some(inner), |e| e.source()).map(|e| e.to_string()).collect::<Vec<_>>();
        at(e.location(&text).map(|l| l.line_number), causes.join(": "))
    })?;
    let ours = module.entry_points.iter().enumerate().filter(|(_, e)| ["btm_vs", "btm_fs"].contains(&&*e.name)).map(|(i, _)| info.get_entry_point(i));
    let ours: Vec<_> = ours.collect();
    if ours.iter().any(|e| e.may_kill) {
        return Err(match draws {
            Draws::Effect => "it uses discard, and an effect gives each pixel a colour",
            Draws::Shapes(..) => "it uses discard; an alpha of 0 leaves a pixel as it is",
        }
        .into());
    }
    let read = |name: &str| module.global_variables.iter().any(|(h, v)| v.name.as_deref() == Some(name) && ours.iter().any(|e| !e[h].is_empty()));
    let reads = Reads {
        world: read("btm_world_picture"),
        heights: read("btm_depth_picture"),
        faces: read("btm_face_picture"),
        ground: read("btm_ground_picture"),
        units: read("btm_unit_picture"),
        cells: read("btm_cells"),
        map: read("btm_map"),
    };
    // it could show elsewhere what the fog is to cover
    if place == At::World && reads.world {
        return Err("it reads btm_world, which a shader at \"world\" can't: the picture has no fog there yet".into());
    }
    Ok(Checked { text, reads })
}

/// The places in `Given::drawn` of what solid shapes give beside their colour: how high they are, which way they face, and that they are
/// no unit.
const GIVES: [usize; 3] = [0, 1, 3];

/// A shader's pipelines.
struct Pipes {
    plain: wgpu::RenderPipeline,
    /// Of solid shapes: with the targets of `GIVES` too.
    with_more: Option<wgpu::RenderPipeline>,
}

struct Loaded {
    name: String,
    text: Arc<Vec<u8>>,
    at: At,
    draws: Draws,
    /// None: it failed, and is off.
    pipes: Option<Pipes>,
    reads: Reads,
    own: wgpu::Buffer,
    data: Vec<u8>,
    shapes: u32,
    /// Where the data goes, once there was any.
    sent: Option<wgpu::Buffer>,
    on: bool,
}

impl Loaded {
    fn solid(&self) -> bool {
        matches!(self.draws, Draws::Shapes(_, Blend::Solid))
    }
}

/// How long a mod has been slow.
#[derive(Default)]
struct Slow(Duration);

impl Slow {
    /// Counts one measured frame, `since` after the last one. True once the mod is to go.
    fn measured(&mut self, took: Duration, limit: Duration, since: Duration) -> bool {
        // a pause in the drawing says nothing of the shader
        let since = since.min(Duration::from_millis(250));
        self.0 = if took > limit { self.0 + since } else { self.0.saturating_sub(since) };
        self.0 >= SUSTAINED
    }
}

const IDLE: u8 = 0;
const WAITING: u8 = 1;
const READY: u8 = 2;
const FAILED: u8 = 3;

/// Times a mod's passes, without waiting for the adapter: while one frame's time is on its way, the next ones are not timed.
struct Timer {
    /// The start and the end of its passes at each place.
    set: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    read: wgpu::Buffer,
    /// The places of the frame that is timed, a bit each.
    places: u32,
    state: Arc<AtomicU8>,
    last: Instant,
}

/// The places in a frame, and the bytes of each one's two times: resolved, which has an alignment, and to read.
const PLACES: u32 = 3;
const RESOLVED: u64 = wgpu::QUERY_RESOLVE_BUFFER_ALIGNMENT;
const TIMES: u64 = 16;

impl Timer {
    fn new(device: &wgpu::Device) -> Option<Timer> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        use wgpu::BufferUsages as U;
        let buffer = |each, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some("effect time"), size: PLACES as u64 * each, usage, mapped_at_creation: false });
        Some(Timer {
            set: device.create_query_set(&wgpu::QuerySetDescriptor { label: Some("effect time"), ty: wgpu::QueryType::Timestamp, count: 2 * PLACES }),
            resolved: buffer(RESOLVED, U::QUERY_RESOLVE | U::COPY_SRC),
            read: buffer(TIMES, U::COPY_DST | U::MAP_READ),
            places: 0,
            state: Arc::new(AtomicU8::new(IDLE)),
            last: Instant::now(),
        })
    }

    /// The time of the frame timed last, once it is here: of all its places together. It is none in a frame that the mod had nothing to draw in.
    fn take(&mut self, period: f32) -> Option<Duration> {
        let places = std::mem::take(&mut self.places);
        match self.state.load(Ordering::Acquire) {
            READY => {}
            FAILED => {
                self.state.store(IDLE, Ordering::Release);
                return None;
            }
            WAITING => {
                self.places = places;
                return None;
            }
            _ => return (places == 0).then_some(Duration::ZERO),
        }
        let took = self.read.slice(..).get_mapped_range().ok().map(|b| {
            let time = |i: usize| u64::from_le_bytes(std::array::from_fn(|k| b[i * 8 + k]));
            let of = (0..PLACES as usize).filter(|p| places & (1 << p) != 0).map(|p| time(2 * p + 1).saturating_sub(time(2 * p)));
            Duration::from_nanos((of.sum::<u64>() as f64 * period as f64) as u64)
        });
        self.read.unmap();
        self.state.store(IDLE, Ordering::Release);
        took
    }

    /// The times of the passes that `enc` has for this place go where they are read.
    fn resolve(&self, enc: &mut wgpu::CommandEncoder, at: At) {
        let p = at as u32;
        enc.resolve_query_set(&self.set, 2 * p..2 * p + 2, &self.resolved, p as u64 * RESOLVED);
        enc.copy_buffer_to_buffer(&self.resolved, p as u64 * RESOLVED, &self.read, p as u64 * TIMES, TIMES);
    }

    /// Asks for the times of the frame's passes, which are all submitted.
    fn ask(&self) {
        if self.places == 0 || self.state.load(Ordering::Acquire) != IDLE {
            return;
        }
        self.state.store(WAITING, Ordering::Release);
        let state = self.state.clone();
        self.read.slice(..).map_async(wgpu::MapMode::Read, move |r| state.store(if r.is_ok() { READY } else { FAILED }, Ordering::Release));
    }
}

struct Mod {
    name: String,
    shaders: Vec<Loaded>,
    settings: Vec<i32>,
    timer: Option<Timer>,
    /// How long they took in the last frame that was timed, while they are in use.
    took: Option<Duration>,
    slow: Slow,
    /// The player had one of them switched on in the last frame.
    used: bool,
    /// It was too slow. The next match, or the player's switch off and on, starts it again.
    off: bool,
}

impl Mod {
    /// Its shaders that are switched on, and work.
    fn in_use(&self) -> impl Iterator<Item = &Loaded> {
        self.shaders.iter().filter(|s| s.on && !self.off && s.pipes.is_some())
    }

    /// Those that run in this frame. One with no shapes to draw does not.
    fn running(&self) -> impl Iterator<Item = &Loaded> {
        self.in_use().filter(|s| s.draws == Draws::Effect || s.shapes > 0)
    }

    fn running_at(&self, at: At) -> impl Iterator<Item = &Loaded> {
        self.running().filter(move |s| s.at == at)
    }
}

/// What a pass draws on: a texture, and where the world is in it, in its pixels.
struct Target<'a> {
    view: &'a wgpu::TextureView,
    corner: [u32; 2],
    size: (u32, u32),
    /// Its pixels for each world pixel.
    fine: [f32; 2],
}

pub(super) struct Effects {
    /// Of the effects and of the shapes, whose scripts give them more: a uniform buffer and a storage buffer.
    layouts: [(wgpu::BindGroupLayout, wgpu::PipelineLayout); 2],
    sampler: wgpu::Sampler,
    view: wgpu::Buffer,
    /// In the place of a picture that the shader doesn't read: one of numbers, and one of whole ones.
    no_picture: wgpu::TextureView,
    no_tiles: wgpu::TextureView,
    /// The map's size and colours, for the shaders that read its picture.
    map: wgpu::Buffer,
    /// In the place of a script's numbers when it gave none: a count of 0.
    nothing_sent: wgpu::Buffer,
    /// The world as large as it is shown, for shaders that read it: what they draw goes from one to the other by turns.
    worlds: Vec<wgpu::Texture>,
    /// The pictures of `GIVES`, each in its place, as they were before solid shapes that read them.
    before: [Option<wgpu::Texture>; 4],
    /// Where they ran in the last frame.
    ran: Option<[i32; 4]>,
    mods: Vec<Mod>,
    /// What to tell the player.
    said: Vec<String>,
    pub(super) limit: Duration,
}

/// The mod that an error is of, when it is of one alone, and the error.
type Fault = (Option<usize>, String);

impl Effects {
    fn new(device: &wgpu::Device) -> Effects {
        let picture = |filterable| wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
        let buffer = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let uniform = buffer(wgpu::BufferBindingType::Uniform);
        let whole = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Uint, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
        let layouts = [uniform, buffer(wgpu::BufferBindingType::Storage { read_only: true })].map(|sent| {
            let types = [
                picture(true), picture(false), wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), uniform, uniform, sent,
                picture(false), picture(false), picture(true), whole, whole, uniform, picture(false),
            ];
            let visibility = wgpu::ShaderStages::VERTEX_FRAGMENT;
            let entries: Vec<_> = types.into_iter().enumerate().map(|(i, ty)| wgpu::BindGroupLayoutEntry { binding: i as u32, visibility, ty, count: None }).collect();
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("effect"), entries: &entries });
            let pipes = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("effect"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
            (layout, pipes)
        });
        let nothing = |format| texture(device, "nothing", (1, 1), format, wgpu::TextureUsages::TEXTURE_BINDING).create_view(&Default::default());
        Effects {
            layouts,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor { label: Some("effect"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() }),
            view: uniform_buffer(device, 32),
            nothing_sent: uniform_buffer(device, 16 + SENT as u64),
            no_picture: nothing(COLOUR),
            no_tiles: nothing(wgpu::TextureFormat::R8Uint),
            map: uniform_buffer(device, 16 + 16 * 256),
            worlds: Vec::new(),
            before: Default::default(),
            ran: None,
            mods: Vec::new(),
            said: Vec::new(),
            limit: SLOW,
        }
    }

    /// Checks and compiles a mod's file. An error is the text for the player.
    fn make(&self, device: &wgpu::Device, s: &ModShader) -> Result<(Pipes, Reads), String> {
        let draws = s.draws;
        let checked = check(s.text, s.at, draws)?;
        let pipes = scoped(device, || {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("effect"), source: wgpu::ShaderSource::Wgsl(checked.text.into()) });
            use wgpu::{BlendComponent as C, BlendFactor as F, BlendOperation as O};
            // the colour comes times its alpha, and the picture stays opaque
            let (blend, solid) = match draws {
                Draws::Effect => (None, false),
                Draws::Shapes(_, blend) => {
                    let (dst_factor, operation) = match blend {
                        Blend::Over | Blend::Solid => (F::OneMinusSrcAlpha, O::Add),
                        Blend::Add => (F::One, O::Add),
                        Blend::Max => (F::One, O::Max),
                    };
                    let how = C { src_factor: F::One, dst_factor, operation };
                    (Some(wgpu::BlendState { color: how, alpha: how }), blend == Blend::Solid)
                }
            };
            let colour = wgpu::ColorTargetState { format: COLOUR, blend, write_mask: if blend.is_some() { wgpu::ColorWrites::COLOR } else { wgpu::ColorWrites::ALL } };
            let [height, face, unit] = keep_by_alpha();
            let targets = [Some(colour), Some(height), Some(face), Some(unit)];
            let pipe = |targets| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("effect"),
                    layout: Some(&self.layouts[(draws != Draws::Effect) as usize].1),
                    vertex: wgpu::VertexState { module: &module, entry_point: Some("btm_vs"), compilation_options: Default::default(), buffers: &[] },
                    fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("btm_fs"), compilation_options: Default::default(), targets }),
                    primitive: Default::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    multiview_mask: None,
                    cache: None,
                })
            };
            Pipes { plain: pipe(&targets[..1]), with_more: solid.then(|| pipe(&targets)) }
        })?;
        Ok((pipes, checked.reads))
    }

    /// Switches off, for as long as their mods are loaded, the shaders that `which` says, by the mod's place, whether it is in use, and the shader.
    fn fail(&mut self, e: &str, which: impl Fn(usize, bool, &Loaded) -> bool) {
        for (i, m) in self.mods.iter_mut().enumerate() {
            for s in m.shaders.iter_mut().filter(|s| s.pipes.is_some() && which(i, s.on && !m.off, s)) {
                s.pipes = None;
                self.said.push(format!("mod {}: the shader {} is off: {e}", m.name, s.name));
            }
        }
    }

    /// Makes the pictures that the shaders at a place need: `readers` of them read the world, which is `size` large.
    fn fit(&mut self, device: &wgpu::Device, at: At, readers: usize, size: (u32, u32), given: &Given) -> Result<(), String> {
        use wgpu::TextureUsages as U;
        if self.worlds.first().is_some_and(|t| (t.width(), t.height()) != size) {
            self.worlds.clear();
        }
        while self.worlds.len() < readers.min(2) {
            self.worlds.push(scoped(device, || texture(device, "world", size, COLOUR, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING | U::COPY_DST | U::COPY_SRC))?);
        }
        let mut read = Reads::default();
        self.mods.iter().flat_map(|m| m.running_at(at)).filter(|s| s.solid()).for_each(|s| read = read.and(s.reads));
        for (i, (read, format)) in GIVES.into_iter().zip([(read.heights, HEIGHT), (read.faces, FACES), (read.units, UNITS)]) {
            if let Some(t) = given.drawn[i].filter(|t| read && self.before[i].as_ref().is_none_or(|b| b.size() != t.size())) {
                self.before[i] = Some(scoped(device, || texture(device, "before", (t.width(), t.height()), format, U::TEXTURE_BINDING | U::COPY_DST))?);
            }
        }
        Ok(())
    }

    /// Runs those of a place on the world as it is drawn so far in `target`, `s` times its size, and gives the part of the frame that may have changed. After an error
    /// what the shaders before it drew can be there.
    fn draw(&mut self, (device, queue): (&wgpu::Device, &wgpu::Queue), (target, s): (&wgpu::Texture, u32), given: &Given, at: At, world: &World, sea: i32) -> Result<Option<[i32; 4]>, Fault> {
        let rect = cut(world.rect, [0, 0, (target.width() / s) as i32, (target.height() / s) as i32]);
        if rect[0] >= rect[2] || rect[1] >= rect[3] {
            return Ok(None);
        }
        let [x, y, w, h] = [rect[0], rect[1], rect[2] - rect[0], rect[3] - rect[1]].map(|v| v as u32);
        let size = (w * s, h * s);
        // none is left when the heights could not be made just now
        let running = || self.mods.iter().flat_map(|m| m.running_at(at));
        if running().next().is_none() {
            return Ok(None);
        }
        // those that read the world and are still to come
        let mut left = running().filter(|e| e.reads.world).count();
        let map = running().any(|s| s.reads.map);
        self.fit(device, at, left, size, given).map_err(|e| (None, e))?;

        // a view whose corner is cut off starts that much further in the map
        let camera = [world.camera.0 + rect[0] - world.rect[0], world.camera.1 + rect[1] - world.rect[1]];
        let mut b = Bytes::default();
        b.f32s(&[camera[0] as f32, camera[1] as f32, w as f32, h as f32, world.time, sea as f32, s as f32, 0.0]);
        queue.write_buffer(&self.view, 0, &b.0);
        if map {
            let mut b = Bytes::default();
            b.f32s(&given.map.map_or([0.0; 2], |m| m.0));
            b.f32s(&[0.0; 2]);
            given.palette.as_chunks::<4>().0.iter().take(256).for_each(|c| b.f32s(&[c[0], c[1], c[2], 255].map(|v| v as f32 / 255.0)));
            queue.write_buffer(&self.map, 0, &b.0);
        }

        let whole = |t: &wgpu::Texture| t.create_view(&Default::default());
        let (frame, worlds) = (whole(target), self.worlds.iter().map(whole).collect::<Vec<_>>());
        let (drawn, before) = (given.drawn.map(|t| t.map(whole)), self.before.each_ref().map(|t| t.as_ref().map(whole)));
        let extent = wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 };
        let corner = wgpu::Origin3d { x: x * s, y: y * s, z: 0 };
        let in_frame = |texture| wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: corner, aspect: wgpu::TextureAspect::All };
        // where the picture is so far: in the frame, or in one of `worlds` when a shader that is to come reads it there
        let mut now: Option<usize> = None;
        for (k, m) in self.mods.iter().enumerate().filter(|(_, m)| m.running_at(at).next().is_some()) {
            // each mod's passes are sent by themselves, so that an error is known to be its own
            let mut enc = device.create_command_encoder(&Default::default());
            let timer = m.timer.as_ref().filter(|t| t.state.load(Ordering::Acquire) == IDLE);
            let passes = m.running_at(at).count();
            scoped(device, || {
                for (i, e) in m.running_at(at).enumerate() {
                    let mut read = None;
                    if e.reads.world {
                        left -= 1;
                        if now.is_none() {
                            enc.copy_texture_to_texture(in_frame(target), self.worlds[0].as_image_copy(), extent);
                        }
                        read = Some(now.unwrap_or(0));
                    }
                    // all of these are there when a solid one runs and a shader reads one of them
                    let more = GIVES.map(|i| drawn[i].as_ref());
                    let more = more.iter().all(|t| t.is_some() && e.solid()).then_some(more);
                    match (e.draws, now) {
                        // only the last that reads it draws in the frame, whose other parts it leaves alone
                        (Draws::Effect, _) => now = (left > 0).then_some(if read == Some(0) { 1 } else { 0 }),
                        // these are drawn on the picture that they read, or beside the heights, which are as large as the frame
                        (_, Some(from)) if e.reads.world || more.is_some() => {
                            enc.copy_texture_to_texture(self.worlds[from].as_image_copy(), in_frame(target), extent);
                            now = None;
                        }
                        _ => {}
                    }
                    let mut read_drawn = [(e.reads.heights, 0), (e.reads.faces, 1), (e.reads.ground, 2), (e.reads.units, 3)].map(|(read, i)| drawn[i].as_ref().filter(|_| read));
                    // what it draws on it can't read
                    for i in GIVES {
                        if let (Some(_), Some(_), Some(from), Some(to)) = (more, read_drawn[i], given.drawn[i], &self.before[i]) {
                            enc.copy_texture_to_texture(in_frame(from), in_frame(to), extent);
                            read_drawn[i] = before[i].as_ref();
                        }
                    }
                    let on = match now {
                        None => Target { view: &frame, corner: [x * s, y * s], size, fine: [s as f32; 2] },
                        Some(i) => Target { view: &worlds[i], corner: [0; 2], size, fine: [s as f32; 2] },
                    };
                    let group = self.bind(device, queue, (m, e), &on, read.map(|i| &worlds[i]), read_drawn, given, [x * s, y * s]);
                    let (first, end) = (i == 0, i + 1 == passes);
                    let mut targets = vec![onto(on.view, wgpu::LoadOp::Load)];
                    targets.extend(more.into_iter().flatten().flatten().map(|t| onto(t, wgpu::LoadOp::Load)));
                    let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some(&e.name),
                        color_attachments: &targets,
                        timestamp_writes: timer.filter(|_| first || end).map(|t| wgpu::RenderPassTimestampWrites {
                            query_set: &t.set,
                            beginning_of_pass_write_index: first.then_some(2 * at as u32),
                            end_of_pass_write_index: end.then_some(2 * at as u32 + 1),
                        }),
                        ..Default::default()
                    });
                    let ([left, top], (w, h)) = (on.corner, on.size);
                    pass.set_viewport(left as f32, top as f32, w as f32, h as f32, 0.0, 1.0);
                    pass.set_scissor_rect(left, top, w, h);
                    if let Some(p) = &e.pipes {
                        pass.set_pipeline(p.with_more.as_ref().filter(|_| more.is_some()).unwrap_or(&p.plain));
                    }
                    pass.set_bind_group(0, &group, &[]);
                    match e.draws {
                        Draws::Effect => pass.draw(0..3, 0..1),
                        Draws::Shapes(corners, _) => pass.draw(0..corners, 0..e.shapes),
                    }
                }
                if let Some(t) = timer {
                    t.resolve(&mut enc, at);
                }
                queue.submit([enc.finish()]);
            })
            .map_err(|e| (Some(k), e))?;
        }
        for m in &mut self.mods {
            let ran = m.running_at(at).next().is_some();
            if let Some(t) = m.timer.as_mut().filter(|t| ran && t.state.load(Ordering::Acquire) == IDLE) {
                t.places |= 1 << at as u32;
            }
        }
        Ok(Some(rect))
    }

    /// Sends what is a shader's own in this frame, and binds what it reads: the world's picture, and those that are drawn beside it. `corner`
    /// is the world's in these.
    #[allow(clippy::too_many_arguments)]
    fn bind(&self, device: &wgpu::Device, queue: &wgpu::Queue, (m, e): (&Mod, &Loaded), on: &Target, world: Option<&wgpu::TextureView>, drawn: [Option<&wgpu::TextureView>; 4], given: &Given, corner: [u32; 2]) -> wgpu::BindGroup {
        let mut b = Bytes::default();
        b.f32s(&on.corner.map(|c| c as f32));
        b.f32s(&corner.map(|c| c as f32));
        b.f32s(&[on.fine[0], on.fine[1], 0.0, 0.0]);
        b.u32s(&std::array::from_fn::<u32, SETTINGS, _>(|k| m.settings.get(k).map_or(0, |v| *v as u32)));
        queue.write_buffer(&e.own, 0, &b.0);
        let sent = e.sent.as_ref().filter(|_| e.draws != Draws::Effect || !e.data.is_empty());
        if let Some(sent) = sent {
            let mut b = Bytes::default();
            b.u32s(&[(e.data.len() / 16) as u32, e.shapes, 0, 0]);
            b.0.extend(&e.data);
            queue.write_buffer(sent, 0, &b.0);
        }
        let [heights, faces, ground, units] = drawn;
        let [world, heights, faces, ground, units, cells] = [world, heights, faces, ground, units, given.cells].map(|t| wgpu::BindingResource::TextureView(t.unwrap_or(&self.no_picture)));
        let [tile_map, tiles] = given.map.map_or([&self.no_tiles; 2], |m| m.1).map(wgpu::BindingResource::TextureView);
        let all = [
            world,
            heights,
            wgpu::BindingResource::Sampler(&self.sampler),
            self.view.as_entire_binding(),
            e.own.as_entire_binding(),
            sent.unwrap_or(&self.nothing_sent).as_entire_binding(),
            faces,
            ground,
            cells,
            tile_map,
            tiles,
            self.map.as_entire_binding(),
            units,
        ];
        let entries: Vec<_> = all.into_iter().enumerate().map(|(i, resource)| wgpu::BindGroupEntry { binding: i as u32, resource }).collect();
        device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("effect"), layout: &self.layouts[(e.draws != Draws::Effect) as usize].0, entries: &entries })
    }

    /// The frame's passes are all submitted.
    pub(super) fn end_frame(&self) {
        self.mods.iter().filter_map(|m| m.timer.as_ref()).for_each(Timer::ask);
    }
}

fn uniform_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor { label: Some("effect"), size, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
}

/// For what a script sends shapes: 16 bytes and the values, one of them at least.
fn storage_buffer(device: &wgpu::Device, values: usize) -> wgpu::Buffer {
    let (size, usage) = (16 + values.next_power_of_two().max(16) as u64, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST);
    device.create_buffer(&wgpu::BufferDescriptor { label: Some("shapes"), size, usage, mapped_at_creation: false })
}

/// Makes something on the device, whose errors are then this call's and not the program's. A compiler that panics is an error too.
pub(super) fn scoped<T>(device: &wgpu::Device, make: impl FnOnce() -> T) -> Result<T, String> {
    let filters = [wgpu::ErrorFilter::Internal, wgpu::ErrorFilter::OutOfMemory, wgpu::ErrorFilter::Validation];
    let mut scopes: Vec<_> = filters.map(|f| device.push_error_scope(f)).into();
    let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(make));
    let mut error = None;
    while let Some(s) = scopes.pop() {
        error = pollster::block_on(s.pop()).or(error);
    }
    match (made, error) {
        (Ok(t), None) => Ok(t),
        (_, Some(e)) => Err(format!("the graphics adapter refuses it: {}", e.to_string().split_whitespace().collect::<Vec<_>>().join(" "))),
        (Err(_), None) => Err("its compiler failed".into()),
    }
}

impl GpuRenderer {
    /// Lets the shaders of mods run.
    pub fn allow_shaders(&mut self) {
        self.effects = Some(Box::new(Effects::new(&self.device)));
    }

    pub fn runs_shaders(&self) -> bool {
        self.effects.is_some()
    }

    /// Whether a shader runs on the frame that has begun.
    pub fn has_effects(&self) -> bool {
        self.effects.as_ref().is_some_and(|fx| fx.mods.iter().any(|m| m.running().next().is_some()))
    }

    /// What became of the shader `i` of the mod `m` that `set_effects` was given.
    pub fn became(&self, m: usize, i: usize) -> Option<Became> {
        let m = self.effects.as_ref()?.mods.get(m)?;
        Some(match m.shaders.get(i)?.pipes {
            None => Became::Failed,
            Some(_) if m.off => Became::Slow,
            Some(_) => Became::Runs,
        })
    }

    /// How long the shaders of the mod `m` took together in the last frame that the adapter timed, if it did and they are in use.
    pub fn took(&self, m: usize) -> Option<Duration> {
        self.effects.as_ref()?.mods.get(m)?.took
    }

    /// What there is to tell the player of the mods' shaders since the last call.
    pub fn messages(&mut self) -> Vec<String> {
        self.effects.as_mut().map_or(Vec::new(), |fx| std::mem::take(&mut fx.said))
    }

    /// The shaders of the frame that has begun, in the order they run. New ones are checked and compiled here, in use or not.
    pub fn set_effects(&mut self, mods: &[ModEffects], new_match: bool, on: &str) {
        let Some(mut fx) = self.effects.take() else { return };
        fx.ran = None;
        // these are drawn anew
        [&mut self.on].into_iter().chain(&mut self.aside).filter(|s| !s.taken).for_each(|s| s.altered = false);
        let alike = |a: &Loaded, b: &ModShader| Arc::ptr_eq(&a.text, b.text) && (a.at, a.draws) == (b.at, b.draws);
        let same = |m: &Mod, n: &ModEffects| m.name == n.name && m.shaders.len() == n.shaders.len() && m.shaders.iter().zip(&n.shaders).all(|(a, b)| alike(a, b));
        if fx.mods.len() != mods.len() || !fx.mods.iter().zip(mods).all(|(m, n)| same(m, n)) {
            fx.mods = mods.iter().map(|m| self.load(&mut fx, m)).collect();
        }
        if fx.mods.iter().any(|m| m.timer.as_ref().is_some_and(|t| t.state.load(Ordering::Acquire) == WAITING)) {
            let _ = self.device.poll(wgpu::PollType::Poll);
        }
        let period = self.queue.get_timestamp_period();
        for (m, now) in fx.mods.iter_mut().zip(mods) {
            m.settings = now.settings.to_vec();
            for (s, now) in m.shaders.iter_mut().zip(&now.shaders) {
                s.on = now.on;
                s.shapes = now.shapes.min(SHAPES);
                s.data.clear();
                s.data.extend(&now.data[..now.data.len().min(if s.draws == Draws::Effect { SENT } else { SENT_SHAPES })]);
                if !s.on {
                    // one that isn't in use keeps no room
                    (s.data, s.sent) = (Vec::new(), None);
                    continue;
                }
                if s.draws != Draws::Effect {
                    if s.shapes > 0 && s.sent.as_ref().is_none_or(|b| b.size() < 16 + s.data.len() as u64) {
                        s.sent = Some(storage_buffer(&self.device, s.data.len()));
                    }
                } else if s.sent.is_none() && !s.data.is_empty() {
                    s.sent = Some(uniform_buffer(&self.device, 16 + SENT as u64));
                }
            }
            // the time is of an earlier frame, in which they may have had more to draw than in this one
            let used = !m.off && m.shaders.iter().any(|s| s.on);
            if let Some(t) = &mut m.timer {
                if let Some(took) = t.take(period).filter(|_| used && m.used) {
                    let since = t.last.elapsed();
                    t.last = Instant::now();
                    m.took = Some(took);
                    if m.slow.measured(took, fx.limit, since) {
                        m.off = true;
                        fx.said.push(format!(
                            "mod {}: its shaders are off, as they took {:.1} ms a frame and may take {} ms; the next match starts them again, and so does the mod menu's switch off and on",
                            m.name,
                            took.as_secs_f64() * 1e3,
                            fx.limit.as_millis()
                        ));
                    }
                }
            }
            if new_match || m.shaders.iter().all(|s| !s.on) {
                (m.off, m.took, m.slow) = (false, None, Slow::default());
            } else if m.off {
                m.took = None;
            }
            m.used = used && !m.off;
        }
        self.world_on = on.to_string();
        // also of those that have no shapes to draw now: each set of reads has pipelines of its own, and making them takes too long for a
        // frame of a battle
        let in_use = || fx.mods.iter().flat_map(Mod::in_use);
        self.reads = in_use().fold(Reads::default(), |all, s| all.and(s.reads));
        // solid shapes give all of these or none
        if (self.reads.heights || self.reads.faces || self.reads.units) && in_use().any(Loaded::solid) {
            (self.reads.heights, self.reads.faces, self.reads.units) = (true, true, true);
        }
        self.shows = super::Shows::Other;
        self.effects = Some(fx);
        if let Some(h) = &mut self.heights {
            h.blank = true;
            if let Err(e) = h.ready(&self.device, &self.pipes, self.reads) {
                self.drop_heights(&e);
            }
        }
    }

    fn load(&mut self, fx: &mut Effects, m: &ModEffects) -> Mod {
        let mut shaders = Vec::new();
        for s in &m.shaders {
            let mut made = fx.make(&self.device, s);
            let reads = made.as_ref().map_or(Reads::default(), |m| m.1);
            if reads.drawn() || reads.cells {
                if let Err(e) = self.ready_for(reads) {
                    made = Err(format!("it reads the heights, which this adapter can't draw: {e}"));
                }
            }
            if let Err(e) = &made {
                fx.said.push(format!("mod {}: the shader {} is off: {e}", m.name, s.name));
            }
            let (pipes, reads) = made.ok().map_or((None, Reads::default()), |(p, reads)| (Some(p), reads));
            let own = uniform_buffer(&self.device, 32 + 4 * SETTINGS as u64);
            shaders.push(Loaded { name: s.name.to_string(), text: s.text.clone(), at: s.at, draws: s.draws, pipes, reads, own, data: Vec::new(), shapes: 0, sent: None, on: false });
        }
        Mod { name: m.name.to_string(), shaders, settings: Vec::new(), timer: Timer::new(&self.device), took: None, slow: Slow::default(), used: false, off: false }
    }

    fn ready_for(&mut self, reads: Reads) -> Result<(), String> {
        if self.heights.is_none() {
            self.heights = Some(scoped(&self.device, || Heights::new(&self.device, &self.pipes))?);
        }
        self.heights.as_mut().map_or(Ok(()), |h| h.ready(&self.device, &self.pipes, reads))
    }

    /// The adapter can't draw the heights, or what else comes with them: the shaders that read any are off, also those not in use, as they
    /// aren't made again.
    pub(super) fn drop_heights(&mut self, e: &str) {
        (self.reads, self.heights) = (Reads { world: self.reads.world, map: self.reads.map, ..Reads::default() }, None);
        if let Some(fx) = &mut self.effects {
            fx.fail(e, |_, _, s| s.reads.drawn() || s.reads.cells);
        }
    }

    /// Runs the mods' shaders of a place in the frame on the world, which is drawn up to there. The places come in their order.
    pub fn run_effects(&mut self, at: At, world: &World) {
        let on = self.world_on.clone();
        if !self.effects.as_ref().is_some_and(|fx| fx.mods.iter().any(|m| m.running_at(at).next().is_some())) || !self.holds(&on) {
            return;
        }
        self.draw_on(&on);
        self.flush();
        let Some(mut fx) = self.effects.take() else { return };
        let (heights, terrain) = (self.heights.as_ref(), self.terrain.as_ref());
        let given = Given {
            drawn: heights.filter(|_| self.has_heights()).map_or([None; 4], |h| h.drawn(self.reads)),
            cells: heights.filter(|_| self.reads.cells).and_then(Heights::cells),
            map: terrain.filter(|_| self.reads.map).map(|t| ([t.map.width, t.map.height].map(|c| c as f32 * 16.0), [&t.tile_map, &t.tiles])),
            palette: &self.palette,
        };
        let sea = terrain.map_or(0, |t| t.map.sea);
        let drawn = fx.draw((&self.device, &self.queue), (&self.on.screen.flat, self.on.scale), &given, at, world, sea);
        if let Err((which, e)) = &drawn {
            // without one of its own it is a picture that couldn't be made
            fx.fail(e, |i, used, s| used && which.map_or(s.at == at && s.reads != Reads::default(), |k| k == i));
        }
        if !matches!(drawn, Ok(None)) {
            let whole = cut(world.rect, [0, 0, self.on.size.0 as i32, self.on.size.1 as i32]);
            self.drew(whole);
            self.on.altered = true;
            fx.ran = Some(whole);
        }
        self.effects = Some(fx);
    }

    /// Where shaders ran in the last frame, makes the renderer ready to draw the world again without them, and gives what is to be kept
    /// of the frame for `leave`. What was drawn from the first operation of the world on is to be drawn again.
    pub fn without_effects(&mut self) -> Option<Kept> {
        let rect = self.effects.as_mut()?.ran.take()?;
        self.draw_on("screen");
        self.flush();
        let shown = self.read_shown();
        [&mut self.on].into_iter().chain(&mut self.aside).filter(|s| !s.taken).for_each(|s| s.altered = false);
        Some(Kept { shown, rect })
    }
}

#[cfg(test)]
#[path = "effects_test.rs"]
mod test;
