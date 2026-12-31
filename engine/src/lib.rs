//! The engine module (`specs/engine.md`): the slots of its manifest entry.
#![no_std]

mod alloc;
mod block;
mod events;
mod fail;
mod gaf;
mod load;
mod network;
mod number;
mod plan;
mod random;
mod scenario;
mod setup;
mod sight;
mod tdf;
mod text;
mod world;

// A function pointer in the data keeps the table import and its element segment (ABI 2.3, 9.1).
#[used]
static TABLE_IMPORT: extern "C" fn(i32) -> i32 = random::GameRand;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}
