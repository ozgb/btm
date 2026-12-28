//! The pictures of a mod's own that its shaders draw into and read (`specs/client-lua.md`, section 4.16).

use std::cell::Cell;

use super::effects::{scoped, Clock};
use super::{onto, COLOUR};

/// Of a picture that holds more than a colour.
const WIDE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The most bytes that a mod's pictures take, and those of all mods.
pub const MOST: u64 = 768 << 20;
pub const MOST_OF_ALL: u64 = 1536 << 20;

/// A picture that a mod's shaders draw into and read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModPicture<'a> {
    pub name: &'a str,
    pub size: Size,
    /// Of 16-bit floats and not of 8 bits.
    pub wide: bool,
    /// It holds what earlier frames drew.
    pub keep: bool,
    /// Past its edge it goes on from the other side.
    pub repeat: bool,
    /// How many it is, 1 or more, each with half of the sides of the one before.
    pub levels: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// The view's as it is drawn, with each side divided by this.
    View(u32),
    /// The same of its size in the world's pixels.
    World(u32),
    Fixed(u32, u32),
}

impl Size {
    /// In pixels, for this view.
    fn pixels(self, view: Drawn) -> (u32, u32) {
        let part = |(w, h): (u32, u32), n| (w.div_ceil(n), h.div_ceil(n));
        match self {
            Size::View(n) => part(view.pixels, n),
            Size::World(n) => part(view.places, n),
            Size::Fixed(w, h) => (w, h),
        }
    }
}

/// How large the view is: in the world's pixels, and in those it is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drawn {
    pub places: (u32, u32),
    pub pixels: (u32, u32),
}

/// What makes the levels of pictures, of the format "colour" and of "wide".
pub struct Halving {
    layout: wgpu::BindGroupLayout,
    pipes: [wgpu::RenderPipeline; 2],
}

pub struct Own {
    pub name: String,
    size: Size,
    wide: bool,
    pub keep: bool,
    pub repeat: bool,
    levels: u32,
    /// A shader reads it while it draws into it.
    twice: bool,
    made: Option<Made>,
    /// How often it was made since `take_times`.
    times: Cell<u32>,
}

struct Made {
    /// The second one is for what it held before a shader that reads it drew into it.
    sheets: Vec<Sheet>,
    halve: Option<wgpu::RenderPipeline>,
    /// The one that it is in.
    now: Cell<usize>,
    /// Nothing was drawn into it since it was to be all 0, and what the texture has is of before.
    blank: Cell<bool>,
    /// The first level was drawn on since the others were made of it.
    stale: Cell<bool>,
    of: Drawn,
    bytes: u64,
}

struct Sheet {
    texture: wgpu::Texture,
    /// All of its levels.
    whole: wgpu::TextureView,
    /// Each of them, and for all but the first the one before it, to be read.
    levels: Vec<(wgpu::TextureView, Option<wgpu::BindGroup>)>,
}

/// Where a shader draws in a picture.
pub struct Onto<'a> {
    pub view: &'a wgpu::TextureView,
    pub load: wgpu::LoadOp<wgpu::Color>,
    pub pixels: (u32, u32),
}

const ZEROS: wgpu::LoadOp<wgpu::Color> = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);

impl Halving {
    pub fn ready(device: &wgpu::Device, halving: &mut Option<Halving>) -> Result<(), String> {
        if halving.is_none() {
            *halving = Some(scoped(device, || Halving::new(device))?);
        }
        Ok(())
    }

    fn new(device: &wgpu::Device) -> Halving {
        let ty = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
        let entries = [wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None }];
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("levels"), entries: &entries });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("levels"), source: wgpu::ShaderSource::Wgsl(include_str!("levels.wgsl").into()) });
        let pipes = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("levels"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipe = |format: wgpu::TextureFormat| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("levels"),
                layout: Some(&pipes),
                vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(format.into())] }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        Halving { pipes: [pipe(COLOUR), pipe(WIDE)], layout }
    }
}

impl Sheet {
    fn new(device: &wgpu::Device, size: (u32, u32), levels: u32, format: wgpu::TextureFormat, halving: Option<&Halving>) -> Sheet {
        use wgpu::TextureUsages as U;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("a mod's picture"),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: U::RENDER_ATTACHMENT | U::TEXTURE_BINDING | U::COPY_SRC | U::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let level = |i| texture.create_view(&wgpu::TextureViewDescriptor { base_mip_level: i, mip_level_count: Some(1), ..Default::default() });
        let before = |i| {
            let entries = [wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&level(i)) }];
            halving.map(|h| device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("levels"), layout: &h.layout, entries: &entries }))
        };
        let levels = (0..levels).map(|i| (level(i), i.checked_sub(1).and_then(before))).collect();
        Sheet { whole: texture.create_view(&Default::default()), levels, texture }
    }
}

