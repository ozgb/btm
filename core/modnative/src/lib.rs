//! The modules of `../modules/*.wasm` translated to Rust by `build.rs` (a translation of each function body, instruction by instruction, with
//! the semantics of WebAssembly: wrapping integers, trapping division and conversions, bounds-checked memory, the canonical NaN rewrite of
//! `src/nan.rs` and no fuel meter), and the runtime they need. A trap unwinds with a `Trap` payload to the caller of `Desc::call`.
#![allow(clippy::all, unused_parens, non_snake_case, unused_mut, unused_variables, unused_assignments, unreachable_code, unused_labels, dead_code, unused_unsafe)]

pub mod rt;
pub use rt::*;

include!(concat!(env!("OUT_DIR"), "/gen.rs"));
