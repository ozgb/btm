//! The `map_setup` group (`docs/core-gate.md`, "map_setup"; `specs/engine-core.md`, section 4.10): a made match, and the map module's
//! `AllocateBuckets` and `FreeBuckets` run on it, each call reported with the allocations the slot made and the bucket grid it left.
use crate::play::layout_gen as L;
use crate::play::host::AllocEvent;
use crate::play::machine::*;
use crate::play::routes::Module;
use crate::Call;

/// Lowercase hexadecimal only, as the group's heights are written.
fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)) {
        return None;
    }
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()).collect()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn fnv1a64(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, x| (h ^ *x as u64).wrapping_mul(0x100_0000_01b3))
}

/// A new match with no buckets: the map of `grid`'s arguments.
fn grid(call: &Call) -> Result<Machine, String> {
    if call.args.len() > 6 {
        return Err("grid: too many arguments".to_string());
    }
    let n = |i: usize| -> Result<i64, String> { call.args.get(i).and_then(|s| s.trim().parse().ok()).ok_or_else(|| format!("grid: bad argument {i}")) };
    let (w, h, base_x, base_y, sea) = (n(0)?, n(1)?, n(2)?, n(3)?, n(4)?);
    let base = i32::MIN as i64..=i32::MAX as i64;
    if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) || !(0..=255).contains(&sea) || !base.contains(&base_x) || !base.contains(&base_y) {
        return Err("grid: argument out of range".to_string());
    }
    let count = (w * h) as usize;
    let heights = match call.args.get(5).map(|s| s.as_str()) {
        None | Some("-") => vec![0u8; count],
        Some(s) => unhex(s).filter(|v| v.len() == count).ok_or("grid: heights do not fit the cells")?,
    };
    let mut m = Machine::new_with(false)?;
    m.init_state_sized(0);
    let c = &mut m.store;
    if let Some(e) = host(c).fatal.clone() {
        return Err(format!("grid: {e}"));
    }
    host(c).test_mode = true;
    let cells = sim_alloc(c, count as u32 * L::Cell::SIZE)?;
    let hh = host(c);
    // the start block's own version fields are not part of this block: every other field is 0
    hh.gw8(L::Game::version, 0);
    hh.gw8(L::Game::versionMinor, 0);
    hh.gw32(L::Game::cells, hh.off(cells));
    hh.gw32(L::Game::width, w as u32);
    hh.gw32(L::Game::height, h as u32);
    hh.gw32(L::Game::baseX, base_x as i32 as u32);
    hh.gw32(L::Game::baseY, base_y as i32 as u32);
    hh.gw8(L::Game::seaLevel, sea as u8);
    for (i, v) in heights.iter().enumerate() {
        hh.mem.w8(cells + i as u32 * L::Cell::SIZE + L::Cell::high, *v);
    }
    Ok(m)
}

/// Runs one slot and reports it.
fn slot(m: &mut Machine, sizes: &mut Vec<(u32, u32)>, name: &str, hash: bool) -> Result<String, String> {
    let c = &mut m.store;
    host(c).alloc_log = Some(Vec::new());
    let r = call_void(c, Module::Map, name, &[]);
    let log = host(c).alloc_log.take().unwrap_or_default();
    r.map_err(|e| host(c).fatal.clone().unwrap_or_else(|| e.to_string()))?;
    // a free names the size its allocation had
    let mut allocs = Vec::new();
    for ev in log {
        if let AllocEvent::Free { addr } = ev {
            // the module frees the address `SimAlloc` answered; the offset form is not tried, it could name another allocation
            let at = sizes.iter().rposition(|(a, _)| *a == addr).ok_or_else(|| format!("free of {addr:#x}, which is no live allocation"))?;
            let sz = sizes.remove(at).1;
            allocs.push(format!("[\"free\", {sz}]"));
        } else if let AllocEvent::Alloc { size, addr } = ev {
            sizes.push((addr, size));
            allocs.push(format!("[\"alloc\", {size}]"));
        }
    }
    let h = host(c);
    let at = h.game + L::Game::cells_1429f;
    let (width, height, count) = (h.mem.r32(at + 4), h.mem.r32(at + 8), h.mem.r32(at + 12));
    let (wf, hf) = (h.mem.r32(at + 16) as i32, h.mem.r32(at + 20) as i32);
    let ob = h.blk(h.g32(L::Game::overflowBucket));
    let overflow = if ob == 0 { "null".to_string() } else { format!("\"{}\"", hex(&h.mem.read(ob, 10))) };
    let cells = h.blk(h.mem.r32(at));
    let buckets = if cells == 0 || count == 0 {
        "null".to_string()
    } else {
        if !h.mem.ok(cells, count as usize * 10) {
            return Err("the bucket grid lies outside the block".to_string());
        }
        let b = h.mem.read(cells, count as usize * 10);
        if hash { format!("\"fnv1a64:{:016x}\"", fnv1a64(&b)) } else { format!("\"{}\"", hex(&b)) }
    };
    Ok(format!(
        "{{\"allocs\": [{}], \"width\": {width}, \"height\": {height}, \"count\": {count}, \"widthFixed\": {wf}, \"heightFixed\": {hf}, \"overflow\": {overflow}, \"buckets\": {buckets}}}",
        allocs.join(", ")
    ))
}

fn run_calls(calls: &[Call]) -> Vec<String> {
    let mut out = Vec::new();
    let mut machine: Option<Machine> = None;
    // the live allocations of the module's, by address and size, across the slots of one match
    let mut sizes: Vec<(u32, u32)> = Vec::new();
    for call in calls {
        if call.name == "grid" {
            // the last match's memory goes before the next one's is made
            machine = None;
            sizes.clear();
        }
        let value = match call.name.as_str() {
            "grid" => match grid(call) {
                Ok(m) => {
                    machine = Some(m);
                    "null".to_string()
                }
                Err(e) => {
                    eprintln!("map_setup: {e}");
                    break;
                }
            },
            name @ ("allocate" | "free") => {
                let hash = match (name, call.args.as_slice()) {
                    (_, []) => false,
                    ("allocate", [a]) if a == "hash" => true,
                    _ => {
                        eprintln!("map_setup: {name}: bad argument");
                        break;
                    }
                };
                let Some(m) = machine.as_mut() else {
                    eprintln!("map_setup: {name} before grid");
                    break;
                };
                let slot_name = if name == "allocate" { "AllocateBuckets" } else { "FreeBuckets" };
                match slot(m, &mut sizes, slot_name, hash) {
                    Ok(v) => v,
                    Err(e) => {
                        eprintln!("map_setup: {name}: {e}");
                        break;
                    }
                }
            }
            other => {
                eprintln!("map_setup: unknown call {other}");
                break;
            }
        };
        out.push(format!("{}\t{}", call.name, value));
    }
    out
}

/// The group: its lines, one for each call it answered.
pub fn run(calls: &[Call]) -> Vec<String> {
    let calls = calls.to_vec();
    let child = std::thread::Builder::new().name("map_setup".to_string()).stack_size(1 << 30).spawn(move || run_calls(&calls));
    match child {
        Ok(h) => h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)),
        Err(e) => {
            eprintln!("map_setup: no thread: {e}");
            std::process::exit(1)
        }
    }
}
