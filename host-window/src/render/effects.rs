//! The shaders of client mods on the world (`specs/client-lua.md`, section 4.16): effects, which give the whole picture anew, and shapes,
//! which are drawn on it.

use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use wgpu::naga;

use super::bytes::Bytes;
use super::draw::cut;
use super::heights::{Heights, Reads};
use super::pictures::{Drawn, Halving, ModPicture, Own, MOST, MOST_OF_ALL};
use super::pipelines::keep_by_alpha;
use super::{onto, texture, GpuRenderer, COLOUR, FACES, HEIGHT, UNITS};

/// The largest shader file, and the largest value in one, in bytes.
const LARGEST_FILE: usize = 65536;
const LARGEST_VALUE: u32 = 65536;
/// The settings a shader can read: all that a mod can have.
const SETTINGS: usize = 64;
/// The most pictures of its mod's own that a shader reads. With btm's 8 textures these are the 16 that a stage has on every adapter.
pub const READS: usize = 8;
/// Where the bindings of these start, and those of their samplers. btm's own come before them.
const PICTURES: usize = 32;
const SAMPLERS: usize = PICTURES + READS;
/// The most a script gives an effect for a frame, in bytes: 256 `vec4<f32>`; and shapes: 65536.
const SENT: usize = 4096;
const SENT_SHAPES: usize = 1 << 20;
/// The most shapes that a shader draws in a frame, and the most corners of one.
const SHAPES: u32 = 65536;
const CORNERS: u32 = 36;
/// A mod whose shaders take longer than this in a frame is slow, and is switched off once it was slow for `SUSTAINED` longer than not.
const SLOW: Duration = Duration::from_millis(10);
/// The same on a dedicated adapter, which has memory of its own and draws nothing but this.
const SLOW_DEDICATED: Duration = Duration::from_millis(20);
const SUSTAINED: Duration = Duration::from_secs(3);

const INPUTS: &str = concat!(include_str!("inputs.wgsl"), include_str!("normals.wgsl"), include_str!("pictures.wgsl"));
/// What an effect has besides, and what calls it.
const EFFECT: [&str; 2] = [include_str!("effect.wgsl"), concat!(include_str!("effect_entry.wgsl"), include_str!("whole_entry.wgsl"))];
/// The same of shapes, and of solid ones.
const BLENDED: [&str; 2] = [include_str!("shapes.wgsl"), concat!(include_str!("shapes_entry.wgsl"), include_str!("blended_entry.wgsl"))];
const SOLID: [&str; 2] = [include_str!("shapes.wgsl"), concat!(include_str!("shapes_entry.wgsl"), include_str!("solid_entry.wgsl"))];
/// What calls them when they draw into a picture of the mod's: an effect that gives three numbers or four, shapes that are blended over
/// what is there, and those whose four numbers are added or compared as they are.
const EFFECT_INTO: &str = concat!(include_str!("effect_entry.wgsl"), include_str!("into_entry.wgsl"));
const SHAPES_INTO: &str = concat!(include_str!("shapes_entry.wgsl"), include_str!("into_entry.wgsl"));
const THREE: &str = "@fragment fn btm_fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> { return btm_held(vec4<f32>(effect(btm_place(p.xy)), 1.0)); }";
const FOUR: &str = "@fragment fn btm_fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> { return btm_held(effect(btm_place(p.xy))); }";
const OVER: &str = "@fragment fn btm_fs(v: BtmBetween) -> @location(0) vec4<f32> { let c = paint(btm_point(v)); let a = clamp(c.a, 0.0, 1.0); return btm_held(vec4<f32>(c.rgb * a, a)); }";
const EACH: &str = "@fragment fn btm_fs(v: BtmBetween) -> @location(0) vec4<f32> { return btm_held(paint(btm_point(v))); }";

/// A mod's shaders in a frame.
pub struct ModEffects<'a> {
    pub name: &'a str,
    pub settings: &'a [i32],
    pub shaders: Vec<ModShader<'a>>,
    pub pictures: Vec<ModPicture<'a>>,
}

