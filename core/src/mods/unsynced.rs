//! Unsynced Lua scripts (`specs/lua.md`, section 4.10; `specs/mods.md`, section 4.16): the client mods and the unsynced parts
//! of the set's mods, run once a frame by a live session to draw over the battle view. Each mod has a sandbox of its own, a
//! store and a memory apart from the match's, so nothing a script does reaches the match state, its hashes or its records.
use super::lua::check_place;
use super::session;
use crate::play::present::display::{inter, nonempty, LiveOp, Rect};
use crate::wasm::{self, Caller, Engine, Error, Extern, Func, Linker, Memory, Module, Store, Val};
use std::sync::Arc;

const WASM: &[u8] = include_bytes!("../../modules/lua_unsynced.wasm");
const WHO: &str = "mods: the unsynced Lua runtime";

/// Where lua/build.sh puts the module's data and stack (`UNSYNCED=1`), and its table slots.
const WINDOW: (u32, u32) = (65536, 3145728);
const TABLE: (u32, u32) = (1, 256);
const VIEW: u32 = WINDOW.0 + WINDOW.1;
const VIEW_WORDS: usize = 10;
const MESSAGE: u32 = VIEW + 64;
const MESSAGE_SIZE: u32 = 1024;
/// Where a script's name and text are put for `Load`; the arena follows the longest.
const TEXT: u32 = VIEW + 4096;
const ARENA_SIZE: u32 = 4 << 20;
const FUEL_LOAD: i64 = 1_100_000_000;
const FUEL_CALL: i64 = 110_000_000;
/// The items one mod may draw in one frame on each layer.
pub const MAX_ITEMS: usize = 16384;
/// The pixels one mod's items of a frame may cover, in battle views: what is clipped off doesn't count, but for a picture.
pub const MAX_COVER: i64 = 16;

/// The colours the presentation gives nano particles (`specs/presentation-battle.md`, 4.D.4.5).
const NANO: std::ops::Range<i32> = 161..168;

/// The pixels of a picture by its name, 0 for one that isn't there.
pub type Size<'a> = &'a mut dyn FnMut(&[u8]) -> i64;

/// What the scripts did in a frame.
#[derive(Default)]
pub struct Drawn {
    /// Over the terrain and under everything else.
    pub ground: Vec<LiveOp>,
    pub items: Vec<LiveOp>,
    /// The nano particles' colours, of the last mod that gave any.
    pub nano: Vec<i32>,
}

/// Gives the nano particles among a frame's items the scripts' colours. They are the battle view's only fills of at most
/// 2 by 2 pixels in those colours.
pub fn recolour_nano(items: &mut [LiveOp], colours: &[i32]) {
    if colours.is_empty() {
        return;
    }
    for op in items {
        let LiveOp::Line(l) = op else { continue };
        let Some(n) = l.strip_prefix("fill screen ").map(|f| f.split(' ').filter_map(|w| w.parse::<i32>().ok()).collect::<Vec<_>>()) else { continue };
        let [x0, y0, x1, y1, c] = n[..] else { continue };
        if x1 - x0 <= 2 && y1 - y0 <= 2 && NANO.contains(&c) {
            *l = format!("fill screen {x0} {y0} {x1} {y1} {}", colours[(c - NANO.start) as usize % colours.len()]);
        }
    }
}

/// The map's ground as it is at the start of a match: a copy, so that a script reads nothing of the match itself.
#[derive(Clone, Debug, Default)]
pub struct Ground {
    /// The map's size in cells of 16 by 16.
    pub width: i32,
    pub depth: i32,
    pub sea: i32,
    pub heights: Vec<u8>,
}

impl Ground {
    /// The height of the cell at a map position; -1 off the map.
    fn height(&self, x: i32, z: i32) -> i32 {
        let (cx, cz) = (x >> 4, z >> 4);
        if x < 0 || z < 0 || cx >= self.width || cz >= self.depth {
            return -1;
        }
        self.heights.get((cz * self.width + cx) as usize).map_or(-1, |h| *h as i32)
    }
}

/// What a script is told of a frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct View {
    pub tick: i32,
    pub steps: i32,
    pub width: i32,
    pub height: i32,
    /// The battle view on the screen, where the items land.
    pub area: Rect,
    /// The map position, in pixels, at the area's top left corner.
    pub camera: (i32, i32),
}

struct State {
    memory: Option<Memory>,
    area: Rect,
    palette: Vec<u8>,
    items: Vec<LiveOp>,
    /// The pixels the frame's items cover, but for the pictures, and the pictures' names.
    cover: i64,
    pictures: Vec<String>,
    nano: Vec<i32>,
    ground: Arc<Ground>,
    index: i32,
    rng: u64,
}

