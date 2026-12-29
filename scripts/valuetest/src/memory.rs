//! The memory that the module shares with the engine, on the host.
use crate::block::{g_blockBase, g_game};
use std::ffi::c_void;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

/// A linear memory's addresses have 32 bits, so the bytes are mapped where a pointer to them has no more.
pub const START: u32 = 0x1000_0000;
const SIZE: usize = 0x80000;

/// The state block. It starts past `START`, so that no offset is an address.
pub const BLOCK: u32 = START + 0x10;
pub const GAME: u32 = START + 0x100;

extern "C" {
    fn mmap(address: *mut c_void, length: usize, protection: i32, flags: i32, file: i32, offset: i64) -> *mut c_void;
}

/// Maps the bytes, by the numbers that Linux has for this.
fn map() {
    const READ_WRITE: i32 = 1 | 2;
    const PRIVATE_ANONYMOUS_FIXED_NOREPLACE: i32 = 0x2 | 0x20 | 0x10_0000;
    let at = START as usize as *mut c_void;
    // SAFETY: a new mapping, which replaces none.
    let got = unsafe { mmap(at, SIZE, READ_WRITE, PRIVATE_ANONYMOUS_FIXED_NOREPLACE, -1, 0) };
    assert_eq!(got, at, "no memory at {START:#x}");
}

/// The memory, for one test at a time: it and the module's data words are the process's.
pub struct Memory {
    _turn: MutexGuard<'static, ()>,
}

impl Memory {
    /// The memory, all 0, and the data words that lead into it.
    pub fn new() -> Self {
        static TURN: Mutex<()> = Mutex::new(());
        static MAPPED: OnceLock<()> = OnceLock::new();
        let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        MAPPED.get_or_init(map);
        g_blockBase.set(BLOCK);
        g_game.set(GAME);
        let mut memory = Memory { _turn: turn };
        memory.bytes().fill(0);
        memory
    }

    /// The bytes. The module must not run while they are borrowed.
    pub fn bytes(&mut self) -> &mut [u8] {
        // SAFETY: they are mapped, and this is the only `Memory`.
        unsafe { std::slice::from_raw_parts_mut(START as usize as *mut u8, SIZE) }
    }
}
