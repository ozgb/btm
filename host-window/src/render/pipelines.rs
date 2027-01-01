//! The ways a frame's pieces are put on the screen.

use wgpu::{BlendComponent, BlendFactor as F, BlendOperation, BlendState, CompareFunction as C};

use super::heights::Reads;
use super::{mesh, COLOUR, DEPTH, FACES, HEIGHT, QUAD, UNITS};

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
    /// `Opaque` of the map's tiles alone.
    Terrain,
    /// `Model` of one that lets nothing through and has nothing out of the ordinary: no other colours, no bands and nothing cut off.
    ModelPlain,
    /// `ModelNearest` of a see-through model, where a shader reads what lies over the world (`WithMore` alone).
    ModelOver,
}

pub struct Pipelines {
    pub layout: wgpu::BindGroupLayout,
    pipe_layout: wgpu::PipelineLayout,
    kinds: Vec<(Kind, wgpu::RenderPipeline)>,
    pub overlay: wgpu::RenderPipeline,
}

/// The same with more targets: for the heights of what shows, for which way it faces, for which unit it is, or for several of them.
pub struct WithMore {
    kinds: Vec<(Kind, wgpu::RenderPipeline)>,
    pub ground: wgpu::RenderPipeline,
}

impl WithMore {
    pub fn of(&self, kind: Kind) -> &wgpu::RenderPipeline {
        of(&self.kinds, kind)
    }
}

/// The list is in the order of the kinds.
fn of(kinds: &[(Kind, wgpu::RenderPipeline)], kind: Kind) -> &wgpu::RenderPipeline {
    &kinds.get(kind as usize).unwrap_or(&kinds[Kind::ModelNearest as usize]).1
}

/// The factors of the colours, and those of the alphas: an opaque screen stays opaque with each pair used here.
fn blend(colour: (F, F), alpha: (F, F)) -> Option<BlendState> {
    let c = |(src_factor, dst_factor)| BlendComponent { src_factor, dst_factor, operation: BlendOperation::Add };
    Some(BlendState { color: c(colour), alpha: c(alpha) })
}

/// The targets of a height, of which way it faces and of which unit it is, of a pass that gives them: where the alpha is 0 they stay as
/// they are, and where it is 1 they are its. The gray of the fog, the second one's alpha, stays in either case.
pub fn keep_by_alpha() -> [wgpu::ColorTargetState; 3] {
    let keep = BlendComponent { src_factor: F::SrcAlpha, dst_factor: F::OneMinusSrcAlpha, operation: BlendOperation::Add };
    let most = BlendComponent { src_factor: F::One, dst_factor: F::One, operation: BlendOperation::Max };
    [
        wgpu::ColorTargetState { format: HEIGHT, blend: Some(BlendState { color: keep, alpha: keep }), write_mask: wgpu::ColorWrites::RED },
        wgpu::ColorTargetState { format: FACES, blend: Some(BlendState { color: keep, alpha: most }), write_mask: wgpu::ColorWrites::COLOR },
        wgpu::ColorTargetState { format: UNITS, blend: Some(BlendState { color: keep, alpha: keep }), write_mask: wgpu::ColorWrites::COLOR },
    ]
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
        let (kinds, overlay) = kinds(device, [&pipe_layout; 2], include_str!("shader.wgsl"), Reads::default());
        Pipelines { layout, pipe_layout, kinds, overlay }
    }

    /// What the ground's heights are drawn from: its place and the map's cells.
    pub fn ground_layout(&self, device: &wgpu::Device) -> wgpu::BindGroupLayout {
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ground"),
            entries: &[
                entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
                entry(1, wgpu::ShaderStages::VERTEX, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
            ],
        })
    }

    fn with_ground(&self, device: &wgpu::Device, ground: &wgpu::BindGroupLayout) -> wgpu::PipelineLayout {
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("heights"), bind_group_layouts: &[Some(&self.layout), Some(ground)], immediate_size: 0 })
    }

    /// `of` says which of the targets there are, and has one of them.
    pub fn with_more(&self, device: &wgpu::Device, ground: &wgpu::BindGroupLayout, of: Reads) -> WithMore {
        let layout = self.with_ground(device, ground);
        let text = if of.faces || of.units { WITH_FACES } else { concat!(include_str!("shader.wgsl"), include_str!("heights.wgsl")) };
        let (kinds, ground) = kinds(device, [&self.pipe_layout, &layout], text, of);
        WithMore { kinds, ground }
    }

    /// Draws the ground's heights on a target that has nothing else.
    pub fn ground_alone(&self, device: &wgpu::Device, ground: &wgpu::BindGroupLayout) -> wgpu::RenderPipeline {
        let layout = self.with_ground(device, ground);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("ground"), source: wgpu::ShaderSource::Wgsl(WITH_FACES.into()) });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ground"),
            layout: Some(&layout),
            vertex: wgpu::VertexState { module: &shader, entry_point: Some("ground_vs"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some("ground_alone_fs"), compilation_options: Default::default(), targets: &[Some(HEIGHT.into())] }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        })
    }

    pub fn of(&self, kind: Kind) -> &wgpu::RenderPipeline {
        of(&self.kinds, kind)
    }
}

