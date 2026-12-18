//! A probe: at each call of a module the scalar reads and writes of the kit's stored recording of the same scenario (`tools/gen_refcalls.py`,
//! `refcalls.txt`) are compared with the core's own state. Active only in a probe build (`run::PROBE_BUILD`), for the scenarios the table holds.
use super::host::Host;
use super::layout_gen as L;
use super::routes::Module;
use std::cell::RefCell;
use std::collections::HashMap;

#[cfg(feature = "probe")]
const TABLE: &str = include_str!("refcalls.txt");
#[cfg(not(feature = "probe"))]
const TABLE: &str = "";

struct Item {
    kind: u8,
    off: u32,
    size: u8,
    val: u32,
    path: String,
}

struct RCall {
    tick: u32,
    slot: String,
    res: Option<u32>,
    r: Vec<Item>,
    w: Vec<Item>,
}

#[derive(Default)]
struct State {
    calls: HashMap<String, Vec<RCall>>,
    ptr: HashMap<String, usize>,
    window: HashMap<String, (u32, u32)>,
    out: Vec<String>,
    groups: Vec<(String, u32, String)>,
    all: Vec<String>,
    seq_noted: HashMap<String, u32>,
    checked: u32,
    bad: u32,
}

thread_local! {
    static ST: RefCell<Option<State>> = RefCell::new(None);
}

pub fn init(stem: &str) {
    let mut st = State::default();
    let mut on = false;
    let mut cur: Option<(String, RCall)> = None;
    let mut flush = |st: &mut State, cur: &mut Option<(String, RCall)>| {
        if let Some((m, c)) = cur.take() {
            let w = st.window.entry(m.clone()).or_insert((u32::MAX, 0));
            w.0 = w.0.min(c.tick);
            w.1 = w.1.max(c.tick);
            st.calls.entry(m).or_default().push(c);
        }
    };
    for line in TABLE.lines() {
        if let Some(n) = line.strip_prefix("@ ") {
            flush(&mut st, &mut cur);
            on = n == stem;
            continue;
        }
        if !on {
            continue;
        }
        if let Some(rest) = line.strip_prefix("C ") {
            flush(&mut st, &mut cur);
            let mut it = rest.splitn(4, ' ');
            let m = it.next().unwrap_or("").to_string();
            let tick = it.next().and_then(|t| t.parse().ok()).unwrap_or(0);
            let slot = it.next().unwrap_or("").to_string();
            let res = it.next().and_then(|t| t.trim().parse().ok());
            cur = Some((m, RCall { tick, slot, res, r: vec![], w: vec![] }));
        } else if let Some((_, c)) = cur.as_mut() {
            let mut it = line.splitn(7, ' ');
            let k = it.next().unwrap_or("");
            let kind = it.next().unwrap_or("G").as_bytes()[0];
            let off: u32 = it.next().and_then(|t| t.parse().ok()).unwrap_or(0);
            let size: u8 = it.next().and_then(|t| t.parse().ok()).unwrap_or(4);
            let val: u32 = it.next().and_then(|t| t.parse().ok()).unwrap_or(0);
            let path = it.next().unwrap_or("").to_string();
            let item = Item { kind, off, size, val, path };
            if k == "r" {
                c.r.push(item);
            } else {
                c.w.push(item);
            }
        }
    }
    flush(&mut st, &mut cur);
    if st.calls.is_empty() {
        return;
    }
    ST.with(|s| *s.borrow_mut() = Some(st));
}

fn read(h: &Host, it: &Item) -> u32 {
    let base = match it.kind {
        b'G' => h.game,
        b'S' => h.sim,
        b'U' => h.blk(h.g32(L::Game::units)),
        b'D' => h.blk(h.g32(L::Game::defs)),
        _ => 0,
    };
    if it.kind == b'R' {
        return match it.off {
            0 => h.rng.main,
            1 => h.rng.load,
            _ => h.rng.seed,
        };
    }
    let a = base + it.off;
    match it.size {
        1 => h.mem.r8(a) as u32,
        2 => h.mem.r16(a) as u32,
        _ => h.mem.r32(a),
    }
}

