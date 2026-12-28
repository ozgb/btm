//! The bodies of the packets of a match (docs/multiplayer-implementation.md, section 4.3). Every decoder checks each length and count against
//! the body before it uses it, allocates nothing a field sizes beyond the bounds here, and takes a body only when it ends exactly.
use crate::wire::{Rd, Wr};

/// The longest command: the kind and length bytes of a `Send` and a group order of 112 bytes.
pub const MAX_COMMAND: usize = 114;
/// The most bundles one packet may stand for (a run of empty bundles counts each).
pub const MAX_BUNDLES: usize = 1024;
/// The most bytes of commands one bundle may hold, so that any bundle fits a datagram with room for the header of its packet.
pub const MAX_BUNDLE_BYTES: usize = 1000;
/// The most sync hashes one `State` carries.
pub const MAX_HASHES: usize = 8;

/// The most bytes of a chat line.
pub const MAX_LINE: usize = 128;

/// A command as it travels: the bytes the core made of it.
pub type Command = Vec<u8>;

/// The commands of every player for one tick, in the order every peer delivers them: each with its player's slot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bundle(pub Vec<(u8, Command)>);

impl Bundle {
    /// The bytes it takes in a packet.
    pub fn wire_len(&self) -> usize {
        2 + self.0.iter().map(|(_, c)| 2 + c.len()).sum::<usize>()
    }
}

/// Guest to host: the guest's commands the host has not acknowledged, and the highest tick whose bundle the guest has in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Input {
    pub ack_tick: u32,
    /// the number of the first command here; the guest numbers its commands from 0
    pub first: u32,
    pub cmds: Vec<Command>,
}

/// Host to guest: the bundles the guest has not acknowledged, and the number of the next command the host expects of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bundles {
    pub ack_cmd: u32,
    pub host_tick: u32,
    /// the tick of the first bundle here
    pub first: u32,
    pub bundles: Vec<Bundle>,
}

/// Both ways: where the sender is, the pause, and the sync hashes the other end has not acknowledged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub tick: u32,
    pub pause_rev: u32,
    pub paused: bool,
    /// the number of the next hash the sender expects of the other end
    pub ack: u32,
    /// the number of the first hash here
    pub first: u32,
    pub hashes: Vec<(u32, u64)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// the first tick at which the peers' sync hashes differ, with each slot's hash
    Desync { tick: u32, hashes: Vec<(u8, u64)> },
    /// a player is dropped: its `Leave` is in the bundle of this tick
    Drop { slot: u8, tick: u32 },
    End { reason: String },
}

/// A chat line as its player typed it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// whose it is; the host takes a guest's from its link, not from here
    pub slot: u8,
    /// whom it is for: bit *n* is slot *n*
    pub to: u16,
    pub text: Vec<u8>,
}

/// Both ways: the lines the other end has not acknowledged, and the number of the next line expected of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chat {
    pub ack: u32,
    /// the number of the first line here
    pub first: u32,
    pub lines: Vec<Line>,
}

impl Chat {
    /// The body with as many of `lines` (numbered from `first`) as fit in `room` bytes.
    pub fn encode<'a>(ack: u32, first: u32, lines: impl Iterator<Item = &'a Line>, room: usize) -> Vec<u8> {
        let mut w = Wr::default();
        w.u32(ack);
        w.u32(first);
        let at = w.len();
        w.u8(0);
        let mut n = 0;
        for l in lines {
            if n == 255 || w.len() + 4 + l.text.len() > room || l.text.len() > MAX_LINE {
                break;
            }
            w.u8(l.slot);
            w.u16(l.to);
            w.u8(l.text.len() as u8);
            w.bytes(&l.text);
            n += 1;
        }
        w.0[at] = n as u8;
        w.0
    }

    pub fn decode(b: &[u8]) -> Option<Chat> {
        let mut r = Rd::new(b);
        let (ack, first, n) = (r.u32()?, r.u32()?, r.u8()?);
        let mut lines = Vec::new();
        for _ in 0..n {
            let (slot, to, len) = (r.u8()?, r.u16()?, r.u8()? as usize);
            if slot >= 10 || len == 0 || len > MAX_LINE {
                return None;
            }
            // it is shown to a person and given to client mods
            let text = r.bytes(len)?.iter().map(|c| if c.is_ascii_control() { b' ' } else { *c }).collect();
            lines.push(Line { slot, to, text });
        }
        r.end()?;
        Some(Chat { ack, first, lines })
    }
}

fn command(r: &mut Rd) -> Option<Command> {
    let n = r.u8()? as usize;
    if n == 0 || n > MAX_COMMAND {
        return None;
    }
    Some(r.bytes(n)?.to_vec())
}

impl Input {
    /// The body with as many of `cmds` (numbered from `first`) as fit in `room` bytes, and how many that is.
    pub fn encode(ack_tick: u32, first: u32, cmds: &[Command], room: usize) -> (Vec<u8>, usize) {
        let mut w = Wr::default();
        w.u32(ack_tick);
        w.u32(first);
        let mut n = 0;
        let at = w.len();
        w.u8(0);
        for c in cmds {
            if n == 255 || w.len() + 1 + c.len() > room || c.is_empty() || c.len() > MAX_COMMAND {
                break;
            }
            w.u8(c.len() as u8);
            w.bytes(c);
            n += 1;
        }
        w.0[at] = n as u8;
        (w.0, n)
    }