pub struct ModShader<'a> {
    pub name: &'a str,
    /// The same `Arc` in each frame.
    pub text: &'a Arc<Vec<u8>>,
    pub on: bool,
    pub at: At,
    pub draws: Draws,
    /// The place in the mod's pictures of the one that it draws into. None: the world.
    pub into: Option<u8>,
    /// Those of the ones that it reads.
    pub from: [Option<u8>; READS],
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
    /// The colour is added, and the larger alpha stays: only for a picture of the mod's, as the world has no alpha.
    AddMax,
    /// It takes the place of what is there, the alpha as well. The same holds of it.
    Set,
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
    /// The bindings that it uses, a bit each.
    used: u64,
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

/// A function's name, the names and types of what it takes, and the types that it may give.
type Signature = (&'static str, &'static [(&'static str, &'static str)], &'static [&'static str]);

/// Why a mod's file is not one that btm runs, if it is not. It may draw `into` a picture of the mod's, and read some with `from`.
fn check(file: &[u8], place: At, draws: Draws, into: bool, from: bool) -> Result<Checked, String> {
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
        Draws::Shapes(_, Blend::Solid) if into => return Err("solid shapes have a height, and a picture has none".into()),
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
        Draws::Effect => &[("effect", &[("at", "vec2<f32>")], if into { &["vec3<f32>", "vec4<f32>"] } else { &["vec3<f32>"] })],
        Draws::Shapes(_, blend) => &[
            ("corner", &[("shape", "i32"), ("corner", "i32")], &["BtmCorner"]),
            ("paint", &[("p", "BtmPoint")], if blend == Blend::Solid { &["BtmSolid"] } else { &["vec4<f32>"] }),
        ],
    };
    let mut given = "";
    for (name, takes, gives) in functions {
        let result = |f: &naga::Function| f.result.as_ref().and_then(|r| gives.iter().find(|g| **g == spelled(r.ty)).copied());
        let fits = |f: &naga::Function| if f.arguments.iter().map(|a| spelled(a.ty)).eq(takes.iter().map(|t| t.1)) { result(f) } else { None };
        let Some(found) = module.functions.iter().filter(|(_, f)| f.name.as_deref() == Some(name)).find_map(|(_, f)| fits(f)) else {
            let takes: Vec<String> = takes.iter().map(|(name, ty)| format!("{name}: {ty}")).collect();
            return Err(format!("it has no fn {name}({}) -> {}", takes.join(", "), gives.join(" or ")));
        };
        given = found;
    }
    let (entry, last) = match draws {
        _ if !into => (entry, ""),
        Draws::Effect => (EFFECT_INTO, if given == "vec4<f32>" { FOUR } else { THREE }),
        Draws::Shapes(_, Blend::Over) => (SHAPES_INTO, OVER),
        Draws::Shapes(..) => (SHAPES_INTO, EACH),
    };

    let text = format!("{own}\n{INPUTS}{more}{entry}{last}");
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
    if !from && (0..READS).any(|k| read(&format!("btm_picture_{k}"))) {
        return Err("it reads btm_picture, and its part has no \"reads\" that names one".into());
    }
    let used = module.global_variables.iter().filter(|(h, _)| ours.iter().any(|e| !e[*h].is_empty())).filter_map(|(_, v)| Some(v.binding?.binding));
    let used = used.fold(0, |all, i| all | 1u64.checked_shl(i).unwrap_or(0));
    Ok(Checked { text, reads, used })
}

/// The places in `Given::drawn` of what solid shapes give beside their colour: how high they are, which way they face, and that they are
/// no unit.
const GIVES: [usize; 3] = [0, 1, 3];

/// A shader's pipelines, and what is bound for them.
struct Pipes {
    layout: wgpu::BindGroupLayout,
    used: u64,
    plain: wgpu::RenderPipeline,
    /// Of solid shapes: with the targets of `GIVES` too.
    with_more: Option<wgpu::RenderPipeline>,
    /// What is a shader's own in a frame, whatever its script sends.
    own: wgpu::Buffer,
}

struct Loaded {
    name: String,
    text: Arc<Vec<u8>>,
    at: At,
    draws: Draws,
    into: Option<u8>,
    from: [Option<u8>; READS],
    /// None: it failed, and is off.
    pipes: Option<Pipes>,
    reads: Reads,
    data: Vec<u8>,
    shapes: u32,
    /// Where the data goes, once there was any.
    sent: Option<wgpu::Buffer>,
    on: bool,
    /// It works, and reads a picture that isn't there for it: see `Mod::follow`.
    misled: bool,
    /// The player was told so.
    told: bool,
}

