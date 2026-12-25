//! Shows the pixels in a replaced player colour in that colour's own palette (specs/host-window.md, section 4.4, "Replaced player
//! colours"): drawn over the converted frame, in the areas that have such pixels alone, so that the rest of a frame costs what a
//! frame with no such colour does.

use crate::display::{Owned, Players};

const SHADER: &str = r#"
@group(0) @binding(0) var index_tex: texture_2d<u32>;
@group(0) @binding(1) var owner_tex: texture_2d<u32>;
@group(0) @binding(2) var palettes: texture_2d<u32>;

struct Area {
    @builtin(position) pos: vec4<f32>,
    // The left, top, width and height of the area, and where its owners start.
    @location(0) @interpolate(flat) area: vec4<u32>,
    @location(1) @interpolate(flat) first: u32,
}

@vertex
fn vs(@builtin(vertex_index) i: u32, @location(0) area: vec4<u32>, @location(1) first: u32) -> Area {
    let corner = vec2<u32>(select(0u, 1u, i == 1u || i == 2u || i == 4u), select(0u, 1u, i == 2u || i >= 4u));
    let p = vec2<f32>(area.xy + corner * area.zw) / vec2<f32>(textureDimensions(index_tex));
    return Area(vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0), area, first);
}

@fragment
fn recolour(a: Area) -> @location(0) vec4<f32> {
    let at = vec2<u32>(a.pos.xy);
    // the areas' owners follow one another
    let n = a.first + (at.y - a.area.y) * a.area.z + at.x - a.area.x;
    let wide = textureDimensions(owner_tex).x;
    let owner = textureLoad(owner_tex, vec2<u32>(n % wide, n / wide), 0).r;
    let i = textureLoad(index_tex, at, 0);
    // the second byte is set where the picture under the frame shows
    if (owner == 0u || i.g != 0u) { discard; }
    let c = textureLoad(palettes, vec2<i32>(i32(i.r), i32(owner) - 1), 0);
    return vec4<f32>(f32(c.r), f32(c.g), f32(c.b), 255.0) / 255.0;
}
"#;

/// A picture's pixels with an owner: the texture holds those of its areas one after the other, and the buffer the areas.
pub struct Layer {
    owners: wgpu::Texture,
    group: wgpu::BindGroup,
    areas: wgpu::Buffer,
    count: u32,
}

/// The bytes of an area in the buffer.
const AREA: u64 = 20;

pub struct Recolour {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    palettes: wgpu::Texture,
}

fn texture(device: &wgpu::Device, label: &str, width: u32, height: u32, format: wgpu::TextureFormat) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn write(queue: &wgpu::Queue, to: &wgpu::Texture, [x, y, width, height]: [u32; 4], each: u32, bytes: &[u8]) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x, y, z: 0 }, ..to.as_image_copy() },
        bytes,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * each), rows_per_image: Some(height) },
        wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
    );
}

impl Recolour {
    pub fn new(device: &wgpu::Device) -> Recolour {
        let entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Uint,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("recolour"), entries: &[entry(0), entry(1), entry(2)] });
        let pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("recolour"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("recolour"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let attributes = wgpu::vertex_attr_array![0 => Uint32x4, 1 => Uint32];
        let areas = wgpu::VertexBufferLayout { array_stride: AREA, step_mode: wgpu::VertexStepMode::Instance, attributes: &attributes };
        let pipeline = crate::gpu::Gpu::pipeline(device, &shader, &pipe_layout, "recolour", wgpu::TextureFormat::Rgba8Unorm, &[Some(areas)]);
        let palettes = texture(device, "player palettes", 256, Players::MOST as u32, wgpu::TextureFormat::Rgba8Uint);
        Recolour { layout, pipeline, palettes }
    }

    pub fn set_palettes(&self, queue: &wgpu::Queue, palettes: &[u8]) {
        write(queue, &self.palettes, [0, 0, 256, palettes.len() as u32 / 1024], 4, palettes);
    }

    /// Sends the owners of a picture, whose layer is made at its first ones.
    pub fn send(&self, device: &wgpu::Device, queue: &wgpu::Queue, layer: &mut Option<Layer>, index: &wgpu::Texture, owned: &Owned) {
        if owned.areas.is_empty() {
            layer.iter_mut().for_each(|l| l.count = 0);
            return;
        }
        let l = layer.get_or_insert_with(|| {
            let owners = texture(device, "owners", index.width(), index.height(), wgpu::TextureFormat::R8Uint);
            let view = |t: &wgpu::Texture| t.create_view(&Default::default());
            let views = [view(index), view(&owners), view(&self.palettes)];
            let entries: Vec<_> = (0..).zip(&views).map(|(binding, v)| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) }).collect();
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("recolour"), layout: &self.layout, entries: &entries });
            Layer { owners, group, areas: areas_buffer(device, 256), count: 0 }
        });
        let mut areas = Vec::with_capacity(owned.areas.len() * AREA as usize);
        let mut first = 0;
        for a in &owned.areas {
            areas.extend(a.iter().chain([&first]).flat_map(|v| v.to_le_bytes()));
            first += a[2] * a[3];
        }
        l.count = owned.areas.len() as u32;
        if l.areas.size() < areas.len() as u64 {
            l.areas = areas_buffer(device, l.count.next_power_of_two());
        }
        queue.write_buffer(&l.areas, 0, &areas);
        // they never are more than the picture's pixels
        let w = index.width();
        let (rows, rest) = owned.cells.split_at(owned.cells.len() - owned.cells.len() % w as usize);
        for (y, n, cells) in [(0, w, rows), (rows.len() as u32 / w, rest.len() as u32, rest)] {
            if !cells.is_empty() {
                write(queue, &l.owners, [0, y, n, cells.len() as u32 / n], 1, cells);
            }
        }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, layer: &Layer) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &layer.group, &[]);
        pass.set_vertex_buffer(0, layer.areas.slice(..));
        pass.draw(0..6, 0..layer.count);
    }
}

fn areas_buffer(device: &wgpu::Device, areas: u32) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("owned areas"),
        size: areas as u64 * AREA,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
