//! Native check of the engine module's `Setup` reader and `Next` plan against `reference/core/engine_setup.json`.
//! Run: `cargo run --offline --release` here. Not part of the module's build.
#[path = "../../src/plan.rs"]
mod plan;
#[path = "../../src/scenario.rs"]
mod scenario;

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashMap;

struct Sim {
    mem: Vec<u8>,
    top: u32,
    dims: (u32, u32, u32),
}

impl plan::Env for Sim {
    fn alloc(&mut self, size: u32) -> u32 {
        let at = self.top;
        self.top += size.div_ceil(8) * 8 + 8;
        at
    }
    fn write(&mut self, offset: u32, bytes: &[u8]) {
        self.mem[offset as usize..offset as usize + bytes.len()].copy_from_slice(bytes);
    }
    fn map(&self) -> (u32, u32, u32) {
        self.dims
    }
}

fn word(mem: &[u8], at: u32) -> u32 {
    u32::from_le_bytes(mem[at as usize..at as usize + 4].try_into().unwrap())
}

fn cstr(mem: &[u8], at: u32) -> String {
    let end = mem[at as usize..].iter().position(|&b| b == 0).unwrap();
    String::from_utf8_lossy(&mem[at as usize..at as usize + end]).into_owned()
}

fn run_plan(state: &mut scenario::State, names: &[Vec<String>], entries: &[String], dims: (u32, u32, u32), cap: u32, seat_line: u32) -> Vec<String> {
    let mut sim = Sim { mem: vec![0; 1 << 20], top: 64, dims };
    let mut out = vec![0u32; cap as usize / 4];
    let mut lines = Vec::new();
    let mut seat_done = false;
    loop {
        let n = plan::next(state, &mut sim, &mut out, cap);
        if n == 0 {
            break;
        }
        let mut last = 0;
        for r in 0..n as usize {
            let w = &out[1 + 10 * r..11 + 10 * r];
            let (entry, slot, flags, w3) = (w[0] as usize, w[1] as usize, w[2], w[3]);
            let name = format!("{}.{}", entries[entry], names[entry][slot]);
            let count = w3 & 15;
            let mut args = Vec::new();
            for k in 0..count as usize {
                let kind = (w3 >> (4 + 2 * k)) & 3;
                let v = w[4 + k];
                args.push(if kind == 0 {
                    // the last int of an Init is a size
                    if name.ends_with(".Init") { "size".to_string() } else { v.to_string() }
                } else {
                    match name.as_str() {
                        "mission.LoadCampaign" | "mission.LoadMissionByName" => format!("block text \"{}\"", cstr(&sim.mem, v)),
                        "units.GetMovementLimits" | "map.BuildAllPassMaps" => "block limits".to_string(),
                        "wind_meteors.Apply" => {
                            assert_eq!(word(&sim.mem, v), 69);
                            "block event WIND_METEORS_RESET".to_string()
                        }
                        _ if name.ends_with(".RegionSize") => {
                            let (label, cnt) = match entries[entry].as_str() {
                                "pathfinding" => ("PathMapInfo", 4),
                                "economy" => ("EconMapInfo", 2),
                                "players" => ("PlayersMapInfo", 1),
                                _ => ("LosRadarMapInfo", 1),
                            };
                            let ws: Vec<String> = (0..cnt).map(|i| word(&sim.mem, v + 4 * i).to_string()).collect();
                            format!("block {label}{{{}}}", ws.join(","))
                        }
                        _ if k == 0 => format!("block {}", match entries[entry].as_str() {
                            "pathfinding" => "PathMapInfo",
                            "economy" => "EconMapInfo",
                            "players" => "PlayersMapInfo",
                            _ => "LosRadarMapInfo",
                        }),
                        _ => {
                            let tag = match entries[entry].as_str() {
                                "economy" => "Economy region",
                                "los_radar" => "LosRadar region",
                                "players" => "Players region",
                                _ => "AISearch region",
                            };
                            format!("block region \"{tag}\"")
                        }
                    }
                });
            }
            let mut line = format!("{name}({})", args.join(", "));
            last = match name.as_str() {
                "mission.LoadMissionByName" => {
                    line += " = 1";
                    1
                }
                "units.GetMovementLimits" => {
                    line += " = 15";
                    15
                }
                "engine.MoveClass" => {
                    let k = w[4];
                    let res = (k < 15) as u32;
                    line += &format!(" = {res}");
                    res
                }
                n if n.ends_with(".RegionSize") => 1000 + entry as u32,
                _ => 0,
            };
            if flags & 1 != 0 {
                line = format!("[open 1] {line}");
            }
            if flags & 2 != 0 {
                line += " [close 1]";
            }
            lines.push(line);
            if name == "mission.LoadMissionByName" && !seat_done {
                lines.push(format!("seat {seat_line}"));
                seat_done = true;
            }
            if name == "weapons.InitExplosions" {
                lines.push("start units".to_string());
            }
        }
        out[0] = last;
    }
    lines
}

