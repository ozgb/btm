//! The shaders of client mods on the finished world (`specs/client-lua.md`, section 4.16).

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use wgpu::naga;

use super::bytes::Bytes;
use super::draw::cut;
use super::heights::Heights;
use super::{onto, read_texture, texture, GpuRenderer, Screen, COLOUR, HEIGHT};

/// The largest shader file, and the largest value in one, in bytes.
const LARGEST_FILE: usize = 65536;
const LARGEST_VALUE: u32 = 65536;
/// The settings a shader can read: all that a mod can have.
const SETTINGS: usize = 64;
/// The most a script gives a shader for a frame, in bytes: 256 `vec4<f32>`.
const SENT: usize = 4096;
/// A mod whose shaders take longer than this in a frame is slow, and is switched off once it was slow for this much longer than not.
const SLOW: Duration = Duration::from_millis(10);
const SUSTAINED: Duration = Duration::from_secs(3);

const INPUTS: &str = include_str!("inputs.wgsl");
const ENTRY: &str = include_str!("entry.wgsl");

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
    /// What the mod's script gives it for this frame: `vec4<f32>`s.
    pub data: &'a [u8],
}

/// What became of a shader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Became {
    Runs,
    Failed,
    Slow,
}

/// What a frame shows of the world.
#[derive(Clone)]
pub struct World {
    /// x0, y0, x1, y1 in the frame, the last two exclusive.
    pub rect: [i32; 4],
    /// The map's point at the rectangle's corner.
    pub camera: (i32, i32),
    /// The match's time in seconds.
    pub time: f32,
}

/// A file that may run: with btm's part, and whether it reads the heights.
#[derive(Debug)]
struct Checked {
    text: String,
    heights: bool,
}

/// Why a mod's file is not one that btm runs, if it is not.
fn check(file: &[u8]) -> Result<Checked, String> {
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

    let module = parse(&format!("{own}\n{INPUTS}"))?;
    let vector = |ty: naga::Handle<naga::Type>, size| module.types[ty].inner == naga::TypeInner::Vector { size, scalar: naga::Scalar::F32 };
    let effect = module.functions.iter().find(|(_, f)| f.name.as_deref() == Some("effect")).map(|(_, f)| f);
    let fits = |f: &naga::Function| {
        matches!(&f.arguments[..], [a] if vector(a.ty, naga::VectorSize::Bi)) && f.result.as_ref().is_some_and(|r| vector(r.ty, naga::VectorSize::Tri))
    };
    if !effect.is_some_and(fits) {
        return Err("it has no fn effect(at: vec2<f32>) -> vec3<f32>".into());
    }

    let text = format!("{own}\n{INPUTS}{ENTRY}");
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
    let Some(entry) = module.entry_points.iter().position(|e| e.name == "btm_fs") else { return Err("it has no btm_fs".into()) };
    let used = info.get_entry_point(entry);
    if used.may_kill {
        return Err("it uses discard, and an effect gives each pixel a colour".into());
    }
    let heights = module.global_variables.iter().any(|(h, v)| v.name.as_deref() == Some("btm_depth_picture") && !used[h].is_empty());
    Ok(Checked { text, heights })
}

struct Loaded {
    name: String,
    text: Arc<Vec<u8>>,
    /// None: it failed, and is off.
    pipe: Option<wgpu::RenderPipeline>,
    heights: bool,
    own: wgpu::Buffer,
    data: Vec<u8>,
    /// Where the data goes, once there was any.
    sent: Option<wgpu::Buffer>,
    on: bool,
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
    set: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    read: wgpu::Buffer,
    state: Arc<AtomicU8>,
    last: Instant,
}

impl Timer {
    fn new(device: &wgpu::Device) -> Option<Timer> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        use wgpu::BufferUsages as U;
        let buffer = |usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some("effect time"), size: 16, usage, mapped_at_creation: false });
        Some(Timer {
            set: device.create_query_set(&wgpu::QuerySetDescriptor { label: Some("effect time"), ty: wgpu::QueryType::Timestamp, count: 2 }),
            resolved: buffer(U::QUERY_RESOLVE | U::COPY_SRC),
            read: buffer(U::COPY_DST | U::MAP_READ),
            state: Arc::new(AtomicU8::new(IDLE)),
            last: Instant::now(),
        })
    }

    /// The time of the frame timed last, once it is here.
    fn take(&mut self, period: f32) -> Option<Duration> {
        match self.state.load(Ordering::Acquire) {
            READY => {}
            FAILED => {
                self.state.store(IDLE, Ordering::Release);
                return None;
            }
            _ => return None,
        }
        let took = self.read.slice(..).get_mapped_range().ok().map(|b| {
            let [from, to]: [u64; 2] = std::array::from_fn(|i| u64::from_le_bytes(std::array::from_fn(|k| b[i * 8 + k])));
            Duration::from_nanos((to.saturating_sub(from) as f64 * period as f64) as u64)
        });
        self.read.unmap();
        self.state.store(IDLE, Ordering::Release);
        took
    }

    /// Asks for the time of the passes just submitted.
    fn ask(&self) {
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
    slow: Slow,
    /// It was too slow. The next match, or the player's switch off and on, starts it again.
    off: bool,
}

