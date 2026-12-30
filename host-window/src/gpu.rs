//! The path from a finished frame to the screen, on the graphics adapter through `wgpu` (section 4.4).
//!
//! The 8-bit frame goes up as one texture of its size (640 by 480 unless resized) of one byte a pixel and the palette as a table of 256 entries. The
//! conversion step draws the three bytes of each pixel's entry, with alpha 255, into the *frame texture* (the same size, four
//! 8-bit unsigned normalised components). The scaling step draws the frame texture, nearest-neighbour, into a target at the
//! factor and offset of section 4.4. Neither step changes a byte: the targets are formats with no conversion. A frame shown at
//! a scale that is not whole (a match size other than 640 by 480, or a 640 by 480 frame filled to the window, `keys::set_fill`)
//! is not covered by section 4.4: it is drawn sharp-bilinear, whole blocks with their edges blended, so that its pixels are even.
//! A screen with a UI scale (`Fit::sharp`) is not blended where it is made larger: it is mostly text, which blending blurs.
//!
//! A picture under the frame (`Under`) is converted to a texture of its own. The frame's index texture then has a second byte a
//! pixel, not 0 where the picture shows; the frame texture has alpha 0 there, and the scaling step draws the picture at its own
//! scale behind it. A frame drawn on the adapter (`Frame`) can come with such a picture too, as a texture.
//!
//! With replaced player colours (`Players`) their pixels are drawn over the converted ones (`recolour`).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use wgpu::PowerPreference;

use crate::display::{Players, Under};
use crate::keys::Fit;
use crate::recolour::{Layer, Recolour};

pub const W: u32 = 640;
pub const H: u32 = 480;

const SHADER: &str = r#"
struct Params {
    offset: vec2<i32>,
    shown: vec2<i32>,
    border: vec4<f32>,
    cursor: i32,
    filtered: i32,
    under: i32,
    // Where the picture under the frame lies, in the frame texture's pixels, and the part of its texture that is the picture.
    rect: vec4<i32>,
    part: vec4<i32>,
}

@group(0) @binding(0) var index_tex: texture_2d<u32>;
@group(0) @binding(1) var palette_tex: texture_2d<u32>;

@group(1) @binding(0) var frame_tex: texture_2d<f32>;
@group(1) @binding(1) var cursor_tex: texture_2d<f32>;
@group(1) @binding(2) var<uniform> params: Params;
@group(1) @binding(3) var under_tex: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn convert(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let i = textureLoad(index_tex, vec2<i32>(pos.xy), 0);
    if (i.g != 0u) {
        return vec4<f32>(0.0);
    }
    let c = textureLoad(palette_tex, vec2<i32>(i32(i.r), 0), 0);
    return vec4<f32>(f32(c.r), f32(c.g), f32(c.b), 255.0) / 255.0;
}

// A pixel of the picture shown: the frame's, or the cursor's where the cursor has one (its layer has the frame's own size, where
// the frame's picture may be drawn larger). The cursor is laid over the frame here,
// before the scaling, so that it is made larger as the frame is (filtered too, at a scale that is not whole).
fn shown_texel(i: vec2<i32>) -> vec4<f32> {
    var c = textureLoad(frame_tex, i, 0);
    if (params.cursor != 0) {
        let k = textureLoad(cursor_tex, i * vec2<i32>(textureDimensions(cursor_tex)) / vec2<i32>(textureDimensions(frame_tex)), 0);
        if (k.a > 0.5) {
            c = vec4<f32>(k.rgb, 1.0);
        }
    }
    return c;
}

// A scale that is not whole: each frame pixel is a block of k by k (k the whole part of the scale, at least 1), and only the
// edges between blocks are blended, linearly, so the picture is as sharp as a whole scale allows and its pixels come out even.
fn sharp_bilinear(p: vec2<i32>, dims: vec2<i32>) -> vec4<f32> {
    let s = vec2<f32>(params.shown) / vec2<f32>(dims);
    let texel = (vec2<f32>(p) + 0.5) / s;
    let k = max(floor(s), vec2<f32>(1.0));
    let base = floor(texel);
    let d = texel - base - 0.5;
    let r = 0.5 - 0.5 / k;
    let at = base + (d - clamp(d, -r, r)) * k;
    let i0 = vec2<i32>(floor(at));
    let t = at - floor(at);
    let top = dims - 1;
    let a = shown_texel(clamp(i0, vec2<i32>(0), top));
    let b = shown_texel(clamp(i0 + vec2<i32>(1, 0), vec2<i32>(0), top));
    let e = shown_texel(clamp(i0 + vec2<i32>(0, 1), vec2<i32>(0), top));
    let g = shown_texel(clamp(i0 + vec2<i32>(1, 1), vec2<i32>(0), top));
    return mix(mix(a, b, t.x), mix(e, g, t.x), t.y);
}

// The picture under the frame at a window pixel: sharp-bilinear when it is made larger, the mean of its pixels when smaller.
fn under_at(p: vec2<i32>, dims: vec2<i32>) -> vec3<f32> {
    let size = params.part.zw;
    let first = params.part.xy;
    let top = size - 1;
    let to = vec2<f32>(size) / vec2<f32>(params.rect.zw);
    let pace = vec2<f32>(dims) / vec2<f32>(params.shown) * to;
    let corner = (vec2<f32>(p) * vec2<f32>(dims) / vec2<f32>(params.shown) - vec2<f32>(params.rect.xy)) * to;
    if (max(pace.x, pace.y) > 1.001) {
        let n = vec2<i32>(clamp(ceil(pace), vec2<f32>(1.0), vec2<f32>(8.0)));
        var sum = vec3<f32>(0.0);
        for (var y = 0; y < n.y; y++) {
            for (var x = 0; x < n.x; x++) {
                let q = corner + (vec2<f32>(f32(x), f32(y)) + 0.5) / vec2<f32>(n) * pace;
                sum += textureLoad(under_tex, first + clamp(vec2<i32>(floor(q)), vec2<i32>(0), top), 0).rgb;
            }
        }
        return sum / f32(n.x * n.y);
    }
    let k = max(floor(1.0 / pace + 0.001), vec2<f32>(1.0));
    let texel = corner + 0.5 * pace;
    let base = floor(texel);
    let d = texel - base - 0.5;
    let r = 0.5 - 0.5 / k;
    let at = base + (d - clamp(d, -r, r)) * k;
    let i0 = vec2<i32>(floor(at));
    let t = at - floor(at);
    let a = textureLoad(under_tex, first + clamp(i0, vec2<i32>(0), top), 0).rgb;
    let b = textureLoad(under_tex, first + clamp(i0 + vec2<i32>(1, 0), vec2<i32>(0), top), 0).rgb;
    let e = textureLoad(under_tex, first + clamp(i0 + vec2<i32>(0, 1), vec2<i32>(0), top), 0).rgb;
    let g = textureLoad(under_tex, first + clamp(i0 + vec2<i32>(1, 1), vec2<i32>(0), top), 0).rgb;
    return mix(mix(a, b, t.x), mix(e, g, t.x), t.y);
}

@fragment
fn scale(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(pos.xy) - params.offset;
    if (p.x < 0 || p.y < 0 || p.x >= params.shown.x || p.y >= params.shown.y) {
        return params.border;
    }
    let dims = vec2<i32>(textureDimensions(frame_tex));
    var c: vec4<f32>;
    if (params.filtered != 0) {
        c = sharp_bilinear(p, dims);
    } else {
        // the frame's pixel under the middle of the window's
        c = shown_texel((2 * p + 1) * dims / (2 * params.shown));
    }
    if (params.under != 0 && c.a < 1.0) {
        return vec4<f32>(c.rgb + under_at(p, dims) * (1.0 - c.a), 1.0);
    }
    return vec4<f32>(c.rgb, 1.0);
}

