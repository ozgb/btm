//! Hash kernels shared by the native harness (`src/main.rs`) and the wasm build (driven by `wasm.mjs`).

pub const SHA256: u32 = 0;
pub const BLAKE3: u32 = 1;
pub const RING_SHA256: u32 = 2;
pub const BLAKE3_RAYON: u32 = 3;

pub const SIZES: &[usize] = &[64, 1024, 1048, 16 << 10, 64 << 10, 1 << 20, 4 << 20, 64 << 20];

pub const MAX_MODS: usize = 64;
pub const HOOK_RECORD: usize = 1048;

pub fn available() -> Vec<u32> {
    #[allow(unused_mut)]
    let mut v = vec![SHA256, BLAKE3];
    #[cfg(feature = "ring")]
    v.push(RING_SHA256);
    #[cfg(feature = "rayon")]
    v.push(BLAKE3_RAYON);
    v
}

pub fn name(alg: u32) -> &'static str {
    match alg {
        SHA256 => "sha256",
        BLAKE3 => "blake3",
        RING_SHA256 => "ring-sha256",
        BLAKE3_RAYON => "blake3-rayon",
        _ => "?",
    }
}

trait Streaming {
    fn start() -> Self;
    fn feed(&mut self, data: &[u8]);
    fn end(self) -> u8;
}

impl Streaming for sha2::Sha256 {
    fn start() -> Self {
        <Self as sha2::Digest>::new()
    }
    fn feed(&mut self, data: &[u8]) {
        sha2::Digest::update(self, data)
    }
    fn end(self) -> u8 {
        sha2::Digest::finalize(self)[0]
    }
}

impl Streaming for blake3::Hasher {
    fn start() -> Self {
        blake3::Hasher::new()
    }
    fn feed(&mut self, data: &[u8]) {
        self.update(data);
    }
    fn end(self) -> u8 {
        self.finalize().as_bytes()[0]
    }
}

#[cfg(feature = "ring")]
struct Ring(ring::digest::Context);

#[cfg(feature = "ring")]
impl Streaming for Ring {
    fn start() -> Self {
        Ring(ring::digest::Context::new(&ring::digest::SHA256))
    }
    fn feed(&mut self, data: &[u8]) {
        self.0.update(data)
    }
    fn end(self) -> u8 {
        self.0.finish().as_ref()[0]
    }
}

/// One-shot digest of `data`; returns a digest byte so the work can't be optimised away.
pub fn hash(alg: u32, data: &[u8]) -> u8 {
    match alg {
        SHA256 => <sha2::Sha256 as sha2::Digest>::digest(data)[0],
        BLAKE3 => blake3::hash(data).as_bytes()[0],
        #[cfg(feature = "ring")]
        RING_SHA256 => ring::digest::digest(&ring::digest::SHA256, data).as_ref()[0],
        #[cfg(feature = "rayon")]
        BLAKE3_RAYON => {
            let mut h = blake3::Hasher::new();
            h.update_rayon(data);
            h.finalize().as_bytes()[0]
        }
        _ => panic!("algorithm {alg} not built"),
    }
}

fn tick_with<H: Streaming>(mods: usize, set_digest: &[u8; 32], base: u64, records: &[u8], stores: &[u8]) -> u8 {
    let mut h = H::start();
    h.feed(set_digest);
    h.feed(&base.to_le_bytes());
    for m in 0..mods {
        h.feed(&records[m * HOOK_RECORD..(m + 1) * HOOK_RECORD]);
        h.feed(&stores[m * 32..(m + 1) * 32]);
    }
    h.end()
}

/// The per-tick sync hash with mods on and no store written: mod-set digest, base sync hash,
/// then each mod's hook state record and cached store digest, fed in order to one hasher.
pub fn tick(alg: u32, mods: usize, records: &[u8], stores: &[u8]) -> u8 {
    let set_digest = [7u8; 32];
    let base = 0x0123_4567_89ab_cdef;
    match alg {
        SHA256 => tick_with::<sha2::Sha256>(mods, &set_digest, base, records, stores),
        BLAKE3 | BLAKE3_RAYON => tick_with::<blake3::Hasher>(mods, &set_digest, base, records, stores),
        #[cfg(feature = "ring")]
        RING_SHA256 => tick_with::<Ring>(mods, &set_digest, base, records, stores),
        _ => panic!("algorithm {alg} not built"),
    }
}

/// The same bytes as [`tick`], laid out contiguously and hashed in one call, as when the mod region
/// keeps the records and digests side by side. BLAKE3 only uses SIMD across chunks it is given at once.
pub fn tick_contiguous(alg: u32, mods: usize, region: &[u8]) -> u8 {
    hash(alg, &region[..40 + mods * (HOOK_RECORD + 32)])
}

pub fn fill(buf: &mut [u8], seed: u64) {
    let mut x = seed | 1;
    for b in buf {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *b = x as u8;
    }
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use super::*;

    #[unsafe(no_mangle)]
    pub extern "C" fn alloc(len: usize) -> *mut u8 {
        let mut v = vec![0u8; len];
        fill(&mut v, len as u64);
        v.leak().as_mut_ptr()
    }

    /// Hashes the `len` bytes at `ptr` `iters` times.
    #[unsafe(no_mangle)]
    pub extern "C" fn run(alg: u32, ptr: *const u8, len: usize, iters: u32) -> u32 {
        let data = unsafe { core::slice::from_raw_parts(ptr, len) };
        let mut acc = 0u32;
        for _ in 0..iters {
            acc = acc.wrapping_add(hash(alg, core::hint::black_box(data)) as u32);
        }
        acc
    }

    /// Runs the per-tick sync hash for `mods` mods `iters` times; `records` and `stores`
    /// point at `MAX_MODS` hook records and `MAX_MODS` 32-byte store digests.
    #[unsafe(no_mangle)]
    pub extern "C" fn run_tick(alg: u32, mods: usize, records: *const u8, stores: *const u8, iters: u32) -> u32 {
        let r = unsafe { core::slice::from_raw_parts(records, MAX_MODS * HOOK_RECORD) };
        let s = unsafe { core::slice::from_raw_parts(stores, MAX_MODS * 32) };
        let mut acc = 0u32;
        for _ in 0..iters {
            acc = acc.wrapping_add(tick(alg, mods, core::hint::black_box(r), core::hint::black_box(s)) as u32);
        }
        acc
    }

    /// Runs [`tick_contiguous`] `iters` times; `region` holds 40 + `MAX_MODS` * 1080 bytes.
    #[unsafe(no_mangle)]
    pub extern "C" fn run_tickc(alg: u32, mods: usize, region: *const u8, iters: u32) -> u32 {
        let r = unsafe { core::slice::from_raw_parts(region, 40 + MAX_MODS * (HOOK_RECORD + 32)) };
        let mut acc = 0u32;
        for _ in 0..iters {
            acc = acc.wrapping_add(tick_contiguous(alg, mods, core::hint::black_box(r)) as u32);
        }
        acc
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn algs() -> u32 {
        available().iter().fold(0, |m, a| m | (1 << a))
    }
}