impl Loaded {
    fn works(&self) -> bool {
        self.on && self.pipes.is_some() && !self.misled
    }

    fn solid(&self) -> bool {
        matches!(self.draws, Draws::Shapes(_, Blend::Solid))
    }

    /// The places in the mod's pictures of those that it draws into or reads.
    fn pictures(&self) -> impl Iterator<Item = usize> + '_ {
        [self.into].into_iter().chain(self.from).flatten().map(usize::from)
    }

    fn reads_its_own(&self) -> bool {
        self.into.is_some() && self.from.contains(&self.into)
    }
}

fn limit_on(adapter: wgpu::DeviceType) -> Duration {
    if adapter == wgpu::DeviceType::DiscreteGpu { SLOW_DEDICATED } else { SLOW }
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

/// Marks the times of a mod's passes at a place: when the first starts and the last ends.
pub(super) struct Clock<'a> {
    timer: Option<&'a Timer>,
    at: At,
    begun: Cell<bool>,
}

impl Clock<'_> {
    pub(super) fn pass(&self, last: bool) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let (first, i) = (!self.begun.replace(true), 2 * self.at as u32);
        let query_set = &self.timer.filter(|_| first || last)?.set;
        Some(wgpu::RenderPassTimestampWrites { query_set, beginning_of_pass_write_index: first.then_some(i), end_of_pass_write_index: last.then_some(i + 1) })
    }
}

struct Mod {
    name: String,
    shaders: Vec<Loaded>,
    pictures: Vec<Own>,
    settings: Vec<i32>,
    timer: Option<Timer>,
    /// How long they took in the last frame that was timed, while they are in use.
    took: Option<Duration>,
    slow: Slow,
    /// The view of the last frame is drawn again.
    again: bool,
    /// The player had one of them switched on in the last frame.
    used: bool,
    /// It was too slow. The next match, or the player's switch off and on, starts it again.
    off: bool,
}

impl Mod {
    /// Its shaders that are switched on, and work.
    fn in_use(&self) -> impl Iterator<Item = &Loaded> {
        self.shaders.iter().filter(|s| !self.off && s.works())
    }

    /// Those that run in this frame. One with no shapes to draw does not.
    fn running(&self) -> impl Iterator<Item = &Loaded> {
        self.in_use().filter(|s| s.draws == Draws::Effect || s.shapes > 0)
    }

    fn running_at(&self, at: At) -> impl Iterator<Item = &Loaded> {
        // a picture that is kept goes on by the game's frames, not by those in between
        self.running().filter(move |s| s.at == at && !(self.again && s.into.is_some_and(|p| self.pictures[p as usize].keep)))
    }

    /// Finds the shaders that read a picture which would show them only the zeros of a step that is missing: one that is switched on and draws
    /// into it failed, or is such a one itself, and no other that works does. They are off for as long as that is so. Gives a line for each the
    /// first time.
    fn follow(&mut self) -> Vec<String> {
        self.shaders.iter_mut().for_each(|s| s.misled = false);
        let mut said = Vec::new();
        while let Some((i, p, by)) = self.misled() {
            let picture = self.pictures.get(p as usize).map_or("", |p| &p.name);
            let line = format!("mod {}: the shader {} is off: it reads the picture {picture}, and {}, which draws into it, is off", self.name, self.shaders[i].name, self.shaders[by].name);
            let s = &mut self.shaders[i];
            s.misled = true;
            if !std::mem::replace(&mut s.told, true) {
                said.push(line);
            }
        }
        said
    }

    /// The next one of these: its place, the picture, and the place of the one that should have drawn it.
    fn misled(&self) -> Option<(usize, u8, usize)> {
        self.shaders.iter().enumerate().filter(|(_, s)| s.works()).find_map(|(i, s)| {
            s.from.iter().flatten().find_map(|p| {
                let mut into = self.shaders.iter().enumerate().filter(|(k, f)| *k != i && f.into == Some(*p) && f.on);
                let (by, first) = into.next()?;
                (!first.works() && into.all(|(_, f)| !f.works())).then_some((i, *p, by))
            })
        })
    }
}

/// What a pass draws on: a texture, and where in it the world is, or the whole of a picture, in its pixels.
struct Target<'a> {
    view: &'a wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
    corner: [u32; 2],
    size: (u32, u32),
    /// How many places that is.
    places: [f32; 2],
}

