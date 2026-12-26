//! The shaders of mods, on made pictures. The tests of the drawing need a graphics adapter and say so where there is none;
//! WGPU_BACKEND and WGPU_ADAPTER_NAME choose it.
use std::rc::Rc;
use std::sync::Arc;

use btm_raster::formats::{Model, Picture, Tnt};
use btm_raster::raster::Renderer;
use btm_raster::{tables::Tables, vfs::Vfs};

use super::super::{windowless, GpuRenderer, Is, Shows};
use super::*;

#[path = "inputs_test.rs"]
mod inputs;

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

/// A mod with these files and settings, and what its script sends each file.
struct Files(&'static str, Vec<Arc<Vec<u8>>>, Vec<i32>, Vec<u8>);

fn files(name: &'static str, texts: &[&str]) -> Files {
    Files(name, texts.iter().map(|t| Arc::new(t.as_bytes().to_vec())).collect(), vec![], vec![])
}

impl Stage {
    fn new() -> Option<Stage> {
        let Ok((adapter, device, queue)) = windowless() else {
            eprintln!("no graphics adapter: not checked");
            return None;
        };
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
        self.g.begin(&mut self.r, scale, 1);
        let shaders = |m: &'static str, on, data| move |t| ModShader { name: m, text: t, on, data };
        let mods: Vec<_> = mods.iter().map(|(m, on)| ModEffects { name: m.0, settings: &m.2, shaders: m.1.iter().map(shaders("a.wgsl", *on, &m.3[..])).collect() }).collect();
        self.g.set_effects(&mods, false, "screen");
        self.item("fill screen 0 0 640 480 200");
        self.item("terrain screen 128 32 640 448 m 384 0");
        world(self);
        self.g.shows(Shows::Other);
        self.g.run_effects(&World { rect: WORLD, camera: (384, 0), time: 2.0 });
        self.item("fill screen 300 200 340 220 77");
        self.g.finish(None);
        self.g.read_shown()
    }
}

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
        let f = |m: &Files| m.1.clone();
        let texts = m.map(f).unwrap_or_default();
        let mods: Vec<_> = m.iter().map(|m| ModEffects { name: m.0, settings: &[], shaders: texts.iter().map(|t| ModShader { name: "a.wgsl", text: t, on: true, data: &[] }).collect() }).collect();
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
        s.g.run_effects(&World { rect: view, camera: (384, 0), time: 2.0 });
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
    let interface = |s: &mut Stage| {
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
            interface(&mut s);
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
    let why = |text: &str| check(text.as_bytes()).unwrap_err();
    assert!(!check(INVERT.as_bytes()).unwrap().reads.heights);
    assert!(check(include_bytes!("../../../mods/dusk/dusk.wgsl")).unwrap().reads.heights);
    assert!(check(HEIGHT_SEEN.as_bytes()).unwrap().reads.heights);
    // through a function of the mod's, and with the byte order mark an editor may leave
    let through = "\u{feff}fn h(p: vec2<f32>) -> f32 { return btm_height(p); }\nfn effect(at: vec2<f32>) -> vec3<f32> { return vec3<f32>(h(at)); }";
    assert!(check(through.as_bytes()).unwrap().reads.heights);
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
    assert_eq!(check(&[0xff]).unwrap_err(), "the file is not UTF-8 text");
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
        s.g.effects.as_mut().unwrap().mods[faulty].shaders[0].own.destroy();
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
        assert_eq!(fx.draw((&s.g.device, &s.g.queue), &s.g.on.screen.flat, 1, &Given::default(), &World { rect: WORLD, camera: (384, 0), time: 2.0 }, 0), Ok(None));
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

    let Some(mut s) = Stage::new() else { return };
    let (a, b) = (files("A", &[INVERT]), files("B", &["fn effect(at: vec2<f32>) -> vec3<f32> { return btm_world(at) * 0.5; }"]));
    let both = s.frame(1, &[(&a, true), (&b, true)], |_| {});
    let only_b = s.frame(1, &[(&a, false), (&b, true)], |_| {});
    s.frame(1, &[(&a, true), (&b, true)], |_| {});
    let fx = s.g.effects.as_mut().unwrap();
    if fx.mods[0].timer.is_none() {
        eprintln!("the adapter has no timestamps: not checked");
        return;
    }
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
    s.g.effects.as_mut().unwrap().limit = SLOW;
    assert!(s.frame(1, &[(&a, true), (&b, true)], |_| {}) == only_b);
    // switched off and on again, it runs
    s.frame(1, &[(&a, false), (&b, true)], |_| {});
    assert!(s.frame(1, &[(&a, true), (&b, true)], |_| {}) == both);
    assert_eq!(crate::gpu::take_failure(), None);
}

#[test]
fn a_renderer_made_anew_runs_shaders_as_the_one_before() {
    let Some(mut s) = Stage::new() else { return };
    assert!(s.g.runs_shaders() && s.g.anew(&[0; 1024]).runs_shaders());
    s.g.effects = None;
    assert!(!s.g.anew(&[0; 1024]).runs_shaders());
}