@fragment
fn copy(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(frame_tex, vec2<i32>(pos.xy), 0);
}
"#;

/// The bytes of the shader's `Params`.
const PARAMS_SIZE: u64 = 80;

/// The colour of the border and the letterbox (free).
const BORDER: [f32; 4] = [0.05, 0.05, 0.08, 1.0];

#[derive(Debug)]
pub struct GpuError(pub String);

impl std::fmt::Display for GpuError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

static FAILURE: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

thread_local! {
    /// The first error in this thread's `own_errors`, while it is in one.
    static OWN: std::cell::RefCell<Option<Option<String>>> = const { std::cell::RefCell::new(None) };
}

/// Runs `f`, and returns the first error the adapter reported for what `f` itself asked of it, which is then no failure of the
/// device. An error is reported on the thread that made the call. A lost device stays a failure.
pub fn own_errors<T>(f: impl FnOnce() -> T) -> (T, Option<String>) {
    let outer = OWN.replace(Some(None));
    let out = f();
    (out, OWN.replace(outer).flatten())
}

fn report(e: wgpu::Error) {
    let why = format!("the graphics adapter reported an error: {e}");
    let own = OWN.with_borrow_mut(|o| o.as_mut().map(|first| first.get_or_insert_with(|| why.clone())).is_some());
    if !own {
        fail(why);
    }
}

/// Record the first failure of the device.
pub fn fail(why: String) {
    let mut f = FAILURE.lock().unwrap_or_else(|e| e.into_inner());
    if f.is_none() {
        *f = Some(why);
    }
}

/// The failure of the device that was recorded, if any (it is taken).
pub fn take_failure() -> Option<String> {
    FAILURE.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// Run `f` and return what it did to the failure slot apart from what was recorded before: the earlier failure stays recorded.
pub fn scoped_failure<T>(f: impl FnOnce() -> T) -> (T, Option<String>) {
    let earlier = take_failure();
    let out = f();
    let mine = take_failure();
    if let Some(e) = earlier {
        fail(e);
    }
    (out, mine)
}

/// The fixture of part G of the smoke check (section 7.1), built only with the cargo feature `fixtures`: the outcome that the
/// next attempt at the surface's texture *made by a present* is made to have. A redraw that no present asked for (the
/// housekeeper's, a resize's) leaves it alone. The default build has none of it.
#[cfg(feature = "fixtures")]
mod fixture {
    use std::sync::atomic::{AtomicU8, Ordering};
    static ARMED: AtomicU8 = AtomicU8::new(0);

    /// What an armed attempt gives instead of the window system's answer.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Outcome {
        Lost = 1,
        Outdated = 2,
        TimedOut = 3,
        AdapterLost = 4,
    }

    pub fn arm(o: Outcome) {
        ARMED.store(o as u8, Ordering::SeqCst);
    }

    /// The armed outcome, used up, when the attempt is a present's.
    pub fn take(from_present: bool) -> Option<Outcome> {
        if !from_present {
            return None;
        }
        match ARMED.swap(0, Ordering::SeqCst) {
            1 => Some(Outcome::Lost),
            2 => Some(Outcome::Outdated),
            3 => Some(Outcome::TimedOut),
            4 => Some(Outcome::AdapterLost),
            _ => None,
        }
    }
}

#[cfg(feature = "fixtures")]
pub use fixture::{arm, Outcome};

/// What is made anew when the frame takes another size.
struct Sized {
    index_tex: wgpu::Texture,
    frame_tex: wgpu::Texture,
    cursor_tex: wgpu::Texture,
    src_group: wgpu::BindGroup,
    shade_group: wgpu::BindGroup,
    under: Option<UnderTex>,
    owned: Option<Layer>,
}

/// The textures of a picture under the frame.
struct UnderTex {
    size: (u32, u32),
    index_tex: wgpu::Texture,
    colour_tex: wgpu::Texture,
    src_group: wgpu::BindGroup,
    owned: Option<Layer>,
}

/// A frame drawn on the adapter.
#[derive(Clone, Debug)]
pub struct Frame {
    /// A whole number of times the frame's size, its colours multiplied by their alpha. The view shows where that is below 1.
    pub texture: Arc<wgpu::Texture>,
    pub view: Option<FrameView>,
}

/// A battle view of its own resolution behind a frame drawn on the adapter.
#[derive(Clone, Debug)]
pub struct FrameView {
    pub texture: Arc<wgpu::Texture>,
    /// The part of the texture that is shown: x, y, width and height.
    pub part: (u32, u32, u32, u32),
    /// Where it lies, in the frame's pixels.
    pub rect: (u32, u32, u32, u32),
}

/// A frame drawn on the adapter, shown in place of the frame texture.
struct Drawn {
    frame: Frame,
    group: wgpu::BindGroup,
}

/// The window's picture without the cursor. The scaling shader is too slow over a whole window for every move of the pointer at a
/// high refresh rate, so a move copies this and runs the shader only where the cursor is. A picture that is shown once goes to the
/// window without it, which saves the copy.
struct Scaled {
    texture: wgpu::Texture,
    group: wgpu::BindGroup,
    /// The shader's parameters of the picture shown last; `None` when the frame has changed since.
    params: Option<Vec<u8>>,
    /// The texture has that picture.
    made: bool,
    /// The picture shown last was shown more than once, as the pointer moved: the next one probably will be too.
    again: bool,
}

pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    size: (u32, u32),
    sized: Sized,
    /// Made for the first frame with replaced player colours.
    recolour: Option<Recolour>,
    drawn: Option<Drawn>,
    scaled: Option<Scaled>,
    /// Where the picture under the frame lies.
    rect: (u32, u32, u32, u32),
    palette_tex: wgpu::Texture,
    params_buf: wgpu::Buffer,
    src_layout: wgpu::BindGroupLayout,
    shade_layout: wgpu::BindGroupLayout,
    shader: wgpu::ShaderModule,
    pipe_layout_scale: wgpu::PipelineLayout,
    convert: wgpu::RenderPipeline,
    /// The scaling and the copying pipeline for each format of a target.
    scale: HashMap<wgpu::TextureFormat, [wgpu::RenderPipeline; 2]>,
    /// Whether the cursor layer holds anything.
    cursor_on: bool,
    cursor_layer: Vec<u8>,
    /// The rows `[from, to)` of the layer that hold the cursor last put.
    cursor_rows: (u32, u32),
    /// The columns `[from, to)` of it.
    cursor_columns: (u32, u32),
}

fn tex(
    device: &wgpu::Device,
    label: &str,
    w: u32,
    h: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn shade_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    frame: &wgpu::Texture,
    cursor: &wgpu::Texture,
    params: &wgpu::Buffer,
    under: &wgpu::Texture,
) -> wgpu::BindGroup {
    let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("scale"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view(frame)),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&view(cursor)),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: params.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(&view(under)),
            },
        ],
    })
}