struct Client {
    label: String,
    store: Store<State>,
    memory: Memory,
    arena: u32,
    scripts: usize,
    fuel_set: Func,
    frame: Func,
    message: Func,
}

/// The session's unsynced scripts, for one match.
pub struct Unsynced {
    clients: Vec<Client>,
}

fn int(v: &[Val], i: usize) -> i32 {
    match v.get(i) {
        Some(Val::I32(n)) => *n,
        _ => 0,
    }
}

/// Adds an item, cut to the view; one with no pixel in it counts too. 0 when the mod has drawn its frame's share.
fn item(s: &mut State, kind: &str, area: Rect, fields: std::fmt::Arguments) -> i32 {
    if s.items.len() >= MAX_ITEMS {
        return 0;
    }
    let a = inter(area, s.area);
    if nonempty(a) {
        let (w, h) = ((a[2] - a[0]) as i64, (a[3] - a[1]) as i64);
        s.cover += match kind {
            "fill" => w * h,
            "sprite" => 0,
            _ => 4 * (w + h),
        };
        s.items.push(LiveOp::Line(format!("{kind} screen {} {} {} {} {fields}", a[0], a[1], a[2], a[3])));
    }
    1
}

/// The palette entry nearest to a colour, the lowest of equals.
fn nearest(palette: &[u8], want: [i32; 3]) -> i32 {
    let far = |e: &[u8]| (0..3).map(|k| (e[k] as i32 - want[k]).pow(2)).sum::<i32>();
    palette.chunks_exact(4).enumerate().min_by_key(|(_, e)| far(e)).map_or(0, |(i, _)| i as i32)
}

fn import(s: &mut State, picture: Option<String>, group: &str, name: &str, p: &[Val]) -> Option<i32> {
    let a = |i| int(p, i);
    Some(match (group, name) {
        // xorshift64*: a script's draws are the client's own and take nothing from the match's streams
        ("hooks", "Random") => {
            s.rng ^= s.rng >> 12;
            s.rng ^= s.rng << 25;
            s.rng ^= s.rng >> 27;
            (s.rng.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 32) as i32
        }
        ("hooks", "Self") => s.index,
        ("draw", "Fill") => item(s, "fill", [a(0), a(1), a(2), a(3)], format_args!("{}", a(4))),
        ("draw", "Pixel") => item(s, "pixel", [a(0), a(1), a(0) + 1, a(1) + 1], format_args!("{} {} {}", a(0), a(1), a(2))),
        ("draw", "Line") => {
            let area = [a(0).min(a(2)), a(1).min(a(3)), a(0).max(a(2)) + 1, a(1).max(a(3)) + 1];
            item(s, "line", area, format_args!("{} {} {} {} {}", a(0), a(1), a(2), a(3), a(4)))
        }
        ("draw", "Circle") => {
            let (x, y, r) = (a(0), a(1), a(2));
            item(s, "circle", [x - r, y - r, x + r + 1, y + r + 1], format_args!("{x} {y} {r} {}", a(3)))
        }
        // the whole view: a picture that is not there draws nothing, and its size is the window's to know
        ("draw", "Sprite") => {
            let picture = picture?;
            let r = item(s, "sprite", s.area, format_args!("{picture} {} {}", a(2), a(3)));
            s.pictures.push(picture);
            r
        }
        ("draw", "Nano") => {
            // the first colour of a call begins the list anew
            if a(0) == 0 {
                s.nano.clear();
            }
            s.nano.push(a(1));
            1
        }
        ("ground", "Height") => s.ground.height(a(0), a(1)),
        ("ground", "Size") => 16 * if a(0) == 0 { s.ground.width } else { s.ground.depth },
        ("ground", "Sea") => s.ground.sea,
        ("draw", "Colour") => nearest(&s.palette, [a(0), a(1), a(2)]),
        _ => return None,
    })
}

