//! Typed access to the memory the game modules share.
//!
//! The modules read and write one linear memory whose records have fixed offsets, mostly unaligned, and which the host and the other
//! modules write between and during a module's calls. A Rust reference to a record would promise what the ABI doesn't, so a
//! record here is a `Copy` handle that holds an address, and each access is one unaligned load or store.
//!
//! The one promise callers make is that a handle's address is good, where they make the handle: [`Record::at`] is `unsafe`,
//! and a slot that takes a record as its argument has the host's word for it.
#![no_std]

mod ai;
mod block;
mod conditions;
mod hooks;
mod load;
mod mem;
mod movement;
mod script;
mod word;

pub use ai::*;
pub use block::*;
pub use conditions::*;
pub use hooks::hook_wanted;
pub use load::*;
pub use mem::{address_or_null, fits, Array, BlockArray, BlockRef, Field, LoadRef, Pod, Record, Table};
pub use movement::*;
pub use script::*;
pub use word::{Static, Word};
