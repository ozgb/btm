//! What the shaders of mods read beside the world's picture (`specs/client-lua.md`, section 4.16): how high what shows is, which way it
//! faces, what it is, which unit, and whether the fog is on it, on targets as large as the frame, and the map's heights.
//!
//! Only what the player may know goes in: the ground, the things of the scene that are marked as seen, and 0 where the fog is black.
//! What no shader that is switched on reads is not drawn.

use std::rc::Rc;

use btm_raster::formats::Tnt;

use super::effects::scoped;
use super::bytes::Bytes;
use super::draw::cut;
use super::pipelines::{Kind, Pipelines, WithMore};
use super::{texture, GpuRenderer, Step, FACES, HEIGHT, UNITS};

/// What a shader reads, or all of a frame's do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reads {
    /// The picture that is drawn so far.
    pub world: bool,
    /// How high what shows is.
    pub heights: bool,
    /// Which way it faces, what it is, and the gray of the fog.
    pub faces: bool,
    /// How high the ground is, whatever stands on it.
    pub ground: bool,
    /// The number of the unit that shows, and what lies over what shows: one picture has both.
    pub units: bool,
    /// The map's heights.
    pub cells: bool,
    /// The map's picture or its size.
    pub map: bool,
}

impl Reads {
    pub fn and(self, b: Reads) -> Reads {
        Reads {
            world: self.world || b.world,
            heights: self.heights || b.heights,
            faces: self.faces || b.faces,
            ground: self.ground || b.ground,
            units: self.units || b.units,
            cells: self.cells || b.cells,
            map: self.map || b.map,
        }
    }

    /// Whether something is drawn for it.
    pub fn drawn(&self) -> bool {
        self.heights || self.faces || self.ground || self.units
    }

    /// How many targets the world's pass has with these.
    pub fn targets(&self) -> usize {
        if self.units { 4 } else if self.faces { 3 } else { 1 + self.heights as usize }
    }

    fn each(&self) -> [bool; 4] {
        [self.heights, self.faces, self.ground, self.units]
    }
}

/// What the next operations show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    /// A thing in the world that the player sees, this high above the map's 0.
    Thing(i32, Is),
    /// What lies over it and has no height, of a thing that the player sees.
    Over(Over),
    /// The fog, whose black hides the height too.
    Fog,
    /// What has no height, or none that may be told.
    Other,
}

/// What a thing is to a shader, as the constants of `inputs.wgsl` number it. The ground is 1, and the black 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Is {
    Unit = 2,
    Feature = 3,
    Shot = 4,
    Blast = 5,
    Wreck = 6,
}

/// What lies over what shows, to a shader, as the constants of `inputs.wgsl` number it. 0 is nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    Shadow = 1,
    Smoke = 2,
    Flame = 3,
    Spark = 4,
    Foam = 5,
    Light = 6,
    /// What else is half transparent, such as a cloaked unit.
    Ghost = 7,
}

/// In the place of what a quad shows (`faces.wgsl`): the fog's gray.
pub(super) const GRAY: u32 = 15;

/// A height as the lists hold it. 0 is none.
fn code(h: i32) -> u32 {
    (h.clamp(-32767, 32767) + 32768) as u32
}

/// Which way a face with these three of its corners faces, in the map's axes, as a quad holds it in 12 bits (`normals.wgsl`): the side that
/// the viewer sees. 0 for one that has none.
pub(super) fn facing([a, b, c]: [[f32; 3]; 3]) -> u32 {
    let (p, q): ([f32; 3], [f32; 3]) = (std::array::from_fn(|k| b[k] - a[k]), std::array::from_fn(|k| c[k] - a[k]));
    let n: [f32; 3] = std::array::from_fn(|k| p[(k + 1) % 3] * q[(k + 2) % 3] - p[(k + 2) % 3] * q[(k + 1) % 3]);
    let sum = n.iter().map(|v| v.abs()).sum::<f32>();
    if sum == 0.0 || !sum.is_finite() {
        return 0;
    }
    let to_viewer = 2.0 * n[1] + n[2];
    let [x, y, z] = n.map(|v| v / if to_viewer < 0.0 { -sum } else { sum });
    let side = |v: f32| if v < 0.0 { -1.0 } else { 1.0 };
    let (x, z) = if y < 0.0 { ((1.0 - z.abs()) * side(x), (1.0 - x.abs()) * side(z)) } else { (x, z) };
    let bits = |v: f32| (v * 31.0 + 31.0).round().clamp(0.0, 62.0) as u32;
    bits(x) | bits(z) << 6
}

pub(super) struct Heights {
    /// For the heights, for which way things face, for the units' numbers, and for those of them that are read together.
    pipes: [Option<WithMore>; 7],
    alone: Option<wgpu::RenderPipeline>,
    ground_layout: wgpu::BindGroupLayout,
    /// In the order of `Reads::each`.
    targets: [Option<wgpu::Texture>; 4],
    /// The frame's first pass is still to come.
    pub blank: bool,
    params: wgpu::Buffer,
    ground: Option<(Rc<Tnt>, wgpu::TextureView, wgpu::BindGroup)>,
}