    pub fn decode(b: &[u8]) -> Option<Input> {
        let mut r = Rd::new(b);
        let (ack_tick, first, n) = (r.u32()?, r.u32()?, r.u8()?);
        let mut cmds = Vec::with_capacity(n as usize);
        for _ in 0..n {
            cmds.push(command(&mut r)?);
        }
        r.end()?;
        Some(Input { ack_tick, first, cmds })
    }
}

impl Bundles {
    /// The body with as many of `bundles` (the first of tick `first`) as fit in `room` bytes, and how many that is. A run of empty
    /// bundles is written as its length.
    pub fn encode(ack_cmd: u32, host_tick: u32, first: u32, bundles: &[&Bundle], room: usize) -> (Vec<u8>, usize) {
        let mut w = Wr::default();
        w.u32(ack_cmd);
        w.u32(host_tick);
        w.u32(first);
        let at = w.len();
        w.u16(0);
        let mut n = 0usize;
        while n < bundles.len() && n < MAX_BUNDLES {
            let run = bundles[n..].iter().take(MAX_BUNDLES - n).take_while(|b| b.0.is_empty()).count();
            if run > 0 {
                if w.len() + 4 > room {
                    break;
                }
                w.u16(0xffff);
                w.u16(run as u16);
                n += run;
                continue;
            }
            let b = bundles[n];
            if w.len() + b.wire_len() > room || b.0.len() >= 0xffff {
                break;
            }
            w.u16(b.0.len() as u16);
            for (slot, c) in &b.0 {
                w.u8(*slot);
                w.u8(c.len() as u8);
                w.bytes(c);
            }
            n += 1;
        }
        w.0[at..at + 2].copy_from_slice(&(n as u16).to_le_bytes());
        (w.0, n)
    }

    pub fn decode(b: &[u8]) -> Option<Bundles> {
        let mut r = Rd::new(b);
        let (ack_cmd, host_tick, first, n) = (r.u32()?, r.u32()?, r.u32()?, r.u16()? as usize);
        if n > MAX_BUNDLES {
            return None;
        }
        let mut bundles = Vec::with_capacity(n);
        while bundles.len() < n {
            let k = r.u16()?;
            if k == 0xffff {
                let run = r.u16()? as usize;
                if run == 0 || bundles.len() + run > n {
                    return None;
                }
                bundles.resize(bundles.len() + run, Bundle::default());
                continue;
            }
            // a bundle with no command is written as a run
            if k == 0 {
                return None;
            }
            let mut v = Vec::new();
            let mut bytes = 0;
            for _ in 0..k {
                let slot = r.u8()?;
                if slot >= 10 {
                    return None;
                }
                let c = command(&mut r)?;
                bytes += 2 + c.len();
                v.push((slot, c));
            }
            if bytes > MAX_BUNDLE_BYTES {
                return None;
            }
            bundles.push(Bundle(v));
        }
        r.end()?;
        Some(Bundles { ack_cmd, host_tick, first, bundles })
    }
}

impl State {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Wr::default();
        w.u32(self.tick);
        w.u32(self.pause_rev);
        w.u8(self.paused as u8);
        w.u32(self.ack);
        w.u32(self.first);
        let n = self.hashes.len().min(MAX_HASHES);
        w.u8(n as u8);
        for (t, h) in &self.hashes[..n] {
            w.u32(*t);
            w.u64(*h);
        }
        w.0
    }

    pub fn decode(b: &[u8]) -> Option<State> {
        let mut r = Rd::new(b);
        let (tick, pause_rev, paused, ack, first, n) = (r.u32()?, r.u32()?, r.u8()?, r.u32()?, r.u32()?, r.u8()? as usize);
        if paused > 1 || n > MAX_HASHES {
            return None;
        }
        let mut hashes = Vec::with_capacity(n);
        for _ in 0..n {
            hashes.push((r.u32()?, r.u64()?));
        }
        r.end()?;
        Some(State { tick, pause_rev, paused: paused == 1, ack, first, hashes })
    }
}

