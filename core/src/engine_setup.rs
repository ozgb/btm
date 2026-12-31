//! The `engine_setup` group (`docs/core-gate.md`, "engine_setup"; `specs/engine-core.md`, section 4.1 and 4.7): `parse`, `plan` and `plan-list`
//! run the engine module's `Setup` and `Next` as a match's setup does, and `fscan` and `ftol` are the runtime's number routines.
use crate::play::host::*;
use crate::play::layout_gen as L;
use crate::play::machine::*;
use crate::play::routes::Module;
use crate::play::{plan, scenario, setup};
use crate::wasm::AsContextMut;
use crate::Call;
use std::path::Path;

/// The game directory of the plan calls: `--game DIR`, else `/game` where the gate mounts it.
pub struct Opts {
    pub game: Option<String>,
}

fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    (0..b.len() / 2).map(|i| u8::from_str_radix(std::str::from_utf8(&b[2 * i..2 * i + 2]).unwrap_or("0"), 16).unwrap_or(0)).collect()
}

/// The `%f` conversion of `sscanf` on a text (`specs/engine-core.md`, section 4.7): the count and the stored pattern.
fn fscan(text: &[u8]) -> String {
    let at = |i: usize| text.get(i).copied();
    let mut i = 0;
    while at(i).is_some_and(|b| (9..=13).contains(&b) || b == b' ') {
        i += 1;
    }
    if i >= text.len() {
        return "{\"n\": -1}".to_string();
    }
    let start = i;
    if matches!(at(i), Some(b'+' | b'-')) {
        i += 1;
    }
    let mut digits = 0;
    while at(i).is_some_and(|b| b.is_ascii_digit()) {
        i += 1;
        digits += 1;
    }
    if at(i) == Some(b'.') {
        i += 1;
        while at(i).is_some_and(|b| b.is_ascii_digit()) {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return if i >= text.len() { "{\"n\": -1}".to_string() } else { "{\"n\": 0}".to_string() };
    }
    let bits = crate::runtime::float_bits(&text[start..]);
    format!("{{\"n\": 1, \"bits\": \"{bits:08x}\"}}")
}

/// SHA-256 of a byte string.
fn sha256(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3,
        0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
        0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
        0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

/// A machine with every module but the presentation, and a block.
fn machine() -> Result<Machine, String> {
    let mut m = Machine::new_with(false)?;
    m.init_state_sized(0);
    host(&mut m.store).test_mode = true;
    Ok(m)
}

/// `parse`: `Setup` of the file with the seat -1 (`status`, the line, and `local` for a file that has a plan).
fn parse(m: &mut Machine, text: &[u8]) -> Result<String, String> {
    m.init_state_sized(0);
    let c = &mut m.store;
    host(c).test_mode = true;
    let (status, line) = plan::setup_raw(c, text, -1)?;
    if status != 0 {
        return Ok(format!("{{\"status\": {status}, \"line\": {line}}}"));
    }
    if plan::has_plan(c)? {
        let local = host(c).g8(L::Game::localPlayer);
        Ok(format!("{{\"status\": 0, \"local\": {local}}}"))
    } else {
        Ok("{\"status\": 0}".to_string())
    }
}

/// `plan` and `plan-list`: the lines of the plan of a match the file sets up, made as a run of the match makes them, against the game data.
fn plan_lines(file: &str, seat: i32, game: &Option<String>) -> Result<Vec<String>, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("cannot read {file}: {e}"))?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let sc = scenario::parse(file, &text)?;
    // a file with `frontend 1` or a `load` line has no plan: its match comes from the menus or the saved game
    if sc.frontend || sc.has_load {
        return Ok(Vec::new());
    }
    let game = game.clone().ok_or("the plan needs the game directory (--game DIR or /game)")?;
    let mut m = Machine::new_with(false)?;
    m.init_state_sized(sc.block_bytes);
    let store = &mut m.store;
    {
        let mut files = files::vfs::GameFiles::new(&game);
        files.mount();
        host(store).files = Some(files);
        host(store).seed_stream(0, sc.crt_seed);
        host(store).test_mode = true;
        host(store).gw16(L::Game::uiOptionFlags, 0x000c);
    }
    let sides = setup::load_sides(store);
    setup::alloc_records(store)?;
    call_void(store, Module::Orders, "RegisterAllOrderTypes", &[]).map_err(|e| host(store).fatal.clone().unwrap_or_else(|| e.to_string()))?;
    end_process_load(store);
    host(store).plan.lines = Some(Vec::new());
    host(store).plan_seat = seat;
    let mut st = setup::setup_match(store, &sc, sides)?;
    crate::play::run::setup_game_record(store, &sc, &mut st)?;
    let mut digest = crate::play::events_digest::Digest::new();
    crate::play::load::load_match(store, &sc, &st, &mut digest)?;
    Ok(host(store).plan.lines.take().unwrap_or_default())
}

