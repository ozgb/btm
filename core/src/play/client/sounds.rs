//! The sounds that the client scripts play (`specs/client-lua.md`, section 4.3, `Client.sound`).
use super::api::{bad, int, opt_int, text, Out};
use super::lua::{Arg, Enc};
use super::{ground, read_file, running, word};
use crate::play::client_sound::{ClientSound, Pcm, SoundOrder};
use crate::play::host::{Host, VIEW_BASE};
use crate::play::machine::host;
use crate::play::view::layout::PlayerView as PV;
use crate::wasm::Caller;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// The most sounds that all mods start in a frame, bytes of one file, and files and samples kept in a match.
const MAX_STARTS: usize = 8;
const MAX_FILE: usize = 1 << 20;
const MAX_FILES: usize = 64;
const MAX_SAMPLES: usize = 16 << 20;

#[derive(Default)]
pub struct Sounds {
    /// By path; None for a file that is missing or can't be played.
    files: HashMap<Vec<u8>, Option<Arc<Pcm>>>,
    /// What the scripts want in this frame, for the window.
    pub now: Vec<SoundOrder>,
    /// The stops wanted since the last frame.
    between: Vec<SoundOrder>,
    /// The number of the sound started last. The numbers go on from match to match, as a sound may.
    last: u32,
    /// The stops of this frame, so that each is wanted of the mixer once.
    stopped: HashSet<(usize, u32)>,
    /// Those of this frame, as lines of the sound log.
    pub lines: Vec<String>,
}

impl Sounds {
    fn play(&mut self, m: usize, sound: Arc<Pcm>, volume: f32, place: Option<(i32, i32)>, keep: bool) -> i32 {
        self.last = self.last % i32::MAX as u32 + 1;
        self.now.push(SoundOrder::Play(ClientSound { by: m, id: self.last, sound, volume, place, keep }));
        self.last as i32
    }

    /// Ends the sound `id` of the mod `m`, if it still plays.
    fn stop(&mut self, m: usize, id: i32) {
        if let Some(id) = u32::try_from(id).ok().filter(|id| (1..=self.last).contains(id) && self.stopped.insert((m, *id))) {
            self.now.push(SoundOrder::Stop { by: m, id: Some(id) });
        }
    }

    /// The mod `m` ends or starts anew.
    pub fn end_mod(&mut self, m: usize) {
        if self.last > 0 {
            self.now.push(SoundOrder::Stop { by: m, id: None });
        }
    }

    /// As `end_mod`, outside a frame: the order goes with the next one.
    pub fn end_mod_between_frames(&mut self, m: usize) {
        if self.last > 0 {
            self.between.push(SoundOrder::Stop { by: m, id: None });
        }
    }

    /// A frame starts. What the last one wanted was taken, but in a run that has no use for it.
    pub fn new_frame(&mut self) {
        self.now = std::mem::take(&mut self.between);
        self.stopped.clear();
    }

    pub fn end_match(&mut self) {
        *self = Sounds { last: self.last, ..Default::default() };
    }

    #[cfg(test)]
    pub fn give(&mut self, path: &[u8], sound: Option<Arc<Pcm>>) {
        self.files.insert(path.to_vec(), sound);
    }
}

/// A RIFF WAVE file of PCM samples, or None when it is not one that a script may play.
fn decode(b: &[u8]) -> Option<Pcm> {
    let (half, word) = (|i: usize| Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?)), |i: usize| Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?)));
    if b.len() > MAX_FILE || b.get(..4)? != b"RIFF" || b.get(8..12)? != b"WAVE" {
        return None;
    }
    let (mut at, mut format) = (12, None);
    loop {
        let (tag, size) = (b.get(at..at + 4)?, word(at + 4)? as usize);
        at += 8;
        match tag {
            b"fmt " if size >= 16 => format = Some((half(at)?, half(at + 2)?, word(at + 4)?, half(at + 14)?)),
            b"data" => {
                let (kind, channels, rate, bits) = format?;
                if kind != 1 || !(1..=2).contains(&channels) || !(8000..=48000).contains(&rate) {
                    return None;
                }
                let body = &b[at..at.saturating_add(size).min(b.len())];
                let mut data: Vec<i16> = match bits {
                    8 => body.iter().map(|s| (*s as i16 - 128) * 256).collect(),
                    16 => body.chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]])).collect(),
                    _ => return None,
                };
                data.truncate(data.len() / channels as usize * channels as usize);
                return (!data.is_empty()).then_some(Pcm { rate, channels: channels as usize, data });
            }
            _ => {}
        }
        // a chunk of an odd size has a byte after it
        at = at.checked_add(size)?.checked_add(size & 1)?;
    }
}

