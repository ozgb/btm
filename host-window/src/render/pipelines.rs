//! The ways a frame's pieces are put on the screen.

use wgpu::{BlendComponent, BlendFactor as F, BlendOperation, BlendState, CompareFunction as C};

use super::{mesh, COLOUR, DEPTH, HEIGHT, QUAD};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Quads over what is there, thinned by their alpha.
    Over,
    /// `Over` of what lets nothing through, which needs no blending.
    Opaque,
    /// `Over` of what lets something through and gives its height all the same.
    Through,
    Lighten,
    Gray,
    Model,
    /// A see-through model's depth, and then its colours where its nearest faces are.
    ModelDepth,
    ModelNearest,
    Shadow,
    Wire,
    /// Behind what is there, as far as that lets it through.
    Fill,
}

pub struct Pipelines {
    pub layout: wgpu::BindGroupLayout,
    pipe_layout: wgpu::PipelineLayout,
    kinds: Vec<(Kind, wgpu::RenderPipeline)>,
    pub overlay: wgpu::RenderPipeline,
}

/// The same with a second target, for the heights of what shows.
pub struct WithHeights {
    kinds: Vec<(Kind, wgpu::RenderPipeline)>,
    pub ground: wgpu::RenderPipeline,
    pub ground_layout: wgpu::BindGroupLayout,
}

impl WithHeights {
    pub fn of(&self, kind: Kind) -> &wgpu::RenderPipeline {
        &self.kinds[kind as usize].1
    }
}

/// The factors of the colours, and those of the alphas: an opaque screen stays opaque with each pair used here.
fn blend(colour: (F, F), alpha: (F, F)) -> Option<BlendState> {
    let c = |(src_factor, dst_factor)| BlendComponent { src_factor, dst_factor, operation: BlendOperation::Add };
    Some(BlendState { color: c(colour), alpha: c(alpha) })
}

impl Pipelines {
    pub fn new(device: &wgpu::Device) -> Pipelines {
        let stages = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let picture = |sample_type, view_dimension| wgpu::BindingType::Texture { sample_type, view_dimension, multisampled: false };
        let buffer = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let (one, layers) = (wgpu::TextureViewDimension::D2, wgpu::TextureViewDimension::D2Array);
        let list = buffer(wgpu::BufferBindingType::Storage { read_only: true });
        let types = [
            buffer(wgpu::BufferBindingType::Uniform),
            picture(wgpu::TextureSampleType::Uint, layers),
            picture(wgpu::TextureSampleType::Uint, layers),
            picture(wgpu::TextureSampleType::Uint, one),
            picture(wgpu::TextureSampleType::Uint, one),
            picture(wgpu::TextureSampleType::Float { filterable: false }, one),
            list,
            list,
            list,
            list,
            list,
            picture(wgpu::TextureSampleType::Float { filterable: false }, one),
            picture(wgpu::TextureSampleType::Float { filterable: false }, one),
            list,
        ];
        let entries: Vec<_> = types.into_iter().enumerate().map(|(i, ty)| wgpu::BindGroupLayoutEntry { binding: i as u32, visibility: stages, ty, count: None }).collect();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("frame"), entries: &entries });
        let pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("frame"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let (kinds, overlay) = kinds(device, [&pipe_layout; 2], include_str!("shader.wgsl"), false);
        Pipelines { layout, pipe_layout, kinds, overlay }
    }

    pub fn with_heights(&self, device: &wgpu::Device) -> WithHeights {
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let ground_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ground"),
            entries: &[
                entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
                entry(1, wgpu::ShaderStages::VERTEX, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Uint, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("heights"), bind_group_layouts: &[Some(&self.layout), Some(&ground_layout)], immediate_size: 0 });
        let (kinds, ground) = kinds(device, [&self.pipe_layout, &layout], concat!(include_str!("shader.wgsl"), include_str!("heights.wgsl")), true);
        WithHeights { kinds, ground, ground_layout }
    }

    pub fn of(&self, kind: Kind) -> &wgpu::RenderPipeline {
        // the list is in the order of the kinds
        &self.kinds[kind as usize].1
    }
}

