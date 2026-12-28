//! The shaders of mods, on made pictures. The tests of the drawing need a graphics adapter and say so where there is none;
//! WGPU_BACKEND and WGPU_ADAPTER_NAME choose it.
use std::rc::Rc;
use std::sync::Arc;

use btm_raster::formats::{Model, Picture, Tnt};
use btm_raster::raster::Renderer;
use btm_raster::{tables::Tables, vfs::Vfs};

use super::super::{windowless, GpuRenderer, Is, Over, Shows};
use super::*;

#[path = "inputs_test.rs"]
mod inputs;
#[path = "pictures_test.rs"]
mod pictures;

const WORLD: [i32; 4] = [128, 32, 640, 448];
const INVERT: &str = "fn effect(at: vec2<f32>) -> vec3<f32> { return 1.0 - btm_world(at); }";
const SAME: &str = "fn effect(at: vec2<f32>) -> vec3<f32> { return btm_world(at); }";
const HEIGHT_SEEN: &str = "fn effect(at: vec2<f32>) -> vec3<f32> { return vec3<f32>(btm_height(at) / 255.0); }";

/// A map of 64 by 64 cells, of one tile of colour 50, 40 high and from cell 32 on 120.
fn map() -> Tnt {
    let (cells, tiles) = (64 * 64, 32 * 32);
    let mut d = vec![0u8; 64 + 2 * tiles + 4 * cells];
    let at = [0x2000, 64, 64, 64, 64 + 2 * tiles, d.len(), 0, 0, 0, 75];
    for (i, v) in at.iter().enumerate() {
        d[4 * i..4 * i + 4].copy_from_slice(&(*v as i32).to_le_bytes());
    }
    for i in 0..cells {
        d[64 + 2 * tiles + 4 * i] = if i % 64 < 32 { 40 } else { 120 };
    }
    d.extend([50; 1024]);
    Tnt::parse(d).unwrap()
}

struct Stage {
    g: GpuRenderer,
    r: Renderer,
}

/// A mod with these files and settings, what its script sends each file, and where they run, what they draw and how many: effects at the
/// end where it isn't said.
struct Files(&'static str, Vec<Arc<Vec<u8>>>, Vec<i32>, Vec<u8>, Vec<(At, Draws, u32)>);

fn files(name: &'static str, texts: &[&str]) -> Files {
    Files(name, texts.iter().map(|t| Arc::new(t.as_bytes().to_vec())).collect(), vec![], vec![], vec![])
}

impl Files {
    /// As the renderer takes them.
    fn mod_of(&self, on: bool) -> ModEffects<'_> {
        let part = |i: usize| self.4.get(i).copied().unwrap_or((At::End, Draws::Effect, 0));
        let shaders = self.1.iter().enumerate().map(|(i, text)| {
            let (at, draws, shapes) = part(i);
            ModShader { name: "a.wgsl", text, on, at, draws, into: None, from: [None; READS], data: &self.3, shapes }
        });
        ModEffects { name: self.0, settings: &self.2, shaders: shaders.collect(), pictures: vec![] }
    }
}

/// Rects: of each, two of the values sent, which are its sides in the world's pixels, and its colour and alpha.
const RECTS: &str = "fn corner(shape: i32, corner: i32) -> BtmCorner {
    let r = btm_data(2 * shape);
    let right = corner == 1 || corner == 3 || corner == 4;
    let low = corner == 2 || corner == 4 || corner == 5;
    return BtmCorner(vec2<f32>(select(r.x, r.z, right), select(r.y, r.w, low)), btm_data(2 * shape + 1), vec4<f32>(0.0), vec4<f32>(0.0));
}
";
const PAINT: &str = "fn paint(p: BtmPoint) -> vec4<f32> { return p.a; }";

/// A mod with one shader of rects.
fn rects(name: &'static str, paint: &str, at: At, blend: Blend, all: &[([f32; 4], [f32; 4])]) -> Files {
    let mut m = files(name, &[&format!("{RECTS}{paint}")]);
    m.3 = all.iter().flat_map(|(r, c)| [*r, *c].concat()).flat_map(|v| v.to_le_bytes()).collect();
    m.4 = vec![(at, Draws::Shapes(6, blend), all.len() as u32)];
    m
}

impl Stage {
    fn new() -> Option<Stage> {
        let Ok(gpu) = windowless() else {
            eprintln!("no graphics adapter: not checked");
            return None;
        };
        Stage::on(gpu)
    }

    fn on((adapter, device, queue): (wgpu::Adapter, wgpu::Device, wgpu::Queue)) -> Option<Stage> {
        if let Some(why) = GpuRenderer::refusal(&adapter) {
            eprintln!("{why}: not checked");
            return None;
        }
        let i = adapter.get_info();
        eprintln!("on {} with {}", i.name, i.backend);
        // index 0 is black, and no other
        let palette: Vec<u8> = (0..=255u8).flat_map(|i| [i, i / 2, i.wrapping_mul(7), 0]).collect();
        let mut r = Renderer::new(Vfs::mount(std::path::Path::new("no-such-directory")), Tables::new(palette.clone()));
        r.maps.insert("m".into(), Some(Rc::new(map())));
        let mut g = GpuRenderer::new(device, queue, &palette);
        g.allow_shaders();
        Some(Stage { g, r })
    }

    fn item(&mut self, line: &str) {
        self.g.item(&mut self.r, &line.split(' ').collect::<Vec<_>>());
    }

    /// A frame of the map with its corner 384 pixels in, what `world` draws on it, the shaders, and an interface.
    fn frame(&mut self, scale: u32, mods: &[(&Files, bool)], world: impl FnOnce(&mut Stage)) -> Vec<u8> {
        let mut world = Some(world);
        self.staged(scale, mods, &mut |s, at| if let Some(world) = world.take_if(|_| at == At::World) { world(s) })
    }

    /// A frame where `draw` draws what comes before each place.
    fn staged(&mut self, scale: u32, mods: &[(&Files, bool)], draw: &mut dyn FnMut(&mut Stage, At)) -> Vec<u8> {
        self.with(scale, &mods.iter().map(|(m, on)| m.mod_of(*on)).collect::<Vec<_>>(), false, draw)
    }

    /// The same of any mods, in the first frame of a match or in another.
    fn with(&mut self, scale: u32, mods: &[ModEffects], new_match: bool, draw: &mut dyn FnMut(&mut Stage, At)) -> Vec<u8> {
        self.g.begin(&mut self.r, scale, 1);
        self.g.set_effects(mods, new_match, "screen");
        self.item("fill screen 0 0 640 480 200");
        self.item("terrain screen 128 32 640 448 m 384 0");
        for at in [At::Ground, At::World, At::End] {
            draw(self, at);
            self.g.shows(Shows::Other);
            self.g.run_effects(at, &World { rect: WORLD, camera: (384, 0), time: 2.0 });
        }
        self.item("fill screen 300 200 340 220 77");
        self.g.finish(None);
        self.g.read_shown()
    }
}

/// What the constant of that name is to a shader.
const BTM_MOD: u8 = 7;

/// The colour of a frame's pixel.
fn at(rgba: &[u8], scale: usize, x: usize, y: usize) -> [u8; 3] {
    let i = (y * scale * 640 * scale + x * scale) * 4;
    [rgba[i], rgba[i + 1], rgba[i + 2]]
}

/// Adapters may round differently.
fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2)
}