impl Client {
    fn new(engine: &Engine, module: &Module, label: String, index: i32, seed: u64, ground: Arc<Ground>, scripts: &[(String, Vec<u8>)]) -> Result<Client, String> {
        let longest = scripts.iter().map(|(n, t)| n.len() + t.len()).max().unwrap_or(0) as u32;
        let arena = (TEXT + longest).next_multiple_of(65536);
        let state = State { memory: None, area: [0; 4], palette: Vec::new(), items: Vec::new(), cover: 0, pictures: Vec::new(), nano: Vec::new(), ground, index, rng: seed | 1 };
        let mut store = Store::new(engine, state);
        let memory = wasm::memory(&mut store, (arena + ARENA_SIZE) / 65536)?;
        store.data_mut().memory = Some(memory);
        let table = wasm::func_table(&mut store, TABLE.0 + TABLE.1)?;
        let mut linker = <Linker<State>>::new(engine);
        wasm::define(&mut linker, &store, "env", "memory", memory)?;
        wasm::define(&mut linker, &store, "env", "__indirect_function_table", table)?;
        for imp in module.imports() {
            let (group, name) = (imp.module().to_string(), imp.name().to_string());
            if group == "env" {
                continue;
            }
            let ty = imp.ty().func().cloned().ok_or_else(|| format!("import {group}.{name} is not a function"))?;
            let (g, n) = (group.clone(), name.clone());
            let f = wasm::host_func(&mut store, ty, move |mut c: Caller<'_, State>, p: &[Val], r: &mut [Val]| {
                let mut picture = None;
                if g == "draw" && n == "Sprite" {
                    let mut b = vec![0; int(p, 1).clamp(0, 128) as usize];
                    let memory = c.data().memory.ok_or_else(|| wasm::error("no memory".to_string()))?;
                    memory.read(&c, int(p, 0) as u32 as usize, &mut b).map_err(|e| wasm::error(e.to_string()))?;
                    picture = Some(String::from_utf8_lossy(&b).into_owned());
                }
                let v = import(c.data_mut(), picture, &g, &n, p).ok_or_else(|| wasm::error(format!("no import {g}.{n}")))?;
                r[0] = Val::I32(v);
                Ok(())
            });
            wasm::define(&mut linker, &store, &group, &name, f)?;
        }
        let instance = wasm::instantiate(&linker, &mut store, module).map_err(|e| e.to_string())?;
        let mut func = |n: &str| match instance.get_export(&mut store, n) {
            Some(Extern::Func(f)) => Ok(f),
            _ => Err(format!("missing export {n}")),
        };
        let (fuel_set, start, load, frame, message) = (func("__fuel_set")?, func("Start")?, func("Load")?, func("Frame")?, func("Message")?);
        let mut c = Client { label, store, memory, arena, scripts: scripts.len(), fuel_set, frame, message };
        c.settle(start, FUEL_LOAD, &[arena as i32, ARENA_SIZE as i32])?;
        for (i, (name, text)) in scripts.iter().enumerate() {
            c.write(TEXT, &[name.as_bytes(), text.as_slice()].concat())?;
            c.settle(load, FUEL_LOAD, &[arena as i32, i as i32, TEXT as i32, name.len() as i32, TEXT as i32 + name.len() as i32, text.len() as i32])?;
        }
        Ok(c)
    }

    fn write(&mut self, at: u32, bytes: &[u8]) -> Result<(), String> {
        self.memory.write(&mut self.store, at as usize, bytes).map_err(|e| e.to_string())
    }

    fn call(&mut self, f: Func, fuel: i64, args: &[i32]) -> Result<i32, Error> {
        self.fuel_set.call(&mut self.store, &[Val::I64(fuel)], &mut [])?;
        let args: Vec<Val> = args.iter().map(|v| Val::I32(*v)).collect();
        let mut r = [Val::I32(1)];
        f.call(&mut self.store, &args, &mut r)?;
        Ok(int(&r, 0))
    }

    /// A call that must return 0: else why it didn't, the trap's text or the script's error.
    fn settle(&mut self, f: Func, fuel: i64, args: &[i32]) -> Result<(), String> {
        match self.call(f, fuel, args) {
            Ok(0) => Ok(()),
            Ok(_) => Err(self.error()),
            Err(e) => Err(format!("the Lua runtime trapped: {e}")),
        }
    }

    fn error(&mut self) -> String {
        let n = self.call(self.message, FUEL_CALL, &[self.arena as i32, MESSAGE as i32, MESSAGE_SIZE as i32]).unwrap_or(0);
        let mut b = vec![0; n.clamp(0, MESSAGE_SIZE as i32) as usize];
        match self.memory.read(&self.store, MESSAGE as usize, &mut b) {
            Ok(()) if !b.is_empty() => String::from_utf8_lossy(&b).into_owned(),
            _ => "its Lua state doesn't fit its memory".to_string(),
        }
    }

    fn frame(&mut self, v: &View, palette: &[u8], size: Size) -> Result<Drawn, String> {
        let s = self.store.data_mut();
        s.cover = 0;
        s.area = v.area;
        if s.palette != palette {
            s.palette = palette.to_vec();
        }
        let words: [i32; VIEW_WORDS] = [v.tick, v.steps, v.width, v.height, v.area[0], v.area[1], v.area[2], v.area[3], v.camera.0, v.camera.1];
        self.write(VIEW, &words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>())?;
        let mut layers = [Vec::new(), Vec::new()];
        for (hook, layer) in layers.iter_mut().enumerate() {
            for i in 0..self.scripts {
                self.settle(self.frame, FUEL_CALL, &[self.arena as i32, i as i32, hook as i32, VIEW as i32])?;
            }
            *layer = std::mem::take(&mut self.store.data_mut().items);
        }
        let [ground, items] = layers;
        let s = self.store.data_mut();
        let cover = s.cover + s.pictures.drain(..).map(|p| size(p.as_bytes())).sum::<i64>();
        let view = (v.area[2] - v.area[0]) as i64 * (v.area[3] - v.area[1]) as i64;
        if cover > MAX_COVER * view {
            return Err(format!("it drew over {MAX_COVER} times the battle view in one frame"));
        }
        Ok(Drawn { ground, items, nano: std::mem::take(&mut self.store.data_mut().nano) })
    }
}