/// A pipeline of each kind, and one more, which has the second layout: the overlay's, or the ground's with `heights`.
fn kinds(device: &wgpu::Device, layouts: [&wgpu::PipelineLayout; 2], text: &'static str, heights: bool) -> (Vec<(Kind, wgpu::RenderPipeline)>, wgpu::RenderPipeline) {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("frame"),
        source: wgpu::ShaderSource::Wgsl(text.into()),
    });

    let quad = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Uint32x4, 7 => Float32x4];
    let vertex = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Uint32x4, 3 => Float32x3];
    let make = |fs: &str, meshes: bool, blend: Option<BlendState>, write_mask, depth: Option<(C, bool)>, topology| {
        let buffer = if meshes {
            wgpu::VertexBufferLayout { array_stride: mesh::VERTEX, step_mode: wgpu::VertexStepMode::Vertex, attributes: &vertex }
        } else {
            wgpu::VertexBufferLayout { array_stride: QUAD, step_mode: wgpu::VertexStepMode::Instance, attributes: &quad }
        };
        let buffers = [Some(buffer)];
        let ground = fs == "ground_fs";
        // the entry points that give a height; the others leave the heights as they are
        let gives = ground || fs.contains("_height_");
        let keep = BlendComponent { src_factor: F::SrcAlpha, dst_factor: F::OneMinusSrcAlpha, operation: BlendOperation::Add };
        let height = wgpu::ColorTargetState {
            format: HEIGHT,
            blend: gives.then_some(BlendState { color: keep, alpha: keep }),
            write_mask: if gives { wgpu::ColorWrites::RED } else { wgpu::ColorWrites::empty() },
        };
        let targets = [Some(wgpu::ColorTargetState { format: COLOUR, blend, write_mask }), Some(height)];
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(fs),
            layout: Some(layouts[ground as usize]),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some(if ground { "ground_vs" } else if meshes { "mesh_vs" } else { "quad_vs" }),
                compilation_options: Default::default(),
                buffers: if ground { &[] } else { &buffers },
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(fs),
                compilation_options: Default::default(),
                targets: if heights { &targets } else { &targets[..1] },
            }),
            // the rasteriser's spans have nothing between them on a face that goes round the other way
            primitive: wgpu::PrimitiveState { topology, front_face: wgpu::FrontFace::Cw, cull_mode: meshes.then_some(wgpu::Face::Back), ..Default::default() },
            depth_stencil: depth.map(|(compare, write)| wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(write),
                depth_compare: Some(compare),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        })
    };
    let (all, none) = (wgpu::ColorWrites::ALL, wgpu::ColorWrites::empty());
    let (triangles, lines) = (wgpu::PrimitiveTopology::TriangleList, wgpu::PrimitiveTopology::LineList);
    let over = blend((F::One, F::OneMinusSrcAlpha), (F::One, F::OneMinusSrcAlpha));
    let behind = blend((F::OneMinusDstAlpha, F::One), (F::OneMinusDstAlpha, F::One));
    let flat = Some((C::Always, false));
    let (opaque_fs, mesh_fs) = if heights { ("over_height_fs", "mesh_height_fs") } else { ("over_fs", "mesh_fs") };
    let kinds = vec![
        (Kind::Over, make("over_fs", false, over, all, flat, triangles)),
        (Kind::Opaque, make(opaque_fs, false, None, all, flat, triangles)),
        (Kind::Through, make(opaque_fs, false, over, all, flat, triangles)),
        (Kind::Lighten, make("lighten_fs", false, blend((F::Dst, F::One), (F::Zero, F::One)), all, flat, triangles)),
        (Kind::Gray, make("gray_fs", false, None, all, flat, triangles)),
        (Kind::Model, make(mesh_fs, true, over, all, Some((C::GreaterEqual, true)), triangles)),
        (Kind::ModelDepth, make("mesh_fs", true, None, none, Some((C::GreaterEqual, true)), triangles)),
        (Kind::ModelNearest, make(mesh_fs, true, over, all, Some((C::Equal, false)), triangles)),
        (Kind::Shadow, make("shadow_fs", true, over, all, Some((C::Greater, true)), triangles)),
        (Kind::Wire, make("wire_fs", true, over, all, Some((C::GreaterEqual, false)), lines)),
        (Kind::Fill, make("over_fs", false, behind, all, flat, triangles)),
    ];
    let last = if heights { make("ground_fs", false, None, none, flat, triangles) } else { make("over_fs", false, over, all, None, triangles) };
    (kinds, last)
}