#[test]
fn an_effect_changes_the_world_and_leaves_the_interface() {
    let Some(mut s) = Stage::new() else { return };
    let (invert, same) = (files("Invert", &[INVERT]), files("Same", &[SAME]));
    for scale in [1, 2] {
        let plain = s.frame(scale, &[], |_| {});
        let changed = s.frame(scale, &[(&invert, true)], |_| {});
        assert_eq!(plain.len(), changed.len());
        let k = scale as i32;
        for (i, (a, b)) in plain.as_chunks::<4>().0.iter().zip(changed.as_chunks::<4>().0).enumerate() {
            let (x, y) = (i as i32 % (640 * k) / k, i as i32 / (640 * k) / k);
            let inside = |r: [i32; 4]| x >= r[0] && y >= r[1] && x < r[2] && y < r[3];
            if inside(WORLD) && !inside([300, 200, 340, 220]) {
                assert!(near([255 - a[0], 255 - a[1], 255 - a[2]], [b[0], b[1], b[2]]), "{x} {y}: {a:?} {b:?}");
            } else {
                assert_eq!(a, b, "{x} {y}");
            }
        }
        // off, and with one that changes nothing, the picture is the same to the byte
        assert!(s.frame(scale, &[(&invert, false)], |_| {}) == plain);
        assert!(s.frame(scale, &[(&same, true)], |_| {}) == plain);
    }
    assert_eq!(s.g.messages(), Vec::<String>::new());
    assert_eq!(crate::gpu::take_failure(), None);
}

#[test]
fn an_effect_on_a_zoomed_view_changes_the_view_alone() {
    let Some(mut s) = Stage::new() else { return };
    // the heights too, which are as large as the view and not as the screen
    let (invert, heights) = (files("Invert", &[INVERT]), files("Heights", &[HEIGHT_SEEN]));
    // half as large as the screen's battle rect, so each of its pixels shows on 2 by 2
    let view = [128, 32, 384, 240];
    let mut zoomed = |scale, m: Option<&Files>| {
        let mods: Vec<_> = m.iter().map(|m| m.mod_of(true)).collect();
        s.g.begin(&mut s.r, 1, scale);
        s.g.set_effects(&mods, false, "view");
        s.item("fill screen 0 0 640 480 200");
        s.g.view("view", 384, 272);
        s.g.draw_on("view");
        s.item("terrain view 128 32 384 240 m 384 0");
        // the game draws its panels before the world is done
        s.g.draw_on("screen");
        s.item("fill screen 10 10 20 20 60");
        s.g.draw_on("view");
        s.g.shows(Shows::Thing(90, Is::Unit));
        s.item("fill view 200 100 220 120 30");
        s.g.shows(Shows::Other);
        s.g.run_effects(At::End, &World { rect: view, camera: (384, 0), time: 2.0 });
        s.item("fill view 250 100 270 120 77");
        s.g.show_view("view", view, WORLD);
        s.item("fill screen 300 200 340 220 77");
        s.g.finish(None);
        let shown = s.g.read_shown();
        assert_eq!(s.g.messages(), Vec::<String>::new());
        shown
    };
    for scale in [1, 2] {
        let (plain, changed, high) = (zoomed(scale, None), zoomed(scale, Some(&invert)), zoomed(scale, Some(&heights)));
        // the panels, what scripts draw on the view after the effects, and what lies on the screen's battle rect
        for (x, y) in [(5, 5), (15, 15), (400, 180), (310, 210)] {
            assert_eq!(at(&plain, 1, x, y), at(&changed, 1, x, y), "{x} {y}");
            assert_eq!(at(&plain, 1, x, y), at(&high, 1, x, y), "{x} {y}");
        }
        // the ground and the thing on it
        for (x, y) in [(200, 300), (290, 190)] {
            assert!(near(at(&plain, 1, x, y).map(|c| 255 - c), at(&changed, 1, x, y)), "{x} {y}");
        }
        assert_ne!(at(&high, 1, 200, 300), at(&high, 1, 290, 190));
        assert_eq!(at(&high, 1, 290, 190)[0], 90);
    }
    assert_eq!(crate::gpu::take_failure(), None);
}

#[test]
fn effects_run_in_order_with_their_own_settings() {
    let Some(mut s) = Stage::new() else { return };
    let half = "fn effect(at: vec2<f32>) -> vec3<f32> { return btm_world(at) * 0.5; }";
    let set = "fn effect(at: vec2<f32>) -> vec3<f32> { return btm_world(at) + vec3<f32>(f32(btm_setting(2) + btm_setting(0) + btm_setting(-7) + btm_setting(65) + btm_setting(300)), f32(btm_setting(3)), btm_view.time * 10.0) / 255.0; }";
    let (mut a, mut b) = (files("A", &[INVERT, half, set]), files("B", &[set]));
    a.2 = vec![0, 20];
    b.2 = vec![0, 40, 60];
    let pic = s.frame(1, &[(&a, true), (&b, true)], |_| {});
    // the ground is (50, 25, 94)
    let want = [(255 - 50) / 2 + 20 + 40, (255 - 25) / 2 + 60, (255 - 94) / 2 + 20 + 20];
    assert!(near(at(&pic, 1, 200, 100), want), "{:?} {want:?}", at(&pic, 1, 200, 100));
    let place = files("P", &["fn effect(at: vec2<f32>) -> vec3<f32> { return vec3<f32>(at.x / 512.0, (btm_view.camera.x + at.x) / 1024.0, at.y / btm_view.size.y); }"]);
    let pic = s.frame(2, &[(&place, true)], |_| {});
    assert!(near(at(&pic, 2, 256, 240), [64, 128, 128]), "{:?}", at(&pic, 2, 256, 240));
    assert_eq!(crate::gpu::take_failure(), None);
}

#[test]
fn the_rasteriser_goes_on_from_the_world_without_effects() {
    let Some(mut s) = Stage::new() else { return };
    // black on the left, as the part of the interface that is drawn there
    let half = "fn effect(at: vec2<f32>) -> vec3<f32> { return btm_world(at) * select(0.0, 0.3 + btm_height(at) / 400.0, at.x > 200.0); }";
    // the world is drawn again
    let again = |s: &mut Stage| {
        s.item("terrain screen 128 32 640 448 m 384 0");
        s.item("fill screen 140 300 160 320 30");
        s.item("fill screen 300 200 340 220 77");
        s.item("fill screen 140 100 160 120 0");
    };
    // one pass, two, and enough that each picture of the world is drawn twice
    for (scale, n) in [(1, 1), (2, 2), (1, 5)] {
        let left = [vec![], vec![half; n]].map(|texts| {
            let m = files("Half", &texts);
            s.frame(scale, &[(&m, true)], |s| s.item("fill screen 140 300 160 320 30"));
            let kept = s.g.without_effects();
            assert_eq!(kept.is_some(), !texts.is_empty());
            again(&mut s);
            s.g.leave(&mut s.r, kept);
            s.r.targets["screen"].pix.clone()
        });
        let at = |x: usize, y: usize| left[1][y * 640 + x];
        assert_eq!((at(200, 100), at(150, 310), at(320, 210), at(150, 110), at(5, 0)), (50, 30, 77, 0, 200));
        assert!(left[0] == left[1], "{n} at {scale}");
        s.g.enter(&mut s.r, &s.g.palette.clone(), scale, 1);
    }
    assert_eq!(crate::gpu::take_failure(), None);
}

