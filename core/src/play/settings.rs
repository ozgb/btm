//! The player's settings between runs (specs/presentation-frontend.md, 4.D.11; docs/multiplayer-implementation.md, section 10.3): the
//! import group `settings`, which only the multiplayer build of the presentation module imports, as `netlobby`.
//!
//! It passes one block of bytes, whose layout is the module's. The host program installs a keeper (`install`) that holds the block
//! between runs; with none installed `Load` answers 0 and `Store` 0, and the module starts from the spec's defaults.
//!
//! | Call | What |
//! | --- | --- |
//! | `Load(buf, cap) -> len` | the length of the block kept, 0 for none; the block is written only when it fits `cap` |
//! | `Store(ptr, len) -> ok` | keeps the block; 0 with no keeper, or for one that is empty, longer than `MAX` or outside the module's memory |
use super::host::Host;
use super::machine::{au32, ret_i32, Native};
use std::sync::Mutex;

/// The longest block the calls pass, far above the module's own.
pub const MAX: usize = 65536;

/// What holds the block between runs. It never fails a run: a keeper reports its own troubles.
pub trait Keeper: Send {
    /// The block kept, empty for none.
    fn load(&mut self) -> Vec<u8>;
    /// Keeps `block`; false when it could not.
    fn store(&mut self, block: &[u8]) -> bool;
}

static KEEPER: Mutex<Option<Box<dyn Keeper>>> = Mutex::new(None);

/// Installs the keeper for every session of this process, in place of any installed before.
pub fn install(k: Box<dyn Keeper>) {
    *KEEPER.lock().unwrap_or_else(|e| e.into_inner()) = Some(k);
}

fn load() -> Vec<u8> {
    KEEPER.lock().unwrap_or_else(|e| e.into_inner()).as_mut().map(|k| k.load()).unwrap_or_default()
}

fn store(block: &[u8]) -> bool {
    !block.is_empty() && block.len() <= MAX && KEEPER.lock().unwrap_or_else(|e| e.into_inner()).as_mut().is_some_and(|k| k.store(block))
}

/// What the core declares of the group, as `netlobby::declare` does: only for a machine that loads the multiplayer build.
pub fn declare(core: &mut serde_json::Value) {
    core["majors"]["settings"] = serde_json::json!(1);
    core["signatures"]["settings"] = serde_json::json!({
        "Load": [["linear", "int"], "int"],
        "Store": [["linear", "int"], "int"],
    });
}

/// `Load`: the kept block into the module's memory at `buf`, when it fits `cap`; its length.
fn load_into(h: &Host, buf: u32, cap: u32) -> i32 {
    let block = load();
    if !block.is_empty() && block.len() <= cap as usize && h.mem.ok(buf, block.len()) {
        h.mem.write(buf, &block);
    }
    block.len().min(MAX + 1) as i32
}

/// `Store`: the block at `ptr` to the keeper.
fn store_from(h: &Host, ptr: u32, len: u32) -> bool {
    let len = len as usize;
    len <= MAX && h.mem.ok(ptr, len) && store(&h.mem.read(ptr, len))
}

/// The host functions of the group.
pub fn resolve(name: &str) -> Option<Native> {
    Some(match name {
        "Load" => |c, p, r| {
            ret_i32(r, load_into(c.data(), au32(p, 0), au32(p, 1)));
            Ok(())
        },
        "Store" => |c, p, r| {
            ret_i32(r, store_from(c.data(), au32(p, 0), au32(p, 1)) as i32);
            Ok(())
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::mem::Mem;
    use std::sync::Arc;

    #[derive(Clone, Default)]
    struct Memory(Arc<Mutex<Vec<u8>>>);

    impl Keeper for Memory {
        fn load(&mut self) -> Vec<u8> {
            self.0.lock().unwrap().clone()
        }
        fn store(&mut self, block: &[u8]) -> bool {
            *self.0.lock().unwrap() = block.to_vec();
            true
        }
    }

    #[test]
    fn the_calls_pass_the_block_to_the_keeper_and_back() {
        let mut memory = vec![0u8; 256];
        let h = Host::new(Mem::new(memory.as_mut_ptr(), memory.len()));
        h.mem.write(0, b"abcd");
        // no keeper: nothing is kept, and nothing is there
        assert_eq!((store_from(&h, 0, 4), load_into(&h, 8, 16)), (false, 0));
        let kept = Memory::default();
        install(Box::new(kept.clone()));
        assert_eq!((store_from(&h, 0, 4), load_into(&h, 8, 16)), (true, 4));
        assert_eq!(h.mem.read(8, 4), b"abcd");
        // a buffer too small is not written; nothing is kept from outside the memory, or of no length
        assert_eq!(load_into(&h, 32, 3), 4);
        assert_eq!(h.mem.read(32, 4), [0; 4]);
        assert_eq!((store_from(&h, 250, 40), store_from(&h, 0, 0), store_from(&h, 0, MAX as u32 + 1)), (false, false, false));
        assert_eq!(*kept.0.lock().unwrap(), b"abcd");
        for name in ["Load", "Store"] {
            assert!(resolve(name).is_some(), "{name}");
        }
        *KEEPER.lock().unwrap() = None;
    }
}