impl Own {
    pub fn new(p: &ModPicture, twice: bool) -> Own {
        Own { name: p.name.to_string(), size: p.size, wide: p.wide, keep: p.keep, repeat: p.repeat, levels: p.levels, twice, made: None, times: Cell::new(0) }
    }

    pub fn is(&self, p: &ModPicture) -> bool {
        *p == ModPicture { name: &self.name, size: self.size, wide: self.wide, keep: self.keep, repeat: self.repeat, levels: self.levels }
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        if self.wide { WIDE } else { COLOUR }
    }

    /// Its size in places, for a view of this size in them.
    pub fn places(&self, view: (u32, u32)) -> [f32; 2] {
        let (w, h) = if let Size::Fixed(w, h) = self.size { (w, h) } else { view };
        [w as f32, h as f32]
    }

    /// Its levels when it is this large: they end with one pixel.
    fn levels(&self, (w, h): (u32, u32)) -> u32 {
        self.levels.clamp(1, w.max(h).max(1).ilog2() + 1)
    }

    /// What it takes when it is made for this view.
    pub fn bytes(&self, view: Drawn) -> u64 {
        let (w, h) = self.size.pixels(view);
        let pixels: u64 = (0..self.levels((w, h))).map(|i| (w >> i).max(1) as u64 * (h >> i).max(1) as u64).sum();
        pixels * if self.wide { 8 } else { 4 } * (1 + self.twice as u64)
    }

    /// What it takes now.
    pub fn taken(&self) -> u64 {
        self.made.as_ref().map_or(0, |m| m.bytes)
    }

    pub fn fits(&self, view: Drawn) -> bool {
        self.made.as_ref().is_some_and(|m| match self.size {
            Size::View(_) => m.of == view,
            // it covers the same places with the same pixels at another scale
            Size::World(_) => m.of.places == view.places,
            Size::Fixed(..) => true,
        })
    }

    pub fn take_times(&self) -> u32 {
        self.times.take()
    }

    /// Gives its memory back. It is all 0 when it is made again.
    pub fn drop_it(&mut self) {
        self.made = None;
    }

    /// It is all 0 from here on.
    pub fn clear(&mut self) {
        self.made.iter().for_each(|m| m.blank.set(true));
    }

    pub fn make(&mut self, device: &wgpu::Device, view: Drawn, halving: &mut Option<Halving>) -> Result<(), String> {
        self.made = None;
        let size = self.size.pixels(view);
        let levels = self.levels(size);
        if levels > 1 {
            Halving::ready(device, halving)?;
        }
        let halving = halving.as_ref().filter(|_| levels > 1);
        let sheets = scoped(device, || (0..1 + self.twice as usize).map(|_| Sheet::new(device, size, levels, self.format(), halving)).collect())?;
        let halve = halving.map(|h| h.pipes[self.wide as usize].clone());
        self.made = Some(Made { sheets, halve, now: Cell::new(0), blank: Cell::new(true), stale: Cell::new(false), of: view, bytes: self.bytes(view) });
        self.times.set(self.times.get() + 1);
        Ok(())
    }

    /// What it holds, for a shader to read.
    pub fn held(&self, enc: &mut wgpu::CommandEncoder, clock: &Clock) -> Option<&wgpu::TextureView> {
        let m = self.made.as_ref()?;
        let sheet = &m.sheets[m.now.get()];
        let (blank, stale) = (m.blank.replace(false), m.stale.replace(false));
        for (view, before) in sheet.levels.iter().filter(|(_, before)| blank || stale && before.is_some()) {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("a mod's picture"), color_attachments: &[onto(view, ZEROS)], timestamp_writes: clock.pass(false), ..Default::default() });
            if let (false, Some(halve), Some(before)) = (blank, &m.halve, before) {
                pass.set_pipeline(halve);
                pass.set_bind_group(0, before, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        Some(&sheet.whole)
    }

    /// Where a shader draws, which draws all of it anew if `whole`. When it reads the picture too, after `held`, what that gave stays as it is.
    pub fn next(&self, enc: &mut wgpu::CommandEncoder, whole: bool, reads_it: bool) -> Option<Onto<'_>> {
        let m = self.made.as_ref()?;
        let from = m.now.get();
        let to = if reads_it { 1 - from } else { from };
        let texture = &m.sheets[to].texture;
        if reads_it && !whole {
            enc.copy_texture_to_texture(m.sheets[from].texture.as_image_copy(), texture.as_image_copy(), texture.size());
        }
        m.now.set(to);
        m.stale.set(true);
        let blank = m.blank.replace(false);
        Some(Onto { view: &m.sheets[to].levels[0].0, load: if whole || blank { ZEROS } else { wgpu::LoadOp::Load }, pixels: (texture.width(), texture.height()) })
    }
}