#[test]
fn an_effect_reads_replaced_player_colours_and_makes_no_pixel_a_players() {
    let Some(mut s) = Stage::new() else { return };
    // the player of colour 2 is shown in greens with much blue; the effect makes most of the world nearly one of them
    let own = |c: usize| (0..=255u8).flat_map(move |i| if c == 2 { [0, i, 255, 0] } else { [i, i / 2, i.wrapping_mul(7), 0] });
    s.g.set_players(&(0..10).flat_map(own).collect::<Vec<u8>>());
    s.r.pics.insert("@p".into(), Rc::new(Picture { w: 4, h: 4, pix: vec![60; 16], owners: vec![3; 16], ..Default::default() }));
    let m = files("Near", &["fn effect(at: vec2<f32>) -> vec3<f32> { return select(vec3<f32>(1.0, 61.0, 254.0) / 255.0, btm_world(at), at.x < 100.0); }"]);
    let shown = s.frame(1, &[(&m, true)], |s| s.item("sprite_opaque screen 0 0 640 480 @p 150 100"));
    assert_eq!((at(&shown, 1, 151, 101), at(&shown, 1, 400, 300)), ([0, 60, 255], [1, 61, 254]));
    s.g.take(&mut s.r, "PANEL");
    s.g.draw_on("PANEL");
    s.item("blit PANEL 0 0 640 480 screen 0 0");
    s.g.give_all_back(&mut s.r);
    let t = &s.r.targets["PANEL"];
    assert_eq!((t.get(151, 101), t.owners([151, 101, 152, 102])), (60, vec![3]));
    assert!(t.owners([300, 300, 640, 448]).iter().all(|&o| o == 0));
    assert_eq!(crate::gpu::take_failure(), None);
}

#[test]
fn a_file_is_checked_before_it_runs() {
    let checked = |text: &[u8]| check(text, At::End, Draws::Effect, false, false);
    let why = |text: &str| checked(text.as_bytes()).unwrap_err();
    let reads = |text: &str| checked(text.as_bytes()).map(|c| (c.reads.world, c.reads.heights)).unwrap();
    assert_eq!((reads(INVERT), reads(HEIGHT_SEEN)), ((true, false), (false, true)));
    assert!(checked(include_bytes!("../../../mods/dusk/dusk.wgsl")).unwrap().reads.heights);
    // through a function of the mod's, and with the byte order mark an editor may leave
    let through = "\u{feff}fn h(p: vec2<f32>) -> f32 { return btm_height(p); }\nfn effect(at: vec2<f32>) -> vec3<f32> { return vec3<f32>(h(at)); }";
    assert!(reads(through).1);
    assert!(why("// one\nfn effect(at: vec2<f32>) -> vec3<f32> {\n return vec3<f32>(at, oops);\n}").starts_with("line 3: "));
    assert!(why("fn effect(at: vec2<f32>) -> vec3<f32> { return at; }").starts_with("line 1: "));
    let missing = "it has no fn effect(at: vec2<f32>) -> vec3<f32>";
    assert_eq!(why("fn effekt(at: vec2<f32>) -> vec3<f32> { return btm_world(at); }"), missing);
    assert_eq!(why("fn effect(at: vec2<f32>) -> vec4<f32> { return vec4<f32>(0.0); }"), missing);
    assert_eq!(why(""), missing);
    assert!(why("fn effect(at: vec2<f32>) -> vec3<f32> { if (at.x > 9.0) { discard; } return btm_world(at); }").contains("discard"));
    let large = "var<private> a: array<f32, 100000>;\nfn effect(at: vec2<f32>) -> vec3<f32> { return vec3<f32>(a[i32(at.x)]); }";
    assert!(why(large).contains("larger than 65536 bytes"), "{}", why(large));
    assert!(why(&" ".repeat(65537)).contains("larger than"));
    assert_eq!(checked(&[0xff]).unwrap_err(), "the file is not UTF-8 text");
}

#[test]
fn a_file_of_shapes_is_checked_before_it_runs() {
    let checked = |text: &str, corners, blend| check(text.as_bytes(), At::End, Draws::Shapes(corners, blend), false, false);
    let why = |text: &str| checked(text, 6, Blend::Over).unwrap_err();
    let (full, solid) = (format!("{RECTS}{PAINT}"), format!("{RECTS}fn paint(p: BtmPoint) -> BtmSolid {{ return BtmSolid(p.a, 9.0, vec3<f32>(0.0, 0.0, 1.0)); }}"));
    assert_eq!(checked(&full, 36, Blend::Add).unwrap().reads, Reads::default());
    assert_eq!(checked(&solid, 3, Blend::Solid).unwrap().reads, Reads::default());
    // in either function, and also one that only finds a corner's place
    assert!(checked(&full.replace("return p.a", "return vec4<f32>(btm_world(p.at), 1.0)"), 6, Blend::Over).unwrap().reads.world);
    assert!(checked(&full.replace("let r = btm_data(2 * shape)", "let r = btm_data(2 * shape) + btm_height(vec2<f32>(1.0))"), 6, Blend::Over).unwrap().reads.heights);
    // the example's
    let sparks = |file: &[u8], at| check(file, at, Draws::Shapes(6, Blend::Over), false, false).unwrap().reads;
    assert_eq!(sparks(include_bytes!("../../../mods/sparks/prints.wgsl"), At::Ground), Reads { cells: true, ..Reads::default() });
    assert_eq!(sparks(include_bytes!("../../../mods/sparks/sparks.wgsl"), At::World), Reads::default());
    let (corner, paint) = ("it has no fn corner(shape: i32, corner: i32) -> BtmCorner", "it has no fn paint(p: BtmPoint) -> vec4<f32>");
    assert_eq!((why(PAINT), why(RECTS), why(&solid)), (corner.into(), paint.into(), paint.into()));
    assert_eq!(checked(&full, 6, Blend::Solid).unwrap_err(), "it has no fn paint(p: BtmPoint) -> BtmSolid");
    assert_eq!(why(&full.replace("shape: i32, corner: i32", "shape: i32, corner: i32, more: i32")), corner);
    assert_eq!(why(INVERT), corner);
    assert!(why(&full.replace("return p.a", "return oops")).starts_with("line 7: "), "{}", why(&full.replace("return p.a", "return oops")));
    assert!(why(&full.replace("return p.a;", "if (p.at.x > 9.0) { discard; } return p.a;")).contains("discard"));
    for corners in [0, 4, 39] {
        assert_eq!(checked(&full, corners, Blend::Over).unwrap_err(), "a shape has 3 to 36 corners, by threes");
    }
}