impl Unsynced {
    /// Loads the active session's unsynced scripts. A mod that fails to load is told of and left out.
    pub fn start(ground: Ground) -> Unsynced {
        let found = session::active_session().unwrap_or_default().scripts;
        let texts = |m: &'_ session::ModScripts| (m.label.clone(), m.index, m.scripts.iter().map(|(n, t)| (n.clone(), t.to_vec())).collect());
        Unsynced::load(&found.iter().map(texts).collect::<Vec<_>>(), Arc::new(ground))
    }

    fn load(mods: &[(String, i32, Vec<(String, Vec<u8>)>)], ground: Arc<Ground>) -> Unsynced {
        let mut clients = Vec::new();
        if mods.is_empty() {
            return Unsynced { clients };
        }
        let engine = wasm::engine();
        let module = check_place(WASM, WINDOW, TABLE).and_then(|()| wasm::module(&engine, "lua_unsynced", WASM));
        let module = match module {
            Ok(m) => m,
            Err(e) => {
                eprintln!("{WHO}: {e}");
                return Unsynced { clients };
            }
        };
        let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
        for (n, (label, index, scripts)) in mods.iter().enumerate() {
            let seed = clock.wrapping_add(n as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            match Client::new(&engine, &module, label.clone(), *index, seed, ground.clone(), scripts) {
                Ok(c) => clients.push(c),
                Err(e) => eprintln!("mods: {label}: its unsynced scripts are stopped: {e}"),
            }
        }
        Unsynced { clients }
    }

    /// What the scripts draw in a frame, in the order of the mods. A mod whose script fails is told of and stopped for the
    /// match, and what it drew in that frame is left out.
    pub fn frame(&mut self, v: &View, palette: &[u8], size: Size) -> Drawn {
        let mut out = Drawn::default();
        self.clients.retain_mut(|c| match c.frame(v, palette, size) {
            Ok(d) => {
                out.ground.extend(d.ground);
                out.items.extend(d.items);
                if !d.nano.is_empty() {
                    out.nano = d.nano;
                }
                true
            }
            Err(e) => {
                eprintln!("mods: {}: its unsynced scripts are stopped: {e}", c.label);
                false
            }
        });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const V: View = View { tick: 7, steps: 1, width: 640, height: 480, area: [128, 32, 640, 448], camera: (50, 60) };

    fn grey() -> Vec<u8> {
        (0..=255u8).flat_map(|i| [i, i, i, 0]).collect()
    }

    fn run(scripts: &[&str]) -> Unsynced {
        Unsynced::load(&scripts.iter().map(|s| ("test".to_string(), 0, vec![("main.lua".to_string(), s.as_bytes().to_vec())])).collect::<Vec<_>>(), Arc::new(Ground { width: 3, depth: 2, sea: 10, heights: vec![1, 2, 3, 4, 5, 60] }))
    }

    fn lines(d: Drawn) -> Vec<String> {
        d.items.into_iter().map(|o| if let LiveOp::Line(l) = o { l } else { panic!("not a line") }).collect()
    }

    #[test]
    fn a_script_draws_items_cut_to_the_view() {
        let mut u = run(&[r#"
            Mod.on("DrawWorld", function(v)
              local white = Draw.colour(250, 250, 250)
              Draw.pixel(v.left + 0.9, v.top, white)
              Draw.pixel(v.left - 1, v.top, white)
              Draw.fill(100, 0, 130, 34, v.tick)
              Draw.line(200, 100, 190, 90, 1)
              Draw.circle(v.right, v.bottom, 5, 2)
              Draw.sprite("anims/a.gaf:Snow:3", 7, -8)
              Draw.pixel(200 + v.x, 200 + v.y, 3)
            end)"#]);
        let want = [
            "pixel screen 128 32 129 33 128 32 250",
            "fill screen 128 32 130 34 7",
            "line screen 190 90 201 101 200 100 190 90 1",
            "circle screen 635 443 640 448 640 448 5 2",
            "sprite screen 128 32 640 448 anims/a.gaf:Snow:3 7 -8",
            "pixel screen 250 260 251 261 250 260 3",
        ];
        assert_eq!(lines(u.frame(&V, &grey(), &mut |_| 100_000)), want);
        assert_eq!(lines(u.frame(&V, &grey(), &mut |_| 100_000)), want);
    }

    #[test]
    fn a_script_draws_on_the_ground_it_reads() {
        let mut u = run(&[r#"
            local w, d = Ground.size()
            assert(w == 48 and d == 32 and Ground.sea() == 10 and Ground.height(48, 0) == nil and Ground.height(0, -1) == nil)
            Mod.on("DrawGround", function() Draw.pixel(200, 200, Ground.height(47.5, 31)) end)
            Mod.on("DrawWorld", function() Draw.pixel(200, 200, Ground.height(16, 0)) end)"#]);
        let d = u.frame(&V, &grey(), &mut |_| 100_000);
        assert_eq!(lines(Drawn { items: d.ground, ..Default::default() }), ["pixel screen 200 200 201 201 200 200 60"]);
        assert_eq!(lines(Drawn { items: d.items, ..Default::default() }), ["pixel screen 200 200 201 201 200 200 2"]);
    }

    #[test]
    fn a_script_colours_the_nano_particles() {
        let mut u = run(&["Mod.on('DrawWorld', function() Draw.nano(1, 2, 3, 4, 5, 6, 7) Draw.nano(249, 250) end)"]);
        let d = u.frame(&V, &grey(), &mut |_| 100_000);
        let line = |s: &str| LiveOp::Line(s.to_string());
        let mut ops = vec![line("fill screen 200 90 202 92 161"), line("fill screen 200 90 201 92 162"), line("fill screen 200 90 230 92 161"), line("fill screen 200 90 202 92 160")];
        recolour_nano(&mut ops, &d.nano);
        let want = ["fill screen 200 90 202 92 249", "fill screen 200 90 201 92 250", "fill screen 200 90 230 92 161", "fill screen 200 90 202 92 160"];
        assert_eq!(lines(Drawn { items: ops, ..Default::default() }), want);
    }

    #[test]
    fn a_failing_script_stops_only_its_mod() {
        let good = "Mod.on('DrawWorld', function() Draw.pixel(300, 300, 9) end)";
        for bad in [
            "error('no')",
            "Mod.on('CanTarget', function() end)",
            "Draw.pixel(1, 1, 1)",
            "Mod.on('DrawWorld', function() Draw.pixel(200, 200, 1) error('no') end)",
            "Mod.on('DrawWorld', function() while true do end end)",
            "Mod.on('DrawWorld', function() Draw.pixel(200, 200, 256) end)",
            "Mod.on('DrawWorld', function(v) for i = 1, 17 do Draw.fill(0, 0, v.width, v.height, 1) end end)",
            "Mod.on('DrawGround', function(v) for i = 1, 35 do Draw.sprite('a:b:0', 0, 0) end end)",
            "Mod.on('DrawWorld', function(v) Draw.nano(1, 2, 3, 4, 5, 6, 7, 8) end)",
            "Mod.on('DrawWorld', function() Draw.sprite('a b:c:0', 1, 1) end)",
            "Mod.on('DrawWorld', function() for i = 1, 16385 do Draw.pixel(200, 200, 1) end end)",
            "Mod.on('DrawWorld', function() local t = {} while true do t[#t + 1] = ('x'):rep(1000) .. #t end end)",
        ] {
            let mut u = run(&[bad, good]);
            assert_eq!(lines(u.frame(&V, &grey(), &mut |_| 100_000)), ["pixel screen 300 300 301 301 300 300 9"], "{bad}");
            assert_eq!(u.clients.len(), 1, "{bad}");
        }
    }

    #[test]
    fn a_script_has_no_way_into_the_match() {
        let mut u = run(&["Mod.on('DrawWorld', function() assert(not (Store or Unit or UnitDefs or WeaponDefs or Mod.send or io or os or debug)) end)"]);
        u.frame(&V, &grey(), &mut |_| 100_000);
        assert_eq!(u.clients.len(), 1);
    }
}
