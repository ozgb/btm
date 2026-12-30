//! The windowed host, for Linux, Windows and macOS: the window, the path of a finished frame to the screen, the live input and the audio output
//! (`specs/host-window.md`). The rasteriser is the gate host's, shared as a library.
#![allow(clippy::missing_safety_doc)]

pub mod audio;
pub mod clipboard;
pub mod cursor;
pub mod display;
pub mod errorbox;
pub mod font;
pub mod gpu;
pub mod input;
pub mod keys;
pub mod listplayer;
pub mod logfile;
pub mod mixer;
pub mod music;
pub mod platform;
pub mod player;
mod recolour;
#[cfg(feature = "gpu-renderer")]
pub mod render;
pub mod requests;
pub mod settings;
pub mod slots;
pub mod sound;
pub mod state;
#[cfg(feature = "gpu-renderer")]
mod vblank;
pub mod winsys;

pub use state::{log_error, log_line, log_lines};
pub use winsys::hooks;