#[test]
fn shapes_are_put_on_the_picture_as_their_part_says() {
    let Some(mut s) = Stage::new() else { return };
    let plain = s.frame(1, &[], |_| {});
    let ground = at(&plain, 1, 200, 100);
    // in the world's pixels, whose corner is at 128, 32 on the screen
    let half = ([20.0, 30.0, 60.0, 50.0], [1.0, 0.5, 0.0, 0.5]);
    let light = ([20.0, 30.0, 60.0, 50.0], [0.2, 0.2, 0.2, 1.0]);
    let mix = |f: fn(f32, f32, f32) -> f32, c: [f32; 4]| std::array::from_fn(|i| (f(ground[i] as f32 / 255.0, c[i], c[3]).clamp(0.0, 1.0) * 255.0).round() as u8);
    for scale in [1, 2] {
        let plain = s.frame(scale, &[], |_| {});
        for (blend, one, f) in [
            (Blend::Over, half, (|p, c, a| p * (1.0 - a) + c * a) as fn(f32, f32, f32) -> f32),
            (Blend::Solid, half, |p, c, a| p * (1.0 - a) + c * a),
            (Blend::Add, half, |p, c, a| p + c * a),
            (Blend::Max, light, |p, c, a| p.max(c * a)),
        ] {
            let paint = if blend == Blend::Solid { "fn paint(p: BtmPoint) -> BtmSolid { return BtmSolid(p.a, 9.0, vec3<f32>(0.0)); }" } else { PAINT };
            let pic = s.frame(scale, &[(&rects("R", paint, At::World, blend, &[one]), true)], |_| {});
            let want = mix(f, one.1);
            let k = scale as usize;
            for y in 0..480 * k {
                for x in 0..640 * k {
                    let i = (y * 640 * k + x) * 4;
                    // exactly the pixels between its sides
                    if (148 * k..188 * k).contains(&x) && (62 * k..82 * k).contains(&y) {
                        assert!(near([pic[i], pic[i + 1], pic[i + 2]], want) && pic[i + 3] == 255, "{blend:?} {x} {y}: {:?} {want:?}", &pic[i..i + 4]);
                    } else {
                        assert_eq!(pic[i..i + 4], plain[i..i + 4], "{blend:?} {x} {y}");
                    }
                }
            }
        }
    }
    assert_eq!((s.g.messages(), crate::gpu::take_failure()), (vec![], None));
}

#[test]
fn shapes_stay_in_the_world_and_a_place_that_is_no_number_draws_nothing() {
    let Some(mut s) = Stage::new() else { return };
    let plain = s.frame(1, &[], |_| {});
    let red = [1.0, 0.0, 0.0, 1.0];
    // over all sides of the world, and none of it over the interface
    let pic = s.frame(1, &[(&rects("Large", PAINT, At::End, Blend::Over, &[([-900.0, -900.0, 9000.0, 9000.0], red)]), true)], |_| {});
    for (i, (a, b)) in plain.as_chunks::<4>().0.iter().zip(pic.as_chunks::<4>().0).enumerate() {
        let (x, y) = (i % 640, i / 640);
        let world = (128..640).contains(&x) && (32..448).contains(&y) && !((300..340).contains(&x) && (200..220).contains(&y));
        assert_eq!(b, if world { &[255, 0, 0, 255] } else { a }, "{x} {y}");
    }
    let nowhere = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.1e6, -1.1e6, f32::MAX];
    let bad: Vec<_> = nowhere.iter().flat_map(|&v| (0..4).map(move |i| { let mut r = [10.0, 10.0, 200.0, 200.0]; r[i] = v; (r, red) })).collect();
    // of a rect with one side that is nowhere, no triangle has all its corners; numbers of the picture that are none are a colour yet
    let m = rects("Bad", PAINT, At::End, Blend::Over, &bad);
    assert!(s.frame(1, &[(&m, true)], |_| {}) == plain);
    // none, though numbers were sent; and more shapes than numbers, which are 0 there
    let mut m = rects("Few", PAINT, At::End, Blend::Over, &[([10.0, 10.0, 200.0, 200.0], red)]);
    m.4[0].2 = 0;
    assert!(s.frame(1, &[(&m, true)], |_| {}) == plain);
    m.4[0].2 = 1;
    let one = s.frame(1, &[(&m, true)], |_| {});
    m.4[0].2 = 4000;
    assert!(one != plain && s.frame(1, &[(&m, true)], |_| {}) == one);
    m.3.clear();
    assert!(s.frame(1, &[(&m, true)], |_| {}) == plain);
    // the count of both, by a shader that is sent no number
    let count = "fn corner(shape: i32, corner: i32) -> BtmCorner { return BtmCorner(vec2<f32>(f32(corner % 2), f32(corner / 2)) * 1000.0, vec4<f32>(f32(btm_shapes()), f32(btm_count()), f32(shape), 255.0) / 255.0, vec4<f32>(0.0), vec4<f32>(0.0)); }";
    let mut m = files("Count", &[&format!("{count}{PAINT}")]);
    m.4 = vec![(At::End, Draws::Shapes(3, Blend::Over), 7)];
    assert_eq!(at(&s.frame(1, &[(&m, true)], |_| {}), 1, 200, 100), [7, 0, 6]);
    assert_eq!((s.g.messages(), crate::gpu::take_failure()), (vec![], None));
}

#[test]
fn each_place_is_under_what_comes_after_it() {
    let Some(mut s) = Stage::new() else { return };
    let all = |name, at, c: [f32; 3]| rects(name, PAINT, at, Blend::Over, &[([0.0, 0.0, 512.0, 416.0], [c[0], c[1], c[2], 1.0])]);
    let (red, green, blue) = (all("G", At::Ground, [1.0, 0.0, 0.0]), all("W", At::World, [0.0, 1.0, 0.0]), all("E", At::End, [0.0, 0.0, 1.0]));
    // a unit, a mark on it, the black and the gray
    let draw = &mut |s: &mut Stage, at| match at {
        At::Ground => s.item("fill screen 140 60 160 80 90"),
        At::World => s.item("fill screen 200 100 240 140 30"),
        At::End => {
            s.item("fill screen 210 110 220 120 60");
            s.g.shows(Shows::Fog);
            s.item("fill screen 230 130 260 160 0");
            s.item("gray screen 400 280 500 380");
        }
    };
    // what a script draws on the ground, the ground, the unit, the mark, the black and the gray
    let places = [(150, 70), (600, 400), (205, 105), (215, 115), (235, 135), (450, 330)];
    let see = |s: &mut Stage, mods: &[(&Files, bool)], draw: &mut dyn FnMut(&mut Stage, At)| {
        let pic = s.staged(1, mods, draw);
        places.map(|(x, y)| at(&pic, 1, x, y))
    };
    let plain = see(&mut s, &[], draw);
    let (r, g, b) = ([255, 0, 0], [0, 255, 0], [0, 0, 255]);
    let gray = |s: &mut Stage, m: &Files, draw: &mut dyn FnMut(&mut Stage, At)| see(s, &[(m, true)], draw)[5];
    let (of_red, of_green) = (gray(&mut s, &red, draw), gray(&mut s, &green, draw));
    assert!([of_red, of_green].iter().all(|c| c[0] == c[1] && c[1] == c[2] && *c != plain[5]), "{of_red:?} {of_green:?}");
    assert_eq!(see(&mut s, &[(&red, true)], draw), [r, r, plain[2], plain[3], [0; 3], of_red]);
    assert_eq!(see(&mut s, &[(&green, true)], draw), [g, g, g, plain[3], [0; 3], of_green]);
    assert_eq!(see(&mut s, &[(&blue, true)], draw), [b; 6]);
    // the place counts and not the mods' order
    assert_eq!(see(&mut s, &[(&blue, true), (&green, true), (&red, true)], draw), [b; 6]);
    assert_eq!(see(&mut s, &[(&green, true), (&red, true)], draw), [g, g, g, plain[3], [0; 3], of_green]);
    // at one place it is the order of the mods, and what the later one reads is what the first drew
    let other = all("O", At::World, [1.0, 1.0, 0.0]);
    assert_eq!(see(&mut s, &[(&green, true), (&other, true)], draw)[1], [255, 255, 0]);
    assert_eq!(see(&mut s, &[(&other, true), (&green, true)], draw)[1], g);
    // an effect under a unit, which is not in what it reads
    let mut invert = files("I", &[INVERT]);
    invert.4 = vec![(At::Ground, Draws::Effect, 0)];
    let not = |c: [u8; 3]| c.map(|v| 255 - v);
    let seen = see(&mut s, &[(&invert, true)], draw);
    assert!(near(seen[0], not(plain[0])) && near(seen[1], not(plain[1])) && seen[2..5] == plain[2..5], "{seen:?} {plain:?}");
    assert_eq!(see(&mut s, &[(&invert, true), (&red, true)], draw)[1], r);
    assert_eq!(see(&mut s, &[(&red, true), (&invert, true)], draw)[1], [0, 255, 255]);
    assert_eq!((s.g.messages(), crate::gpu::take_failure()), (vec![], None));
}