impl Heights {
    pub fn new(device: &wgpu::Device, pipes: &Pipelines) -> Heights {
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ground"),
            size: 48,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Heights { pipes: Default::default(), alone: None, ground_layout: pipes.ground_layout(device), targets: Default::default(), blank: true, params, ground: None }
    }

    /// Makes what draws the targets that these read, where it isn't made yet.
    pub fn ready(&mut self, device: &wgpu::Device, pipes: &Pipelines, reads: Reads) -> Result<(), String> {
        if let Some(i) = which(reads).filter(|&i| self.pipes[i].is_none()) {
            self.pipes[i] = Some(scoped(device, || pipes.with_more(device, &self.ground_layout, reads))?);
        }
        if reads.ground && self.alone.is_none() {
            self.alone = Some(scoped(device, || pipes.ground_alone(device, &self.ground_layout))?);
        }
        Ok(())
    }

    /// What the world's pass is drawn with, when it has more targets than the frame's.
    pub fn pipes(&self, reads: Reads) -> Option<&WithMore> {
        self.pipes[which(reads)?].as_ref()
    }

    /// Makes the targets as large as the frame. True when they are to be cleared.
    pub fn fit(&mut self, device: &wgpu::Device, size: (u32, u32), reads: Reads) -> Result<bool, String> {
        for ((t, wanted), format) in self.targets.iter_mut().zip(reads.each()).zip([HEIGHT, FACES, HEIGHT, UNITS]) {
            if t.as_ref().is_some_and(|t| (t.width(), t.height()) != size) {
                *t = None;
            }
            if wanted && t.is_none() {
                *t = Some(scoped(device, || texture(device, "what shows", size, format, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC))?);
                self.blank = true;
            }
        }
        Ok(std::mem::take(&mut self.blank))
    }

    /// The targets that these read, which `fit` has made: the heights, which way things face, the ground's heights, and the units' numbers.
    pub fn drawn(&self, reads: Reads) -> [Option<&wgpu::Texture>; 4] {
        let each = reads.each();
        std::array::from_fn(|i| self.targets[i].as_ref().filter(|_| each[i]))
    }

    pub fn views(&self, reads: Reads) -> [Option<wgpu::TextureView>; 4] {
        self.drawn(reads).map(|t| t.map(|t| t.create_view(&Default::default())))
    }

    /// The map's heights, a value for each cell.
    pub fn cells(&self) -> Option<&wgpu::TextureView> {
        self.ground.as_ref().map(|g| &g.1)
    }

    pub fn draw_ground(&self, pass: &mut wgpu::RenderPass, pipe: &wgpu::RenderPipeline, cells: u32) {
        let Some((.., group)) = &self.ground else { return };
        pass.set_pipeline(pipe);
        pass.set_bind_group(1, group, &[]);
        pass.draw(0..6, 0..cells);
    }

    /// The ground's heights on their own target, in a pass of its own.
    pub fn draw_alone(&self, enc: &mut wgpu::CommandEncoder, frame: &wgpu::BindGroup, on: &wgpu::TextureView, cells: u32) {
        let Some(pipe) = &self.alone else { return };
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ground"),
            color_attachments: &[super::onto(on, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT))],
            ..Default::default()
        });
        pass.set_bind_group(0, frame, &[]);
        self.draw_ground(&mut pass, pipe, cells);
    }

    /// The map's heights, sent once.
    fn send(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, map: &Rc<Tnt>) -> bool {
        if self.ground.as_ref().is_some_and(|(m, ..)| Rc::ptr_eq(m, map)) {
            return true;
        }
        let (w, h) = (map.width, map.height);
        let most = device.limits().max_texture_dimension_2d as i32;
        if w < 1 || h < 1 || w > most || h > most {
            self.ground = None;
            return false;
        }
        let t = texture(device, "cells", (w as u32, h as u32), wgpu::TextureFormat::R8Unorm, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
        let cells: Vec<u8> = (0..h).flat_map(|z| (0..w).map(move |x| (x, z))).map(|(x, z)| map.cell_height(x, z) as u8).collect();
        queue.write_texture(t.as_image_copy(), &cells, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w as u32), rows_per_image: Some(h as u32) }, t.size());
        let view = t.create_view(&Default::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ground"),
            layout: &self.ground_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.params.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
            ],
        });
        self.ground = Some((map.clone(), view, group));
        true
    }
}

/// The place in `Heights::pipes` of those that draw what these read of the world's pass.
fn which(reads: Reads) -> Option<usize> {
    (reads.heights as usize + 2 * reads.faces as usize + 4 * reads.units as usize).checked_sub(1)
}

impl GpuRenderer {
    /// Says what the operations from here on show.
    pub fn shows(&mut self, what: Shows) {
        self.shows = what;
        self.units.clear();
    }