fn run_calls(calls: &[Call], opts: &Opts) -> Vec<String> {
    let mut out = Vec::new();
    let mut machine_for_parse: Option<Machine> = None;
    for call in calls {
        let value = match call.name.as_str() {
            "fscan" => fscan(&unhex(call.args.first().map(|s| s.as_str()).unwrap_or(""))),
            "ftol" => {
                let b = unhex(call.args.first().map(|s| s.as_str()).unwrap_or(""));
                let mut w = [0u8; 8];
                for (i, x) in b.iter().take(8).enumerate() {
                    w[i] = *x;
                }
                format!("{}", crate::runtime::ftol_bits(u64::from_le_bytes(w)))
            }
            "parse" => {
                let file = call.args.first().cloned().unwrap_or_default();
                let text = std::fs::read(Path::new(&file)).unwrap_or_default();
                if machine_for_parse.is_none() {
                    match machine() {
                        Ok(m) => machine_for_parse = Some(m),
                        Err(e) => {
                            eprintln!("engine_setup: {e}");
                            break;
                        }
                    }
                }
                match parse(machine_for_parse.as_mut().unwrap(), &text) {
                    Ok(v) => v,
                    Err(e) => {
                        eprintln!("engine_setup: parse {file}: {e}");
                        break;
                    }
                }
            }
            "plan" | "plan-list" => {
                let file = call.args.first().cloned().unwrap_or_default();
                let seat = call.args.get(1).and_then(|s| s.trim().parse::<i32>().ok()).unwrap_or(-1);
                match plan_lines(&file, seat, &opts.game) {
                    Ok(lines) => {
                        if call.name == "plan" {
                            let mut all = String::new();
                            for l in &lines {
                                all.push_str(l);
                                all.push('\n');
                            }
                            format!("{{\"calls\": {}, \"digest\": \"{}\"}}", lines.len(), sha256(all.as_bytes()))
                        } else {
                            let items: Vec<String> = lines.iter().map(|l| json_str(l)).collect();
                            format!("{{\"calls\": {}, \"lines\": [{}]}}", lines.len(), items.join(", "))
                        }
                    }
                    Err(e) => {
                        eprintln!("engine_setup: {} {file}: {e}", call.name);
                        break;
                    }
                }
            }
            other => {
                eprintln!("engine_setup: unknown call {other}");
                break;
            }
        };
        let mut line = call.name.clone();
        line.push('\t');
        line.push_str(&value);
        out.push(line);
    }
    let _ = hex;
    out
}

/// The group: its lines, one for each call it answered.
pub fn run(calls: &[Call], opts: &Opts) -> Vec<String> {
    let calls = calls.to_vec_owned();
    let opts = Opts { game: opts.game.clone() };
    let child = std::thread::Builder::new().name("engine_setup".to_string()).stack_size(1 << 30).spawn(move || run_calls(&calls, &opts));
    match child {
        Ok(h) => h.join().unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

trait ToVecOwned {
    fn to_vec_owned(&self) -> Vec<Call>;
}

impl ToVecOwned for [Call] {
    fn to_vec_owned(&self) -> Vec<Call> {
        self.iter().map(|c| Call { name: c.name.clone(), args: c.args.clone() }).collect()
    }
}

#[allow(dead_code)]
fn _keep<C: AsContextMut<Data = Host>>(_: &mut C) {}