impl Verdict {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Wr::default();
        match self {
            Verdict::Desync { tick, hashes } => {
                w.u8(1);
                w.u32(*tick);
                let n = hashes.len().min(10);
                w.u8(n as u8);
                for (slot, h) in &hashes[..n] {
                    w.u8(*slot);
                    w.u64(*h);
                }
            }
            Verdict::Drop { slot, tick } => {
                w.u8(2);
                w.u8(*slot);
                w.u32(*tick);
            }
            Verdict::End { reason } => {
                w.u8(3);
                let b = &reason.as_bytes()[..reason.len().min(100)];
                w.u8(b.len() as u8);
                w.bytes(b);
            }
        }
        w.0
    }

    pub fn decode(b: &[u8]) -> Option<Verdict> {
        let mut r = Rd::new(b);
        let v = match r.u8()? {
            1 => {
                let (tick, n) = (r.u32()?, r.u8()?);
                if n > 10 {
                    return None;
                }
                let mut hashes = Vec::with_capacity(n as usize);
                for _ in 0..n {
                    let slot = r.u8()?;
                    if slot >= 10 {
                        return None;
                    }
                    hashes.push((slot, r.u64()?));
                }
                Verdict::Desync { tick, hashes }
            }
            2 => {
                let (slot, tick) = (r.u8()?, r.u32()?);
                if slot >= 10 {
                    return None;
                }
                Verdict::Drop { slot, tick }
            }
            3 => {
                let n = r.u8()? as usize;
                if n > 100 {
                    return None;
                }
                // a reason is shown to a person: what is not plain text is replaced, and a control character never reaches a terminal
                let text: String = String::from_utf8_lossy(r.bytes(n)?).chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
                Verdict::End { reason: text }
            }
            _ => return None,
        };
        r.end()?;
        Some(v)
    }
}

/// What a `Status` says of one seat: it is behind (and by how many seconds), its player lost the connection (and how many seconds are
/// left to come back), or that player is back and plays the match up to now.
pub const BEHIND: u8 = 1;
pub const LOST: u8 = 2;
pub const RETURNING: u8 = 3;

/// What a `Status` says of the machine it goes to: it plays, or it plays the match up to now.
pub const LIVE: u8 = 0;
pub const CATCHING: u8 = 1;
pub const WATCHING: u8 = 2;

/// The most seats a `Status` names.
pub const MAX_NOTES: usize = 10;

/// Something the host says of a seat: which, what (`BEHIND`) and the seconds that go with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Note {
    pub slot: u8,
    pub what: u8,
    pub secs: u16,
}

/// Host to guest: what every player is shown of the others, and of themselves.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// `LIVE`, `CATCHING` or `WATCHING`
    pub you: u8,
    /// how long the host holds a lost player's seat; 0: it does not
    pub rejoin_secs: u16,
    pub notes: Vec<Note>,
}

impl Status {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Wr::default();
        w.u8(self.you);
        w.u16(self.rejoin_secs);
        let n = self.notes.len().min(MAX_NOTES);
        w.u8(n as u8);
        for s in &self.notes[..n] {
            w.u8(s.slot);
            w.u8(s.what);
            w.u16(s.secs);
        }
        w.0
    }

    pub fn decode(b: &[u8]) -> Option<Status> {
        let mut r = Rd::new(b);
        let (you, rejoin_secs, n) = (r.u8()?, r.u16()?, r.u8()? as usize);
        if you > WATCHING || n > MAX_NOTES {
            return None;
        }
        let mut notes = Vec::with_capacity(n);
        for _ in 0..n {
            let (slot, what, secs) = (r.u8()?, r.u8()?, r.u16()?);
            if slot >= 10 || !(BEHIND..=RETURNING).contains(&what) {
                return None;
            }
            notes.push(Note { slot, what, secs });
        }
        r.end()?;
        Some(Status { you, rejoin_secs, notes })
    }
}

/// A guest's `Bye` in a match: the number of its next command, of its next sync hash and of its next chat line, so that the host knows
/// what it still awaits. The lobby's `Bye` is empty and awaits nothing.
pub fn encode_bye(next_cmd: u32, next_hash: u32, next_line: u32) -> Vec<u8> {
    let mut b = next_cmd.to_le_bytes().to_vec();
    b.extend_from_slice(&next_hash.to_le_bytes());
    b.extend_from_slice(&next_line.to_le_bytes());
    b
}

pub fn decode_bye(b: &[u8]) -> Option<(u32, u32, u32)> {
    let mut r = Rd::new(b);
    // a program from before chat names no line
    let v = (r.u32()?, r.u32()?, if b.len() == 8 { 0 } else { r.u32()? });
    if bye_gives_up(b) {
        r.u8()?;
    }
    r.end()?;
    Some(v)
}

/// The byte after a `Bye`'s three numbers when the player gave `Leave`.
pub const GAVE_UP: u8 = 1;

/// Whether the player of this `Bye` gave up the seat.
pub fn bye_gives_up(b: &[u8]) -> bool {
    b.len() == 13 && b[12] == GAVE_UP
}

/// The host's `Bye`: the last tick it has sent that guest, which the guest waits for before its match ends. An empty one names none.
pub fn encode_end(last_tick: u32) -> Vec<u8> {
    last_tick.to_le_bytes().to_vec()
}

pub fn decode_end(b: &[u8]) -> Option<u32> {
    let mut r = Rd::new(b);
    let t = r.u32()?;
    r.end()?;
    Some(t)
}

/// `Ping` and `Pong`: the sender's clock, echoed.
pub fn encode_time(t: u64) -> Vec<u8> {
    t.to_le_bytes().to_vec()
}

pub fn decode_time(b: &[u8]) -> Option<u64> {
    let mut r = Rd::new(b);
    let t = r.u64()?;
    r.end()?;
    Some(t)
}