fn note(st: &mut State, s: String) {
    if st.out.len() < 7 {
        st.out.push(s);
    }
}

fn check(st: &mut State, h: &Host, m: &str, tick: u32, slot: &str, items: &[Item], what: &str) {
    for it in items {
        let mine = read(h, it);
        st.checked += 1;
        if mine != it.val {
            st.bad += 1;
            let mut pat = String::new();
            let mut skip = false;
            for ch in it.path.chars() {
                if ch == '#' {
                    pat.push_str("#N");
                    skip = true;
                } else if skip && ch.is_ascii_digit() {
                } else {
                    skip = false;
                    pat.push(ch);
                }
            }
            if st.all.len() < 14 {
                st.all.push(format!("{}:{} {:x}/{:x}", tick, it.path.replace("Unit#", "U").replace("Player#", "P").replace("position", "pos"), mine, it.val));
            }
            let ex = format!("{m}@{tick} {} {:x}/{:x}", it.path, mine, it.val);
            match st.groups.iter_mut().find(|g| g.0 == pat) {
                Some(g) => g.1 += 1,
                None => st.groups.push((pat, 1, ex)),
            }
        }
    }
}

thread_local! {
    /// Probe: per tick, the position of each call other than `RunOrders` and `RunSecondaryOrders` among the calls of one module, and the number of its calls.
    static ORD_SEQ: RefCell<(u32, u32, String)> = RefCell::new((0, 0, String::new()));
}

/// The module and the ticks a scenario's call sequence is noted for.
fn seq_target(stem: &str) -> Option<(Module, u32, u32)> {
    match stem {
        "mission-build-unit" => Some((Module::Orders, 75, 75)),
        "mission-passes-z" => Some((Module::Orders, 30, 31)),
        "mission-kill-of-type" => Some((Module::Orders, 128, 129)),
        "console-iwin" => Some((Module::Players, 29, 30)),
        _ => None,
    }
}

thread_local! {
    static APPLY_KIND: std::cell::Cell<u32> = std::cell::Cell::new(0);
}

pub fn apply_kind(h: &Host, ev: &[u8]) {
    let w = |i: usize| if ev.len() >= i + 4 { u32::from_le_bytes([ev[i], ev[i + 1], ev[i + 2], ev[i + 3]]) } else { 0 };
    let units = h.g32(L::Game::units);
    let slot = |off: u32| if off == 0 { 0 } else { off.wrapping_sub(units) / 280 };
    let k = w(0);
    // the unit slot and, for STATUS_FLAGS, the order's offset and flags
    let code = if k == 292 { (slot(w(4)) << 8) | (w(12) & 0xff) } else { slot(w(4)) };
    APPLY_KIND.with(|a| a.set((k << 16) | (code & 0xffff)));
}

fn ord_seq(h: &Host, m: Module, slot: &str) {
    let stem = super::run::PROBE_STEM.with(|p| p.borrow().clone());
    let Some((tm, lo, hi)) = seq_target(&stem) else { return };
    if m != tm || h.tick < lo || h.tick > hi {
        return;
    }
    ORD_SEQ.with(|s| {
        let mut s = s.borrow_mut();
        if s.0 != h.tick {
            if s.0 != 0 {
                let n = s.1;
                s.2.push_str(&format!("/{n} "));
            }
            s.0 = h.tick;
            s.1 = 0;
            s.2.push_str(&format!("t{}:", h.tick));
        }
        if slot != "RunOrders" && slot != "RunSecondaryOrders" {
            let n = s.1;
            let short: String = slot.chars().take(9).collect();
            let k = if slot == "Apply" { { let v = APPLY_KIND.with(|a| a.get()); format!("k{}u{}", v >> 16, v & 0xffff) } } else { String::new() };
            s.2.push_str(&format!("{n}{short}{k},"));
        }
        s.1 += 1;
    });
}

thread_local! {
    static PUBS: RefCell<Vec<String>> = RefCell::new(Vec::new());
}

