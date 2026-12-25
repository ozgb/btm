//! Pictures of palette indexes packed on the layers of an array texture.

use btm_raster::formats::Picture;

/// The width and height of a layer. A frame is at most 3840 by 2160, so any target fits.
pub const PAGE: u32 = 4096;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub page: u32,
    /// Every cell that is present is index 0.
    pub black: bool,
}

struct Shelf {
    page: u32,
    y: u32,
    h: u32,
    x: u32,
}

/// Where the pictures go: rows of pictures of about one height.
#[derive(Default)]
struct Shelves {
    shelves: Vec<Shelf>,
    /// The height used of each page.
    used: Vec<u32>,
}

impl Shelves {
    fn place(&mut self, w: u32, h: u32, most: u32) -> Option<Slot> {
        if w == 0 || h == 0 || w > PAGE || h > PAGE {
            return None;
        }
        let fits = |s: &&mut Shelf| s.h >= h && s.h <= h + h / 4 + 4 && PAGE - s.x >= w;
        if let Some(s) = self.shelves.iter_mut().find(fits) {
            let slot = Slot { x: s.x, y: s.y, w, h, page: s.page, black: false };
            s.x += w;
            return Some(slot);
        }
        let page = match self.used.iter().position(|u| PAGE - u >= h) {
            Some(p) => p,
            None if (self.used.len() as u32) < most => {
                self.used.push(0);
                self.used.len() - 1
            }
            None => return None,
        };
        let y = self.used[page];
        self.used[page] += h;
        self.shelves.push(Shelf { page: page as u32, y, h, x: w });
        Some(Slot { x: 0, y, w, h, page: page as u32, black: false })
    }
}

pub struct Atlas {
    label: &'static str,
    texture: wgpu::Texture,
    shelves: Shelves,
    most: u32,
    /// A picture found no room.
    pub full: bool,
    bytes: Vec<u8>,
}

fn make(device: &wgpu::Device, label: &str, pages: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: PAGE, height: PAGE, depth_or_array_layers: pages },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rg8Uint,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

impl Atlas {
    pub fn new(device: &wgpu::Device, label: &'static str, most: u32) -> Atlas {
        Atlas { label, texture: make(device, label, 1), shelves: Shelves::default(), most, full: false, bytes: Vec::new() }
    }

    pub fn view(&self) -> wgpu::TextureView {
        self.texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() })
    }

    /// Every slot is free again; the texture stays as large as it is.
    pub fn clear(&mut self) {
        self.shelves = Shelves::default();
        self.full = false;
    }

    #[cfg(test)]
    pub fn fill_up(&mut self) {
        self.shelves = Shelves { shelves: Vec::new(), used: vec![PAGE; self.most as usize] };
    }

    /// Packs the cells of `p`, each with whether it is present and, in the bits above that, whose it is. `None` for an empty picture and when there is no room.
    pub fn add(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, p: &Picture) -> Option<Slot> {
        let (w, h) = (p.w.max(0) as u32, p.h.max(0) as u32);
        let n = w as usize * h as usize;
        if n == 0 || p.pix.len() < n || (p.compressed != 0 && p.mask.len() < n) {
            return None;
        }
        let Some(mut slot) = self.shelves.place(w, h, self.most) else {
            self.full = true;
            return None;
        };
        let pages = self.texture.depth_or_array_layers();
        if slot.page >= pages {
            self.grow(device, queue, (slot.page + 1).max(pages * 2).min(self.most));
        }
        self.bytes.clear();
        self.bytes.extend((0..n).flat_map(|i| [p.pix[i], p.present(i) as u8 | p.owner(i) << 1]));
        slot.black = (0..n).all(|i| (p.pix[i] == 0 && p.owner(i) == 0) || !p.present(i));
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x: slot.x, y: slot.y, z: slot.page },
                aspect: wgpu::TextureAspect::All,
            },
            &self.bytes,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 2), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        Some(slot)
    }

    fn grow(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pages: u32) {
        let bigger = make(device, self.label, pages);
        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_texture_to_texture(self.texture.as_image_copy(), bigger.as_image_copy(), self.texture.size());
        // The submit also carries out the writes queued to the smaller texture, before the copy.
        queue.submit([enc.finish()]);
        self.texture = bigger;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_slots_overlap_and_a_full_atlas_gives_none() {
        let mut s = Shelves::default();
        let mut got: Vec<Slot> = Vec::new();
        for i in 0..4000u32 {
            let (w, h) = (1 + i * 37 % 211, 1 + i * 53 % 173);
            let Some(n) = s.place(w, h, 2) else { continue };
            assert!(n.x + w <= PAGE && n.y + h <= PAGE && n.page < 2);
            assert!(got.iter().all(|o| o.page != n.page || o.x + o.w <= n.x || n.x + n.w <= o.x || o.y + o.h <= n.y || n.y + n.h <= o.y));
            got.push(n);
        }
        assert!(got.len() > 1000);
        while s.place(PAGE, 512, 2).is_some() {}
        assert_eq!(s.place(PAGE, 512, 2), None);
        assert_eq!(s.place(PAGE + 1, 1, 2), None);
    }
}