/// What is drawn on the world's things is under the fog, but what is read there could be drawn beside it.
#[test]
fn a_shader_on_the_things_cannot_read_what_the_fog_will_hide() {
    let world = |text: &str, draws| check(text.as_bytes(), At::World, draws, false, false).map(|c| c.reads);
    let copies = format!("{RECTS}fn paint(p: BtmPoint) -> vec4<f32> {{ return vec4<f32>(btm_world(p.at + 50.0), 1.0); }}");
    for (text, draws) in [(INVERT, Draws::Effect), (&copies, Draws::Shapes(6, Blend::Over))] {
        assert_eq!(world(text, draws).unwrap_err(), "it reads btm_world, which a shader at \"world\" can't: the picture has no fog there yet");
        assert!([At::Ground, At::End].iter().all(|at| check(text.as_bytes(), *at, draws, false, false).is_ok()));
    }
    assert!(world(HEIGHT_SEEN, Draws::Effect).unwrap().heights && world(&format!("{RECTS}{PAINT}"), Draws::Shapes(6, Blend::Over)).is_ok());
}

#[test]
fn shapes_and_effects_read_the_picture_as_it_is_so_far() {
    let Some(mut s) = Stage::new() else { return };
    // each adds a part, so that the order shows in the sum
    let reads = "fn paint(p: BtmPoint) -> vec4<f32> { return vec4<f32>(btm_world(p.at) * 0.5 + p.a.rgb, 1.0); }";
    let one = |paint, blend| rects("R", paint, At::End, blend, &[([0.0, 0.0, 512.0, 416.0], [0.2, 0.0, 0.1, 1.0])]);
    let texts = [INVERT.to_string(), format!("{RECTS}{reads}"), format!("{RECTS}{PAINT}"), "fn effect(at: vec2<f32>) -> vec3<f32> { return vec3<f32>(0.5, 0.25, 0.1); }".to_string()];
    let kinds = [Draws::Effect, Draws::Shapes(6, Blend::Over), Draws::Shapes(6, Blend::Add), Draws::Effect];
    let does: [fn([f32; 3]) -> [f32; 3]; 4] = [
        |p| p.map(|v| 1.0 - v),
        |p| [p[0] * 0.5 + 0.2, p[1] * 0.5, p[2] * 0.5 + 0.1],
        |p| [(p[0] + 0.2).min(1.0), p[1], (p[2] + 0.1).min(1.0)],
        |_| [0.5, 0.25, 0.1],
    ];
    let start = [50.0, 25.0, 94.0].map(|v: f32| v / 255.0);
    // all the orders of three of them, in one mod
    for order in (0..64).map(|i| [i % 4, i / 4 % 4, i / 16]) {
        let mut m = files("M", &order.map(|i| &texts[i][..]));
        m.3 = one(PAINT, Blend::Over).3;
        m.4 = order.iter().map(|&i| (At::End, kinds[i], 1)).collect();
        let pic = s.frame(1, &[(&m, true)], |_| {});
        let want = order.iter().fold(start, |p, &i| does[i](p)).map(|v| (v * 255.0).round() as u8);
        let got = at(&pic, 1, 200, 100);
        assert!(got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 3), "{order:?}: {got:?} {want:?}");
        assert_eq!(at(&pic, 1, 310, 210), [77, 38, 27]);
    }
    assert_eq!((s.g.messages(), crate::gpu::take_failure()), (vec![], None));
}

#[test]
fn solid_shapes_give_their_height_to_the_shaders_after_them() {
    let Some(mut s) = Stage::new() else { return };
    let solid = |height: &str| format!("fn paint(p: BtmPoint) -> BtmSolid {{ return BtmSolid(p.a, {height}, vec3<f32>(0.0, 0.0, 1.0)); }}");
    let heights = files("Heights", &[HEIGHT_SEEN]);
    let gray = |v: u8| [v; 3];
    // one that covers, one that hardly does, and one under the black
    let three = [([20.0, 30.0, 60.0, 50.0], [1.0, 0.0, 0.0, 1.0]), ([80.0, 30.0, 120.0, 50.0], [1.0, 0.0, 0.0, 0.25]), ([140.0, 30.0, 180.0, 50.0], [1.0; 4])];
    let black = |s: &mut Stage, at| if at == At::End {
        s.g.shows(Shows::Fog);
        s.item("fill screen 268 32 310 82 0");
    };
    for scale in [1, 2] {
        let fixed = rects("S", &solid("90.0"), At::World, Blend::Solid, &three);
        let pic = s.staged(scale, &[(&fixed, true), (&heights, true)], &mut { black });
        let see = |x, y| at(&pic, scale as usize, x, y);
        assert!(near(see(150, 70), gray(90)) && near(see(210, 70), gray(40)) && near(see(150, 100), gray(40)), "{:?} {:?}", see(150, 70), see(210, 70));
        assert_eq!(see(275, 70), gray(0));
        // it reads the heights that it changes, as they were
        let raised = rects("S", &solid("btm_height(p.at) + 60.0"), At::World, Blend::Solid, &[three[0], three[0]]);
        let pic = s.staged(scale, &[(&raised, true), (&heights, true)], &mut { black });
        assert!(near(at(&pic, scale as usize, 150, 70), gray(100)), "{:?}", at(&pic, scale as usize, 150, 70));
        // the next one adds to them
        let pic = s.staged(scale, &[(&raised, true), (&raised, true), (&heights, true)], &mut { black });
        assert!(near(at(&pic, scale as usize, 150, 70), gray(160)), "{:?}", at(&pic, scale as usize, 150, 70));
        // which way they face, what they are and that no fog is on them; the same with a reader of these alone
        let faces = files("Faces", &["fn effect(at: vec2<f32>) -> vec3<f32> { return select(btm_normal(at) * 0.5 + 0.5, vec3<f32>(f32(btm_kind(at)) * 10.0, f32(btm_sight(at)) * 50.0, btm_ground(at)) / 255.0, floor(at.y) % 2.0 == 0.0); }"]);
        let turned = |n: &str| rects("S", &solid("90.0").replace("vec3<f32>(0.0, 0.0, 1.0)", n), At::World, Blend::Solid, &three);
        for (n, want) in [("vec3<f32>(0.0, 0.0, 7.0)", [128, 128, 255]), ("vec3<f32>(-2.0, 0.0, 0.0)", [0, 128, 128]), ("vec3<f32>(0.0)", [128, 255, 128])] {
            for more in [&[][..], &[(&heights, false)], &[(&heights, true)]] {
                let (m, mut mods) = (turned(n), more.to_vec());
                mods.extend([(&m, true), (&faces, true)]);
                let pic = s.staged(scale, &mods, &mut { black });
                let see = |x, y| at(&pic, scale as usize, x, y);
                assert!(near(see(150, 71), want), "{n}: {:?}", see(150, 71));
                assert_eq!((see(150, 70), see(150, 100), see(275, 70)), ([BTM_MOD * 10, 100, 40], [10, 100, 40], [0, 0, 120]));
                // the ground is flat there
                assert!(near(see(210, 71), [128, 255, 128]));
            }
        }
        let nan = rects("S", &solid("p.a.x / (p.a.x - 1.0)"), At::World, Blend::Solid, &three[..1]);
        let pic = s.staged(scale, &[(&nan, true), (&heights, true)], &mut { black });
        assert_eq!(at(&pic, scale as usize, 150, 70), gray(0));
    }
    assert_eq!((s.g.messages(), crate::gpu::take_failure()), (vec![], None));
}