impl Sized {
    fn new(
        device: &wgpu::Device,
        (w, h): (u32, u32),
        src_layout: &wgpu::BindGroupLayout,
        shade_layout: &wgpu::BindGroupLayout,
        palette_tex: &wgpu::Texture,
        params_buf: &wgpu::Buffer,
        under: Option<(u32, u32)>,
    ) -> Sized {
        use wgpu::{TextureFormat as F, TextureUsages as U};
        let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        let group = |index: &wgpu::Texture| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("convert"),
                layout: src_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view(index)),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&view(palette_tex)),
                    },
                ],
            })
        };
        let under = under.map(|(w, h)| {
            let index_tex = tex(
                device,
                "under index",
                w,
                h,
                F::R8Uint,
                U::TEXTURE_BINDING | U::COPY_DST,
            );
            let colour_tex = tex(
                device,
                "under",
                w,
                h,
                F::Rgba8Unorm,
                U::RENDER_ATTACHMENT | U::TEXTURE_BINDING,
            );
            UnderTex {
                size: (w, h),
                src_group: group(&index_tex),
                index_tex,
                colour_tex,
                owned: None,
            }
        });
        let index_tex = tex(
            device,
            "index",
            w,
            h,
            if under.is_some() {
                F::Rg8Uint
            } else {
                F::R8Uint
            },
            U::TEXTURE_BINDING | U::COPY_DST,
        );
        let frame_tex = tex(
            device,
            "frame",
            w,
            h,
            F::Rgba8Unorm,
            U::RENDER_ATTACHMENT | U::TEXTURE_BINDING | U::COPY_SRC | U::COPY_DST,
        );
        let cursor_tex = tex(
            device,
            "cursor",
            w,
            h,
            F::Rgba8Unorm,
            U::TEXTURE_BINDING | U::COPY_DST,
        );
        let src_group = group(&index_tex);
        let behind = under.as_ref().map_or(&frame_tex, |u| &u.colour_tex);
        let shade_group = shade_group(device, shade_layout, &frame_tex, &cursor_tex, params_buf, behind);
        Sized {
            index_tex,
            frame_tex,
            cursor_tex,
            src_group,
            shade_group,
            under,
            owned: None,
        }
    }
}

static FAST: AtomicBool = AtomicBool::new(false);

/// From here on a device is of the fast adapter of a PC that has two. Without it, it is of the one that `wgpu` lists first: drivers
/// normally put the screen's there, and a frame drawn on another is copied to it.
pub fn prefer_fast() {
    FAST.store(true, Ordering::Relaxed);
}

/// The dedicated adapter that `prefer_fast` would give in place of this one, when neither was asked for.
pub fn faster_than(adapter: &wgpu::Adapter) -> Option<String> {
    let dedicated = |a: &wgpu::Adapter| a.get_info().device_type == wgpu::DeviceType::DiscreteGpu;
    if FAST.load(Ordering::Relaxed) || PowerPreference::from_env().is_some() || dedicated(adapter) {
        return None;
    }
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let fast = Gpu::adapter(&instance, None, PowerPreference::HighPerformance).ok()?;
    (dedicated(&fast) && renderer_refusal(&fast).is_none()).then(|| fast.get_info().name)
}

/// What `make` gives for the adapter that the user chose, for the fast one, or else for the one that `wgpu` picks by itself. That one is
/// also the way out where the first can't be used.
fn by_preference<T>(chosen: Option<PowerPreference>, fast: bool, mut make: impl FnMut(PowerPreference) -> Result<T, GpuError>) -> Result<T, GpuError> {
    let usual = PowerPreference::default();
    let first = chosen.unwrap_or(if fast { PowerPreference::HighPerformance } else { usual });
    match make(first) {
        Err(_) if first != usual => make(usual),
        made => made,
    }
}

/// Why the GPU renderer can't use this adapter, if it can't.
fn renderer_refusal(adapter: &wgpu::Adapter) -> Option<String> {
    #[cfg(feature = "gpu-renderer")]
    let why = crate::render::GpuRenderer::refusal(adapter);
    #[cfg(not(feature = "gpu-renderer"))]
    let why = {
        let _ = adapter;
        None
    };
    why
}

/// The format to show frames on `surface` in: one that writes bytes as they are.
fn plain_format(surface: &wgpu::Surface<'_>, adapter: &wgpu::Adapter) -> Result<wgpu::TextureFormat, GpuError> {
    let formats = surface.get_capabilities(adapter).formats;
    formats
        .into_iter()
        .find(|f| matches!(f, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm))
        .ok_or_else(|| GpuError("the surface has no format that writes bytes as they are".into()))
}

