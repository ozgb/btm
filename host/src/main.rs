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
    #[cfg_attr(not(feature = "testhooks"), allow(dead_code))]
    trace: i32,
}

/// Run one item; a panic inside it loses that item only.
fn guarded<F: FnOnce(&mut Renderer)>(r: &mut Renderer, target: &str, f: F) {
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(r)));
    if res.is_err() && !r.targets.contains_key(target) {
        r.targets.insert(target.to_string(), raster::Target::new(640, 480));
    }
}

fn make_renderer(game: &str) -> Option<Renderer> {
    let mut vfs = vfs::Vfs::mount(std::path::Path::new(game));
    #[cfg(feature = "testhooks")]
    let pal = if let Ok(p) = std::env::var("RASTER_PAL") {
        let d = std::fs::read(p).ok()?;
        d.get(16..1040)?.to_vec()
    } else {
        vfs.read("palettes/PALETTE.PAL")?
    };
    #[cfg(not(feature = "testhooks"))]
    let pal = vfs.read("palettes/PALETTE.PAL")?;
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
                run.r.scroll = (0, 0);
                run.r.cur_map = None;
                in_target = t == tick && !run.done.contains_key(&t);
            }
            "picture" => {
                if tk.len() >= 6 {
                    let w_h = picture_dims(tk[1]);
                    let mut pix = util::unhex(tk[5].as_bytes());
                    let (mut w, mut h) = w_h.unwrap_or((0, 0));
                    if w < 0 || h < 0 || (w as i64) * (h as i64) > (1 << 26) {
                        w = 0;
                        h = 0;
                    }
                    pix.resize((w * h) as usize, 0);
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
                let mut k = i;
                while k < lines.len() && !lines[k].starts_with("model ") {
                    if lines[k].starts_with("cargo ") {
                        cargos.push(lines[k].split(' ').collect());
                    }
                    k += 1;
                }
                guarded(&mut run.r, tk.get(1).copied().unwrap_or(""), |r| r.item_with_cargo(&tk, frame_tick, &cargos));
            }
            "bt-display" => {}
            _ => guarded(&mut run.r, tk.get(1).copied().unwrap_or(""), |r| r.item(&tk)),
        }
        #[cfg(feature = "testhooks")]
        if in_target {
            if let Ok(v) = std::env::var("RASTER_TRACE") {
                let c: Vec<usize> = v.split(',').filter_map(|s| s.parse().ok()).collect();
                if let Some(t) = run.r.targets.get("screen") {
                    let cur = if c.len() >= 2 && c[1] < t.h as usize && c[0] < t.w as usize { t.pix[c[1] * t.w as usize + c[0]] } else { 0 };
                    if run.trace != cur as i32 {
                        eprintln!("{} {} -> {} : {}", i, run.trace, cur, line.chars().take(100).collect::<String>());
                        run.trace = cur as i32;
                    }
                }
            }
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
    if cfg!(not(feature = "testhooks")) || std::env::var_os("RASTER_PANIC").is_none() {
        std::panic::set_hook(Box::new(|_| {}));
    }
    let args: Vec<String> = std::env::args().collect();
    #[cfg(feature = "testhooks")]
    {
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
    }
    if args.len() < 2 || args[1] != "raster" && args[1] != "raster-made" {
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
            text = std::fs::read(list).map(|b| b.iter().map(|&c| c as char).collect::<String>()).unwrap_or_default();
            cur_list = list.to_string();
            run = None;
        }
        let lines: Vec<&str> = text.lines().collect();
        let value: String = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match name {
            "draw" => {
                if run.is_none() {
                    run = make_renderer(&game).map(|r| Run { r, pos: 0, done: HashMap::new(), trace: -1 });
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
                            format!("[\"{}\",\"{}\"]", a, b)
                        }
                    }
                }
            }
            "frame-dump" => match make_renderer(&game) {
                None => "null".to_string(),
                Some(r) => {
                    let mut fresh = Run { r, pos: 0, done: HashMap::new(), trace: -1 };
                    advance(&mut fresh, &lines, tick);
                    format!("\"{}\"", util::hex(&frame_file(&fresh.r, tick)))
                }
            },
            _ => String::new(),
        })) {
            Ok(v) if v.is_empty() => continue,
            Ok(v) => v,
            Err(_) => {
                run = None;
                "null".to_string()
            }
        };
        writeln!(out, "{}\t{}", name, value).ok();
        out.flush().ok();
    }
}
