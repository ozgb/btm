//! The rules that client scripts set for what the game plays and shows (`specs/client-lua.md`, section 4.17): sounds and messages by
//! name. No Lua runs for a sound or a message: the host applies what the scripts set.
use super::api::{bad, opt_int, text, Out};
use super::lua::{Arg, Enc};
use super::{running, Client};
use crate::play::host::Host;
use crate::wasm::Caller;
use std::collections::HashMap;

/// The most rules a mod holds of each kind, and the longest name or text of one, in bytes.
const MAX_RULES: usize = 256;
const MAX_TEXT: usize = 255;
/// The longest text of a message, as the message log holds it.
pub const MAX_MESSAGE: usize = 63;

#[derive(Clone, Default)]
pub struct Rules {
    sounds: HashMap<Vec<u8>, Sound>,
    texts: HashMap<Vec<u8>, Vec<u8>>,
}

#[derive(Clone)]
struct Sound {
    /// None: not played. Some(None): the sound itself.
    play: Option<Option<String>>,
    /// Not played when it was asked for fewer ticks ago than this.
    gap: u32,
}

/// A sound's name as rules compare it.
fn key(name: &[u8]) -> Vec<u8> {
    let mut k = name.to_ascii_lowercase();
    if k.ends_with(b".wav") {
        k.truncate(k.len() - 4);
    }
    k
}

/// Puts `rule` for `name` in `map`, or takes the mod's rule out.
fn put<T>(map: &mut HashMap<Vec<u8>, T>, name: Vec<u8>, rule: Option<T>) -> Out {
    if name.is_empty() || name.len() > MAX_TEXT {
        return bad("the name is empty or too long");
    }
    match rule {
        Some(r) if map.len() < MAX_RULES || map.contains_key(&name) => drop(map.insert(name, r)),
        Some(_) => return bad(format!("more than {MAX_RULES} rules")),
        None => drop(map.remove(&name)),
    }
    Ok(())
}

/// A sound's name as the game's requests spell them: printable ASCII with no directory.
fn sound_name(n: &[u8]) -> Out<String> {
    if n.is_empty() || n.len() > MAX_TEXT || !n.iter().all(|b| (0x20..0x7f).contains(b) && !b"/\\".contains(b)) {
        return bad("a sound is named by printable ASCII with no directory");
    }
    Ok(n.iter().map(|b| *b as char).collect())
}

/// `Client.soundRule(name[, play[, gap]])`
pub fn sound_rule(c: &mut Caller<'_, Host>, a: &[Arg], _: &mut Enc) -> Out {
    let name = key(text(a, 0)?);
    let gap = opt_int(a, 2)?.unwrap_or(0);
    if gap < 0 {
        return bad("argument 3 is below 0");
    }
    let gap = gap as u32;
    let rule = match a.get(1) {
        None | Some(Arg::Nil) => None,
        Some(Arg::Bool(on)) => Some(Sound { play: on.then_some(None), gap }),
        Some(Arg::Str(s)) => Some(Sound { play: Some(Some(sound_name(s)?)), gap }),
        Some(_) => return bad("argument 2 is not a boolean or a string"),
    };
    let cl = running(crate::play::machine::host(c)).0;
    put(&mut cl.mods[cl.cur].rules.sounds, name, rule)
}

/// `Client.textRule(text[, replacement])`
pub fn text_rule(c: &mut Caller<'_, Host>, a: &[Arg], _: &mut Enc) -> Out {
    let from = text(a, 0)?.to_vec();
    let to = match a.get(1) {
        None | Some(Arg::Nil) => None,
        _ => Some(text(a, 1)?.to_vec()),
    };
    if to.as_ref().is_some_and(|t| t.len() > MAX_TEXT || t.contains(&0)) {
        return bad("the text is too long or has a zero byte");
    }
    let cl = running(crate::play::machine::host(c)).0;
    put(&mut cl.mods[cl.cur].rules.texts, from, to)
}

/// The request of a line of the sound log as the rules leave it: None when it is not played.
fn sound_line(cl: &mut Client, line: &str) -> Option<String> {
    let w: Vec<&str> = line.split(' ').collect();
    let n = w.len();
    if n < 7 || !matches!(w[1], "play" | "play_file") {
        return Some(line.to_string());
    }
    let name = key(w[2..n - 4].join(" ").as_bytes());
    // the mod later in the running order wins
    let Some(rule) = cl.mods.iter().rev().find_map(|m| m.rules.sounds.get(&name)).cloned() else { return Some(line.to_string()) };
    let tick: u32 = w[0].parse().unwrap_or(0);
    let again = cl.asked.insert(name, tick).is_some_and(|last| tick.wrapping_sub(last) < rule.gap);
    match rule.play.filter(|_| !again)? {
        None => Some(line.to_string()),
        Some(mut other) => {
            // a `play` request names an entry of the sound table, which has no ending; a speech line names a file
            if other.to_ascii_lowercase().ends_with(".wav") {
                other.truncate(other.len() - 4);
            }
            let ending = if w[1] == "play_file" && !other.contains('.') { ".WAV" } else { "" };
            Some(format!("{} {} {other}{ending} {}", w[0], w[1], w[n - 4..].join(" ")))
        }
    }
}

/// Applies the rules to the sound requests of a frame, those of `lines` from `from` on.
pub fn sounds(h: &mut Host, lines: &mut Vec<String>, from: usize) {
    let Some(cl) = h.client.as_deref_mut().filter(|cl| cl.mods.iter().any(|m| !m.rules.sounds.is_empty())) else { return };
    let kept: Vec<String> = lines.drain(from.min(lines.len())..).filter_map(|l| sound_line(cl, &l)).collect();
    lines.extend(kept);
}

/// What the message log gets for `text`: a rule's text for the whole of it, else for what follows the speaker's name.
fn message_text(cl: &Client, text: &[u8]) -> Option<Vec<u8>> {
    let rule = |t: &[u8]| cl.mods.iter().rev().find_map(|m| m.rules.texts.get(t));
    if let Some(to) = rule(text) {
        return Some(to.clone());
    }
    let at = text.windows(2).position(|w| w == b": ")? + 2;
    let to = rule(&text[at..])?;
    Some(if to.is_empty() { Vec::new() } else { [&text[..at], to].concat() })
}

/// `client.Message`: replaces the message of `len` bytes at `at`, and gives its length, 0 for no message.
pub fn message(h: &mut Host, at: u32, len: i32) -> i32 {
    let len = len.clamp(0, MAX_MESSAGE as i32);
    let Some(cl) = h.client.as_deref() else { return len };
    let text = h.mem.read(at, len as usize);
    let Some(mut to) = message_text(cl, &text) else { return len };
    to.truncate(MAX_MESSAGE);
    h.mem.write(at, &to);
    to.len() as i32
}