impl Gpu {
    /// Find an adapter (that can show `surface` when one is given) and make the device and the fixed resources.
    pub fn new(
        instance: wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Gpu, GpuError> {
        // test knob: a windowless device of the adapter that has this in its name
        if let (Ok(name), None) = (std::env::var("WGPU_ADAPTER_NAME"), surface) {
            let adapter = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()))
                .into_iter()
                .find(|a| a.get_info().name.to_lowercase().contains(&name.to_lowercase()))
                .ok_or_else(|| GpuError(format!("no graphics adapter has {name} in its name")))?;
            return Gpu::of(instance, adapter);
        }
        // `WGPU_POWER_PREF`
        Gpu::choose(&instance, surface, PowerPreference::from_env(), FAST.load(Ordering::Relaxed), renderer_refusal)
    }

    /// `refusal` says why the renderer that runs the shaders can't use an adapter. One that the user chose is taken all the same.
    fn choose(instance: &wgpu::Instance, surface: Option<&wgpu::Surface<'_>>, chosen: Option<PowerPreference>, fast: bool, refusal: impl Fn(&wgpu::Adapter) -> Option<String>) -> Result<Gpu, GpuError> {
        by_preference(chosen, fast, |p| {
            let adapter = Gpu::adapter(instance, surface, p)?;
            if chosen.is_none() && p == PowerPreference::HighPerformance {
                if let Some(why) = refusal(&adapter) {
                    return Err(GpuError(why));
                }
            }
            Gpu::of(instance.clone(), adapter)
        })
    }

    fn adapter(instance: &wgpu::Instance, surface: Option<&wgpu::Surface<'_>>, power_preference: PowerPreference) -> Result<wgpu::Adapter, GpuError> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference,
            force_fallback_adapter: false,
            compatible_surface: surface,
            apply_limit_buckets: false,
        }))
        .map_err(|e| GpuError(format!("no graphics adapter can show the window: {e}")))?;
        if let Some(s) = surface {
            plain_format(s, &adapter)?;
        }
        Ok(adapter)
    }

    fn of(instance: wgpu::Instance, adapter: wgpu::Adapter) -> Result<Gpu, GpuError> {
        // the GPU renderer times the shaders of mods
        let timed = if cfg!(feature = "gpu-renderer") { adapter.features() & wgpu::Features::TIMESTAMP_QUERY } else { wgpu::Features::empty() };
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("host-window"),
            required_features: timed,
            ..Default::default()
        }))
        .map_err(|e| GpuError(format!("the graphics adapter gave no device: {e}")))?;
        Ok(Gpu::with_device(instance, adapter, device, queue))
    }

    fn with_device(
        instance: wgpu::Instance,
        adapter: wgpu::Adapter,
        device: wgpu::Device,
        queue: wgpu::Queue,
    ) -> Gpu {
        use wgpu::TextureFormat as F;
        // An error that no scope takes and a lost device are kept for the window code to end the program (section 4.9): the
        // default handler would panic, and the callbacks may run on any thread.
        device.on_uncaptured_error(Arc::new(report));
        device.set_device_lost_callback(|reason, why| {
            if reason != wgpu::DeviceLostReason::Destroyed {
                fail(format!("the graphics device is lost: {why}"));
            }
        });
        use wgpu::TextureUsages as U;
        let palette_tex = tex(
            &device,
            "palette",
            256,
            1,
            F::Rgba8Uint,
            U::TEXTURE_BINDING | U::COPY_DST,
        );
        let params_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("params"),
            size: PARAMS_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("host-window"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let tex_entry =
            |binding: u32, sample: wgpu::TextureSampleType| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: sample,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            };
        let src_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("convert"),
            entries: &[
                tex_entry(0, wgpu::TextureSampleType::Uint),
                tex_entry(1, wgpu::TextureSampleType::Uint),
            ],
        });
        let shade_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scale"),
            entries: &[
                tex_entry(0, wgpu::TextureSampleType::Float { filterable: false }),
                tex_entry(1, wgpu::TextureSampleType::Float { filterable: false }),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                tex_entry(3, wgpu::TextureSampleType::Float { filterable: false }),
            ],
        });
        let pipe_layout_convert = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("convert"),
            bind_group_layouts: &[Some(&src_layout)],
            immediate_size: 0,
        });
        let pipe_layout_scale = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scale"),
            bind_group_layouts: &[None, Some(&shade_layout)],
            immediate_size: 0,
        });
        let convert = Self::pipeline(
            &device,
            &shader,
            &pipe_layout_convert,
            "convert",
            F::Rgba8Unorm,
            &[],
        );
        let size = (W, H);
        let sized = Sized::new(
            &device,
            size,
            &src_layout,
            &shade_layout,
            &palette_tex,
            &params_buf,
            None,
        );
        let mut g = Gpu {
            instance,
            adapter,
            device,
            queue,
            size,
            sized,
            recolour: None,
            drawn: None,
            scaled: None,
            rect: (0, 0, 0, 0),
            palette_tex,
            params_buf,
            src_layout,
            shade_layout,
            shader,
            pipe_layout_scale,
            convert,
            scale: HashMap::new(),
            cursor_on: false,
            cursor_layer: Vec::new(),
            cursor_rows: (0, 0),
            cursor_columns: (0, 0),
        };
        g.upload_palette(&[0u8; 1024]);
        g.upload_indices(&vec![0u8; (W * H) as usize]);
        g.convert_frame();
        g
    }

    pub(crate) fn pipeline(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        entry: &str,
        format: wgpu::TextureFormat,
        buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
    ) -> wgpu::RenderPipeline {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(entry),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers,
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    }

    /// The frame's size in pixels.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// The frame takes another size; its contents are to be sent again.
    pub fn resize(&mut self, size: (u32, u32)) {
        if size == self.size {
            return;
        }
        self.size = size;
        self.make_sized(None);
    }

    fn make_sized(&mut self, under: Option<(u32, u32)>) {
        self.sized = Sized::new(
            &self.device,
            self.size,
            &self.src_layout,
            &self.shade_layout,
            &self.palette_tex,
            &self.params_buf,
            under,
        );
        self.drawn = None;
        self.scaled = None;
        self.cursor_on = false;
        self.cursor_layer = Vec::new();
    }

    fn frame_changed(&mut self) {
        if let Some(s) = &mut self.scaled {
            s.params = None;
        }
    }

    /// Shows a frame drawn on this device in place of the frame's indexes (`None`: those again).
    pub fn set_drawn(&mut self, f: Option<Frame>) {
        self.frame_changed();
        self.drawn = f.map(|frame| {
            let under = frame.view.as_ref().map_or(&frame.texture, |v| &v.texture);
            let group = shade_group(&self.device, &self.shade_layout, &frame.texture, &self.sized.cursor_tex, &self.params_buf, under);
            Drawn { frame, group }
        });
    }

    /// Send the frame up with the picture under it and the replaced player colours, if any. A change of that picture's size takes
    /// the cursor away.
    pub fn upload_frame(
        &mut self,
        pixels: &[u8],
        under: Option<&Under>,
        players: Option<&Players>,
    ) {
        let under = under.filter(|u| u.fits(self.size));
        let size = under.map(|u| u.size);
        if self.sized.under.as_ref().map(|u| u.size) != size {
            self.make_sized(size);
        }
        self.upload_players(players.filter(|p| p.fits(self.size, under)));
        let (Some(u), Some(t)) = (under, &self.sized.under) else {
            return self.upload_indices(pixels);
        };
        self.rect = u.rect;
        self.upload_bytes(&t.index_tex, u.size, 1, &u.pixels);
        let mut both: Vec<u8> = pixels.iter().flat_map(|&i| [i, 0]).collect();
        let (x, y, w, _) = u.rect;
        for (row, clear) in u.clear.chunks_exact(w as usize).enumerate() {
            let at = (y as usize + row) * self.size.0 as usize + x as usize;
            for (i, &c) in clear.iter().enumerate() {
                both[(at + i) * 2 + 1] = c;
            }
        }
        self.upload_bytes(&self.sized.index_tex, self.size, 2, &both);
    }

    fn upload_players(&mut self, players: Option<&Players>) {
        let s = &mut self.sized;
        let Some(p) = players else {
            s.owned = None;
            if let Some(u) = &mut s.under {
                u.owned = None;
            }
            return;
        };
        let (device, queue) = (&self.device, &self.queue);
        let r = self
            .recolour
            .get_or_insert_with(|| Recolour::new(device));
        r.set_palettes(queue, &p.palettes);
        r.send(device, queue, &mut s.owned, &s.index_tex, &p.frame);
        if let Some(u) = &mut s.under {
            r.send(device, queue, &mut u.owned, &u.index_tex, &p.under);
        }
    }

    fn upload_bytes(&self, to: &wgpu::Texture, (w, h): (u32, u32), each: u32, bytes: &[u8]) {
        self.queue.write_texture(
            to.as_image_copy(),
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * each),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Send the frame's indices up as one byte a pixel.
    fn upload_indices(&self, pixels: &[u8]) {
        self.upload_bytes(&self.sized.index_tex, self.size, 1, pixels);
    }

    /// Send the palette up: 256 entries of four bytes.
    pub fn upload_palette(&self, entries: &[u8]) {
        self.queue.write_texture(
            self.palette_tex.as_image_copy(),
            entries,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(1024),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 256,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
    }

    /// The conversion step: the indices and the palette into the frame texture, and into that of the picture under it.
    pub fn convert_frame(&mut self) {
        self.frame_changed();
        self.convert_into(&self.sized.frame_tex, &self.sized.src_group, self.sized.owned.as_ref());
        if let Some(u) = &self.sized.under {
            self.convert_into(&u.colour_tex, &u.src_group, u.owned.as_ref());
        }
    }

    fn convert_into(
        &self,
        target: &wgpu::Texture,
        from: &wgpu::BindGroup,
        owned: Option<&Layer>,
    ) {
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("convert"),
            });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("convert"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.convert);
            pass.set_bind_group(0, from, &[]);
            pass.draw(0..3, 0..1);
            if let (Some(r), Some(l)) = (&self.recolour, owned) {
                r.draw(&mut pass, l);
            }
        }
        self.queue.submit([enc.finish()]);
    }

    /// Put the cursor's pixels (`(x, y, red, green, blue)` for each one) over the picture shown; none removes it.
    pub fn set_cursor(&mut self, pixels: &[(i32, i32, [u8; 3])]) {
        if pixels.is_empty() {
            self.cursor_on = false;
            return;
        }
        let (w, h) = self.size;
        // The layer is kept between calls; only the rows that held the last cursor or hold this one are written and uploaded.
        if self.cursor_layer.len() != (w * h * 4) as usize {
            self.cursor_layer = vec![0u8; (w * h * 4) as usize];
            self.cursor_rows = (0, h);
        }
        let (mut y0, mut y1) = if self.cursor_on {
            self.cursor_rows
        } else {
            (h, 0)
        };
        let (old0, old1) = (y0, y1);
        for row in old0..old1 {
            let i = (row * w * 4) as usize;
            self.cursor_layer[i..i + (w * 4) as usize].fill(0);
        }
        let (mut n0, mut n1) = (h, 0);
        let (mut x0, mut x1) = (w, 0);
        for &(x, y, c) in pixels {
            if x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h {
                let i = ((y as u32 * w + x as u32) * 4) as usize;
                self.cursor_layer[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
                n0 = n0.min(y as u32);
                n1 = n1.max(y as u32 + 1);
                x0 = x0.min(x as u32);
                x1 = x1.max(x as u32 + 1);
            }
        }
        y0 = y0.min(n0);
        y1 = y1.max(n1);
        if y0 < y1 {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    origin: wgpu::Origin3d { x: 0, y: y0, z: 0 },
                    ..self.sized.cursor_tex.as_image_copy()
                },
                &self.cursor_layer[(y0 * w * 4) as usize..(y1 * w * 4) as usize],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(y1 - y0),
                },
                wgpu::Extent3d {
                    width: w,
                    height: y1 - y0,
                    depth_or_array_layers: 1,
                },
            );
        }
        self.cursor_rows = (n0.min(n1), n1);
        self.cursor_columns = (x0.min(x1), x1);
        self.cursor_on = true;
    }

    /// The scaling shader's parameters.
    fn params(&self, fit: Fit, cursor: bool) -> Vec<u8> {
        let mut p = Vec::with_capacity(PARAMS_SIZE as usize);
        for v in [fit.offset.0, fit.offset.1, fit.shown.0, fit.shown.1] {
            p.extend_from_slice(&(v as i32).to_le_bytes());
        }
        for c in BORDER {
            p.extend_from_slice(&c.to_le_bytes());
        }
        p.extend_from_slice(&(cursor as i32).to_le_bytes());
        // a picture drawn at the size it is shown at, or shown at whole steps of its own, needs no filter
        let (whole, size) = match &self.drawn {
            Some(d) => {
                let (w, h) = (d.frame.texture.width(), d.frame.texture.height());
                (fit.shown.0.is_multiple_of(w) && fit.shown.1.is_multiple_of(h), (w, h))
            }
            None => (fit.is_whole(), fit.frame),
        };
        let sharp = fit.sharp && fit.shown.0 >= size.0 && fit.shown.1 >= size.1;
        p.extend_from_slice(&((!whole && !sharp) as i32).to_le_bytes());
        let under = match (&self.drawn, &self.sized.under) {
            (Some(d), _) => d.frame.view.as_ref().map(|v| {
                let k = d.frame.texture.width() / self.size.0;
                ((v.rect.0 * k, v.rect.1 * k, v.rect.2 * k, v.rect.3 * k), v.part)
            }),
            (None, Some(u)) => Some((self.rect, (0, 0, u.size.0, u.size.1))),
            (None, None) => None,
        };
        p.extend_from_slice(&(under.is_some() as i32).to_le_bytes());
        // the uniform's rect is aligned to 16 bytes
        p.resize(48, 0);
        let (rect, part) = under.unwrap_or_default();
        for v in [rect.0, rect.1, rect.2, rect.3, part.0, part.1, part.2, part.3] {
            p.extend_from_slice(&(v as i32).to_le_bytes());
        }
        p
    }

    /// The part of a target of `window` pixels that the cursor can change: x, y, width and height, `None` when that is nothing.
    fn cursor_area(&self, fit: &Fit, window: (u32, u32)) -> Option<[u32; 4]> {
        // the filter reaches one frame pixel past the cursor's own
        let along = |(from, to): (u32, u32), offset: u32, shown: u32, frame: u32, window: u32| {
            let a = offset as u64 + from.saturating_sub(1) as u64 * shown as u64 / frame as u64;
            let b = offset as u64 + ((to + 1) as u64 * shown as u64).div_ceil(frame as u64);
            let b = b.min(window as u64);
            (from < to && a < b).then(|| (a as u32, (b - a) as u32))
        };
        let (x, w) = along(self.cursor_columns, fit.offset.0, fit.shown.0, self.size.0, window.0)?;
        let (y, h) = along(self.cursor_rows, fit.offset.1, fit.shown.1, self.size.1, window.1)?;
        Some([x, y, w, h])
    }

    /// The scaling step: the frame texture (and the cursor) into `target`, which has `window` pixels, at the size and offset of
    /// `fit`.
    pub fn scale_into(&mut self, target: &wgpu::TextureView, format: wgpu::TextureFormat, window: (u32, u32), fit: Fit, cursor: bool) {
        if !self.scale.contains_key(&format) {
            let pipe = |entry| Self::pipeline(&self.device, &self.shader, &self.pipe_layout_scale, entry, format, &[]);
            let pipes = [pipe("scale"), pipe("copy")];
            self.scale.insert(format, pipes);
        }
        let [scale, copy] = &self.scale[&format];
        let from = self.drawn.as_ref().map_or(&self.sized.shade_group, |d| &d.group);
        let kept = self.scaled.take().filter(|s| (s.texture.width(), s.texture.height()) == window && s.texture.format() == format);
        let mut kept = kept.unwrap_or_else(|| {
            let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
            let texture = tex(&self.device, "scaled", window.0, window.1, format, usage);
            let group = shade_group(&self.device, &self.shade_layout, &texture, &self.sized.cursor_tex, &self.params_buf, &texture);
            Scaled { texture, group, params: None, made: false, again: false }
        });
        let params = self.params(fit, false);
        let new = kept.params.as_ref() != Some(&params);
        if new || !kept.made {
            self.queue.write_buffer(&self.params_buf, 0, &params);
        }
        if new {
            (kept.params, kept.made) = (Some(params), false);
        }
        let direct = new && !kept.again;
        kept.again = !new;
        if !direct && !kept.made {
            let view = kept.texture.create_view(&wgpu::TextureViewDescriptor::default());
            self.scale_pass(&view, true, &[(scale, from, None)]);
            kept.made = true;
        }
        let mut draws = vec![if direct { (scale, from, None) } else { (copy, &kept.group, None) }];
        let mut first = true;
        if let Some(area) = self.cursor_area(&fit, window).filter(|_| cursor && self.cursor_on) {
            if direct {
                // it has the parameters without the cursor
                self.scale_pass(target, true, &draws);
                draws.clear();
                first = false;
            }
            self.queue.write_buffer(&self.params_buf, 0, &self.params(fit, true));
            draws.push((scale, from, Some(area)));
        }
        self.scale_pass(target, first, &draws);
        self.scaled = Some(kept);
    }

    /// Draws over `target` with each pipeline and its textures, in the area given or in all of it. `first`: nothing is on it yet.
    fn scale_pass(&self, target: &wgpu::TextureView, first: bool, draws: &[(&wgpu::RenderPipeline, &wgpu::BindGroup, Option<[u32; 4]>)]) {
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("scale") });
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scale"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: if first { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load }, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        for (pipe, group, area) in draws {
            if let Some([x, y, w, h]) = *area {
                pass.set_scissor_rect(x, y, w, h);
            }
            pass.set_pipeline(pipe);
            pass.set_bind_group(1, *group, &[]);
            pass.draw(0..3, 0..1);
        }
        drop(pass);
        self.queue.submit([enc.finish()]);
    }

    /// The hook of the check: the frame texture as 4 bytes a pixel, before the cursor and before scaling.
    pub fn read_frame_texture(&self) -> Vec<u8> {
        self.read_texture(&self.sized.frame_tex, self.size.0, self.size.1)
    }

    /// The hook of the check: the frame texture drawn through the scaling pass into an off-screen target `f` times its
    /// size at offset 0, read back as 4 bytes a pixel.
    pub fn scaled_frame(&mut self, f: u32) -> Vec<u8> {
        self.scaled_to((self.size.0 * f, self.size.1 * f), false)
    }

    /// The frame texture drawn through the scaling pass into an off-screen target of `window` pixels, placed by
    /// `Fit::with(.., fill)`, read back as 4 bytes a pixel.
    pub fn scaled_to(&mut self, window: (u32, u32), fill: bool) -> Vec<u8> {
        self.scaled_with(window, fill, false)
    }

    fn scaled_with(&mut self, window: (u32, u32), fill: bool, cursor: bool) -> Vec<u8> {
        self.fitted(window, Fit::with(self.size, window, fill), cursor)
    }

    fn fitted(&mut self, (w, h): (u32, u32), fit: Fit, cursor: bool) -> Vec<u8> {
        let target = tex(
            &self.device,
            "offscreen",
            w,
            h,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        self.scale_into(&view, wgpu::TextureFormat::Rgba8Unorm, (w, h), fit, cursor);
        self.read_texture(&target, w, h)
    }

    fn read_texture(&self, t: &wgpu::Texture, w: u32, h: u32) -> Vec<u8> {
        let row = w * 4;
        let padded = row.div_ceil(256) * 256;
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: (padded * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("readback"),
            });
        enc.copy_texture_to_buffer(
            t.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([enc.finish()]);
        let slice = buf.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        rx.recv().expect("readback").expect("map");
        let data = slice.get_mapped_range().expect("mapped range");
        let mut out = Vec::with_capacity((row * h) as usize);
        for y in 0..h {
            let s = (y * padded) as usize;
            out.extend_from_slice(&data[s..s + row as usize]);
        }
        drop(data);
        buf.unmap();
        out
    }
}

