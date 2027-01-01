#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod bigalloc;
mod commands;
mod console;
mod engine;
mod engine_setup;
mod map_setup;
mod events;
mod hash;
mod host;
mod linkcheck;
mod loader;
#[cfg(feature = "mods")]
#[allow(dead_code)]
mod mods;
mod nan;
mod play;
mod rand;
mod runtime;
mod statehash;
mod wasm;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[global_allocator]
static ALLOC: bigalloc::BigAlloc = bigalloc::BigAlloc;

use std::fs;
use std::io::Write;

/// One call of a vector: the name and its tab separated arguments.
#[derive(Clone)]
pub struct Call {
    pub name: String,
    pub args: Vec<String>,
}

fn parse_calls(text: &str) -> Vec<Call> {
    text.lines()
        .filter(|l| !l.is_empty())
        .map(|l| {
            let mut it = l.split('\t');
            let name = it.next().unwrap_or("").to_string();
            Call { name, args: it.map(|s| s.to_string()).collect() }
        })
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|s| s.as_str()) == Some("play") {
        std::process::exit(play::run(&args[2..]));
    }
    if args.get(1).map(|s| s.as_str()) == Some("prestest") { std::process::exit(play::present::prestest(&args[2..])) }
    if args.get(1).map(|s| s.as_str()) == Some("engine_setup") {
        // `core engine_setup [--game DIR] CALLS OUT`: the plan calls need the game data, which the gate mounts at /game
        let mut rest: Vec<&String> = args[2..].iter().collect();
        let mut game = None;
        if rest.first().map(|s| s.as_str()) == Some("--game") && rest.len() >= 4 {
            game = Some(rest[1].clone());
            rest.drain(..2);
        }
        if rest.len() < 2 {
            eprintln!("usage: core engine_setup [--game DIR] CALLS OUT");
            std::process::exit(2);
        }
        if game.is_none() && std::path::Path::new("/game").is_dir() {
            game = Some("/game".to_string());
        }
        let calls = match fs::read(rest[0]) {
            Ok(b) => parse_calls(&String::from_utf8_lossy(&b)),
            Err(e) => {
                eprintln!("cannot read {}: {e}", rest[0]);
                std::process::exit(2);
            }
        };
        let lines = engine_setup::run(&calls, &engine_setup::Opts { game });
        // a call that failed ends the output early: the run is not a success
        let complete = lines.len() == calls.len();
        let mut out = Vec::new();
        for l in lines {
            out.extend_from_slice(l.as_bytes());
            out.push(b'\n');
        }
        if let Err(e) = fs::File::create(rest[1]).and_then(|mut f| f.write_all(&out)) {
            eprintln!("cannot write {}: {e}", rest[1]);
            std::process::exit(1);
        }
        if !complete {
            std::process::exit(1);
        }
        return;
    }
    if args.len() < 4 {
        eprintln!("usage: core GROUP CALLS OUT");
        std::process::exit(2);
    }
    let group = &args[1];
    let calls_text = match fs::read(&args[2]) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) => {
            eprintln!("cannot read {}: {e}", args[2]);
            std::process::exit(2);
        }
    };
    let calls = parse_calls(&calls_text);
    if !matches!(group.as_str(), "rand" | "events" | "commands" | "console" | "runtime" | "hash" | "loader" | "fuel" | "host" | "map_setup") {
        eprintln!("unknown group {group}");
        std::process::exit(2);
    }
    let run_group = |calls: &[Call]| -> Option<Vec<String>> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match group.as_str() {
            "rand" => rand::run(calls),
            "events" => events::run(calls),
            "commands" => commands::run(calls),
            "console" => console::run(calls),
            "runtime" => runtime::run(calls),
            "hash" => hash::run(calls),
            "host" => host::run(calls),
            "map_setup" => map_setup::run(calls),
            _ => loader::run(calls),
        }))
        .ok()
    };
    // a panic loses no output: the lines of the longest prefix of the calls that runs are written
    let lines: Vec<String> = match run_group(&calls) {
        Some(l) => l,
        None => {
            let (mut lo, mut hi) = (0, calls.len());
            while lo + 1 < hi {
                let mid = (lo + hi) / 2;
                if run_group(&calls[..mid]).is_some() {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            run_group(&calls[..lo]).unwrap_or_default()
        }
    };
    let mut out = Vec::new();
    for l in lines {
        out.extend_from_slice(l.as_bytes());
        out.push(b'\n');
    }
    fs::File::create(&args[3]).and_then(|mut f| f.write_all(&out)).expect("write OUT");
}
