mod formats;
mod items;
mod model;
mod raster;
mod tables;
mod util;
mod vfs;

use std::collections::HashMap;
use std::io::Write;
use std::rc::Rc;

use raster::Renderer;

struct Run {
    r: Renderer,
    pos: usize,
    /// ticks whose first frame has been drawn: tick -> (palette sha, pixels sha)
    done: HashMap<i32, (String, String)>,
    last_tick: i32,
}

fn make_renderer(game: &str) -> Option<Renderer> {
    let mut vfs = vfs::Vfs::mount(std::path::Path::new(game));
    let pal = if let Ok(p) = std::env::var("RASTER_PAL") {
        let d = std::fs::read(p).ok()?;
        d[16..1040].to_vec()
    } else {
        vfs.read("palettes/PALETTE.PAL")?
    };
    if pal.len() < 1024 {
        return None;
    }
    let tab = tables::Tables::new(pal[..1024].to_vec());
    Some(Renderer::new(vfs, tab))
}

/// Draw the lines from `run.pos` through the end of the first frame of `tick`.
/// Returns false when the list ends first.
fn advance(run: &mut Run, lines: &[&str], tick: i32) -> bool {
    let mut in_target = false;
    let mut i = run.pos;
    let mut frame_tick = 0;
    while i < lines.len() {
        let line = lines[i];
        i += 1;
        let tk: Vec<&str> = line.split(' ').collect();
        match tk[0] {
            "frame" => {
                let t = raster::pnum(tk.get(2).copied().unwrap_or("0"));
                let steps = raster::pnum(tk.get(3).copied().unwrap_or("0"));
                frame_tick = t;
                run.r.clock += steps.max(0) as u64;
                run.r.tick = t;
                in_target = t == tick && !run.done.contains_key(&t);
            }
            "picture" => {
                if tk.len() >= 6 {
                    let w_h = picture_dims(tk[1]);
                    let pix = util::unhex(tk[5].as_bytes());
                    let (w, h) = w_h.unwrap_or((0, 0));
                    let p = formats::Picture {
                        w,
                        h,
                        xo: raster::pnum(tk[2]),
                        yo: raster::pnum(tk[3]),
                        transparent: raster::pnum(tk[4]) as u8,
                        compressed: 0,
                        blend: 0,
                        pix,
                        mask: Vec::new(),
                        layers: Vec::new(),
                    };
                    run.r.pics.insert(tk[1].to_string(), Rc::new(p));
                }
            }
            "cursor" => {
                if in_target {
                    run.pos = i;
                    return true;
                }
            }
            "cargo" => {}
            "model" => {
                let mut cargos: Vec<Vec<&str>> = Vec::new();
                while i < lines.len() && lines[i].starts_with("cargo ") {
                    cargos.push(lines[i].split(' ').collect());
                    i += 1;
                }
                run.r.item_with_cargo(&tk, frame_tick, &cargos);
            }
            "bt-display" => {}
            _ => run.r.item(&tk, frame_tick),
        }
    }
    run.pos = i;
    false
}

/// The `<width>x<height>` of a made picture name (`@name:WxH:hash` or `?WxH:hash`).
fn picture_dims(name: &str) -> Option<(i32, i32)> {
    for part in name.rsplit(':') {
        let part = part.trim_start_matches('?');
        if let Some((a, b)) = part.split_once('x') {
            if let (Ok(w), Ok(h)) = (a.parse::<i32>(), b.parse::<i32>()) {
                return Some((w, h));
            }
        }
    }
    None
}

fn pixels_of(r: &Renderer) -> Vec<u8> {
    r.targets["screen"].pix.clone()
}

fn frame_file(r: &Renderer, tick: i32) -> Vec<u8> {
    let mut out = Vec::with_capacity(16 + 1024 + 307200);
    out.extend_from_slice(b"BTFR");
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&640u16.to_le_bytes());
    out.extend_from_slice(&480u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(tick as u32).to_le_bytes());
    out.extend_from_slice(&r.tab.pal);
    out.extend_from_slice(&pixels_of(r));
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 4 && args[1] == "cat" {
        let mut v = vfs::Vfs::mount(std::path::Path::new(&args[2]));
        match v.read(&args[3]) {
            Some(d) => {
                std::io::stdout().write_all(&d).ok();
            }
            None => std::process::exit(3),
        }
        return;
    }
    if args.len() >= 3 && args[1] == "tables" {
        let d = std::fs::read(&args[2]).unwrap();
        let t = tables::Tables::new(d[16..1040].to_vec());
        for (n, v) in [("blend", &t.blend), ("shade", &t.shade), ("light", &t.light), ("gray", &t.gray), ("tint", &t.tint)] {
            println!("{} {}", n, util::hex(&util::sha256(v)));
        }
        return;
    }
    if args.len() < 2 || args[1] != "raster" {
        return;
    }
    // CORE raster --game DIR CALLS OUT
    let mut game = String::new();
    let mut rest = Vec::new();
    let mut i = 2;
    while i < args.len() {
        if args[i] == "--game" && i + 1 < args.len() {
            game = args[i + 1].clone();
            i += 2;
        } else {
            rest.push(args[i].clone());
            i += 1;
        }
    }
    if rest.len() < 2 {
        return;
    }
    let calls = std::fs::read_to_string(&rest[0]).unwrap_or_default();
    let mut out = std::fs::File::create(&rest[1]).expect("out");

    let mut cur_list = String::new();
    let mut text = String::new();
    let mut run: Option<Run> = None;
    for line in calls.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 3 {
            continue;
        }
        let (name, list, tick) = (f[0], f[1], raster::pnum(f[2]));
        if list != cur_list {
            text = std::fs::read(list).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default();
            cur_list = list.to_string();
            run = None;
        }
        let lines: Vec<&str> = text.lines().collect();
        let value: String = match name {
            "draw" => {
                if run.is_none() {
                    run = make_renderer(&game).map(|r| Run { r, pos: 0, done: HashMap::new(), last_tick: -1 });
                }
                match run.as_mut() {
                    None => "null".to_string(),
                    Some(run) => {
                        if let Some((a, b)) = run.done.get(&tick) {
                            format!("[\"{}\",\"{}\"]", a, b)
                        } else {
                            advance(run, &lines, tick);
                            let a = util::hex(&util::sha256(&run.r.tab.pal));
                            let b = util::hex(&util::sha256(&pixels_of(&run.r)));
                            run.done.insert(tick, (a.clone(), b.clone()));
                            run.last_tick = tick;
                            format!("[\"{}\",\"{}\"]", a, b)
                        }
                    }
                }
            }
            "frame-dump" => match make_renderer(&game) {
                None => "null".to_string(),
                Some(r) => {
                    let mut fresh = Run { r, pos: 0, done: HashMap::new(), last_tick: -1 };
                    advance(&mut fresh, &lines, tick);
                    format!("\"{}\"", util::hex(&frame_file(&fresh.r, tick)))
                }
            },
            _ => continue,
        };
        writeln!(out, "{}\t{}", name, value).ok();
        out.flush().ok();
    }
}