/// A surface the frame is shown on, with its configuration.
pub struct Screen {
    window: Arc<winit::window::Window>,
    pub surface: wgpu::Surface<'static>,
    pub format: wgpu::TextureFormat,
    pub config: wgpu::SurfaceConfiguration,
}

impl Screen {
    /// Make the surface for `window` and the GPU that can show it.
    pub fn new(
        window: Arc<winit::window::Window>,
        size: (u32, u32),
    ) -> Result<(Gpu, Screen), GpuError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| GpuError(format!("no surface for the window: {e}")))?;
        let gpu = Gpu::new(instance, Some(&surface))?;
        let caps = surface.get_capabilities(&gpu.adapter);
        let format = plain_format(&surface, &gpu.adapter)?;
        // Mailbox where there is it: with Fifo a cursor that moves queues a picture for each refresh, and the game's next frame
        // waits behind them.
        let present_mode = [wgpu::PresentMode::Mailbox, wgpu::PresentMode::Fifo]
            .into_iter()
            .find(|m| caps.present_modes.contains(m))
            .unwrap_or(caps.present_modes[0]);
        let alpha_mode = caps.alpha_modes[0];
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: Default::default(),
            width: size
                .0
                .clamp(1, gpu.device.limits().max_texture_dimension_2d),
            height: size
                .1
                .clamp(1, gpu.device.limits().max_texture_dimension_2d),
            present_mode,
            // Each frame queued ahead of the screen is a refresh the cursor trails the pointer by.
            desired_maximum_frame_latency: 1,
            alpha_mode,
            view_formats: vec![],
        };
        surface.configure(&gpu.device, &config);
        Ok((
            gpu,
            Screen {
                window,
                surface,
                format,
                config,
            },
        ))
    }

    pub fn resize(&mut self, gpu: &Gpu, w: u32, h: u32) {
        let limit = gpu.device.limits().max_texture_dimension_2d;
        self.config.width = w.clamp(1, limit);
        self.config.height = h.clamp(1, limit);
        self.surface.configure(&gpu.device, &self.config);
    }
}