    /// Whether a shader of this frame reads which unit shows.
    pub fn wants_units(&self) -> bool {
        self.reads.units
    }

    /// The numbers of the units that the next operation shows, after `shows`: its own, and after a model's those of its `cargo` lines.
    /// 0 is for one that the player doesn't see.
    pub fn units(&mut self, numbers: Vec<u16>) {
        self.units = numbers;
    }

    /// The number of a unit that is drawn now: of the one itself, or of its `i`th cargo from 1. 0 when it is no unit, or no shader reads it.
    pub(super) fn unit_number(&self, i: usize) -> u16 {
        match self.shows {
            Shows::Thing(_, Is::Unit) if self.reads.units && self.on_world() => self.units.get(i).copied().unwrap_or(0),
            _ => 0,
        }
    }

    /// Whether what is drawn now is the world's surface.
    fn on_world(&self) -> bool {
        self.on.name == self.world_on
    }

    /// Whether what is drawn now has heights, or the other targets: the world's surface has them, when a shader reads them.
    pub(super) fn has_heights(&self) -> bool {
        self.reads.drawn() && self.on_world()
    }

    /// What lies over what shows, as a list holds it: nothing when no shader reads it.
    pub(super) fn over(&self, what: Over) -> u32 {
        if self.reads.units && self.on_world() { what as u32 } else { 0 }
    }

    /// What a model's bits have for its shadow, or for one that is half transparent.
    pub(super) fn model_over(&self, what: Over) -> u32 {
        if matches!(self.shows, Shows::Thing(..)) { self.over(what) << 12 } else { 0 }
    }

    /// What a quad says of what it shows: its height in the lower half, and what it is above that. One that lets the world through leaves
    /// all of it as it is, unless its look is solid, and has no height and above that what lies over the world.
    pub(super) fn quad_height(&self, kind: Kind, alpha: f32) -> u32 {
        if !self.has_heights() {
            return 0;
        }
        let look = self.looks.own;
        let through = alpha != 1.0 && (!look.solid || self.looks.shadow);
        match (self.shows, kind) {
            (Shows::Over(what), Kind::Over | Kind::Lighten) => self.over(what) << 16,
            (Shows::Thing(..), Kind::Lighten) => self.over(Over::Light) << 16,
            (Shows::Thing(_, Is::Shot | Is::Blast), Kind::Over) if through => self.over(Over::Flame) << 16,
            (Shows::Thing(..), Kind::Over) if through => self.over(Over::Ghost) << 16,
            (Shows::Fog, Kind::Gray) => GRAY << 16,
            (_, Kind::Over) if through => 0,
            (Shows::Thing(h, is), Kind::Over) => code(h + look.up.round() as i32) | (is as u32) << 16,
            (Shows::Fog, Kind::Over) => code(0),
            _ => 0,
        }
    }

    /// Whether black dots are the fog's gray now, which hide the height and nothing else.
    pub(super) fn dots_are_gray(&self) -> bool {
        (self.reads.faces || self.reads.units) && self.on_world() && self.shows == Shows::Fog
    }

    /// The part of a model's bits that is about the heights: what is added to those of its pieces in the upper half, and below it what it is.
    pub(super) fn model_height(&self, add: i32) -> u32 {
        match self.shows {
            Shows::Thing(_, is) if self.has_heights() => code(add) << 16 | (is as u32) << 12,
            _ => 0,
        }
    }

    /// The heights of the ground in this area, whose pixel (x, y) shows the map's (x + sx, y + sy).
    pub(super) fn ground(&mut self, a: [i32; 4], sx: i32, sy: i32) {
        let (here, drawn) = (self.on_world() && (self.reads.drawn() || self.reads.cells), self.reads.drawn());
        let (Some(h), Some(t)) = (self.heights.as_mut().filter(|_| here), &self.terrain) else { return };
        let map = t.map.clone();
        if !h.send(&self.device, &self.queue, &map) || !drawn {
            return;
        }
        let a = cut(a, [0, 0, self.on.size.0 as i32, self.on.size.1 as i32]);
        let cell = |v: i32, by: i32| v.saturating_add(by).div_euclid(16);
        // a cell is drawn up to 255 / 2 pixels above its place
        let first = [cell(a[0], sx).max(0), cell(a[1], sy).max(0)];
        let end = [(cell(a[2], sx) + 1).min(map.width), (cell(a[3].saturating_add(128), sy) + 1).min(map.height)];
        let (across, down) = (end[0] - first[0], end[1] - first[1]);
        if across <= 0 || down <= 0 {
            return;
        }
        let mut b = Bytes::default();
        b.f32s(&[-sx as f32, -sy as f32, 0.0, 0.0]);
        b.f32s(&a.map(|c| c as f32));
        b.u32s(&[first[0] as u32, first[1] as u32, across as u32, 0]);
        self.queue.write_buffer(&h.params, 0, &b.0);
        self.on.steps.push(Step::Ground((across * down) as u32));
    }
}