#[test]
fn how_many_shapes_there_are_changes_nothing_of_what_the_world_is_drawn_with() {
    let Some(mut s) = Stage::new() else { return };
    let heights = files("Heights", &[HEIGHT_SEEN]);
    let (one, kind) = ([([20.0, 30.0, 60.0, 50.0], [1.0; 4])], "fn paint(p: BtmPoint) -> vec4<f32> { return p.a * f32(btm_kind(p.at)); }");
    let solid = "fn paint(p: BtmPoint) -> BtmSolid { return BtmSolid(p.a, 9.0, vec3<f32>(0.0)); }";
    for (paint, blend, units) in [(kind, Blend::Add, false), (solid, Blend::Solid, true)] {
        // none in the first frame, as before the first explosion
        for all in [&one[..0], &one[..]] {
            let shapes = rects("S", paint, At::World, blend, all);
            s.frame(1, &[(&shapes, true), (&heights, true)], |_| {});
            assert_eq!(s.g.reads, Reads { heights: true, faces: true, units, ..Reads::default() });
        }
    }
    assert_eq!((s.g.messages(), crate::gpu::take_failure()), (vec![], None));
}

#[test]
fn a_solid_shape_is_no_unit_and_nothing_lies_over_it() {
    let Some(mut s) = Stage::new() else { return };
    s.r.pics.insert("@smoke".into(), Rc::new(Picture { w: 20, h: 20, transparent: 9, pix: vec![60; 400], ..Default::default() }));
    // as red as the number of the unit that it is drawn on, twice at one place, and one that hardly covers
    let paint = "fn paint(p: BtmPoint) -> BtmSolid { return BtmSolid(vec4<f32>(f32(btm_unit(p.at)) / 255.0, 0.0, 0.0, p.a.a), 90.0, vec3<f32>(0.0, 1.0, 0.0)); }";
    let (covers, hardly) = (([20.0, 30.0, 60.0, 50.0], [1.0; 4]), ([80.0, 30.0, 120.0, 50.0], [0.25; 4]));
    let solid = rects("S", paint, At::World, Blend::Solid, &[covers, covers, hardly]);
    let told = "fn effect(at: vec2<f32>) -> vec3<f32> { return select(btm_world(at), vec3<f32>(f32(btm_unit(at)), f32(btm_over(at)) * 10.0, f32(btm_kind(at)) * 10.0) / 255.0, floor(at.y) % 2.0 == 0.0); }";
    let told = files("Told", &[told]);
    for scale in [1, 2] {
        let pic = s.staged(scale, &[(&solid, true), (&told, true)], &mut |s, at| if at == At::World {
            s.g.shows(Shows::Thing(90, Is::Unit));
            s.g.units(vec![200]);
            s.item("fill screen 140 60 260 100 30");
            s.g.shows(Shows::Over(Over::Smoke));
            s.item("sprite_blend screen 128 32 640 448 @smoke 160 60");
            s.item("sprite_blend screen 128 32 640 448 @smoke 215 60");
            s.g.shows(Shows::Other);
        });
        let see = |x, y| at(&pic, scale as usize, x, y);
        assert_eq!([see(170, 70), see(155, 70), see(225, 70), see(170, 90)], [[0, 0, BTM_MOD * 10], [0, 0, BTM_MOD * 10], [200, 20, 20], [200, 0, 20]]);
        assert_eq!(see(170, 71), [200, 0, 0]);
    }
    assert_eq!((s.g.messages(), crate::gpu::take_failure()), (vec![], None));
}

#[test]
fn an_error_at_a_place_leaves_the_ones_after_it() {
    let Some(mut s) = Stage::new() else { return };
    let corner = |name, at, x: f32, c: [f32; 4]| rects(name, PAINT, at, Blend::Over, &[([x, 0.0, x + 20.0, 20.0], c)]);
    let (ground, world, end) = (corner("G", At::Ground, 0.0, [1.0; 4]), corner("W", At::World, 40.0, [1.0; 4]), files("E", &[INVERT]));
    let mods = [(&ground, true), (&world, true), (&end, true)];
    let without = [&mods[1..], &[mods[0], mods[2]], &mods[..2]].map(|mods| s.frame(1, mods, |_| {}));
    for (faulty, name) in ["G", "W", "E"].iter().enumerate() {
        s.frame(1, &[], |_| {});
        s.frame(1, &mods, |_| {});
        s.g.effects.as_mut().unwrap().mods[faulty].shaders[0].pipes.as_ref().unwrap().own.destroy();
        // in the very frame too: no shader before it at its place was read by it
        assert!(s.frame(1, &mods, |_| {}) == without[faulty], "{name}");
        let said = s.g.messages();
        assert!(said.len() == 1 && said[0].starts_with(&format!("mod {name}: the shader a.wgsl is off: the graphics adapter ")), "{said:?}");
        assert!(s.frame(1, &mods, |_| {}) == without[faulty]);
    }
    assert_eq!(crate::gpu::take_failure(), None);
}

#[test]
fn a_shader_reads_what_a_script_sent_it_for_the_frame() {
    let Some(mut s) = Stage::new() else { return };
    // the count, the sum of the values, and what is past them on both sides
    let sum = "fn effect(at: vec2<f32>) -> vec3<f32> {
        var all = btm_data(-1) + btm_data(btm_count()) + btm_data(256);
        for (var i = 0; i < btm_count(); i++) { all += btm_data(i); }
        return vec3<f32>(f32(btm_count()), all.x + all.y, all.z + all.w) / 255.0;
    }";
    let mut m = files("Sum", &[sum]);
    let see = |s: &mut Stage, m: &Files| {
        let pic = s.frame(1, &[(m, true)], |_| {});
        at(&pic, 1, 200, 100)
    };
    let buffers = |s: &Stage| s.g.effects.as_ref().unwrap().mods[0].shaders.iter().filter(|s| s.sent.is_some()).count();
    assert_eq!((see(&mut s, &m), buffers(&s)), ([0; 3], 0));
    m.3 = [1.0f32, 2.0, 3.0, 4.0, 10.0, 20.0, 30.0, 40.0].iter().flat_map(|v| v.to_le_bytes()).collect();
    assert!(near(see(&mut s, &m), [2, 33, 77]));
    m.3 = [0.25f32; 1024].iter().flat_map(|v| v.to_le_bytes()).collect();
    assert_eq!(see(&mut s, &m), [255, 128, 128]);
    m.3.clear();
    assert_eq!(see(&mut s, &m), [0; 3]);
    assert_eq!((s.g.became(0, 0), s.g.became(0, 1)), (Some(Became::Runs), None));
    assert_eq!(crate::gpu::take_failure(), None);
}

