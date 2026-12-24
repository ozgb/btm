//! Numbers laid out as the shader reads them.

#[derive(Default)]
pub struct Bytes(pub Vec<u8>);

impl Bytes {
    pub fn f32s(&mut self, v: &[f32]) {
        self.0.extend(v.iter().flat_map(|x| x.to_le_bytes()));
    }

    pub fn u32s(&mut self, v: &[u32]) {
        self.0.extend(v.iter().flat_map(|x| x.to_le_bytes()));
    }

    /// Writes over what is at this byte.
    pub fn put(&mut self, at: usize, v: &[u32]) {
        for (to, x) in self.0[at..].chunks_exact_mut(4).zip(v) {
            to.copy_from_slice(&x.to_le_bytes());
        }
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}