pub(super) struct Effects {
    sampler: wgpu::Sampler,
    /// Of a picture that goes on from its other side past the edge.
    repeating: wgpu::Sampler,
    /// What makes the levels of pictures, once one has some.
    halving: Option<Halving>,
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
    /// The most bytes that a mod's pictures take, and those of all mods.
    pub(super) most: [u64; 2],
}

/// What an error is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Of {
    /// All that read something at the place where it was.
    Place,
    /// The mod in this place.
    Mod(usize),
    /// This picture of its.
    Picture(usize, usize),
    /// All of its pictures: the adapter has no memory for one of them, and the others may have taken what the rest of the frame needs.
    Pictures(usize),
}

type Fault = (Of, String);

/// What a shader reads in a frame, beside what all are given.
#[derive(Default)]
struct Read<'a> {
    world: Option<&'a wgpu::TextureView>,
    /// `Heights::drawn`.
    drawn: [Option<&'a wgpu::TextureView>; 4],
    /// The mod's pictures, with their sizes in places.
    pictures: [Option<(&'a wgpu::TextureView, [f32; 2], &'a Own)>; READS],
}

impl Effects {
    fn new(device: &wgpu::Device) -> Effects {
        let nothing = |format| texture(device, "nothing", (1, 1), format, wgpu::TextureUsages::TEXTURE_BINDING).create_view(&Default::default());
        let sampler = |mode| {
            let linear = wgpu::FilterMode::Linear;
            let modes = wgpu::SamplerDescriptor { address_mode_u: mode, address_mode_v: mode, mag_filter: linear, min_filter: linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() };
            device.create_sampler(&wgpu::SamplerDescriptor { label: Some("effect"), ..modes })
        };
        Effects {
            sampler: sampler(wgpu::AddressMode::ClampToEdge),
            repeating: sampler(wgpu::AddressMode::Repeat),
            halving: None,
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
            limit: limit_on(device.adapter_info().device_type),
            most: [MOST, MOST_OF_ALL],
        }
    }

