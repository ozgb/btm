//! `Client.ask`, `Client.answer` and `Client.say` (`specs/client-lua.md`, section 4.20): a question to the language model that the player
//! has set, and a chat line of a computer player. Both are for the machine that runs the match alone.
use super::api::{bad, int, text, Out};
use super::lua::{Arg, Enc};
use super::{client, running};
use crate::play::host::Host;
use crate::play::layout_gen as L;
use crate::play::machine::host;
use crate::wasm::Caller;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const MAX_INSTRUCTIONS: usize = 4096;
pub const MAX_QUESTION: usize = 512;
/// The most bytes of an answer, and of a line of `Client.say`: a chat line travels with no more (`net/src/msg.rs`).
pub const MAX_ANSWER: usize = 255;
pub const MAX_SAID: usize = 128;
/// From one question to the next, whichever mod asks, and from one line of a computer player to its next.
const ASK_EVERY: Duration = Duration::from_secs(10);
const SAY_EVERY: Duration = Duration::from_secs(1);

/// The language model, which the host program asks (`playtest/src/llm.rs`). One question at a time.
pub trait Llm: Send {
    /// The service's name, for the other players.
    fn service(&self) -> &str;
    /// Begins to ask, and returns at once.
    fn ask(&mut self, instructions: String, question: String);
    /// The answer once it is there; None for a question that got none.
    fn answer(&mut self) -> Option<Option<String>>;
}

static LLM: Mutex<Option<Box<dyn Llm>>> = Mutex::new(None);

/// The player has set a language model.
pub fn install(llm: Box<dyn Llm>) {
    *LLM.lock().unwrap() = Some(llm);
}

/// What a match keeps of the questions and of the lines said.
#[derive(Default)]
pub struct Asks {
    /// This machine runs the match: it is a player's own, or the host's of a match between people.
    pub hosts: bool,
    /// The number of the last question, the mod that asked it, and its answer once it came.
    last: Option<(i32, String, Option<Option<Vec<u8>>>)>,
    asked: Option<Instant>,
    /// By slot, when a computer player last said something.
    spoke: [Option<Instant>; 10],
    /// The lines for the match's loop to send: of a computer player's slot, or of the player's own.
    said: Vec<(Option<u8>, Vec<u8>)>,
}

/// One line of at most `most` characters of the game, which are a byte each: a run of spaces and control characters is one space.
fn line(t: &[u8], most: usize) -> Vec<u8> {
    let words: Vec<&[u8]> = t.split(|&c| c <= b' ' || c == 0x7F).filter(|w| !w.is_empty()).collect();
    let mut out = words.join(&b' ');
    out.truncate(most);
    out.truncate(out.trim_ascii_end().len());
    out
}

/// A text in the game's characters. Those it has no byte for go, but for marks that a plain one stands for.
fn to_game(t: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for c in t.chars() {
        match c {
            '\u{0}'..='\u{7F}' | '\u{A1}'..='\u{FF}' => out.push(c as u8),
            '\u{2018}'..='\u{201B}' => out.push(b'\''),
            '\u{201C}'..='\u{201F}' => out.push(b'"'),
            '\u{2010}'..='\u{2015}' | '\u{2212}' => out.push(b'-'),
            '\u{2026}' => out.extend(b"..."),
            c if c.is_whitespace() => out.push(b' '),
            _ => {}
        }
    }
    out
}

/// A script's text for the service: UTF-8 as a script's file has it, else the game's characters, as a chat line has them.
fn from_script(t: &[u8]) -> String {
    match std::str::from_utf8(t) {
        Ok(t) => t.to_string(),
        Err(_) => t.iter().map(|&c| c as char).collect(),
    }
}

impl Asks {
    /// Takes the answer once it is there. A question goes on when its match ends: what comes of it is thrown away.
    pub fn frame(&mut self) {
        let mut llm = LLM.lock().unwrap();
        let Some(came) = llm.as_mut().and_then(|l| l.answer()) else { return };
        if let Some((_, _, answer @ None)) = &mut self.last {
            *answer = Some(came.map(|t| line(&to_game(&t), MAX_ANSWER)).filter(|t| !t.is_empty()));
        }
    }

