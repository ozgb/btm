//! The heights of what shows, for the shaders of mods (`specs/client-lua.md`, section 4.16): a second target beside the frame.
//!
//! Only what the player may know goes in: the ground, the things of the scene that are marked as seen, and 0 where the fog is black.

use std::rc::Rc;

use btm_raster::formats::Tnt;

use super::effects::scoped;
use super::bytes::Bytes;
use super::draw::cut;
use super::pipelines::{Kind, Pipelines, WithHeights};
use super::{texture, GpuRenderer, Step, HEIGHT};

/// What the next operations show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    /// A thing in the world that the player sees, this high above the map's 0.
    Thing(i32),
    /// The fog, whose black hides the height too.
    Fog,
    /// What has no height, or none that may be told.
    Other,
}

/// A height as the lists hold it. 0 is none.
fn code(h: i32) -> u32 {
    (h.clamp(-32767, 32767) + 32768) as u32
}

pub(super) struct Heights {
    pub pipes: WithHeights,
    target: Option<wgpu::Texture>,
    /// The frame's first pass is still to come.
    pub blank: bool,
    params: wgpu::Buffer,
    ground: Option<(Rc<Tnt>, wgpu::BindGroup)>,
}

impl Heights {
    pub fn new(device: &wgpu::Device, pipes: &Pipelines) -> Heights {
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ground"),
            size: 48,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Heights { pipes: pipes.with_heights(device), target: None, blank: true, params, ground: None }
    }

    /// Makes the target as large as the frame. True when it is to be cleared.
    pub fn fit(&mut self, device: &wgpu::Device, size: (u32, u32)) -> Result<bool, String> {
        if self.target.as_ref().is_none_or(|t| (t.width(), t.height()) != size) {
            self.target = Some(scoped(device, || texture(device, "heights", size, HEIGHT, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING))?);
            self.blank = true;
        }
        Ok(std::mem::take(&mut self.blank))
    }

    /// The target, which `fit` has made.
    pub fn view(&self) -> wgpu::TextureView {
        self.target.as_ref().expect("fit makes it").create_view(&Default::default())
    }

    pub fn draw_ground(&self, pass: &mut wgpu::RenderPass, cells: u32) {
        let Some((_, group)) = &self.ground else { return };
        pass.set_pipeline(&self.pipes.ground);
        pass.set_bind_group(1, group, &[]);
        pass.draw(0..6, 0..cells);
    }

    /// The map's heights, sent once.
    fn send(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, map: &Rc<Tnt>) -> bool {
        if self.ground.as_ref().is_some_and(|(m, _)| Rc::ptr_eq(m, map)) {
            return true;
        }
        let (w, h) = (map.width, map.height);
        let most = device.limits().max_texture_dimension_2d as i32;
        if w < 1 || h < 1 || w > most || h > most {
            return false;
        }
        let t = texture(device, "cells", (w as u32, h as u32), wgpu::TextureFormat::R8Uint, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
        let cells: Vec<u8> = (0..h).flat_map(|z| (0..w).map(move |x| (x, z))).map(|(x, z)| map.cell_height(x, z) as u8).collect();
        queue.write_texture(t.as_image_copy(), &cells, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w as u32), rows_per_image: Some(h as u32) }, t.size());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ground"),
            layout: &self.pipes.ground_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.params.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&t.create_view(&Default::default())) },
            ],
        });
        self.ground = Some((map.clone(), group));
        true
    }
}

impl GpuRenderer {
    /// Says what the operations from here on show.
    pub fn shows(&mut self, what: Shows) {
        self.shows = what;
    }

    /// Whether what is drawn now has heights: the world's surface has them, when a shader reads them.
    pub(super) fn has_heights(&self) -> bool {
        self.with_heights && self.on.name == self.world_on
    }

    /// The height that a quad puts in the heights. One that lets the world through leaves them as they are, unless its look is solid.
    pub(super) fn quad_height(&self, kind: Kind, alpha: f32) -> u32 {
        if !self.has_heights() || kind != Kind::Over || alpha != 1.0 && (!self.looks.own.solid || self.looks.shadow) {
            return 0;
        }
        match self.shows {
            Shows::Thing(h) => code(h + self.looks.own.up.round() as i32),
            Shows::Fog => code(0),
            Shows::Other => 0,
        }
    }

    /// The upper half of a model's bits: what is added to the heights of its pieces.
    pub(super) fn model_height(&self, add: i32) -> u32 {
        match self.shows {
            Shows::Thing(_) if self.has_heights() => code(add) << 16,
            _ => 0,
        }
    }

    /// The heights of the ground in this area, whose pixel (x, y) shows the map's (x + sx, y + sy).
    pub(super) fn ground(&mut self, a: [i32; 4], sx: i32, sy: i32) {
        let with_heights = self.has_heights();
        let (Some(h), Some(t)) = (self.heights.as_mut().filter(|_| with_heights), &self.terrain) else { return };
        let map = t.map.clone();
        let a = cut(a, [0, 0, self.on.size.0 as i32, self.on.size.1 as i32]);
        let cell = |v: i32, by: i32| v.saturating_add(by).div_euclid(16);
        // a cell is drawn up to 255 / 2 pixels above its place
        let first = [cell(a[0], sx).max(0), cell(a[1], sy).max(0)];
        let end = [(cell(a[2], sx) + 1).min(map.width), (cell(a[3].saturating_add(128), sy) + 1).min(map.height)];
        let (across, down) = (end[0] - first[0], end[1] - first[1]);
        if across <= 0 || down <= 0 || !h.send(&self.device, &self.queue, &map) {
            return;
        }
        let mut b = Bytes::default();
        b.f32s(&[-sx as f32, -sy as f32, 0.0, 0.0]);
        b.f32s(&a.map(|c| c as f32));
        b.u32s(&[first[0] as u32, first[1] as u32, across as u32, 0]);
        self.queue.write_buffer(&h.params, 0, &b.0);
        self.steps.push(Step::Ground((across * down) as u32));
    }
}