const WITH_FACES: &str = concat!(include_str!("shader.wgsl"), include_str!("heights.wgsl"), include_str!("normals.wgsl"), include_str!("faces.wgsl"));

/// A pipeline of each kind, and one more, which has the second layout: the overlay's, or the ground's with the targets that `more` has.
fn kinds(device: &wgpu::Device, layouts: [&wgpu::PipelineLayout; 2], text: &'static str, more: Reads) -> (Vec<(Kind, wgpu::RenderPipeline)>, wgpu::RenderPipeline) {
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
        let ground = fs.starts_with("ground_");
        // the entry points that give a height, and which way that faces and which unit it is; the others leave these as they are
        let faces = fs.contains("_faces_");
        let gives = ground || faces || fs.contains("_height_");
        let [gives_height, gives_face, gives_unit] = keep_by_alpha();
        let none = |format| wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::empty() };
        let height = if gives { gives_height } else { none(HEIGHT) };
        // those that say where the fog is gray, which stays said, and what lies over a thing, which leaves whose number it is
        let marks = fs.contains("_mark_");
        let some = |target: wgpu::ColorTargetState, marked| match (faces, marks) {
            (true, _) => target,
            (_, true) => wgpu::ColorTargetState { write_mask: marked, ..target },
            _ => none(target.format),
        };
        let (face, unit) = (some(gives_face, wgpu::ColorWrites::ALPHA), some(gives_unit, wgpu::ColorWrites::BLUE));
        let targets = [Some(wgpu::ColorTargetState { format: COLOUR, blend, write_mask }), more.heights.then_some(height), more.faces.then_some(face), more.units.then_some(unit)];
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(fs),
            layout: Some(layouts[ground as usize]),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some(if ground && faces { "ground_faces_vs" } else if ground { "ground_vs" } else if meshes { "mesh_vs" } else { "quad_vs" }),
                compilation_options: Default::default(),
                buffers: if ground { &[] } else { &buffers },
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(fs),
                compilation_options: Default::default(),
                targets: &targets[..more.targets()],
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
    let [over_fs, opaque_fs, gray_fs, mesh_fs, ground_fs] = match more {
        Reads { faces: true, .. } | Reads { units: true, .. } => ["over_mark_fs", "over_faces_fs", "gray_mark_fs", "mesh_faces_fs", "ground_faces_fs"],
        Reads { heights: true, .. } => ["over_fs", "over_height_fs", "gray_fs", "mesh_height_fs", "ground_fs"],
        _ => ["over_fs", "over_fs", "gray_fs", "mesh_fs", ""],
    };
    let [lighten_fs, shadow_fs, wire_fs] = if more.units { ["lighten_mark_fs", "shadow_mark_fs", "wire_mark_fs"] } else { ["lighten_fs", "shadow_fs", "wire_fs"] };
    // these two have shaders of their own where the colour is all that is drawn
    let (terrain_fs, plain_fs, plain_blend) = if more == Reads::default() { ("terrain_fs", "mesh_plain_fs", None) } else { (opaque_fs, mesh_fs, over) };
    let mut kinds = vec![
        (Kind::Over, make(over_fs, false, over, all, flat, triangles)),
        (Kind::Opaque, make(opaque_fs, false, None, all, flat, triangles)),
        (Kind::Through, make(opaque_fs, false, over, all, flat, triangles)),
        (Kind::Lighten, make(lighten_fs, false, blend((F::Dst, F::One), (F::Zero, F::One)), all, flat, triangles)),
        (Kind::Gray, make(gray_fs, false, None, all, flat, triangles)),
        (Kind::Model, make(mesh_fs, true, over, all, Some((C::GreaterEqual, true)), triangles)),
        (Kind::ModelDepth, make("mesh_fs", true, None, none, Some((C::GreaterEqual, true)), triangles)),
        (Kind::ModelNearest, make(mesh_fs, true, over, all, Some((C::Equal, false)), triangles)),
        (Kind::Shadow, make(shadow_fs, true, over, all, Some((C::Greater, true)), triangles)),
        (Kind::Wire, make(wire_fs, true, over, all, Some((C::GreaterEqual, false)), lines)),
        (Kind::Fill, make("over_fs", false, behind, all, flat, triangles)),
        (Kind::Terrain, make(terrain_fs, false, None, all, flat, triangles)),
        (Kind::ModelPlain, make(plain_fs, true, plain_blend, all, Some((C::GreaterEqual, true)), triangles)),
    ];
    if more.units {
        kinds.push((Kind::ModelOver, make("mesh_mark_fs", true, over, all, Some((C::Equal, false)), triangles)));
    }
    let last = if ground_fs.is_empty() { make("over_fs", false, over, all, None, triangles) } else { make(ground_fs, false, None, none, flat, triangles) };
    (kinds, last)
}