#[test]
fn a_broken_shader_is_off_with_a_message_and_the_others_run() {
    let Some(mut s) = Stage::new() else { return };
    let plain = s.frame(1, &[], |_| {});
    // the first is no WGSL; only the adapter refuses the second, which asks for a picture that btm doesn't give
    let own = "@group(0) @binding(99) var mine: texture_2d<f32>;\nfn effect(at: vec2<f32>) -> vec3<f32> { return textureLoad(mine, vec2<i32>(at), 0).rgb; }";
    let (broken, asks, invert) = (files("Broken", &["fn effect("]), files("Asks", &[own]), files("Invert", &[INVERT]));
    assert!(s.frame(1, &[(&broken, true), (&asks, true)], |_| {}) == plain);
    let said = s.g.messages();
    assert_eq!(said.len(), 2, "{said:?}");
    assert_eq!((s.g.became(0, 0), s.g.became(1, 0)), (Some(Became::Failed), Some(Became::Failed)));
    assert!(said[0].starts_with("mod Broken: the shader a.wgsl is off: after its last line: "), "{said:?}");
    assert!(said[1].starts_with("mod Asks: the shader a.wgsl is off: the graphics adapter refuses it: "), "{said:?}");
    let good = s.frame(1, &[(&invert, true)], |_| {});
    assert!(good != plain);
    assert!(s.frame(1, &[(&broken, true), (&invert, true)], |_| {}) == good);
    assert_eq!(crate::gpu::take_failure(), None);
}

#[test]
fn an_error_while_a_shader_runs_switches_off_its_mod_alone() {
    let Some(mut s) = Stage::new() else { return };
    let half = "fn effect(at: vec2<f32>) -> vec3<f32> { return btm_world(at) * 0.5; }";
    let (invert, half, heights) = (files("Invert", &[INVERT]), files("Half", &[half]), files("Heights", &[HEIGHT_SEEN]));
    let only_half = s.frame(1, &[(&half, true)], |_| {});
    let plain = s.frame(1, &[], |_| {});
    // first and last of the two: a buffer that is gone stands for any fault of the adapter
    for faulty in 0..2 {
        let mods = if faulty == 0 { [(&invert, true), (&half, true)] } else { [(&half, true), (&invert, true)] };
        s.frame(1, &[], |_| {});
        s.frame(1, &mods, |_| {});
        s.g.effects.as_mut().unwrap().mods[faulty].shaders[0].pipes.as_ref().unwrap().own.destroy();
        assert!(s.frame(1, &mods, |_| {}) == plain);
        let said = s.g.messages();
        assert!(said.len() == 1 && said[0].starts_with("mod Invert: the shader a.wgsl is off: the graphics adapter "), "{said:?}");
        assert!(s.frame(1, &mods, |_| {}) == only_half);
        assert_eq!((s.g.became(faulty, 0), s.g.became(1 - faulty, 0)), (Some(Became::Failed), Some(Became::Runs)));
    }
    // a picture of the heights that the adapter can't make
    // also for a shader that isn't in use, and when that leaves none to run in the middle of a frame
    for on in [true, false] {
        s.frame(1, &[], |_| {});
        s.frame(1, &[(&heights, true), (&heights, false)], |_| {});
        s.g.drop_heights("no memory");
        let mut fx = s.g.effects.take().unwrap();
        fx.worlds.clear();
        assert_eq!(fx.draw((&s.g.device, &s.g.queue), (&s.g.on.screen.flat, 1), &Given::default(), At::End, &World { rect: WORLD, camera: (384, 0), time: 2.0 }, 0), Ok(None));
        s.g.effects = Some(fx);
        assert_eq!(s.g.messages(), ["mod Heights: the shader a.wgsl is off: no memory"; 2]);
        assert!(s.frame(1, &[(&heights, on), (&heights, true)], |_| {}) == plain);
    }
    assert_eq!(crate::gpu::take_failure(), None);
}

#[test]
fn the_heights_tell_nothing_that_the_fog_hides() {
    let Some(mut s) = Stage::new() else { return };
    let (heights, same) = (files("Heights", &[HEIGHT_SEEN]), files("Same", &[SAME]));
    let gray = |v: u8| [v; 3];
    // a thing at a height of 90, and one that the player doesn't see
    let things = |s: &mut Stage, unseen: bool| {
        s.g.shows(Shows::Thing(90, Is::Unit));
        s.item("fill screen 140 300 160 320 30");
        // over the edge of the black
        s.item("fill screen 190 300 210 320 30");
        if unseen {
            s.g.shows(Shows::Other);
            s.item("fill screen 210 330 230 350 30");
            s.item("fill screen 410 330 430 350 30");
        }
        s.g.shows(Shows::Fog);
        s.item("fill screen 200 280 300 380 0");
        s.item("gray screen 400 280 500 380");
    };
    let pic = s.frame(1, &[(&heights, true)], |s| things(s, false));
    // the cells before 32 are 40 high and the ones after are 120
    assert!(near(at(&pic, 1, 170, 150), gray(40)) && near(at(&pic, 1, 600, 150), gray(120)), "{:?}", at(&pic, 1, 600, 150));
    assert!(near(at(&pic, 1, 150, 310), gray(90)) && near(at(&pic, 1, 195, 310), gray(90)));
    assert_eq!((at(&pic, 1, 205, 310), at(&pic, 1, 250, 330)), (gray(0), gray(0)));
    assert!(near(at(&pic, 1, 450, 330), gray(120)));
    let hidden = s.frame(1, &[(&heights, true)], |s| things(s, true));
    assert!(hidden == pic);
    // under the black, the colours don't tell either
    let colours = [false, true].map(|unseen| s.frame(1, &[(&same, true)], |s| things(s, unseen)));
    let black = |p: &[u8]| (280..380).flat_map(|y| (200..300).map(move |x| (x, y))).all(|(x, y)| at(p, 1, x, y) == gray(0));
    assert!(black(&colours[0]) && black(&colours[1]));
    assert_eq!(crate::gpu::take_failure(), None);
}

/// A model of one flat face 40 pixels wide and 20 high above its place, seen from both sides.
fn flat_model() -> btm_raster::formats::Model {
    let mut d = vec![0u8; 52];
    let words = |at: &[(usize, i32)], d: &mut Vec<u8>| at.iter().for_each(|(o, v)| d[*o..*o + 4].copy_from_slice(&v.to_le_bytes()));
    let (vertices, faces, corners) = (52, 100, 164);
    words(&[(0, 1), (4, 4), (8, 2), (12, -1), (28, 180), (36, vertices), (40, faces)], &mut d);
    for [x, z] in [[-20, -20], [20, -20], [20, 20], [-20, 20]] {
        d.extend([x, 20, z].iter().flat_map(|v: &i32| (v << 16).to_le_bytes()));
    }
    for i in 0..2 {
        d.extend([30, 4, 0, corners + 8 * i, 0, 0, 0, 1].iter().flat_map(|v: &i32| v.to_le_bytes()));
    }
    d.extend([0u16, 1, 2, 3, 3, 2, 1, 0].iter().flat_map(|v| v.to_le_bytes()));
    d.extend(*b"p\0");
    Model::parse(&d).unwrap()
}

#[test]
fn a_model_gives_the_height_of_its_surface_unless_it_is_cloaked() {
    let Some(mut s) = Stage::new() else { return };
    s.r.models.insert("flat".into(), Some(Rc::new(flat_model())));
    let heights = files("Heights", &[HEIGHT_SEEN]);
    let model = |s: &mut Stage, cloak: u8| {
        s.g.shows(Shows::Thing(60, Is::Unit));
        let (up, key) = (60 << 16, format!("u{cloak}"));
        let line = format!("model screen 128 32 640 448 x flat 200 200 0 {up} 0 0 0 0 0 0 {cloak} 0,3f800000,0 {key} n z p,1,0,0,0,0,0,0");
        let tk: Vec<&str> = line.split(' ').collect();
        s.g.model(&mut s.r, &tk, 0, &[]);
    };
    let solid = s.frame(1, &[(&heights, true)], |s| model(s, 0));
    let cloaked = s.frame(1, &[(&heights, true)], |s| model(s, 1));
    // the face is drawn half its height above its place
    assert!(near(at(&solid, 1, 200, 190), [80; 3]), "{:?}", at(&solid, 1, 200, 190));
    assert!(near(at(&cloaked, 1, 200, 190), [40; 3]), "{:?}", at(&cloaked, 1, 200, 190));
    assert_eq!(crate::gpu::take_failure(), None);
}

