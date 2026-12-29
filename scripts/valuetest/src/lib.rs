//! The value sets of the scripts module's `mods` build (specs/scripts.md, section 4, "The value sets"), COB's DIV, and the
//! pose with its maths, run on the host.
#[path = "../../src/block.rs"]
pub mod block;
#[path = "../../src/math.rs"]
pub mod math;
#[path = "../../src/pose.rs"]
pub mod pose;
#[path = "../../src/values.rs"]
pub mod values;

#[cfg(test)]
mod memory;
#[cfg(test)]
mod pose_tests;
#[cfg(test)]
mod tests;