impl Mod {
    /// Its shaders that run in this frame.
    fn running(&self) -> impl Iterator<Item = &Loaded> {
        self.shaders.iter().filter(|s| s.on && !self.off && s.pipe.is_some())
    }
}

pub(super) struct Effects {
    layout: wgpu::BindGroupLayout,
    pipe_layout: wgpu::PipelineLayout,
    sampler: wgpu::Sampler,
    view: wgpu::Buffer,
    /// In the place of the heights when no shader reads them.
    no_heights: wgpu::TextureView,
    /// In the place of a script's numbers when it gave none: a count of 0.
    nothing_sent: wgpu::Buffer,
    /// The world as large as it is shown: first as it was before the effects, then the ones that they draw and read by turns.
    worlds: Vec<wgpu::Texture>,
    /// What they ran on in the last frame.
    ran: Option<(World, i32)>,
    mods: Vec<Mod>,
    /// What to tell the player.
    said: Vec<String>,
    pub(super) limit: Duration,
}

impl Effects {
    fn new(device: &wgpu::Device) -> Effects {
        let picture = |filterable| wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
        let uniform = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
        let types = [picture(true), picture(false), wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), uniform, uniform, uniform];
        let entries: Vec<_> = types.into_iter().enumerate().map(|(i, ty)| wgpu::BindGroupLayoutEntry { binding: i as u32, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None }).collect();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("effect"), entries: &entries });
        Effects {
            pipe_layout: device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("effect"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 }),
            layout,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor { label: Some("effect"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() }),
            view: uniform_buffer(device, 32),
            nothing_sent: uniform_buffer(device, 16 + SENT as u64),
            no_heights: texture(device, "no heights", (1, 1), HEIGHT, wgpu::TextureUsages::TEXTURE_BINDING).create_view(&Default::default()),
            worlds: Vec::new(),
            ran: None,
            mods: Vec::new(),
            said: Vec::new(),
            limit: SLOW,
        }
    }

    /// Checks and compiles a mod's file. An error is the text for the player.
    fn make(&self, device: &wgpu::Device, file: &[u8]) -> Result<(wgpu::RenderPipeline, bool), String> {
        let checked = check(file)?;
        let pipe = scoped(device, || {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("effect"), source: wgpu::ShaderSource::Wgsl(checked.text.into()) });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("effect"),
                layout: Some(&self.pipe_layout),
                vertex: wgpu::VertexState { module: &module, entry_point: Some("btm_vs"), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("btm_fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(COLOUR.into())],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        })?;
        Ok((pipe, checked.heights))
    }

    /// Runs them on the world in `target`, which is drawn `s` times its size, and gives the part of it that may have changed.
    fn draw(&mut self, (device, queue): (&wgpu::Device, &wgpu::Queue), target: &wgpu::Texture, s: u32, heights: Option<&wgpu::TextureView>, world: &World, sea: i32) -> Option<[i32; 4]> {
        let rect = cut(world.rect, [0, 0, (target.width() / s) as i32, (target.height() / s) as i32]);
        if rect[0] >= rect[2] || rect[1] >= rect[3] {
            return None;
        }
        let [x, y, w, h] = [rect[0], rect[1], rect[2] - rect[0], rect[3] - rect[1]].map(|v| v as u32);
        let size = (w * s, h * s);
        let count = self.mods.iter().flat_map(Mod::running).count();
        if self.worlds.first().is_some_and(|t| (t.width(), t.height()) != size) {
            self.worlds.clear();
        }
        use wgpu::TextureUsages as U;
        while self.worlds.len() < count.min(3) {
            self.worlds.push(texture(device, "world", size, COLOUR, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING | U::COPY_DST | U::COPY_SRC));
        }

        // a view whose corner is cut off starts that much further in the map
        let camera = [world.camera.0 + rect[0] - world.rect[0], world.camera.1 + rect[1] - world.rect[1]];
        let mut b = Bytes::default();
        b.f32s(&[camera[0] as f32, camera[1] as f32, w as f32, h as f32, world.time, sea as f32, s as f32, 0.0]);
        queue.write_buffer(&self.view, 0, &b.0);

        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x: x * s, y: y * s, z: 0 }, ..target.as_image_copy() },
            self.worlds[0].as_image_copy(),
            self.worlds[0].size(),
        );
        let frame = target.create_view(&Default::default());
        let worlds: Vec<_> = self.worlds.iter().map(|t| t.create_view(&Default::default())).collect();
        let mut done = 0;
        let mut timed = Vec::new();
        for m in &self.mods {
            let timer = m.timer.as_ref().filter(|t| t.state.load(Ordering::Acquire) == IDLE);
            let passes = m.running().count();
            for (i, e) in m.running().enumerate() {
                // the last one draws in the frame, whose other parts it leaves alone
                let last = done + 1 == count;
                let corner = [(x * s) as f32, (y * s) as f32];
                let mut b = Bytes::default();
                b.f32s(&if last { corner } else { [0.0; 2] });
                b.f32s(&corner);
                b.u32s(&std::array::from_fn::<u32, SETTINGS, _>(|k| m.settings.get(k).map_or(0, |v| *v as u32)));
                queue.write_buffer(&e.own, 0, &b.0);
                if let Some(sent) = e.sent.as_ref().filter(|_| !e.data.is_empty()) {
                    let mut b = Bytes::default();
                    b.u32s(&[(e.data.len() / 16) as u32, 0, 0, 0]);
                    b.0.extend(&e.data);
                    queue.write_buffer(sent, 0, &b.0);
                }
                let v = wgpu::BindingResource::TextureView;
                let all = [
                    v(&worlds[if done == 0 { 0 } else { 2 - done % 2 }]),
                    v(heights.unwrap_or(&self.no_heights)),
                    wgpu::BindingResource::Sampler(&self.sampler),
                    self.view.as_entire_binding(),
                    e.own.as_entire_binding(),
                    e.sent.as_ref().filter(|_| !e.data.is_empty()).unwrap_or(&self.nothing_sent).as_entire_binding(),
                ];
                let entries: Vec<_> = all.into_iter().enumerate().map(|(i, resource)| wgpu::BindGroupEntry { binding: i as u32, resource }).collect();
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("effect"), layout: &self.layout, entries: &entries });
                let (first, end) = (i == 0, i + 1 == passes);
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(&e.name),
                    color_attachments: &[onto(if last { &frame } else { &worlds[1 + done % 2] }, wgpu::LoadOp::Load)],
                    timestamp_writes: timer.filter(|_| first || end).map(|t| wgpu::RenderPassTimestampWrites {
                        query_set: &t.set,
                        beginning_of_pass_write_index: first.then_some(0),
                        end_of_pass_write_index: end.then_some(1),
                    }),
                    ..Default::default()
                });
                if last {
                    pass.set_viewport(corner[0], corner[1], size.0 as f32, size.1 as f32, 0.0, 1.0);
                    pass.set_scissor_rect(x * s, y * s, size.0, size.1);
                }
                if let Some(p) = &e.pipe {
                    pass.set_pipeline(p);
                }
                pass.set_bind_group(0, &group, &[]);
                pass.draw(0..3, 0..1);
                done += 1;
            }
            if let Some(t) = timer.filter(|_| passes > 0) {
                enc.resolve_query_set(&t.set, 0..2, &t.resolved, 0);
                enc.copy_buffer_to_buffer(&t.resolved, 0, &t.read, 0, 16);
                timed.push(t);
            }
        }
        queue.submit([enc.finish()]);
        timed.iter().for_each(|t| t.ask());
        Some(rect)
    }
}