fn main() {
    let kit: Value = serde_json::from_str(&std::fs::read_to_string("/data/wasm/modules.json").unwrap()).unwrap();
    let mods = kit["modules"].as_array().unwrap();
    let entries: Vec<String> = mods.iter().map(|m| m["name"].as_str().unwrap().to_string()).collect();
    let names: Vec<Vec<String>> = mods.iter().map(|m| m["exports"].as_array().unwrap().iter().map(|e| e.as_str().unwrap().to_string()).collect()).collect();
    let d: Value = serde_json::from_str(&std::fs::read_to_string("/data/reference/core/engine_setup.json").unwrap()).unwrap();
    let mut state: Box<scenario::State> = unsafe { Box::new(std::mem::zeroed()) };
    let mut dims: HashMap<String, (u32, u32, u32)> = HashMap::new();
    let (mut ok, mut bad) = (0, 0);
    // two passes: the plan-lists give the map dimensions the digests need
    for pass in 0..2 {
        for v in d["vectors"].as_array().unwrap() {
            let name = v["name"].as_str().unwrap();
            let calls = v["calls"].as_array().unwrap();
            let results = v["results"].as_array().unwrap();
            for (call, res) in calls.iter().zip(results) {
                let c = call.as_array().unwrap();
                let kind = c[0].as_str().unwrap();
                if !matches!(kind, "parse" | "plan" | "plan-list") {
                    continue;
                }
                let path = c[1].as_str().unwrap();
                let file = match path.strip_prefix("engine_setup/stored/") {
                    Some(n) => format!("/data/reference/scenarios/{n}"),
                    None => format!("/data/reference/core/{path}"),
                };
                let text = std::fs::read(&file).unwrap();
                let seat: i32 = if kind == "parse" { -1 } else { c.get(2).map_or(-1, |s| s.as_str().unwrap().parse().unwrap()) };
                let r = scenario::read(&text, seat, &mut state);
                let want = &res[1];
                let mut verdict = Ok(());
                if kind == "parse" {
                    if pass == 1 {
                        continue;
                    }
                    let got = match r {
                        Ok(()) => {
                            if state.sets_up_match() {
                                format!("{{\"status\":0,\"local\":{}}}", state.seat)
                            } else {
                                "{\"status\":0}".to_string()
                            }
                        }
                        Err(l) => format!("{{\"status\":2,\"line\":{l}}}"),
                    };
                    let want_s = serde_json::to_string(&want).unwrap().replace(": ", ":").replace(", ", ",");
                    let norm: Value = serde_json::from_str(&got).unwrap();
                    if &norm != want {
                        verdict = Err(format!("{got} vs {want_s}"));
                    }
                } else {
                    if r.is_err() {
                        verdict = Err(format!("refused {r:?}"));
                    } else {
                        let lines0 = want["lines"].as_array();
                        let key = state.map[..state.map_len as usize].to_vec();
                        let key = format!("{}|{}", state.game_type, String::from_utf8_lossy(&key));
                        if let Some(l) = lines0 {
                            if pass == 0 {
                                let l: Vec<&str> = l.iter().map(|x| x.as_str().unwrap()).collect();
                                if let Some(p) = l.iter().find(|s| s.starts_with("pathfinding.RegionSize")) {
                                    let inner = p.split('{').nth(1).unwrap().trim_end_matches("})");
                                    let n: Vec<u32> = inner.split(',').map(|x| x.parse().unwrap()).collect();
                                    dims.insert(key.clone(), (n[0], n[1], n[2]));
                                }
                            }
                        }
                        let dm = dims.get(&key).copied();
                        let seat_line = if seat >= 0 { seat as u32 } else { state.seat };
                        let sets = state.sets_up_match();
                        if pass == 0 && lines0.is_none() || pass == 1 && lines0.is_some() {
                            continue;
                        }
                        for cap in [484u32, 44, 100, 327680] {
                            let mut st2: Box<scenario::State> = unsafe { Box::new(std::mem::zeroed()) };
                            scenario::read(&text, seat, &mut st2).unwrap();
                            let lines = if sets { run_plan(&mut st2, &names, &entries, dm.unwrap_or((1, 1, 1)), cap, seat_line) } else { run_plan(&mut st2, &names, &entries, (0, 0, 0), cap, 0) };
                            let got_calls = lines.len();
                            let res = if let Some(l) = lines0 {
                                if l.iter().map(|x| x.as_str().unwrap()).collect::<Vec<_>>() == lines.iter().map(|s| s.as_str()).collect::<Vec<_>>() { Ok(()) } else {
                                    let i = lines.iter().zip(l).position(|(a, b)| a != b.as_str().unwrap());
                                    Err(format!("cap {cap}: first diff {:?}: got {:?} want {:?}", i, i.map(|i| &lines[i]), i.map(|i| &l[i])))
                                }
                            } else {
                                let mut h = Sha256::new();
                                for line in &lines {
                                    h.update(line.as_bytes());
                                    h.update(b"\n");
                                }
                                let hex: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
                                if hex == want["digest"].as_str().unwrap() && got_calls as u64 == want["calls"].as_u64().unwrap() { Ok(()) } else { Err(format!("cap {cap}: digest {hex} calls {got_calls} vs {want}")) }
                            };
                            if res.is_err() {
                                verdict = res;
                                break;
                            }
                        }
                    }
                }
                match verdict {
                    Ok(()) => ok += 1,
                    Err(e) => {
                        bad += 1;
                        println!("FAIL {name} {kind} {path}: {e}");
                    }
                }
            }
        }
    }
    println!("ok {ok} bad {bad}");
}