#[test]
fn only_the_mod_that_stays_slow_is_switched_off() {
    let ms = Duration::from_millis;
    let mut slow = Slow::default();
    // one slow frame in two never adds up, and a long pause counts as a short one
    assert!((0..1000).all(|i| !slow.measured(ms(if i % 2 == 0 { 50 } else { 1 }), SLOW, ms(33))));
    assert!(!slow.measured(ms(50), SLOW, ms(60000)));
    let mut slow = Slow::default();
    let frames = (1..).find(|_| slow.measured(ms(11), SLOW, ms(33))).unwrap();
    assert_eq!(frames, 91);
    let slow_after = |on, took| {
        let mut slow = Slow::default();
        (0..1000).any(|_| slow.measured(ms(took), limit_on(on), ms(33)))
    };
    use wgpu::DeviceType as T;
    assert!(!slow_after(T::DiscreteGpu, 19) && slow_after(T::DiscreteGpu, 21));
    for on in [T::IntegratedGpu, T::VirtualGpu, T::Cpu, T::Other] {
        assert!(!slow_after(on, 9) && slow_after(on, 11), "{on:?}");
    }

    let Some(mut s) = Stage::new() else { return };
    let (a, b) = (files("A", &[INVERT]), files("B", &["fn effect(at: vec2<f32>) -> vec3<f32> { return btm_world(at) * 0.5; }"]));
    let both = s.frame(1, &[(&a, true), (&b, true)], |_| {});
    let only_b = s.frame(1, &[(&a, false), (&b, true)], |_| {});
    s.frame(1, &[(&a, true), (&b, true)], |_| {});
    let fx = s.g.effects.as_mut().unwrap();
    if fx.mods[0].timer.is_none() {
        eprintln!("the adapter has no timestamps: not checked");
        assert_eq!(s.g.may_take(0), None);
        return;
    }
    let limit = limit_on(s.g.device.adapter_info().device_type);
    assert_eq!((fx.limit, s.g.may_take(0), s.g.may_take(1), s.g.may_take(2)), (limit, Some(limit), Some(limit), None));
    let fx = s.g.effects.as_mut().unwrap();
    // any time is too long now, and A was slow for long already
    fx.limit = Duration::ZERO;
    fx.mods[0].slow = Slow(SUSTAINED);
    let mut said = Vec::new();
    for _ in 0..100 {
        s.frame(1, &[(&a, true), (&b, true)], |_| {});
        said.extend(s.g.messages());
        if !said.is_empty() {
            break;
        }
    }
    assert!(said.len() == 1 && said[0].starts_with("mod A: its shaders are off"), "{said:?}");
    assert_eq!((s.g.became(0, 0), s.g.became(1, 0)), (Some(Became::Slow), Some(Became::Runs)));
    s.g.effects.as_mut().unwrap().limit = limit;
    assert!(s.frame(1, &[(&a, true), (&b, true)], |_| {}) == only_b);
    // switched off and on again, it runs
    s.frame(1, &[(&a, false), (&b, true)], |_| {});
    assert!(s.frame(1, &[(&a, true), (&b, true)], |_| {}) == both);

    // a frame's time counts in the next one, though that has no shapes, and that one took none
    let some = rects("C", PAINT, At::World, Blend::Over, &[([0.0, 0.0, 500.0, 400.0], [1.0; 4])]);
    let none = Files("C", some.1.clone(), vec![], vec![], vec![(some.4[0].0, some.4[0].1, 0)]);
    let slowness = |s: &mut Stage, m: &Files, slow| {
        let fx = s.g.effects.as_mut().unwrap();
        (fx.limit, fx.mods[0].slow) = (Duration::ZERO, Slow(slow));
        s.g.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        std::thread::sleep(ms(5));
        s.frame(1, &[(m, true)], |_| {});
        s.g.effects.as_ref().unwrap().mods[0].slow.0
    };
    s.frame(1, &[(&some, true)], |_| {});
    assert_eq!(s.g.took(0), None);
    assert!(slowness(&mut s, &none, ms(1000)) > ms(1000));
    assert!(s.g.took(0) > Some(Duration::ZERO));
    assert!(slowness(&mut s, &none, ms(1000)) < ms(1000));
    assert_eq!(s.g.took(0), Some(Duration::ZERO));
    s.frame(1, &[(&none, false)], |_| {});
    assert_eq!(s.g.took(0), None);
    assert_eq!(crate::gpu::take_failure(), None);
}

/// How long the adapter takes for many shapes, on a world of 1536 by 1248 pixels, about as many as a view of 1920 by 1080 has.
#[test]
#[ignore = "a measurement"]
fn how_long_many_shapes_take() {
    let Some(mut s) = Stage::new() else { return };
    let soft = "fn paint(p: BtmPoint) -> vec4<f32> { return vec4<f32>(p.a.rgb, p.a.a * smoothstep(0.0, 1.0, fract(p.at.x))); }";
    let solid = "fn paint(p: BtmPoint) -> BtmSolid { return BtmSolid(p.a, btm_height(p.at) + 1.0, vec3<f32>(0.0, 1.0, 0.0)); }";
    for (n, side, blend) in [(8192, 6, Blend::Over), (8192, 6, Blend::Add), (8192, 6, Blend::Solid), (2048, 64, Blend::Over), (2048, 64, Blend::Add), (2048, 64, Blend::Solid)] {
        let all = (0..n).map(|i| {
            let [x, y] = [i * 7919 % 512, i * 104729 % 416].map(|v| v as f32);
            ([x, y, x + side as f32, y + side as f32], [0.5, 0.4, 0.3, 0.5])
        });
        let mut mods = vec![rects("Many", if blend == Blend::Solid { solid } else { soft }, At::World, blend, &all.collect::<Vec<_>>())];
        mods.push(files("Reads", &[HEIGHT_SEEN]));
        let mods: Vec<_> = mods.iter().map(|m| (m, true)).collect();
        let mut took = Vec::new();
        for _ in 0..30 {
            s.frame(3, &mods, |_| {});
            s.g.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            let ns = s.g.queue.get_timestamp_period();
            took.extend(s.g.effects.as_mut().unwrap().mods[0].timer.as_mut().and_then(|t| t.take(ns)));
        }
        took.sort();
        let ms = |i: usize| took.get(i).map_or(0.0, |t| t.as_secs_f64() * 1e3);
        eprintln!("{n} of {side} by {side}, {blend:?}: {:.2} ms in the middle, {:.2} ms at most", ms(took.len() / 2), ms(took.len().saturating_sub(1)));
    }
    assert_eq!(crate::gpu::take_failure(), None);
}

#[test]
fn a_renderer_made_anew_runs_shaders_as_the_one_before() {
    let Some(mut s) = Stage::new() else { return };
    assert!(s.g.runs_shaders() && s.g.anew(&[0; 1024]).runs_shaders());
    s.g.effects = None;
    assert!(!s.g.anew(&[0; 1024]).runs_shaders());
}