/// `Client.sound(path, volume[, x, z])`: the number of the sound, or nil when none is played.
pub fn sound(c: &mut Caller<'_, Host>, a: &[Arg], o: &mut Enc) -> Out {
    let path = text(a, 0)?.to_vec();
    let volume = match a.get(1) {
        Some(Arg::Int(v)) => (*v).clamp(0, 1) as f32,
        Some(Arg::Float(v)) if v.is_finite() => v.clamp(0.0, 1.0) as f32,
        _ => return bad("argument 2 is not a finite number"),
    };
    let at = match (opt_int(a, 2)?, opt_int(a, 3)?) {
        (Some(x), Some(z)) => Some((x, z)),
        (None, None) => None,
        _ => return bad("a place is both x and z"),
    };
    if running(host(c)).0.sounds.now.iter().filter(|s| matches!(s, SoundOrder::Play(_))).count() >= MAX_STARTS {
        o.nil();
        return Ok(());
    }
    let known = running(host(c)).0.sounds.files.get(&path).cloned();
    let pcm = match known {
        Some(p) => p,
        None => {
            let kept = &running(host(c)).0.sounds.files;
            if kept.len() >= MAX_FILES {
                o.nil();
                return Ok(());
            }
            let samples: usize = kept.values().flatten().map(|p| p.data.len()).sum();
            let p = read_file(c, &path)?.and_then(|b| decode(&b)).filter(|p| samples + p.data.len() <= MAX_SAMPLES).map(Arc::new);
            running(host(c)).0.sounds.files.insert(path.clone(), p.clone());
            p
        }
    };
    let Some(pcm) = pcm else {
        o.nil();
        return Ok(());
    };
    let h = host(c);
    let sea = h.mem.r32(VIEW_BASE + PV::seaLevel as u32) as i32;
    // the place in the view, as the presentation gives those of the game's sounds (`specs/presentation-sound.md`, 4.5)
    let place = at.map(|(x, z)| {
        let y = ground(h, x, z).max(sea);
        let w = running(h).0.state.w;
        let middle = |size: usize, scroll: usize| w[word::SCROLL + scroll].wrapping_add(w[word::RECT + size] / 16 / 2 * 16);
        (x.wrapping_sub(middle(2, 0)), middle(3, 1).wrapping_add(y >> 1).wrapping_sub(z))
    });
    let tick = h.mem.r32(VIEW_BASE + PV::tick as u32);
    let keep = super::api::result(h).is_some();
    let cl = running(h).0;
    let name: String = [cl.mods[cl.cur].def.name.as_bytes(), b"/", &path].concat().iter().map(|b| if (0x20..0x7f).contains(b) { *b as char } else { '?' }).collect();
    let (x, z) = place.map_or(("-".into(), "-".into()), |(x, z)| (x.to_string(), z.to_string()));
    cl.sounds.lines.push(format!("{tick} client_sound {name} {} {x} - {z}", (volume * 1000.0).round() as i32));
    o.int(cl.sounds.play(cl.cur, pcm, volume, place, keep));
    Ok(())
}

/// `Client.soundStop(sound)`
pub fn stop(c: &mut Caller<'_, Host>, a: &[Arg], _: &mut Enc) -> Out {
    let id = int(a, 0)?;
    let cl = running(host(c)).0;
    cl.sounds.stop(cl.cur, id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(kind: u16, channels: u16, rate: u32, bits: u16, data: &[u8]) -> Vec<u8> {
        let mut b = b"RIFF\0\0\0\0WAVEodd \x01\0\0\0x\0fmt \x10\0\0\0".to_vec();
        b.extend(kind.to_le_bytes());
        b.extend(channels.to_le_bytes());
        b.extend(rate.to_le_bytes());
        b.extend([0; 6]);
        b.extend(bits.to_le_bytes());
        b.extend(b"data");
        b.extend((data.len() as u32).to_le_bytes());
        b.extend(data);
        b
    }

    #[test]
    fn only_plain_wave_files_are_played() {
        let pcm = |rate, channels, data: &[i16]| Some(Pcm { rate, channels, data: data.to_vec() });
        assert_eq!(decode(&wav(1, 1, 11025, 8, &[128, 255, 0])), pcm(11025, 1, &[0, 32512, -32768]));
        assert_eq!(decode(&wav(1, 2, 48000, 16, &[1, 0, 2, 0, 9])), pcm(48000, 2, &[1, 2]));
        for bad in [wav(3, 1, 22050, 16, &[0, 0]), wav(1, 3, 22050, 16, &[0; 6]), wav(1, 1, 96000, 16, &[0, 0]), wav(1, 1, 22050, 24, &[0; 3]), wav(1, 1, 22050, 16, &[]), wav(1, 1, 22050, 8, &vec![0; MAX_FILE])] {
            assert_eq!(decode(&bad), None);
        }
        let whole = wav(1, 1, 22050, 8, &[1, 2, 3]);
        for n in 0..whole.len() - 3 {
            assert_eq!(decode(&whole[..n]), None, "{n}");
        }
    }
}