/// How a try at the surface's next texture went.
pub enum Shown {
    Done,
    /// The surface was outdated, lost or timed out: it was made again, and the frame is to be drawn once more.
    Again,
    /// The surface cannot be shown for now (occluded): nothing to do until it can.
    Skipped,
    /// The device or the surface is lost for good.
    Dead(String),
}

impl Screen {
    /// Draw the frame texture on the surface and present it.
    pub fn show(&mut self, gpu: &mut Gpu, cursor: bool, from_present: bool) -> Shown {
        use wgpu::CurrentSurfaceTexture as C;
        #[cfg(feature = "fixtures")]
        let armed = fixture::take(from_present);
        #[cfg(not(feature = "fixtures"))]
        let _ = from_present;
        let (got, made) = match () {
            #[cfg(feature = "fixtures")]
            () if armed == Some(Outcome::Lost) => (C::Lost, None),
            #[cfg(feature = "fixtures")]
            () if armed == Some(Outcome::Outdated) => (C::Outdated, None),
            #[cfg(feature = "fixtures")]
            () if armed == Some(Outcome::TimedOut) => (C::Timeout, None),
            #[cfg(feature = "fixtures")]
            () if armed == Some(Outcome::AdapterLost) => {
                return Shown::Dead(
                    "the adapter reports that it is lost (armed by the check)".into(),
                )
            }
            () => scoped_failure(|| self.surface.get_current_texture()),
        };
        let st = match got {
            C::Success(t) | C::Suboptimal(t) => {
                made.into_iter().for_each(fail);
                t
            }
            C::Outdated | C::Timeout | C::Validation => {
                // A validation error of the acquire was reported to the handler too: it is not a loss of the adapter, and a
                // loss recorded before it stays recorded.
                self.surface.configure(&gpu.device, &self.config);
                return Shown::Again;
            }
            C::Occluded => {
                made.into_iter().for_each(fail);
                return Shown::Skipped;
            }
            C::Lost => {
                made.into_iter().for_each(fail);
                // Only the surface is lost: make it again from the window, let the old one go (a driver may give one swapchain
                // to a window), and then configure the new one.
                return match gpu.instance.create_surface(self.window.clone()) {
                    Ok(s) => {
                        drop(std::mem::replace(&mut self.surface, s));
                        self.surface.configure(&gpu.device, &self.config);
                        Shown::Again
                    }
                    Err(e) => Shown::Dead(format!("the surface cannot be made again: {e}")),
                };
            }
        };
        let fit = Fit::new(gpu.size(), (self.config.width, self.config.height));
        let view = st
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        gpu.scale_into(&view, self.format, (self.config.width, self.config.height), fit, cursor);
        gpu.queue.present(st);
        Shown::Done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display::Owned;

    #[test]
    fn an_earlier_failure_survives_a_scope_and_the_scopes_own_is_returned() {
        let _ = take_failure();
        fail("device lost".into());
        let (v, mine) = scoped_failure(|| {
            fail("acquire".into());
            7
        });
        assert_eq!((v, mine.as_deref()), (7, Some("acquire")));
        assert_eq!(take_failure().as_deref(), Some("device lost"));
        let (_, mine) = scoped_failure(|| ());
        assert!(mine.is_none() && take_failure().is_none());
    }

    #[test]
    fn the_fast_adapter_is_taken_where_it_can_be() {
        use PowerPreference::{HighPerformance as Fast, LowPower, None as Usual};
        let asked = |chosen, fast, fails: &[PowerPreference]| {
            let mut asked = Vec::new();
            let got = by_preference(chosen, fast, |p| {
                asked.push(p);
                if fails.contains(&p) { Err(GpuError(format!("no {p:?}"))) } else { Ok(p) }
            });
            (asked, got.map_err(|e| e.to_string()))
        };
        assert_eq!(asked(None, false, &[]), (vec![Usual], Ok(Usual)));
        assert_eq!(asked(None, true, &[]), (vec![Fast], Ok(Fast)));
        // what the user chose wins, also when that is to have none
        for (chosen, fast) in [(LowPower, true), (Usual, true), (Fast, false)] {
            assert_eq!(asked(Some(chosen), fast, &[]), (vec![chosen], Ok(chosen)));
        }
        // one that can't be used leaves the usual one, whose fault is told when there is none at all
        assert_eq!(asked(None, true, &[Fast]), (vec![Fast, Usual], Ok(Usual)));
        assert_eq!(asked(Some(LowPower), false, &[LowPower]), (vec![LowPower, Usual], Ok(Usual)));
        assert_eq!(asked(None, true, &[Fast, Usual]), (vec![Fast, Usual], Err("no None".into())));
        assert_eq!(asked(None, false, &[Usual]), (vec![Usual], Err("no None".into())));

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let choose = |chosen, fast, refused: &str| Gpu::choose(&instance, None, chosen, fast, |a| (a.get_info().name == refused).then(|| "it lacks something".into())).map(|g| g.adapter.get_info());
        let (Ok(usual), Ok(fast)) = (choose(None, false, ""), choose(None, true, "")) else {
            eprintln!("no graphics adapter: not checked");
            return;
        };
        eprintln!("usual: {} ({:?}); fast: {} ({:?})", usual.name, usual.backend, fast.name, fast.backend);
        let all = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()));
        if all.iter().any(|a| a.get_info().device_type == wgpu::DeviceType::DiscreteGpu) {
            assert_eq!(fast.device_type, wgpu::DeviceType::DiscreteGpu);
        }
        // a fast one that the renderer can't use leaves the usual one, and is still what a user who chose it gets
        assert_eq!(choose(None, true, &fast.name).unwrap().name, usual.name);
        assert_eq!(choose(Some(Fast), true, &fast.name).unwrap().name, fast.name);
        assert_eq!(choose(None, false, &usual.name).unwrap().name, usual.name);
    }

    #[test]
    fn a_picture_under_the_frame_keeps_its_own_resolution() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(mut g) = Gpu::new(instance, None) else {
            eprintln!("no graphics adapter: not checked");
            return;
        };
        g.resize((8, 6));
        let mut palette = [0u8; 1024];
        for (i, e) in palette.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            e[0] = i as u8;
        }
        g.upload_palette(&palette);
        let mut clear = vec![1u8; 4 * 4];
        clear[0] = 0;
        let under = Under {
            size: (8, 8),
            pixels: (100..164).collect(),
            rect: (2, 1, 4, 4),
            clear,
        };
        let red = |g: &mut Gpu, window: (u32, u32)| -> Vec<u8> {
            g.convert_frame();
            g.scaled_to(window, true)
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| p[0])
                .collect()
        };
        // twice as large, each picture pixel is a window pixel, but where the frame lies over it and outside the rect
        g.upload_frame(&[7; 48], Some(&under), None);
        let out = red(&mut g, (16, 12));
        assert_eq!(take_failure(), None);
        for (i, &c) in out.iter().enumerate() {
            let (x, y) = (i % 16, i / 16);
            let inside = (4..12).contains(&x) && (2..10).contains(&y) && !(x < 6 && y < 4);
            let want = if inside {
                100 + (y - 2) * 8 + x - 4
            } else {
                7
            };
            assert_eq!(c as usize, want, "at {x}, {y}");
        }
        // at the frame's own size a window pixel is the mean of four
        let out = red(&mut g, (8, 6));
        assert!((122..=123).contains(&out[2 * 8 + 3]));
        g.upload_frame(&[7; 48], None, None);
        assert!(red(&mut g, (16, 12)).iter().all(|&c| c == 7));
        // the pixels of a replaced colour take its palette, in the frame and in the picture under it
        let owned = |areas: &[[u32; 4]], cells: &[u8]| Owned {
            areas: areas.to_vec(),
            cells: cells.to_vec(),
        };
        let players = |under: Owned| Players {
            frame: owned(&[[0, 0, 2, 1], [4, 5, 1, 1]], &[2, 0, 1]),
            under,
            palettes: [[50u8; 1024], [200u8; 1024]].concat(),
        };
        g.upload_frame(&[7; 48], None, Some(&players(Owned::default())));
        let out = red(&mut g, (8, 6));
        assert_eq!((out[0], out[1], out[5 * 8 + 4]), (200, 7, 50));
        let inner = owned(&[[6, 7, 2, 1]], &[0, 1]);
        g.upload_frame(&[7; 48], Some(&under), Some(&players(inner)));
        let out = red(&mut g, (16, 12));
        assert_eq!(take_failure(), None);
        assert_eq!(
            (out[0], out[2], out[9 * 16 + 10], out[9 * 16 + 11]),
            (200, 7, 162, 50)
        );
        // an owner of an earlier frame is gone
        let mut later = players(Owned::default());
        later.frame = owned(&[[4, 5, 1, 1]], &[1]);
        g.upload_frame(&[7; 48], None, Some(&later));
        let out = red(&mut g, (8, 6));
        assert_eq!((out[0], out[5 * 8 + 4]), (7, 50));
        // ones that don't fit the frame are left out
        later.frame = owned(&[[8, 5, 1, 1]], &[1]);
        g.upload_frame(&[7; 48], None, Some(&later));
        assert!(red(&mut g, (8, 6)).iter().all(|&c| c == 7));
    }

    #[cfg(feature = "gpu-renderer")]
    #[test]
    fn a_drawn_frame_of_the_frames_size_is_scaled_as_the_rasterisers_is() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(mut g) = Gpu::new(instance, None) else {
            eprintln!("no graphics adapter: not checked");
            return;
        };
        g.resize((8, 6));
        let palette: Vec<u8> = (0..=255u8).flat_map(|i| [i, i.wrapping_mul(7), 255 - i, 0]).collect();
        g.upload_palette(&palette);
        let pixels: Vec<u8> = (0..48).map(|i| i * 5).collect();
        g.upload_frame(&pixels, None, None);
        g.convert_frame();
        let windows = [(16, 12), (12, 9), (21, 16)];
        let want = windows.map(|w| g.scaled_to(w, true));
        let size = wgpu::Extent3d { width: 8, height: 6, depth_or_array_layers: 1 };
        let t = g.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let rgba: Vec<u8> = pixels.iter().flat_map(|&i| [i, i.wrapping_mul(7), 255 - i, 255]).collect();
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(32), rows_per_image: None };
        g.queue.write_texture(t.as_image_copy(), &rgba, layout, size);
        g.set_drawn(Some(Frame { texture: Arc::new(t), view: None }));
        assert_eq!(windows.map(|w| g.scaled_to(w, true)), want);
        assert_eq!(take_failure(), None);

        // with a view: the same picture as the rasteriser's frame with the view's pixels under it
        let clear: Vec<u8> = (0..16).map(|i| (i % 5 != 0) as u8).collect();
        let under = Under { size: (6, 6), pixels: (100..136).collect(), rect: (2, 1, 4, 4), clear: clear.clone() };
        g.set_drawn(None);
        g.upload_frame(&pixels, Some(&under), None);
        g.convert_frame();
        let want = windows.map(|w| g.scaled_to(w, true));
        let colour = |i: u8| [i, i.wrapping_mul(7), 255 - i, 255];
        let texture = |(w, h): (u32, u32), rgba: &[u8]| {
            let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
            let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
            let t = tex(&g.device, "drawn", w, h, wgpu::TextureFormat::Rgba8Unorm, usage);
            g.queue.write_texture(t.as_image_copy(), rgba, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None }, size);
            Arc::new(t)
        };
        let shows = |i: usize| (2..6).contains(&(i % 8)) && (1..5).contains(&(i / 8)) && clear[(i / 8 - 1) * 4 + i % 8 - 2] != 0;
        let screen: Vec<u8> = pixels.iter().enumerate().flat_map(|(i, &p)| if shows(i) { [0; 4] } else { colour(p) }).collect();
        // the view is a part of its texture
        let view: Vec<u8> = (0..80u8).flat_map(|i| if i % 8 >= 1 && i % 8 < 7 && i / 8 >= 2 && i / 8 < 8 { colour(100 + (i / 8 - 2) * 6 + i % 8 - 1) } else { [9; 4] }).collect();
        let view = FrameView { texture: texture((8, 10), &view), part: (1, 2, 6, 6), rect: (2, 1, 4, 4) };
        let frame = Frame { texture: texture((8, 6), &screen), view: Some(view) };
        g.set_drawn(Some(frame));
        assert_eq!(windows.map(|w| g.scaled_to(w, true)), want);
        assert_eq!(take_failure(), None);
    }

    #[test]
    fn a_screen_with_a_ui_scale_is_made_larger_without_blending() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(mut g) = Gpu::new(instance, None) else {
            eprintln!("no graphics adapter: not checked");
            return;
        };
        let (w, h) = (24u32, 18u32);
        g.resize((w, h));
        let colour = |i: u8| [i, i.wrapping_mul(7), 255 - i, 255];
        let palette: Vec<u8> = (0..=255u8).flat_map(|i| [i, i.wrapping_mul(7), 255 - i, 0]).collect();
        g.upload_palette(&palette);
        let pixels: Vec<u8> = (0..w * h).map(|i| (i as u8).wrapping_mul(37)).collect();
        let sharp = |window| Fit { sharp: true, ..Fit::with((w, h), window, true) };
        // the frame's pixel under the middle of each of the window's
        let want = |window: (u32, u32), at: &dyn Fn(u32, u32) -> [u8; 4]| -> Vec<u8> {
            let under = |p: u32, frame: u32, shown: u32| (2 * p + 1) * frame / (2 * shown);
            (0..window.1).flat_map(|y| (0..window.0).map(move |x| (x, y))).flat_map(|(x, y)| at(under(x, w, window.0), under(y, h, window.1))).collect()
        };
        let frame = |x: u32, y: u32| colour(pixels[(y * w + x) as usize]);
        // 125%, 150%, 175%, 200%, 250% and one step short of 150%
        let windows = [(30, 22), (36, 27), (42, 31), (48, 36), (60, 45), (35, 26)];
        let exact = windows.map(|(x, y)| if y * w == x * h { (x, y) } else { Fit::with((w, h), (x, y), true).shown });
        g.upload_frame(&pixels, None, None);
        g.convert_frame();
        for window in exact {
            let fit = Fit { shown: window, offset: (0, 0), ..sharp(window) };
            assert!(g.fitted(window, fit, false) == want(window, &frame), "{window:?}");
        }
        // blended without the UI scale, and where the window makes the screen smaller
        assert!(g.scaled_to((36, 27), true) != want((36, 27), &frame));
        assert!(g.fitted((20, 15), sharp((20, 15)), false) == g.scaled_to((20, 15), true));
        // the cursor's pixels are whole too, and only its part of the kept picture is drawn again
        g.set_cursor(&[(9, 7, [255, 0, 0]), (10, 7, [0, 255, 0]), (9, 9, [0, 0, 255])]);
        let with_cursor = |x: u32, y: u32| match (x, y) {
            (9, 7) => [255, 0, 0, 255],
            (10, 7) => [0, 255, 0, 255],
            (9, 9) => [0, 0, 255, 255],
            _ => frame(x, y),
        };
        assert!(g.fitted((36, 27), sharp((36, 27)), true) == want((36, 27), &with_cursor));
        g.set_cursor(&[]);
        // over a battle view the screen's pixels keep their edges, and the view is as without the UI scale
        let under = Under { size: (12, 12), pixels: vec![200; 144], rect: (6, 4, 8, 8), clear: (0..64).map(|i| (i % 3 != 0) as u8).collect() };
        g.upload_frame(&pixels, Some(&under), None);
        g.convert_frame();
        let over_view = |x: u32, y: u32| {
            let inside = (6..14).contains(&x) && (4..12).contains(&y);
            if inside && !((y - 4) * 8 + x - 6).is_multiple_of(3) { colour(200) } else { frame(x, y) }
        };
        assert!(g.fitted((36, 27), sharp((36, 27)), false) == want((36, 27), &over_view));
        assert_eq!(take_failure(), None);
    }

    #[test]
    fn the_cursor_over_the_kept_picture_is_as_the_shader_draws_it_over_the_whole_window() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(mut g) = Gpu::new(instance, None) else {
            eprintln!("no graphics adapter: not checked");
            return;
        };
        let (w, h) = (24, 18);
        g.resize((w, h));
        let palette: Vec<u8> = (0..=255u8).flat_map(|i| [i, i.wrapping_mul(7), 255 - i, 0]).collect();
        g.upload_palette(&palette);
        let cursor = |x: i32, y: i32| [(x, y, [255, 0, 0]), (x + 1, y, [0, 255, 0]), (x, y + 2, [0, 0, 255])];
        for window in [(48, 36), (61, 47), (90, 40), (17, 13)] {
            for shade in [3u8, 5] {
                g.upload_frame(&(0..w * h).map(|i| (i as u8).wrapping_mul(shade)).collect::<Vec<_>>(), None, None);
                g.convert_frame();
                let plain = g.scaled_with(window, true, false);
                for (x, y) in [(9, 7), (10, 7), (0, 0), (-1, 0), (22, 16), (23, 17)] {
                    g.set_cursor(&cursor(x, y));
                    let got = g.scaled_with(window, true, true);
                    assert_ne!(got, plain, "{window:?} {x},{y}");
                    let (rows, columns) = (g.cursor_rows, g.cursor_columns);
                    (g.cursor_rows, g.cursor_columns) = ((0, h), (0, w));
                    assert_eq!(got, g.scaled_with(window, true, true), "{window:?} {x},{y}");
                    (g.cursor_rows, g.cursor_columns) = (rows, columns);
                    // a new picture goes to the window at once, or by the copy if the one before was shown again
                    for _ in 0..2 {
                        g.frame_changed();
                        assert_eq!(got, g.scaled_with(window, true, true), "{window:?} {x},{y}");
                    }
                }
                g.set_cursor(&cursor(-9, -9));
                assert_eq!(g.scaled_with(window, true, true), plain);
                g.set_cursor(&[]);
            }
        }
        assert_eq!(take_failure(), None);
    }
}
