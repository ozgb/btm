//! The sounds that the client scripts play (`specs/client-lua.md`, section 4.3, `Client.sound`), as the host's mixer gets them. They are the
//! player's machine's own: nothing here is read by the match, hashed or recorded.
use std::sync::Arc;

/// The samples of a sound, interleaved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pcm {
    pub rate: u32,
    pub channels: usize,
    pub data: Vec<i16>,
}

/// How many sounds of the scripts play at once: one more cuts the oldest.
pub const VOICES: usize = 16;

/// What the scripts want of the mixer in a frame, in their order, in `Packet::client_sounds`.
#[derive(Clone, Debug, PartialEq)]
pub enum SoundOrder {
    Play(ClientSound),
    /// The sound of this number ends, if it still plays.
    Stop(u32),
}

/// A sound that a script starts. `id` is a number that no other sound has while it plays. `volume` is an amplitude from 0 to 1, under the player's volume of
/// the effects; `place` is from the view's middle, as the x and z of a `play` line of the sound log.
#[derive(Clone, Debug, PartialEq)]
pub struct ClientSound {
    pub id: u32,
    pub sound: Arc<Pcm>,
    pub volume: f32,
    pub place: Option<(i32, i32)>,
}
