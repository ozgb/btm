//! Shows the pixels in a replaced player colour in that colour's own palette (specs/host-window.md, section 4.4, "Replaced player
//! colours"): drawn over the converted frame, in the areas that have such pixels alone, so that the rest of a frame costs what a
//! frame with no such colour does.

use crate::display::{Owned, Players};

const SHADER: &str = r#"
@group(0) @binding(0) var index_tex: texture_2d<u32>;
@group(0) @binding(1) var owner_tex: texture_2d<u32>;
@group(0) @binding(2) var palettes: texture_2d<u32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn recolour(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(pos.xy);
    let owner = textureLoad(owner_tex, at, 0).r;
    let i = textureLoad(index_tex, at, 0);
    // the second byte is set where the picture under the frame shows
    if (owner == 0u || i.g != 0u) { discard; }
    let c = textureLoad(palettes, vec2<i32>(i32(i.r), i32(owner) - 1), 0);
    return vec4<f32>(f32(c.r), f32(c.g), f32(c.b), 255.0) / 255.0;
}
"#;

/// A picture's pixels with an owner. The texture holds them in `areas` alone; the rest of it is of earlier frames.
pub struct Layer {
    owners: wgpu::Texture,
    group: wgpu::BindGroup,
    areas: Vec<[u32; 4]>,
}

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
            visibility: wgpu::ShaderStages::FRAGMENT,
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
        let pipeline = crate::gpu::pipeline(device, &shader, &pipe_layout, "recolour", wgpu::TextureFormat::Rgba8Unorm);
        let palettes = texture(device, "player palettes", 256, Players::MOST as u32, wgpu::TextureFormat::Rgba8Uint);
        Recolour { layout, pipeline, palettes }
    }

    pub fn set_palettes(&self, queue: &wgpu::Queue, palettes: &[u8]) {
        write(queue, &self.palettes, [0, 0, 256, palettes.len() as u32 / 1024], 4, palettes);
    }

    /// Sends the owners of a picture, whose layer is made at its first ones.
    pub fn send(&self, device: &wgpu::Device, queue: &wgpu::Queue, layer: &mut Option<Layer>, index: &wgpu::Texture, owned: &Owned) {
        if owned.areas.is_empty() {
            layer.iter_mut().for_each(|l| l.areas.clear());
            return;
        }
        let l = layer.get_or_insert_with(|| {
            let owners = texture(device, "owners", index.width(), index.height(), wgpu::TextureFormat::R8Uint);
            let view = |t: &wgpu::Texture| t.create_view(&Default::default());
            let views = [view(index), view(&owners), view(&self.palettes)];
            let entries: Vec<_> = (0..).zip(&views).map(|(binding, v)| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) }).collect();
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("recolour"), layout: &self.layout, entries: &entries });
            Layer { owners, group, areas: Vec::new() }
        });
        l.areas.clone_from(&owned.areas);
        for (a, cells) in owned.parts() {
            write(queue, &l.owners, a, 1, cells);
        }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, layer: &Layer) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &layer.group, &[]);
        for &[x, y, w, h] in &layer.areas {
            pass.set_scissor_rect(x, y, w, h);
            pass.draw(0..3, 0..1);
        }
    }
}