    /// Checks and compiles a mod's file, which may draw into a picture of this format. An error is the text for the player.
    fn make(&self, device: &wgpu::Device, s: &ModShader, into: Option<wgpu::TextureFormat>) -> Result<(Pipes, Reads), String> {
        let draws = s.draws;
        let checked = check(s.text, s.at, draws, into.is_some(), s.from != [None; READS])?;
        let pipes = scoped(device, || {
            let layout = layout_of(device, draws, checked.used);
            let bound = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("effect"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("effect"), source: wgpu::ShaderSource::Wgsl(checked.text.into()) });
            use wgpu::{BlendComponent as C, BlendFactor as F, BlendOperation as O};
            // the colour comes times its alpha, and the world stays opaque
            let (blend, solid) = match draws {
                Draws::Effect => (None, false),
                Draws::Shapes(_, blend) => {
                    let how = |dst_factor, operation| C { src_factor: F::One, dst_factor, operation };
                    let (over, add, max) = (how(F::OneMinusSrcAlpha, O::Add), how(F::One, O::Add), how(F::One, O::Max));
                    let how = match blend {
                        Blend::Over | Blend::Solid => Some((over, over)),
                        Blend::Add => Some((add, add)),
                        Blend::Max => Some((max, max)),
                        Blend::AddMax => Some((add, max)),
                        Blend::Set => None,
                    };
                    (how.map(|(color, alpha)| wgpu::BlendState { color, alpha }), blend == Blend::Solid)
                }
            };
            let colour = wgpu::ColorTargetState { format: into.unwrap_or(COLOUR), blend, write_mask: if blend.is_some() && into.is_none() { wgpu::ColorWrites::COLOR } else { wgpu::ColorWrites::ALL } };
            let [height, face, unit] = keep_by_alpha();
            let targets = [Some(colour), Some(height), Some(face), Some(unit)];
            let pipe = |targets| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("effect"),
                    layout: Some(&bound),
                    vertex: wgpu::VertexState { module: &module, entry_point: Some("btm_vs"), compilation_options: Default::default(), buffers: &[] },
                    fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("btm_fs"), compilation_options: Default::default(), targets }),
                    primitive: Default::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    multiview_mask: None,
                    cache: None,
                })
            };
            Pipes { plain: pipe(&targets[..1]), with_more: solid.then(|| pipe(&targets)), layout, used: checked.used, own: uniform_buffer(device, 32 + 4 * SETTINGS as u64 + 16 * READS as u64) }
        })?;
        Ok((pipes, checked.reads))
    }

    /// Switches off, for as long as their mods are loaded, the shaders that `which` says, by the mod's place, whether it is in use, and the shader.
    fn fail(&mut self, e: &str, which: impl Fn(usize, bool, &Loaded) -> bool) {
        for (i, m) in self.mods.iter_mut().enumerate() {
            for s in m.shaders.iter_mut().filter(|s| s.pipes.is_some() && which(i, s.on && !m.off, s)) {
                s.pipes = None;
                m.pictures.iter_mut().for_each(Own::drop_it);
                self.said.push(format!("mod {}: the shader {} is off: {e}", m.name, s.name));
            }
            self.said.extend(m.follow());
        }
    }

    /// Makes the pictures of the mods' own that the shaders at a place draw into and read.
    fn fit_pictures(&mut self, device: &wgpu::Device, at: At, view: Drawn) -> Result<(), Fault> {
        // what doesn't fit is made anew or not needed, and its memory is free for the others
        self.mods.iter_mut().flat_map(|m| &mut m.pictures).filter(|p| !p.fits(view)).for_each(Own::drop_it);
        let needed: Vec<_> = self.mods.iter().enumerate().flat_map(|(k, m)| m.running_at(at).flat_map(move |s| s.pictures().map(move |p| (k, p)))).collect();
        for (k, p) in needed {
            if self.mods[k].pictures[p].fits(view) {
                continue;
            }
            let taken = |m: &Mod| m.pictures.iter().map(Own::taken).sum::<u64>();
            let (own, more) = (taken(&self.mods[k]), self.mods[k].pictures[p].bytes(view));
            let all = self.mods.iter().map(taken).sum::<u64>();
            let mib = |b: u64| b.div_ceil(1 << 20);
            let large = format!("in a view of {} by {} pixels", view.pixels.0, view.pixels.1);
            let refused = if own + more > self.most[0] {
                Err((Of::Picture(k, p), format!("with it the mod's pictures take {} MiB {large}, and may take {}", mib(own + more), mib(self.most[0]))))
            } else if all + more > self.most[1] {
                Err((Of::Picture(k, p), format!("with it the pictures of all mods take {} MiB {large}, and may take {}", mib(all + more), mib(self.most[1]))))
            } else {
                self.mods[k].pictures[p].make(device, view, &mut self.halving).map_err(|e| (Of::Pictures(k), e))
            };
            refused.map_err(|(of, e)| (of, format!("there is no memory for the picture {}: {e}", self.mods[k].pictures[p].name)))?;
        }
        Ok(())
    }

    /// Makes the pictures that the shaders at a place share: `worlds` of the world, which is `size` large.
    fn fit(&mut self, device: &wgpu::Device, at: At, worlds: usize, size: (u32, u32), given: &Given) -> Result<(), String> {
        use wgpu::TextureUsages as U;
        if self.worlds.first().is_some_and(|t| (t.width(), t.height()) != size) {
            self.worlds.clear();
        }
        while self.worlds.len() < worlds {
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
        let (map, on_world) = (running().any(|s| s.reads.map), running().any(|s| s.into.is_none()));
        // an effect that reads one picture of it draws the next, unless it is the last to read it
        let turns = running().skip_while(|e| !(e.reads.world && e.draws == Draws::Effect && e.into.is_none())).skip(1).any(|e| e.reads.world);
        let view = Drawn { places: (w, h), pixels: size };
        self.fit(device, at, if turns { 2 } else { left.min(1) }, size, given).map_err(|e| (Of::Place, e))?;
        self.fit_pictures(device, at, view)?;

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
        // where the world is so far: in the frame, or in one of `worlds` when a shader that is to come reads it there
        let mut now: Option<usize> = None;
        // the first of `worlds` has what is in the frame
        let mut copied = false;
        for (k, m) in self.mods.iter().enumerate().filter(|(_, m)| m.running_at(at).next().is_some()) {
            // each mod's passes are sent by themselves, so that an error is known to be its own
            let mut enc = device.create_command_encoder(&Default::default());
            let timer = m.timer.as_ref().filter(|t| t.state.load(Ordering::Acquire) == IDLE);
            let clock = Clock { timer, at, begun: Cell::new(false) };
            let passes = m.running_at(at).count();
            scoped(device, || {
                for (i, e) in m.running_at(at).enumerate() {
                    let mut read = None;
                    if e.reads.world {
                        left -= 1;
                        if now.is_none() && !std::mem::replace(&mut copied, true) {
                            enc.copy_texture_to_texture(in_frame(target), self.worlds[0].as_image_copy(), extent);
                        }
                        read = Some(now.unwrap_or(0));
                    }
                    // all of these are there when a solid one runs and a shader reads one of them
                    let more = GIVES.map(|i| drawn[i].as_ref());
                    let more = more.iter().all(|t| t.is_some() && e.solid()).then_some(more);
                    match (e.draws, now) {
                        _ if e.into.is_some() => {}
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
                    let own = |p: u8| &m.pictures[p as usize];
                    let read = Read {
                        world: read.map(|i| &worlds[i]),
                        drawn: read_drawn,
                        pictures: e.from.map(|p| p.and_then(|p| Some((own(p).held(&mut enc, &clock)?, own(p).places(view.places), own(p))))),
                    };
                    let into = e.into.and_then(|p| Some((own(p).next(&mut enc, e.draws == Draws::Effect, e.reads_its_own())?, own(p).places(view.places))));
                    let (load, places) = (wgpu::LoadOp::Load, [w as f32, h as f32]);
                    let on = match (into, now) {
                        (Some((on, places)), _) => Target { view: on.view, load: on.load, corner: [0; 2], size: on.pixels, places },
                        (None, None) => Target { view: &frame, load, corner: [x * s, y * s], size, places },
                        (None, Some(i)) => Target { view: &worlds[i], load, corner: [0; 2], size, places },
                    };
                    copied &= e.into.is_some();
                    let Some(pipes) = &e.pipes else { continue };
                    let group = self.bind(device, queue, (m, e, pipes), &on, read, given, [x * s, y * s]);
                    let mut targets = vec![onto(on.view, on.load)];
                    targets.extend(more.into_iter().flatten().flatten().map(|t| onto(t, wgpu::LoadOp::Load)));
                    let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some(&e.name),
                        color_attachments: &targets,
                        timestamp_writes: clock.pass(i + 1 == passes),
                        ..Default::default()
                    });
                    let ([left, top], (w, h)) = (on.corner, on.size);
                    pass.set_viewport(left as f32, top as f32, w as f32, h as f32, 0.0, 1.0);
                    pass.set_scissor_rect(left, top, w, h);
                    pass.set_pipeline(pipes.with_more.as_ref().filter(|_| more.is_some()).unwrap_or(&pipes.plain));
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
            .map_err(|e| (Of::Mod(k), e))?;
        }
        // the last that read it drew into a picture of its own
        if let Some(from) = now {
            scoped(device, || {
                let mut enc = device.create_command_encoder(&Default::default());
                enc.copy_texture_to_texture(self.worlds[from].as_image_copy(), in_frame(target), extent);
                queue.submit([enc.finish()]);
            })
            .map_err(|e| (Of::Place, e))?;
        }
        for m in &mut self.mods {
            let ran = m.running_at(at).next().is_some();
            if let Some(t) = m.timer.as_mut().filter(|t| ran && t.state.load(Ordering::Acquire) == IDLE) {
                t.places |= 1 << at as u32;
            }
        }
        Ok(on_world.then_some(rect))
    }

    /// Sends what is a shader's own in this frame, and binds what it reads. `corner` is the world's in what is drawn beside it.
    #[allow(clippy::too_many_arguments)]
    fn bind<'a>(&'a self, device: &wgpu::Device, queue: &wgpu::Queue, (m, e, pipes): (&Mod, &Loaded, &Pipes), on: &Target, read: Read<'a>, given: &Given<'a>, corner: [u32; 2]) -> wgpu::BindGroup {
        let mut b = Bytes::default();
        b.f32s(&on.corner.map(|c| c as f32));
        b.f32s(&corner.map(|c| c as f32));
        let [across, down] = on.places;
        b.f32s(&[on.size.0 as f32 / across, on.size.1 as f32 / down, across, down]);
        b.u32s(&std::array::from_fn::<u32, SETTINGS, _>(|k| m.settings.get(k).map_or(0, |v| *v as u32)));
        read.pictures.iter().map(|p| p.map_or(([1.0; 2], false), |p| (p.1, p.2.repeat))).for_each(|([w, h], repeat)| b.f32s(&[w, h, repeat as u8 as f32, 0.0]));
        queue.write_buffer(&pipes.own, 0, &b.0);
        let sent = e.sent.as_ref().filter(|_| e.draws != Draws::Effect || !e.data.is_empty());
        if let Some(sent) = sent {
            let mut b = Bytes::default();
            b.u32s(&[(e.data.len() / 16) as u32, e.shapes, 0, 0]);
            b.0.extend(&e.data);
            queue.write_buffer(sent, 0, &b.0);
        }
        let texture = |t: Option<&'a wgpu::TextureView>| wgpu::BindingResource::TextureView(t.unwrap_or(&self.no_picture));
        let [heights, faces, ground, units] = read.drawn.map(texture);
        let [tile_map, tiles] = given.map.map_or([&self.no_tiles; 2], |m| m.1).map(wgpu::BindingResource::TextureView);
        let all = [
            texture(read.world),
            heights,
            wgpu::BindingResource::Sampler(&self.sampler),
            self.view.as_entire_binding(),
            pipes.own.as_entire_binding(),
            sent.unwrap_or(&self.nothing_sent).as_entire_binding(),
            faces,
            ground,
            texture(given.cells),
            tile_map,
            tiles,
            self.map.as_entire_binding(),
            units,
        ];
        let own = read.pictures.iter().enumerate().flat_map(|(k, p)| {
            let sampler = if p.is_some_and(|p| p.2.repeat) { &self.repeating } else { &self.sampler };
            [(PICTURES + k, texture(p.map(|p| p.0))), (SAMPLERS + k, wgpu::BindingResource::Sampler(sampler))]
        });
        let entries: Vec<_> = all.into_iter().enumerate().chain(own).filter(|(i, _)| pipes.used >> i & 1 != 0).map(|(i, resource)| wgpu::BindGroupEntry { binding: i as u32, resource }).collect();
        device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("effect"), layout: &pipes.layout, entries: &entries })
    }

    /// The frame's passes are all submitted.
    pub(super) fn end_frame(&self) {
        self.mods.iter().filter_map(|m| m.timer.as_ref()).for_each(Timer::ask);
    }
}