/// Probe: an effect published in the ticks a scenario's call sequence is noted for.
pub fn pub_note(h: &Host, publisher: Module, kind: u32, ev: &[u8]) {
    if kind != 336 {
        return;
    }
    let stem = super::run::PROBE_STEM.with(|p| p.borrow().clone());
    let Some((_, lo, hi)) = seq_target(&stem) else { return };
    if h.tick < lo || h.tick > hi || stem == "console-iwin" {
        return;
    }
    PUBS.with(|p| {
        let mut p = p.borrow_mut();
        if p.len() < 40 {
            let w = |i: usize| if ev.len() >= i + 4 { u32::from_le_bytes([ev[i], ev[i + 1], ev[i + 2], ev[i + 3]]) } else { 0 };
            let units = h.g32(L::Game::units);
            let _ = publisher;
            p.push(format!("{}:u{}f{}", h.tick, w(4).wrapping_sub(units) / 280, w(12)));
        }
    });
}

pub fn ord_report() -> String {
    let pubs = PUBS.with(|p| p.borrow().join(","));
    let _ = &pubs;
    ORD_SEQ.with(|s| {
        let s = s.borrow();
        format!("SEQ {}/{} PUB {}", s.2, s.1, pubs)
    })
}

/// Called before a module slot runs: returns the index of the recorded call it matches.
pub fn entry(h: &Host, m: Module, slot: &str) -> Option<usize> {
    ord_seq(h, m, slot);
    ST.with(|s| {
        let mut b = s.borrow_mut();
        let st = b.as_mut()?;
        let mn = m.name();
        let list = st.calls.get(mn)?;
        let (lo, hi) = *st.window.get(mn)?;
        let t = h.tick;
        if t < lo || t > hi {
            return None;
        }
        // only the slots the recording holds
        if !list.iter().any(|c| c.slot == slot) {
            return None;
        }
        let p = *st.ptr.get(mn).unwrap_or(&0);
        if p >= list.len() {
            return None;
        }
        let list_ptr: *const Vec<RCall> = list;
        // SAFETY: the vector is not modified after `init`.
        let list = unsafe { &*list_ptr };
        let mut q = p;
        while q < list.len() && !(list[q].tick == t && list[q].slot == slot) {
            q += 1;
        }
        if q == list.len() {
            let n = st.seq_noted.entry(mn.to_string()).or_default();
            *n += 1;
            if *n <= 1 {
                let exp = &list[p];
                note(st, format!("{mn}@{t} extra {slot}, want {}@{}", exp.slot, exp.tick));
            }
            return None;
        }
        if q > p {
            let n = st.seq_noted.entry(mn.to_string()).or_default();
            *n += 1;
            if *n <= 1 {
                note(st, format!("{mn}@{t} skipped {} recorded before {slot}, first {}@{}", q - p, list[p].slot, list[p].tick));
            }
        }
        st.ptr.insert(mn.to_string(), q + 1);
        let rc = &list[q];
        check(st, h, mn, t, slot, &rc.r, "r");
        Some(q)
    })
}

/// Called after the slot returned.
pub fn exit(h: &Host, m: Module, slot: &str, idx: Option<usize>, res: Option<u32>) {
    let Some(q) = idx else { return };
    ST.with(|s| {
        let mut b = s.borrow_mut();
        let Some(st) = b.as_mut() else { return };
        let mn = m.name();
        let list_ptr: *const Vec<RCall> = match st.calls.get(mn) {
            Some(l) => l,
            None => return,
        };
        let list = unsafe { &*list_ptr };
        let rc = &list[q];
        check(st, h, mn, rc.tick, slot, &rc.w, "w");
        if let (Some(a), Some(b)) = (rc.res, res) {
            if a != b {
                st.bad += 1;
                note(st, format!("{mn}@{} {slot} result {:x}/{:x}", rc.tick, b, a));
            }
        }
    });
}

pub fn report() -> String {
    ST.with(|s| match s.borrow().as_ref() {
        Some(st) => {
            let g: Vec<String> = st.groups.iter().take(2).map(|(p, n, ex)| format!("{p}x{n} {ex}")).collect();
            format!("RC {}/{} {} ## {} ## {}", st.bad, st.checked, g.join(" ; "), st.all.join(" "), st.out.join(" ; "))
        }
        None => String::new(),
    })
}
