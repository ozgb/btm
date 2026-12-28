//! A host and a guest of a match (docs/multiplayer-implementation.md, sections 4.1 to 4.7), with no socket and no clock: each is given the
//! datagrams that arrived and the time in milliseconds, and says which datagrams to send.
//!
//! A star: each guest has one link, to the host. A guest sends its commands; the host closes one bundle a tick and sends every guest
//! every bundle. Both ways an item is resent in every packet until it is acknowledged. `A` is whatever names a peer's address.
use crate::mac::Key;
use crate::msg::{self, Bundle, Bundles, Chat, Command, Input, Line, Note, State, Status, Verdict};
use crate::packet::{self, Type, Window, MAX_BODY};
use crate::reliable::{Inbox, Outbox};
use crate::sequencer::Sequencer;
use std::collections::{BTreeMap, VecDeque};

/// A packet goes out at most this often when there is something new, and at least every `SEND_MAX_MS`.
pub const SEND_MIN_MS: u64 = 10;
pub const SEND_MAX_MS: u64 = 100;
/// A peer that sends nothing valid for this long is gone.
pub const DROP_MS: u64 = 15_000;
/// The host stops closing ticks while a guest is this many ticks behind, and drops a guest that stays behind for `BEHIND_DROP_MS`.
pub const BEHIND_TICKS: u32 = 90;
pub const BEHIND_DROP_MS: u64 = 30_000;
/// How long the host waits, after a guest's `Bye`, for the commands and sync hashes the `Bye` says were sent before it.
pub const BYE_WAIT_MS: u64 = 500;
/// How long a guest told `Bye` waits for the bundles up to the last tick of the host's match, which its `Bye` names: the host goes
/// on sending missing bundles while its socket stays open (400 ms after its match ends).
pub const END_WAIT_MS: u64 = 500;
/// The most commands a guest may have unacknowledged.
pub const MAX_PENDING_COMMANDS: usize = 256;
/// The most commands of a guest that wait at the host for a bundle in a match of large armies (`Host::max_waiting`): a control group of 6,553 units is a command for each, a bundle takes
/// 64, and none is closed while the match is paused.
pub const MAX_WAITING_COMMANDS: usize = 32768;
/// The most bundles and the most bytes of them a guest holds ahead of its tick: nine hours of a match. A guest that far behind takes
/// no more until it has played some. It is a bound on memory alone, so that a host cannot fill it: a slow machine is kept.
pub const MAX_HELD: usize = 1 << 20;
pub const MAX_HELD_BYTES: usize = 64 << 20;
/// The most sync hashes waiting for an acknowledgement: a guest that catches up plays many ticks a second, and only a host that is
/// heard but never acknowledges fills it.
const MAX_PENDING_HASHES: usize = 1 << 16;
/// A player is named to the others as behind from this many seconds.
pub const BEHIND_SHOWN_SECS: u64 = 5;
/// A `Status` not renewed for this long says nothing any more.
pub const STATUS_MS: u64 = 1_500;
/// A guest's `ended` when the host said goodbye: the match is over, not the link lost.
pub const HOST_ENDED: &str = "the host ended the match";

/// What the host tells the program that runs it.
/// The most chat lines that wait for an acknowledgement, or for this machine's match to take them; more are dropped.
pub const MAX_LINES: usize = 64;

/// The chat lines of one link, both ways.
struct Talk {
    out: Outbox<Line>,
    inbox: Inbox,
    /// lines came that this end has not acknowledged yet
    owes_ack: bool,
}

impl Talk {
    fn new() -> Talk {
        Talk { out: Outbox::new(0, MAX_LINES), inbox: Inbox::new(0), owes_ack: false }
    }

    /// The lines of a packet that are new.
    fn receive(&mut self, body: &[u8]) -> Vec<Line> {
        let Some(m) = Chat::decode(body) else { return Vec::new() };
        self.out.ack(m.ack);
        self.owes_ack |= !m.lines.is_empty();
        self.inbox.accept(m.first, m.lines)
    }

    /// The body to send now, if there is anything to say.
    fn body(&mut self) -> Option<Vec<u8>> {
        if self.out.is_empty() && !self.owes_ack {
            return None;
        }
        self.owes_ack = false;
        Some(Chat::encode(self.inbox.next(), self.out.first(), self.out.iter(), MAX_BODY))
    }
}

/// Whether `text` can travel as a chat line.
fn fits(text: &[u8]) -> bool {
    (1..=msg::MAX_LINE).contains(&text.len())
}