/// What is bound for a shader: of all that there is what it uses, as a stage has only so many textures.
fn layout_of(device: &wgpu::Device, draws: Draws, used: u64) -> wgpu::BindGroupLayout {
    let picture = |filterable| wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
    let whole = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Uint, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
    let buffer = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
    let (uniform, sampler) = (buffer(wgpu::BufferBindingType::Uniform), wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering));
    // a script gives shapes more than a uniform buffer holds
    let sent = if draws == Draws::Effect { uniform } else { buffer(wgpu::BufferBindingType::Storage { read_only: true }) };
    let types = [picture(true), picture(false), sampler, uniform, uniform, sent, picture(false), picture(false), picture(true), whole, whole, uniform, picture(false)];
    let own = (0..READS).flat_map(|k| [(PICTURES + k, picture(true)), (SAMPLERS + k, sampler)]);
    let types = types.into_iter().enumerate().chain(own).filter(|(i, _)| used >> i & 1 != 0);
    let entries: Vec<_> = types.map(|(i, ty)| wgpu::BindGroupLayoutEntry { binding: i as u32, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty, count: None }).collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("effect"), entries: &entries })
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
            Some(_) if m.shaders[i].misled => Became::Failed,
            Some(_) => Became::Runs,
        })
    }

    /// How long the shaders of the mod `m` took together in the last frame that the adapter timed, if it did and they are in use.
    pub fn took(&self, m: usize) -> Option<Duration> {
        self.effects.as_ref()?.mods.get(m)?.took
    }

    /// How long the shaders of the mod `m` may take together in a frame before it is slow, where the adapter can time them.
    pub fn may_take(&self, m: usize) -> Option<Duration> {
        let fx = self.effects.as_ref()?;
        fx.mods.get(m)?.timer.as_ref().map(|_| fx.limit)
    }

    /// How often the picture `i` of the mod `m` was made since the last call. It is all 0 then.
    pub fn take_made(&self, m: usize, i: usize) -> u32 {
        self.effects.as_ref().and_then(|fx| fx.mods.get(m)?.pictures.get(i)).map_or(0, Own::take_times)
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
        let alike = |a: &Loaded, b: &ModShader| Arc::ptr_eq(&a.text, b.text) && (a.at, a.draws, a.into, a.from) == (b.at, b.draws, b.into, b.from);
        let same = |m: &Mod, n: &ModEffects| {
            let shaders = m.shaders.len() == n.shaders.len() && m.shaders.iter().zip(&n.shaders).all(|(a, b)| alike(a, b));
            m.name == n.name && shaders && m.pictures.len() == n.pictures.len() && m.pictures.iter().zip(&n.pictures).all(|(a, b)| a.is(b))
        };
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
                let small = match s.draws {
                    Draws::Effect => s.sent.is_none() && !s.data.is_empty(),
                    _ => s.shapes > 0 && s.sent.as_ref().is_none_or(|b| b.size() < 16 + s.data.len() as u64),
                };
                if small && s.pipes.is_some() {
                    let made = scoped(&self.device, || match s.draws {
                        Draws::Effect => uniform_buffer(&self.device, 16 + SENT as u64),
                        _ => storage_buffer(&self.device, s.data.len()),
                    });
                    match made {
                        Ok(b) => s.sent = Some(b),
                        Err(e) => {
                            s.pipes = None;
                            fx.said.push(format!("mod {}: the shader {} is off: there is no memory for its numbers: {e}", m.name, s.name));
                        }
                    }
                }
            }
            // the player's settings may have changed which of them are in use
            fx.said.extend(m.follow());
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
            m.again = false;
            for (i, p) in m.pictures.iter_mut().enumerate() {
                let used = !m.off && m.shaders.iter().any(|s| s.works() && s.pictures().any(|q| q == i));
                match p.keep {
                    _ if new_match || !used => p.drop_it(),
                    true => {}
                    false => p.clear(),
                }
            }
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
        let twice = |i: usize| m.shaders.iter().any(|s| s.into == Some(i as u8) && s.from.contains(&s.into));
        let pictures: Vec<_> = m.pictures.iter().enumerate().map(|(i, p)| Own::new(p, twice(i))).collect();
        if m.pictures.iter().any(|p| p.levels > 1) {
            // now, as a pipeline that is compiled in a battle holds it up. An error comes again when a picture is made, which tells the player
            let _ = Halving::ready(&self.device, &mut fx.halving);
        }
        for s in &m.shaders {
            let into = s.into.and_then(|p| pictures.get(p as usize)).map(Own::format);
            let mut made = fx.make(&self.device, s, into);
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
            shaders.push(Loaded { name: s.name.to_string(), text: s.text.clone(), at: s.at, draws: s.draws, into: s.into, from: s.from, pipes, reads, data: Vec::new(), shapes: 0, sent: None, on: false, misled: false, told: false });
        }
        Mod { name: m.name.to_string(), shaders, pictures, settings: Vec::new(), timer: scoped(&self.device, || Timer::new(&self.device)).ok().flatten(), took: None, slow: Slow::default(), again: false, used: false, off: false }
    }

    fn ready_for(&mut self, reads: Reads) -> Result<(), String> {
        if self.heights.is_none() {
            self.heights = Some(scoped(&self.device, || Heights::new(&self.device, &self.pipes))?);
        }
        self.heights.as_mut().map_or(Ok(()), |h| h.ready(&self.device, &self.pipes, reads))
    }

    /// The adapter can't draw the heights, or what else comes with them: the shaders that read any are off, also those not in use, as they
    /// aren't made again.
    /// The view of the last frame is about to be drawn again: what the shaders have for one frame alone is blank. Whether any run.
    pub fn effects_again(&mut self) -> bool {
        self.shows = super::Shows::Other;
        if let Some(h) = &mut self.heights {
            h.blank = true;
        }
        for m in self.effects.iter_mut().flat_map(|fx| &mut fx.mods) {
            m.again = true;
            m.pictures.iter_mut().filter(|p| !p.keep).for_each(Own::clear);
        }
        self.has_effects()
    }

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
        if let Err((of, e)) = &drawn {
            fx.fail(e, |i, used, s| match *of {
                Of::Place => used && s.at == at && s.reads != Reads::default(),
                Of::Mod(k) => used && i == k,
                Of::Picture(k, p) => i == k && s.pictures().any(|q| q == p),
                Of::Pictures(k) => used && i == k && s.pictures().next().is_some(),
            });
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