    /// Whether the last question, also of the match before, was asked long enough ago for another.
    pub fn rested(&self) -> bool {
        self.asked.is_none_or(|t| t.elapsed() >= ASK_EVERY)
    }

    /// The lines said since the last call. Without a slot a line is the player's own.
    pub fn take_said(&mut self) -> Vec<(Option<u8>, Vec<u8>)> {
        std::mem::take(&mut self.said)
    }
}

/// The match ends. The pause between two questions goes on into the next.
pub fn end_match(a: &mut Asks) {
    *a = Asks { asked: a.asked, ..Asks::default() };
}

/// `Client.ask(instructions, question)`
pub fn ask(c: &mut Caller<'_, Host>, a: &[Arg], o: &mut Enc) -> Out {
    let (instructions, question) = (text(a, 0)?, text(a, 1)?);
    if instructions.len() > MAX_INSTRUCTIONS {
        return bad(format!("argument 1 is longer than {MAX_INSTRUCTIONS} bytes"));
    }
    if question.len() > MAX_QUESTION {
        return bad(format!("argument 2 is longer than {MAX_QUESTION} bytes"));
    }
    let [instructions, question] = [instructions, question].map(from_script);
    let cl = running(host(c)).0;
    let name = cl.mods[cl.cur].def.name.clone();
    let asks = &mut cl.asks;
    let mut llm = LLM.lock().unwrap();
    let waits = matches!(asks.last, Some((_, _, None))) || !asks.rested();
    let Some(llm) = llm.as_mut().filter(|_| asks.hosts && !waits) else {
        o.nil();
        return Ok(());
    };
    let n = asks.last.as_ref().map_or(1, |l| l.0.wrapping_add(1).max(1));
    if n == 1 {
        // the others are told once a match where what they write may go
        asks.said.push((None, format!("(btm) Mods may send this chat to {} for replies.", llm.service()).into_bytes()));
    }
    llm.ask(instructions, question);
    (asks.last, asks.asked) = (Some((n, name, None)), Some(Instant::now()));
    o.int(n);
    Ok(())
}

/// `Client.answer(n)`
pub fn answer(c: &mut Caller<'_, Host>, a: &[Arg], o: &mut Enc) -> Out {
    let n = int(a, 0)?;
    let cl = running(host(c)).0;
    let name = &cl.mods[cl.cur].def.name;
    match cl.asks.last.as_ref().filter(|(m, by, _)| *m == n && by == name) {
        Some((_, _, None)) => o.nil(),
        Some((_, _, Some(Some(t)))) => o.str(t),
        _ => o.bool(false),
    };
    Ok(())
}

/// Whether the player of a slot is a computer player of the match.
fn is_computer(h: &Host, slot: i32) -> bool {
    /// `Player.type`: 1 plays at this machine, 2 is the computer's, 3 plays at another.
    const COMPUTER: u32 = 2;
    let at = h.game + L::Game::players + L::Player::SIZE * slot as u32;
    h.mem.r32(at + L::Player::active) != 0 && h.mem.r8(at + L::Player::type_) as u32 == COMPUTER
}

/// `Client.say(player, text)`
pub fn say(c: &mut Caller<'_, Host>, a: &[Arg], o: &mut Enc) -> Out {
    let slot = int(a, 0)?;
    if !(0..10).contains(&slot) {
        return bad("argument 1 is not a player from 0 to 9");
    }
    let t = line(text(a, 1)?, MAX_SAID);
    // a line that starts as one to some of the players, or as a command, would be told to others than are meant
    let plain = !t.is_empty() && !t.starts_with(b"+") && !matches!(t[..], [b'0'..=b'9' | b'a' | b'A' | b'e' | b'E', b',' | b':' | b';', ..]);
    let computer = is_computer(host(c), slot);
    let asks = &mut client(c).asks;
    let spoke = &mut asks.spoke[slot as usize];
    let may = asks.hosts && computer && plain && spoke.is_none_or(|s| s.elapsed() >= SAY_EVERY);
    if may {
        *spoke = Some(Instant::now());
        asks.said.push((Some(slot as u8), t));
    }
    o.bool(may);
    Ok(())
}