fn hear(heard: &mut Vec<Line>, line: Line) {
    if heard.len() < MAX_LINES {
        heard.push(line);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// the first tick at which a guest's sync hash is not the host's, with each slot's hash of that tick
    Desync { tick: u32, hashes: Vec<(u8, u64)> },
    /// a guest is out of the match; its `Leave` goes into the bundle of `tick` or the first after that has room. `tick` 0: the match
    /// had not begun, the slot is free again and no `Leave` follows
    Dropped { slot: u8, tick: u32, why: &'static str },
}

struct Link<A> {
    slot: u8,
    id: u64,
    addr: A,
    key_in: Key,
    key_out: Key,
    number: u64,
    window: Window,
    /// the guest's commands, by their number
    cmds: Inbox,
    /// the tick of the first bundle the guest has not acknowledged: from there it is sent them out of the host's history
    acked: u32,
    /// the last tick the guest says it has played
    played: u32,
    hashes: Inbox,
    talk: Talk,
    last_heard: u64,
    last_sent: u64,
    dirty: bool,
    behind_since: Option<u64>,
    pongs: Vec<u64>,
    gone: bool,
    /// it has sent its sync hash of tick 0: it has loaded the match
    loaded: bool,
    /// the host has said `Bye` to it
    told_bye: bool,
    /// it was told `Bye` and has every bundle it was sent: nothing but `Bye` goes to it, whatever is closed after
    settled: bool,
    /// its `Bye` arrived before what it says was sent first: the next command, hash and chat line numbers awaited, and when it arrived
    bye_wait: Option<((u32, u32, u32), u64)>,
}

impl<A> Link<A> {
    /// Whether every command, hash and chat line below these numbers has come.
    fn has(&self, (cmd, hash, line): (u32, u32, u32)) -> bool {
        self.cmds.next() >= cmd && self.hashes.next() >= hash && self.talk.inbox.next() >= line
    }
}

pub struct Host<A> {
    seq: Sequencer,
    host_slot: u8,
    links: Vec<Link<A>>,
    /// the last tick closed
    tick: u32,
    first_tick: u32,
    /// every bundle closed, the first that of `first_tick`: a link is sent from here what it has not acknowledged
    history: Vec<Bundle>,
    /// the length of a tick in microseconds as the host's clock has it, to say in seconds how far a player is behind
    pub tick_us: u64,
    own_hashes: BTreeMap<u32, u64>,
    /// the guests' hashes of ticks the host has not hashed yet, and of the tick of a desync
    their_hashes: BTreeMap<u32, Vec<(u8, u64)>>,
    desync: Option<Verdict>,
    events: Vec<Event>,
    /// how many guests' hashes of a tick were compared with the host's
    reported: BTreeMap<u32, usize>,
    pause_requests: u32,
    /// the slot whose pause it is, while the match is paused
    pause_of: Option<u8>,
    /// who let the match go on last, and whose pause that ended, when it was another's: a second request of the same slot (its menu
    /// opened and closed) gives the pause back to the one who made it
    pause_ended: Option<(u8, u8)>,
    /// whether a player has paused the match: the guests are told in every `State`
    pub paused: bool,
    /// 0 waits for ever
    pub drop_ms: u64,
    /// the most commands of a guest that wait for a bundle; more are discarded
    pub max_waiting: usize,
    /// datagrams that were not a packet of a link of this match
    pub rejected: u64,
    /// the chat lines for the host's own player
    heard: Vec<Line>,
    /// the last tick of the host's match, fixed when it starts to leave: every `Bye` names it
    end: Option<u32>,
}

impl<A: Clone + PartialEq> Host<A> {
    /// The first tick closed is `first_tick`; the host's own commands are held back `delay` ticks.
    pub fn new(first_tick: u32, delay: u32, host_slot: u8) -> Host<A> {
        Host {
            seq: Sequencer::new(first_tick, delay, host_slot),
            host_slot,
            links: Vec::new(),
            tick: first_tick.saturating_sub(1),
            first_tick,
            history: Vec::new(),
            tick_us: 33_000,
            own_hashes: BTreeMap::new(),
            their_hashes: BTreeMap::new(),
            desync: None,
            events: Vec::new(),
            reported: BTreeMap::new(),
            pause_requests: 0,
            pause_of: None,
            pause_ended: None,
            paused: false,
            drop_ms: DROP_MS,
            max_waiting: MAX_PENDING_COMMANDS * 2,
            rejected: 0,
            heard: Vec::new(),
            end: None,
        }
    }

    /// A guest whose join was accepted: its slot, the link id the host gave it, where it is, and the keys of the two directions.
    pub fn add_link(&mut self, slot: u8, id: u64, addr: A, key_in: Key, key_out: Key, now: u64) {
        self.links.push(Link {
            slot,
            id,
            addr,
            key_in,
            key_out,
            number: 0,
            window: Window::default(),
            cmds: Inbox::new(0),
            acked: self.seq.next_tick(),
            played: 0,
            hashes: Inbox::new(0),
            talk: Talk::new(),
            last_heard: now,
            last_sent: 0,
            dirty: true,
            behind_since: None,
            pongs: Vec::new(),
            gone: false,
            loaded: false,
            told_bye: false,
            settled: false,
            bye_wait: None,
        });
    }

    /// A command of the host's own player.
    pub fn submit(&mut self, cmd: Command) {
        if cmd == crate::sequencer::PAUSE {
            self.pause_requests += 1;
            self.turn_pause(self.host_slot);
        } else {
            self.seq.push_host(cmd);
        }
    }

    /// A chat line of the host's own player, for the slots of the bits of `to`.
    pub fn say(&mut self, to: u16, text: Vec<u8>) {
        if fits(&text) {
            self.pass_on(Line { slot: self.host_slot, to, text });
        }
    }

    /// The chat lines that came for the host's own player since the last call.
    pub fn take_heard(&mut self) -> Vec<Line> {
        std::mem::take(&mut self.heard)
    }

    /// Gives a line to those it is for, and to nobody else.
    fn pass_on(&mut self, line: Line) {
        let is_for = |slot: u8| slot != line.slot && slot < 10 && line.to & (1 << slot) != 0;
        for l in self.links.iter_mut().filter(|l| !l.gone && is_for(l.slot)) {
            l.dirty |= l.talk.out.push(line.clone()).is_ok();
        }
        if is_for(self.host_slot) {
            hear(&mut self.heard, line);
        }
    }

    /// How many times a player asked to pause or to go on since the last call. Each request turns the pause over.
    pub fn take_pause_requests(&mut self) -> u32 {
        std::mem::take(&mut self.pause_requests)
    }

    /// A request of `slot` turns the pause over.
    fn turn_pause(&mut self, slot: u8) {
        match self.pause_of.take() {
            Some(of) => self.pause_ended = (of != slot).then_some((slot, of)),
            None => {
                let back = self.pause_ended.take().filter(|(by, _)| *by == slot);
                self.pause_of = Some(back.map_or(slot, |(_, of)| of));
            }
        }
    }

    /// The guest of `slot` is gone, and the pause it made with it. True when the match was paused by it and goes on now; its going
    /// never pauses a match that runs.
    pub fn pause_left(&mut self, slot: u8) -> bool {
        self.pause_ended = self.pause_ended.filter(|(by, of)| *by != slot && *of != slot);
        if self.pause_of != Some(slot) {
            return false;
        }
        self.pause_of = None;
        true
    }

    /// The slot of a guest the host waits for: one that is `BEHIND_TICKS` behind the last tick closed.
    pub fn stalled(&self) -> Option<u8> {
        self.links.iter().find(|l| !l.gone && l.bye_wait.is_none() && l.acked + BEHIND_TICKS <= self.tick).map(|l| l.slot)
    }

    /// Closes the next tick: its number and its bundle, which the host's own match delivers and every guest is sent.
    pub fn close_tick(&mut self) -> (u32, Bundle) {
        let (tick, bundle) = self.seq.close();
        self.tick = tick;
        self.history.push(bundle.clone());
        for l in self.links.iter_mut().filter(|l| !l.gone) {
            l.dirty = true;
        }
        (tick, bundle)
    }

    /// The host's own sync hash after `tick`.
    pub fn hash(&mut self, tick: u32, sync: u64) {
        self.own_hashes.insert(tick, sync);
        if let Some(theirs) = self.their_hashes.get(&tick).cloned() {
            for (slot, h) in theirs {
                self.compare(slot, tick, h);
            }
        }
        // a hash every guest has answered is not needed again
        if self.own_hashes.len() > 256 {
            while self.own_hashes.len() > 256 {
                let k = *self.own_hashes.keys().next().unwrap();
                self.own_hashes.remove(&k);
            }
            // with them the guests' hashes of those ticks, and of the ticks between them that the host does not hash
            let oldest = *self.own_hashes.keys().next().unwrap();
            self.their_hashes.retain(|t, _| *t >= oldest);
        }
    }

    /// Whether the guest of `slot` is in the session: it was added, and has not left or been dropped.
    pub fn is_here(&self, slot: u8) -> bool {
        self.links.iter().any(|l| l.slot == slot && !l.gone)
    }

    /// Whether every guest still in the match has loaded it. A guest that was dropped is not waited for.
    pub fn all_loaded(&self) -> bool {
        self.links.iter().all(|l| l.gone || l.loaded)
    }

    fn compare(&mut self, slot: u8, tick: u32, theirs: u64) {
        if tick == 0 {
            if let Some(l) = self.links.iter_mut().find(|l| l.slot == slot && !l.gone) {
                l.loaded = true;
            }
        }
        let Some(own) = self.own_hashes.get(&tick).copied() else {
            let v = self.their_hashes.entry(tick).or_default();
            if !v.iter().any(|(s, _)| *s == slot) {
                v.push((slot, theirs));
            }
            return;
        };
        *self.reported.entry(tick).or_default() += 1;
        if own != theirs && self.desync.is_none() {
            let mut hashes = vec![(self.host_slot, own)];
            hashes.extend(self.their_hashes.get(&tick).into_iter().flatten().filter(|(s, _)| *s != slot).copied());
            hashes.push((slot, theirs));
            hashes.sort();
            self.desync = Some(Verdict::Desync { tick, hashes: hashes.clone() });
            self.events.push(Event::Desync { tick, hashes });
            for l in self.links.iter_mut() {
                l.dirty = true;
            }
        }
    }

    fn drop_slot(&mut self, slot: u8, why: &'static str) {
        if let Some(l) = self.links.iter_mut().find(|l| l.slot == slot && !l.gone) {
            l.gone = true;
            // before the first tick is closed the match has not begun: the slot is free again and nothing leaves a match
            let begun = self.tick >= self.first_tick;
            if begun {
                self.seq.leave(slot);
            }
            self.events.push(Event::Dropped { slot, tick: if begun { self.seq.next_tick() } else { 0 }, why });
        }
    }

    /// A datagram that arrived from `from`. One that is not a packet of a link of this match changes nothing and is answered by nothing.
    pub fn receive(&mut self, from: &A, d: &[u8], now: u64) {
        let Ok((_, id)) = packet::peek(d) else {
            self.rejected += 1;
            return;
        };
        let Some(i) = self.links.iter().position(|l| l.id == id && !l.gone) else {
            // a guest sends its `Bye` more than once against loss, with its last chat lines: the ones after the first find the link closed
            let late_bye = self.links.iter().any(|l| l.id == id && packet::open(&l.key_in, d).is_ok_and(|p| matches!(p.ty, Type::Bye | Type::Chat)));
            if !late_bye {
                self.rejected += 1;
            }
            return;
        };
        let p = match packet::open(&self.links[i].key_in, d) {
            Ok(p) => p,
            Err(_) => {
                self.rejected += 1;
                return;
            }
        };
        let l = &mut self.links[i];
        let newest = l.window.newest(p.number);
        if !l.window.accept(p.number) {
            self.rejected += 1;
            return;
        }
        // the newest valid packet of the link says where the guest is now. An older one does not: a packet that was captured and never
        // arrived is still valid when a stranger sends it, and must not turn the link towards the stranger
        if newest && l.addr != *from {
            l.addr = from.clone();
        }
        l.last_heard = now;
        let slot = l.slot;
        match p.ty {
            Type::Input => {
                let Some(m) = Input::decode(p.body) else { return };
                // an acknowledgement of what was never sent is no acknowledgement
                let next = m.ack_tick.wrapping_add(1);
                if next <= self.tick + 1 {
                    l.acked = l.acked.max(next);
                }
                if l.acked + BEHIND_TICKS > self.tick {
                    l.behind_since = None;
                }
                let fresh = l.cmds.accept(m.first, m.cmds);
                if !fresh.is_empty() {
                    l.dirty = true;
                }
                for c in fresh {
                    // a guest holds at most MAX_PENDING_COMMANDS unacknowledged, so more than this waiting here is not an honest guest
                    if c == crate::sequencer::PAUSE {
                        self.pause_requests += 1;
                        self.turn_pause(slot);
                    } else if self.seq.waiting(slot) < self.max_waiting {
                        self.seq.push(slot, c);
                    }
                }
            }
            Type::State => {
                let Some(m) = State::decode(p.body) else { return };
                if m.tick <= self.tick {
                    l.played = l.played.max(m.tick);
                }
                let fresh = l.hashes.accept(m.first, m.hashes);
                if !fresh.is_empty() {
                    l.dirty = true;
                }
                // a guest plays only ticks the host has closed: a hash of a later tick would be kept for a host hash that never comes
                let closed = self.tick;
                for (tick, h) in fresh.into_iter().filter(|(t, _)| *t <= closed) {
                    self.compare(slot, tick, h);
                }
            }
            Type::Chat => {
                let fresh = l.talk.receive(p.body);
                l.dirty |= l.talk.owes_ack;
                for line in fresh {
                    self.pass_on(Line { slot, ..line });
                }
            }
            Type::Ping => {
                if let Some(t) = msg::decode_time(p.body) {
                    if l.pongs.len() < 4 {
                        l.pongs.push(t);
                    }
                    l.dirty = true;
                }
            }
            Type::Bye => match msg::decode_bye(p.body) {
                Some(sent) if !l.has(sent) => {
                    l.bye_wait.get_or_insert((sent, now));
                }
                _ => self.drop_slot(slot, "it left"),
            },
            _ => {}
        }
        let l = &self.links[i];
        if let Some((sent, _)) = l.bye_wait {
            if !l.gone && l.has(sent) {
                self.drop_slot(slot, "it left");
            }
        }
    }

    /// What to send now, and the timeouts. Call it every few milliseconds.
    pub fn poll(&mut self, now: u64) -> Vec<(A, Vec<u8>)> {
        let mut gone = Vec::new();
        for l in self.links.iter_mut().filter(|l| !l.gone) {
            if l.bye_wait.is_some_and(|(_, at)| now.saturating_sub(at) >= BYE_WAIT_MS) {
                gone.push((l.slot, "it left"));
            } else if self.drop_ms != 0 && now.saturating_sub(l.last_heard) > self.drop_ms {
                gone.push((l.slot, "it was silent too long"));
            } else if l.acked + BEHIND_TICKS <= self.tick {
                let since = *l.behind_since.get_or_insert(now);
                if self.drop_ms != 0 && now.saturating_sub(since) > BEHIND_DROP_MS {
                    gone.push((l.slot, "it stayed behind too long"));
                }
            }
        }
        for (slot, why) in gone {
            self.drop_slot(slot, why);
        }
        let mut out = Vec::new();
        for i in 0..self.links.len() {
            let l = &mut self.links[i];
            // a guest told before it had every bundle (a forced `Bye`) may still be missing some, and is sent them until it has
            l.settled |= l.told_bye && l.acked > self.tick;
            if l.gone || l.settled || l.bye_wait.is_some() {
                continue;
            }
            let since = now.saturating_sub(l.last_sent);
            if !(l.dirty && since >= SEND_MIN_MS) && since < SEND_MAX_MS && l.last_sent != 0 {
                continue;
            }
            self.traffic(i, now, &mut out);
        }
        out
    }

    /// What link `i` is sent in one pass: its bundles, the state, the pongs and any verdict.
    fn traffic(&mut self, i: usize, now: u64, out: &mut Vec<(A, Vec<u8>)>) {
        let (tick, paused) = (self.tick, self.paused);
        let status = Status { notes: self.notes() };
        let l = &mut self.links[i];
        l.dirty = false;
        l.last_sent = now.max(1);
        let mut send = |l: &mut Link<A>, ty: Type, body: &[u8]| {
            if let Some(d) = packet::seal(&l.key_out, ty, l.id, l.number, body) {
                l.number += 1;
                out.push((l.addr.clone(), d));
            }
        };
        let at = (l.acked.saturating_sub(self.first_tick) as usize).min(self.history.len());
        let waiting: Vec<&Bundle> = self.history[at..].iter().take(msg::MAX_BUNDLES).collect();
        let (body, _) = Bundles::encode(l.cmds.next(), tick, l.acked, &waiting, MAX_BODY);
        send(l, Type::Bundles, &body);
        let state = State { tick, pause_rev: 0, paused, ack: l.hashes.next(), first: 0, hashes: Vec::new() };
        send(l, Type::State, &state.encode());
        if !status.notes.is_empty() {
            send(l, Type::Status, &status.encode());
        }
        if let Some(body) = l.talk.body() {
            send(l, Type::Chat, &body);
        }
        for t in std::mem::take(&mut l.pongs) {
            send(l, Type::Pong, &msg::encode_time(t));
        }
        if let Some(v) = &self.desync {
            send(l, Type::Verdict, &v.encode());
        }
    }

    /// What the players are shown of each other: who is behind, and by how many seconds.
    pub fn notes(&self) -> Vec<Note> {
        let secs = |ticks: u32| (ticks as u64 * self.tick_us / 1_000_000).min(u16::MAX as u64);
        self.links
            .iter()
            .filter(|l| !l.gone && l.loaded && l.bye_wait.is_none())
            .filter_map(|l| {
                let behind = secs(self.tick.saturating_sub(l.played));
                (behind >= BEHIND_SHOWN_SECS).then_some(Note { slot: l.slot, what: msg::BEHIND, secs: behind as u16 })
            })
            .take(msg::MAX_NOTES)
            .collect()
    }

    /// How many guests have sent their sync hash of `tick`. The hash of tick 0 is a guest's word that it has loaded the match.
    pub fn reported(&self, tick: u32) -> usize {
        let late = self.their_hashes.get(&tick).map(|v| v.len()).unwrap_or(0);
        late.max(self.reported.get(&tick).copied().unwrap_or(0))
    }

    /// A guest in the lobby said it is still there, in a packet of the join that the session does not read: it is not dropped for
    /// silence. Its address is not taken from that packet, which anyone who saw it could send again.
    pub fn heard(&mut self, id: u64, now: u64) {
        if let Some(l) = self.links.iter_mut().find(|l| l.id == id && !l.gone) {
            l.last_heard = l.last_heard.max(now);
        }
    }

    /// The host removes a guest from the match: as if it had left. False when no guest has that slot.
    pub fn kick(&mut self, slot: u8) -> bool {
        let there = self.links.iter().any(|l| l.slot == slot && !l.gone);
        self.drop_slot(slot, "the host removed it");
        there
    }

    /// Before the first tick: the slot a guest plays in the match as it was fixed, which may differ from the slot it joined in. False
    /// once the match has begun, or when no guest has that link.
    pub fn set_slot(&mut self, id: u64, slot: u8) -> bool {
        if self.tick >= self.first_tick {
            return false;
        }
        match self.links.iter_mut().find(|l| l.id == id && !l.gone) {
            Some(l) => {
                l.slot = slot;
                true
            }
            None => false,
        }
    }

    /// Where the guest of a link is, as its newest valid packet says.
    pub fn addr_of_link(&self, id: u64) -> Option<A> {
        self.links.iter().find(|l| l.id == id && !l.gone).map(|l| l.addr.clone())
    }

    /// Where the guest of a slot is.
    pub fn addr_of(&self, slot: u8) -> Option<A> {
        self.links.iter().find(|l| l.slot == slot && !l.gone).map(|l| l.addr.clone())
    }

    /// The key and the place of a link, to answer a packet of the join that the session does not read (`Ready`).
    pub fn link_of(&self, id: u64) -> Option<(Key, Key, u8)> {
        self.links.iter().find(|l| l.id == id && !l.gone).map(|l| (l.key_in, l.key_out, l.slot))
    }

    /// The host leaves: a `Bye` for each guest that has every bundle (or for every guest, with `force`), so that a guest plays what it
    /// was sent before it learns the match is over. Call it until the program ends; a `Bye` may be lost.
    pub fn bye(&mut self, force: bool) -> Vec<(A, Vec<u8>)> {
        let mut out = Vec::new();
        let last = self.end.unwrap_or(self.tick);
        for l in self.links.iter_mut().filter(|l| !l.gone && (force || l.told_bye || l.acked > self.tick)) {
            l.settled |= l.acked > self.tick;
            if let Some(d) = packet::seal(&l.key_out, Type::Bye, l.id, l.number, &msg::encode_end(last)) {
                l.number += 1;
                l.told_bye = true;
                out.push((l.addr.clone(), d));
            }
        }
        out
    }

    /// The host leaves a match: as `bye`, but a guest about to get its first `Bye` is first sent what `poll` would send it (the
    /// last acknowledgements and any verdict), since `poll` sends nothing after the `Bye` to a guest that has every bundle. A guest
    /// once told is told again in every call, whatever is closed after. `last_tick` is the last tick of the host's own match: the first
    /// call fixes it, and every `Bye` names it.
    pub fn leave(&mut self, force: bool, now: u64, last_tick: u32) -> Vec<(A, Vec<u8>)> {
        self.end.get_or_insert(last_tick);
        let mut out = Vec::new();
        for i in 0..self.links.len() {
            let l = &self.links[i];
            if !l.gone && !l.told_bye && (force || l.acked > self.tick) {
                self.traffic(i, now, &mut out);
            }
        }
        out.extend(self.bye(force));
        out
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// The last tick closed.
    pub fn tick(&self) -> u32 {
        self.tick
    }

    pub fn first_tick(&self) -> u32 {
        self.first_tick
    }
}

pub struct Guest<A> {
    id: u64,
    host: A,
    key_in: Key,
    key_out: Key,
    number: u64,
    window: Window,
    /// the guest's own commands, numbered from 0
    out: Outbox<Command>,
    /// the bundles, by their tick
    bundles: Inbox,
    ready: VecDeque<Bundle>,
    /// the bytes of the bundles in `ready`
    held_bytes: usize,
    /// what the host last said of the seats, and when
    status: (Status, u64),
    hashes: Outbox<(u32, u64)>,
    /// the tick the last `State` named
    said_tick: u32,
    talk: Talk,
    heard: Vec<Line>,
    last_heard: u64,
    last_sent: u64,
    dirty: bool,
    /// the last tick the host said it closed
    pub host_tick: u32,
    /// the last tick this guest played, as it tells the host
    pub tick: u32,
    /// whether the host says a player has paused the match
    pub host_paused: bool,
    /// when the last new bundle arrived
    pub last_bundle: u64,
    pub verdict: Option<Verdict>,
    /// why the match is over for this guest
    pub ended: Option<&'static str>,
    /// the last round trip measured, in milliseconds
    pub round_trip: Option<u64>,
    pub rejected: u64,
    /// it has said `Bye`: nothing but `Bye` goes to the host after that
    left: bool,
    /// the host said `Bye`: the last tick it named, and when; the match ends once every bundle up to it is here, or after END_WAIT_MS
    ending: Option<(u32, u64)>,
}

impl<A: Clone + PartialEq> Guest<A> {
    /// `first_tick` is the tick of the first bundle the host will close.
    pub fn new(id: u64, host: A, key_in: Key, key_out: Key, first_tick: u32, now: u64) -> Guest<A> {
        Guest {
            id,
            host,
            key_in,
            key_out,
            number: 0,
            window: Window::default(),
            out: Outbox::new(0, MAX_PENDING_COMMANDS),
            bundles: Inbox::new(first_tick),
            ready: VecDeque::new(),
            held_bytes: 0,
            status: (Status::default(), 0),
            hashes: Outbox::new(0, MAX_PENDING_HASHES),
            said_tick: first_tick.saturating_sub(1),
            talk: Talk::new(),
            heard: Vec::new(),
            last_heard: now,
            last_sent: 0,
            dirty: true,
            host_tick: first_tick.saturating_sub(1),
            tick: first_tick.saturating_sub(1),
            host_paused: false,
            last_bundle: now,
            verdict: None,
            ended: None,
            round_trip: None,
            rejected: 0,
            left: false,
            ending: None,
        }
    }

    /// Whether a command would be taken now.
    pub fn has_room(&self) -> bool {
        self.out.len() < MAX_PENDING_COMMANDS
    }

    /// A command of this guest's player. False when too many wait unacknowledged: the command is not taken.
    pub fn submit(&mut self, cmd: Command) -> bool {
        self.dirty = true;
        self.out.push(cmd).is_ok()
    }

    /// A chat line of this guest's player, for the slots of the bits of `to`. The host passes it on under this guest's slot.
    pub fn say(&mut self, to: u16, text: Vec<u8>) {
        if fits(&text) {
            self.dirty |= self.talk.out.push(Line { slot: 0, to, text }).is_ok();
        }
    }

    /// The chat lines that came since the last call.
    pub fn take_heard(&mut self) -> Vec<Line> {
        std::mem::take(&mut self.heard)
    }

    /// How many more commands `submit` takes now.
    pub fn room(&self) -> usize {
        MAX_PENDING_COMMANDS.saturating_sub(self.out.len())
    }

    /// The last tick the host has said it closed, which may be ahead of the bundles that are here.
    pub fn newest_closed(&self) -> u32 {
        self.host_tick.max(self.newest())
    }

    /// The bundle of the next tick, when it has arrived: the tick and its commands.
    pub fn take_bundle(&mut self) -> Option<(u32, Bundle)> {
        // nothing after the last tick of the host's match is played, though it may have been closed before the host left
        if self.ending.is_some_and(|(last, _)| self.bundles.next() - self.ready.len() as u32 > last) {
            return None;
        }
        let b = self.ready.pop_front()?;
        self.held_bytes = self.held_bytes.saturating_sub(b.wire_len());
        // the host is told where this machine is, though it has nothing else to say
        self.dirty = true;
        let tick = self.bundles.next() - self.ready.len() as u32 - 1;
        self.tick = tick;
        Some((tick, b))
    }

    /// What the host says of the seats, while it goes on saying it.
    pub fn notes(&self, now: u64) -> &[Note] {
        if now.saturating_sub(self.status.1) < STATUS_MS {
            &self.status.0.notes
        } else {
            &[]
        }
    }

    /// The last tick whose bundle has come, with those of every tick before it.
    pub fn newest(&self) -> u32 {
        self.bundles.next().saturating_sub(1)
    }

    /// How many bundles wait to be played.
    pub fn waiting(&self) -> usize {
        self.ready.len()
    }

    /// This guest's sync hash after `tick`.
    pub fn hash(&mut self, tick: u32, sync: u64) {
        // a hash that cannot be sent leaves its tick unchecked: the match cannot go on as if it were
        if self.hashes.push((tick, sync)).is_err() {
            self.ended = Some("the host does not acknowledge this machine's sync hashes");
        }
        self.dirty = true;
    }

    pub fn receive(&mut self, from: &A, d: &[u8], now: u64) {
        let p = match packet::peek(d) {
            Ok((_, id)) if id == self.id => match packet::open(&self.key_in, d) {
                Ok(p) => p,
                Err(_) => {
                    self.rejected += 1;
                    return;
                }
            },
            _ => {
                self.rejected += 1;
                return;
            }
        };
        let newest = self.window.newest(p.number);
        if !self.window.accept(p.number) {
            self.rejected += 1;
            return;
        }
        if newest && self.host != *from {
            self.host = from.clone();
        }
        self.last_heard = now;
        match p.ty {
            Type::Bundles => {
                let Some(m) = Bundles::decode(p.body) else { return };
                self.out.ack(m.ack_cmd);
                self.host_tick = self.host_tick.max(m.host_tick);
                // with no room left nothing is taken and so nothing is acknowledged: the host keeps it
                let room = self.ready.len() < MAX_HELD && self.held_bytes < MAX_HELD_BYTES;
                let fresh = if room { self.bundles.accept(m.first, m.bundles) } else { Vec::new() };
                if !fresh.is_empty() {
                    self.dirty = true;
                    self.last_bundle = now;
                }
                self.held_bytes += fresh.iter().map(Bundle::wire_len).sum::<usize>();
                self.ready.extend(fresh);
                self.check_end(now);
            }
            Type::State => {
                let Some(m) = State::decode(p.body) else { return };
                self.hashes.ack(m.ack);
                self.host_tick = self.host_tick.max(m.tick);
                self.host_paused = m.paused;
            }
            Type::Status => {
                if let Some(s) = Status::decode(p.body) {
                    self.status = (s, now);
                }
            }
            Type::Verdict => {
                if let Some(v) = Verdict::decode(p.body) {
                    self.verdict.get_or_insert(v);
                }
            }
            Type::Chat => {
                for line in self.talk.receive(p.body) {
                    hear(&mut self.heard, line);
                }
                self.dirty |= self.talk.owes_ack;
            }
            Type::Pong => {
                if let Some(t) = msg::decode_time(p.body) {
                    self.round_trip = Some(now.saturating_sub(t));
                }
            }
            // a Bye can overtake the last bundles, or come while some are lost and sent again: they are waited for
            Type::Bye => {
                if self.ending.is_none() {
                    self.ending = Some((msg::decode_end(p.body).unwrap_or(self.host_tick), now));
                }
                self.check_end(now);
            }
            _ => {}
        }
    }

    fn check_end(&mut self, now: u64) {
        if let Some((last, at)) = self.ending {
            if self.ended.is_none() && (self.bundles.next() > last || now.saturating_sub(at) >= END_WAIT_MS) {
                self.ended = Some(HOST_ENDED);
            }
        }
    }

    /// This guest leaves: the `Bye` that tells the host at once. Send it a few times; one may be lost.
    pub fn bye(&mut self) -> Vec<(A, Vec<u8>)> {
        // a line typed just before leaving goes with every `Bye`: the first one it went with may be lost
        let line = self.talk.body().filter(|_| self.left).map(|b| (Type::Chat, b));
        self.left = true;
        let bye = (Type::Bye, msg::encode_bye(self.out.next(), self.hashes.next(), self.talk.out.next()));
        let mut out = Vec::new();
        for (ty, body) in line.into_iter().chain([bye]) {
            if let Some(d) = packet::seal(&self.key_out, ty, self.id, self.number, &body) {
                self.number += 1;
                out.push((self.host.clone(), d));
            }
        }
        out
    }

    /// This guest leaves a match: what `poll` would send now, whatever the time since the last send (its last acknowledgements,
    /// commands and sync hashes, the hash of its last tick among them), then the first `Bye`. Later `Bye`s come from `bye`.
    pub fn leave(&mut self, now: u64) -> Vec<(A, Vec<u8>)> {
        let mut out = if self.left { Vec::new() } else { self.traffic(now, false) };
        out.extend(self.bye());
        out
    }

    /// Whether the host has been silent too long.
    pub fn lost(&self, now: u64) -> bool {
        now.saturating_sub(self.last_heard) > DROP_MS
    }

    /// What to send now. Call it every few milliseconds. `ping` adds a round-trip probe.
    pub fn poll(&mut self, now: u64, ping: bool) -> Vec<(A, Vec<u8>)> {
        self.check_end(now);
        let since = now.saturating_sub(self.last_sent);
        if self.left || (!(self.dirty && since >= SEND_MIN_MS) && since < SEND_MAX_MS && self.last_sent != 0) {
            return Vec::new();
        }
        self.traffic(now, ping)
    }

    fn traffic(&mut self, now: u64, ping: bool) -> Vec<(A, Vec<u8>)> {
        self.dirty = false;
        self.last_sent = now.max(1);
        let mut out = Vec::new();
        let mut send = |g: &mut Guest<A>, ty: Type, body: &[u8]| {
            if let Some(d) = packet::seal(&g.key_out, ty, g.id, g.number, body) {
                g.number += 1;
                out.push((g.host.clone(), d));
            }
        };
        let cmds: Vec<Command> = self.out.iter().cloned().collect();
        let (body, _) = Input::encode(self.bundles.next().wrapping_sub(1), self.out.first(), &cmds, MAX_BODY);
        send(self, Type::Input, &body);
        let hashes: Vec<(u32, u64)> = self.hashes.iter().take(msg::MAX_HASHES).copied().collect();
        // the host is told where this machine is, to say how far behind it is
        if !hashes.is_empty() || self.said_tick != self.tick {
            self.said_tick = self.tick;
            let state = State { tick: self.tick, pause_rev: 0, paused: false, ack: 0, first: self.hashes.first(), hashes };
            send(self, Type::State, &state.encode());
        }
        if let Some(body) = self.talk.body() {
            send(self, Type::Chat, &body);
        }
        if ping {
            send(self, Type::Ping, &msg::encode_time(now));
        }
        out
    }
}
