//! Numbers laid out as the shader reads them.

#[derive(Default)]
pub struct Bytes(pub Vec<u8>);

impl Bytes {
    pub fn f32s(&mut self, v: &[f32]) {
        self.words(v.iter().map(|x| x.to_le_bytes()));
    }

    pub fn u32s(&mut self, v: &[u32]) {
        self.words(v.iter().map(|x| x.to_le_bytes()));
    }

    fn words(&mut self, v: impl ExactSizeIterator<Item = [u8; 4]>) {
        let at = self.0.len();
        self.0.resize(at + v.len() * 4, 0);
        self.0[at..].as_chunks_mut::<4>().0.iter_mut().zip(v).for_each(|(to, x)| *to = x);
    }

    /// Writes over what is at this byte.
    pub fn put(&mut self, at: usize, v: &[u32]) {
        for (to, x) in self.0[at..].as_chunks_mut::<4>().0.iter_mut().zip(v) {
            *to = x.to_le_bytes();
        }
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}