fn uniform_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor { label: Some("effect"), size, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
}

/// Makes something on the device, whose errors are then this call's and not the program's. A compiler that panics is an error too.
fn scoped<T>(device: &wgpu::Device, make: impl FnOnce() -> T) -> Result<T, String> {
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
        Some(match m.shaders.get(i)?.pipe {
            None => Became::Failed,
            Some(_) if m.off => Became::Slow,
            Some(_) => Became::Runs,
        })
    }

    /// What there is to tell the player of the mods' shaders since the last call.
    pub fn messages(&mut self) -> Vec<String> {
        self.effects.as_mut().map_or(Vec::new(), |fx| std::mem::take(&mut fx.said))
    }

    /// The shaders of the frame that has begun, in the order they run. New ones are checked and compiled here, in use or not.
    pub fn set_effects(&mut self, mods: &[ModEffects], new_match: bool) {
        let Some(mut fx) = self.effects.take() else { return };
        fx.ran = None;
        let same = |m: &Mod, n: &ModEffects| m.name == n.name && m.shaders.len() == n.shaders.len() && m.shaders.iter().zip(&n.shaders).all(|(a, b)| Arc::ptr_eq(&a.text, b.text));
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
                s.data.clear();
                s.data.extend(&now.data[..now.data.len().min(SENT)]);
                if s.sent.is_none() && !s.data.is_empty() {
                    s.sent = Some(uniform_buffer(&self.device, 16 + SENT as u64));
                }
            }
            let running = m.running().next().is_some();
            if let Some(t) = &mut m.timer {
                if let Some(took) = t.take(period).filter(|_| running) {
                    let since = t.last.elapsed();
                    t.last = Instant::now();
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
                (m.off, m.slow) = (false, Slow::default());
            }
        }
        self.with_heights = fx.mods.iter().flat_map(Mod::running).any(|s| s.heights);
        if let Some(h) = &mut self.heights {
            h.blank = true;
        }
        self.shows = super::Shows::Other;
        self.effects = Some(fx);
    }

    fn load(&mut self, fx: &mut Effects, m: &ModEffects) -> Mod {
        let mut shaders = Vec::new();
        for s in &m.shaders {
            let mut made = fx.make(&self.device, s.text);
            if matches!(made, Ok((_, true))) && self.heights.is_none() {
                match scoped(&self.device, || Heights::new(&self.device, &self.pipes)) {
                    Ok(h) => self.heights = Some(h),
                    Err(e) => made = Err(format!("it reads the heights, which this adapter can't draw: {e}")),
                }
            }
            if let Err(e) = &made {
                fx.said.push(format!("mod {}: the shader {} is off: {e}", m.name, s.name));
            }
            let heights = matches!(made, Ok((_, true)));
            shaders.push(Loaded { name: s.name.to_string(), text: s.text.clone(), pipe: made.ok().map(|p| p.0), heights, own: uniform_buffer(&self.device, 16 + 4 * SETTINGS as u64), data: Vec::new(), sent: None, on: false });
        }
        Mod { name: m.name.to_string(), shaders, settings: Vec::new(), timer: Timer::new(&self.device), slow: Slow::default(), off: false }
    }

    /// Runs the mods' shaders on the world, which is drawn so far in the frame.
    pub fn run_effects(&mut self, world: &World) {
        if !self.has_effects() {
            return;
        }
        self.flush();
        let Some(mut fx) = self.effects.take() else { return };
        let heights = self.heights.as_ref().filter(|_| self.with_heights).map(Heights::view);
        let sea = self.terrain.as_ref().map_or(0, |t| t.map.sea);
        if let Some(a) = fx.draw((&self.device, &self.queue), &self.screen.flat, self.scale, heights.as_ref(), world, sea) {
            self.drew(a);
            fx.ran = Some((world.clone(), sea));
        }
        self.effects = Some(fx);
    }

    /// The last frame with the world as it was before the shaders ran, where they did: what stays on the screen when the rasteriser
    /// goes on from it. What was drawn over the world since shows where the frame isn't what the shaders give, so they run again here.
    pub(super) fn without_effects(&mut self) -> Option<Vec<u8>> {
        let (world, sea) = self.effects.as_mut()?.ran.take()?;
        self.flush();
        let mut fx = self.effects.take()?;
        let (device, queue, s) = (&self.device, &self.queue, self.scale);
        let mut shown = read_texture(device, queue, &self.screen.flat);
        let before = read_texture(device, queue, &fx.worlds[0]);
        let again = Screen::frame(device, (self.screen.flat.width(), self.screen.flat.height()));
        let rect = cut(world.rect, [0, 0, self.size.0 as i32, self.size.1 as i32]).map(|v| v as u32 * s);
        let mut enc = device.create_command_encoder(&Default::default());
        let to = wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x: rect[0], y: rect[1], z: 0 }, ..again.as_image_copy() };
        enc.copy_texture_to_texture(fx.worlds[0].as_image_copy(), to, fx.worlds[0].size());
        queue.submit([enc.finish()]);
        let heights = self.heights.as_ref().filter(|_| self.with_heights).map(Heights::view);
        fx.draw((device, queue), &again, s, heights.as_ref(), &world, sea);
        let after = read_texture(device, queue, &again);
        self.effects = Some(fx);
        let (across, wide) = (4 * self.screen.flat.width() as usize, 4 * (rect[2] - rect[0]) as usize);
        for (y, row) in before.chunks_exact(wide).enumerate() {
            let at = (rect[1] as usize + y) * across + 4 * rect[0] as usize;
            let (shown, after) = (&mut shown[at..at + wide], &after[at..at + wide]);
            for ((s, a), b) in shown.as_chunks_mut::<4>().0.iter_mut().zip(after.as_chunks::<4>().0).zip(row.as_chunks::<4>().0) {
                if s == a {
                    s.copy_from_slice(b);
                }
            }
        }
        Some(shown)
    }
}

#[cfg(test)]
#[path = "effects_test.rs"]
mod test;
