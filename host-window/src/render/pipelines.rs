//! The ways a frame's pieces are put on the screen.

use wgpu::{BlendComponent, BlendFactor as F, BlendOperation, BlendState, CompareFunction as C};

use super::{mesh, COLOUR, DEPTH, QUAD};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Quads over what is there, thinned by their alpha.
    Over,
    /// `Over` of what lets nothing through, which needs no blending.
    Opaque,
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
    kinds: Vec<(Kind, wgpu::RenderPipeline)>,
    pub overlay: wgpu::RenderPipeline,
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
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("frame"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });

        let quad = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Uint32x4, 7 => Float32x4];
        let vertex = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Uint32x4, 3 => Float32x3];
        let make = |fs: &str, meshes: bool, blend: Option<BlendState>, write_mask, depth: Option<(C, bool)>, topology| {
            let buffer = if meshes {
                wgpu::VertexBufferLayout { array_stride: mesh::VERTEX, step_mode: wgpu::VertexStepMode::Vertex, attributes: &vertex }
            } else {
                wgpu::VertexBufferLayout { array_stride: QUAD, step_mode: wgpu::VertexStepMode::Instance, attributes: &quad }
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&pipe_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(if meshes { "mesh_vs" } else { "quad_vs" }),
                    compilation_options: Default::default(),
                    buffers: &[Some(buffer)],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: COLOUR, blend, write_mask })],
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
        let kinds = vec![
            (Kind::Over, make("over_fs", false, over, all, flat, triangles)),
            (Kind::Opaque, make("over_fs", false, None, all, flat, triangles)),
            (Kind::Lighten, make("lighten_fs", false, blend((F::Dst, F::One), (F::Zero, F::One)), all, flat, triangles)),
            (Kind::Gray, make("gray_fs", false, None, all, flat, triangles)),
            (Kind::Model, make("mesh_fs", true, over, all, Some((C::GreaterEqual, true)), triangles)),
            (Kind::ModelDepth, make("mesh_fs", true, None, none, Some((C::GreaterEqual, true)), triangles)),
            (Kind::ModelNearest, make("mesh_fs", true, over, all, Some((C::Equal, false)), triangles)),
            (Kind::Shadow, make("shadow_fs", true, over, all, Some((C::Greater, true)), triangles)),
            (Kind::Wire, make("wire_fs", true, over, all, Some((C::GreaterEqual, false)), lines)),
            (Kind::Fill, make("over_fs", false, behind, all, flat, triangles)),
        ];
        let overlay = make("over_fs", false, over, all, None, triangles);
        Pipelines { layout, kinds, overlay }
    }

    pub fn of(&self, kind: Kind) -> &wgpu::RenderPipeline {
        // the list is in the order of the kinds
        &self.kinds[kind as usize].1
    }
}
