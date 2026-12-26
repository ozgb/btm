//! Models and pictures drawn as scripts have them, on a flat map. They need a graphics adapter and say so where there is none;
//! WGPU_BACKEND and WGPU_ADAPTER_NAME choose it.
use std::f32::consts::FRAC_PI_2;
use std::rc::Rc;
use std::sync::Arc;

use btm_raster::formats::{Model, Picture, Tnt};
use btm_raster::raster::Renderer;
use btm_raster::{tables::Tables, vfs::Vfs};

use super::super::{windowless, At, Draws, GpuRenderer, Is, ModEffects, ModPicture, ModShader, Over, Shows, Size, World};
use super::*;

const VIEW: [i32; 4] = [128, 32, 640, 448];
const HEIGHT_SEEN: &str = "fn effect(at: vec2<f32>) -> vec3<f32> { return vec3<f32>(btm_height(at) / 255.0); }";
/// The picture as it is, by a shader that has the heights drawn.
const COLOURS_SEEN: &str = "fn effect(at: vec2<f32>) -> vec3<f32> { return btm_world(at) + min(btm_height(at), 0.0); }";
/// The same by one that has the numbers of the units and the directions drawn too.
const ALL_SEEN: &str = "fn effect(at: vec2<f32>) -> vec3<f32> { return btm_world(at) + min(btm_height(at) + f32(btm_unit(at) + btm_kind(at)), 0.0); }";
/// The number of the unit, the kind of what shows and what lies over it, each times 10.
const TOLD_SEEN: &str = "fn effect(at: vec2<f32>) -> vec3<f32> { return vec3<f32>(vec3<i32>(btm_unit(at), btm_kind(at), btm_over(at)) * 10) / 255.0; }";
/// Which way it faces, with 128 for 0. The ground and a picture have the two after it.
const WAY_SEEN: &str = "fn effect(at: vec2<f32>) -> vec3<f32> { return btm_normal(at) * 0.5 + 0.5; }";
const UPWARD: [u8; 3] = [128, 255, 128];
const TO_VIEWER: [u8; 3] = [128, 242, 185];
/// The colours of the ground, of what stands on it and of a shadow, and half of the first two.
const GROUND: [u8; 3] = [100, 40, 0];
const THING: [u8; 3] = [0, 200, 40];
const SHADE: [u8; 3] = [50, 20, 0];
const HALF: [u8; 3] = [50, 120, 20];
const BLUE: Paint = Paint { colour: [0.0, 0.0, 1.0], tint: 1.0, shade: 0.0, alpha: 1.0 };
/// White with the light and shade of the thing: as bright as `THING` is.
const PALE: Paint = Paint { colour: [1.0; 3], tint: 1.0, shade: 1.0, alpha: 1.0 };
const THING_PALE: [u8; 3] = [122; 3];

/// A face 20 wide and 40 high that stands on its place across the view, seen from both sides.
fn card() -> Model {
    let mut d = vec![0u8; 52];
    let (vertices, faces, corners) = (52, 100, 164);
    for (o, v) in [(0, 1), (4, 4), (8, 2), (12, -1), (28, 180), (36, vertices), (40, faces)] {
        d[o..o + 4].copy_from_slice(&i32::to_le_bytes(v));
    }
    for [x, y] in [[-10, 0], [10, 0], [10, 40], [-10, 40]] {
        d.extend([x, y, 0].iter().flat_map(|v: &i32| (v << 16).to_le_bytes()));
    }
    for i in 0..2 {
        d.extend([30, 4, 0, corners + 8 * i, 0, 0, 0, 1].iter().flat_map(|v: &i32| v.to_le_bytes()));
    }
    d.extend([0u16, 1, 2, 3, 3, 2, 1, 0].iter().flat_map(|v| v.to_le_bytes()));
    d.extend(*b"p\0");
    Model::parse(&d).unwrap()
}

/// Two faces of 40 by 40 that lie one over the other, seen from above: one in the colour of `card` at 30, and a later one of colour 20 at 10.
fn stack() -> Model {
    let mut d = vec![0u8; 52];
    let (vertices, faces, corners) = (52, 52 + 8 * 12, 52 + 8 * 12 + 64);
    for (o, v) in [(0, 1), (4, 8), (8, 2), (12, -1), (28, corners + 16), (36, vertices), (40, faces)] {
        d[o..o + 4].copy_from_slice(&i32::to_le_bytes(v));
    }
    for y in [30, 10] {
        for [x, z] in [[-20, -20], [20, -20], [20, 20], [-20, 20]] {
            d.extend([x, y, z].iter().flat_map(|v: &i32| (v << 16).to_le_bytes()));
        }
    }
    for (i, colour) in [30, 20].into_iter().enumerate() {
        d.extend([colour, 4, 0, corners + 8 * i as i32, 0, 0, 0, 1].iter().flat_map(|v: &i32| v.to_le_bytes()));
    }
    d.extend([3u16, 2, 1, 0, 7, 6, 5, 4].iter().flat_map(|v| v.to_le_bytes()));
    d.extend(*b"p\0");
    Model::parse(&d).unwrap()
}

/// A map of 64 by 64 cells, all 40 high and of colour 50, with the sea at `sea`.
fn map(sea: u8) -> Tnt {
    let mut d = vec![0u8; 64 + 2048];
    for (i, v) in [0x2000, 64, 64, 64, 64 + 2048, 64 + 2048 + 4 * 4096].into_iter().enumerate() {
        d[4 * i..4 * i + 4].copy_from_slice(&i32::to_le_bytes(v));
    }
    d[36] = sea;
    d.extend([40, 0, 0, 0].repeat(4096));
    d.extend([50; 1024]);
    Tnt::parse(d).unwrap()
}

struct Stage {
    g: GpuRenderer,
    r: Renderer,
    scale: usize,
    map: &'static str,
    model: &'static str,
    cloak: bool,
    /// How much higher an animation has the model's piece.
    raised: i32,
}

/// A frame's colours.
struct Shown(Vec<u8>, usize);

impl Shown {
    fn at(&self, x: usize, y: usize) -> [u8; 3] {
        let i = (y * self.1 * 640 * self.1 + x * self.1) * 4;
        [self.0[i], self.0[i + 1], self.0[i + 2]]
    }

    /// Adapters may round differently.
    fn has(&self, want: &[((usize, usize), [u8; 3])]) {
        for ((x, y), c) in want {
            let got = self.at(*x, *y);
            assert!(got.iter().zip(c).all(|(a, b)| a.abs_diff(*b) <= 2), "{x} {y}: {got:?}, not {c:?}, at scale {}", self.1);
        }
    }
}

const UNIT: &str = "200 200 0 2621440 0 0 0 0 0";

impl Stage {
    fn new(scale: usize) -> Option<Stage> {
        let Ok((adapter, device, queue)) = windowless() else {
            eprintln!("no graphics adapter: not checked");
            return None;
        };
        if let Some(why) = GpuRenderer::refusal(&adapter) {
            eprintln!("{why}: not checked");
            return None;
        }
        eprintln!("on {}", adapter.get_info().name);
        let mut palette = vec![0u8; 1024];
        for (i, c) in [(50, GROUND), (30, THING), (20, [200, 0, 200])] {
            palette[4 * i..4 * i + 3].copy_from_slice(&c);
        }
        let mut r = Renderer::new(Vfs::mount(std::path::Path::new("no-such-directory")), Tables::new(palette.clone()));
        r.maps.insert("m".into(), Some(Rc::new(map(0))));
        r.maps.insert("sea".into(), Some(Rc::new(map(60))));
        r.maps.insert("shore".into(), Some(Rc::new(map(30))));
        r.models.insert("card".into(), Some(Rc::new(card())));
        r.models.insert("stack".into(), Some(Rc::new(stack())));
        // 10 wide and 20 above its foot, and the shadow of such a one, which reaches as far to the right and up
        r.pics.insert("@tree".into(), Rc::new(Picture { w: 10, h: 20, xo: 5, yo: 20, transparent: 9, pix: vec![30; 200], ..Default::default() }));
        r.pics.insert("@shade".into(), Rc::new(Picture { w: 10, h: 10, xo: 0, yo: 10, transparent: 9, pix: vec![0; 100], ..Default::default() }));
        let mut g = GpuRenderer::new(device, queue, &palette);
        g.allow_shaders();
        g.enter(&mut r, &palette, scale as u32, 1);
        Some(Stage { g, r, scale, map: "m", model: "card", cloak: false, raised: 0 })
    }

    /// A frame of the ground and what `world` draws on it, with its heights in place of its colours.
    fn frame_with(&mut self, heights: bool, world: impl FnOnce(&mut Stage)) -> Shown {
        self.frame_by(if heights { HEIGHT_SEEN } else { "" }, world)
    }

    /// The same as a shader shows it, if there is one.
    fn frame_by(&mut self, shader: &str, world: impl FnOnce(&mut Stage)) -> Shown {
        self.frame_of(&[shader], world)
    }

    /// The last of these on the world. Each of the others draws into a picture of the mod's own, which the next one can read.
    fn frame_of(&mut self, steps: &[&str], world: impl FnOnce(&mut Stage)) -> Shown {
        self.g.begin(&mut self.r, self.scale as u32, 1);
        let texts: Vec<_> = steps.iter().map(|s| Arc::new(s.as_bytes().to_vec())).collect();
        let shaders = texts.iter().enumerate().map(|(i, text)| {
            let mut from = [None; 8];
            from[0] = (i as u8).checked_sub(1);
            let into = (i + 1 < texts.len()).then_some(i as u8);
            ModShader { name: "a.wgsl", text, on: true, at: At::End, draws: Draws::Effect, into, from, data: &[], shapes: 0 }
        });
        let picture = ModPicture { name: "seen", size: Size::View(1), wide: false, keep: false, repeat: false, levels: 1 };
        let mods = [ModEffects { name: "Heights", settings: &[], shaders: shaders.collect(), pictures: vec![picture; texts.len() - 1] }];
        self.g.set_effects(if texts[0].is_empty() { &[] } else { &mods }, false, "screen");
        self.item(&format!("terrain screen 128 32 640 448 {} 0 0", self.map));
        self.g.shows(Shows::Thing(40, Is::Unit));
        world(self);
        self.g.looks(VIEW, Look::default(), false, vec![]);
        self.g.shows(Shows::Other);
        self.g.run_effects(At::End, &World { rect: VIEW, camera: (0, 0), time: 0.0 });
        self.g.finish(None);
        Shown(self.g.read_shown(), self.scale)
    }

    fn frame(&mut self, world: impl FnOnce(&mut Stage)) -> Shown {
        self.frame_with(false, world)
    }

    fn item(&mut self, line: &str) {
        self.g.item(&mut self.r, &line.split(' ').collect::<Vec<_>>());
    }

    /// The model with its foot at (200, 200), on the ground, for the unit 7 and its cargo from 8 on. `draw` are the item's letters, `build` what is left to build of it.
    fn unit(&mut self, look: Look, build: f32, draw: &str, cargo: &[(&str, Look)]) {
        let (model, cloak, raised) = (self.model, self.cloak as i32, self.raised << 16);
        let line = |kind: &str, at: &str, key: &str| format!("{kind} screen 128 32 640 448 x {model} {at} {:x} {cloak} 0,bf800000,0 {key} n {draw} p,7,0,0,0,0,{raised},0", build.to_bits());
        let own = line("model", UNIT, "u1");
        let lines: Vec<String> = cargo.iter().enumerate().map(|(i, c)| line("cargo", c.0, &format!("c{i}"))).collect();
        self.g.shows(Shows::Thing(40, Is::Unit));
        self.g.units((7..).take(1 + cargo.len()).collect());
        self.g.looks(VIEW, look, false, cargo.iter().map(|c| c.1).collect());
        let cargo: Vec<Vec<&str>> = lines.iter().map(|l| l.split(' ').collect()).collect();
        self.g.model(&mut self.r, &own.split(' ').collect::<Vec<_>>(), 0, &cargo);
    }

    /// The tree with its foot at (400, 200), on its shadow. As the game's, its operations have room for the pictures as they stand alone.
    fn tree(&mut self, look: Look) {
        for (shadow, line) in [(true, "sprite_blend screen 400 190 410 200 @shade 400 200"), (false, "sprite screen 395 180 405 200 @tree 400 200")] {
            self.g.shows(if shadow { Shows::Over(Over::Shadow) } else { Shows::Thing(40, Is::Feature) });
            self.g.looks(VIEW, look, shadow, vec![]);
            self.item(line);
        }
    }
}

/// The same thing at both scales.
fn at_scales(test: impl Fn(&mut Stage)) {
    for scale in [1, 2] {
        let Some(mut s) = Stage::new(scale) else { return };
        test(&mut s);
        assert_eq!(crate::gpu::take_failure(), None);
    }
}

#[test]
fn a_model_is_drawn_as_its_look_says_with_its_shadow() {
    at_scales(|s| {
        let plain = Look::default();
        let mut draw = |look: Look| s.frame(|s| s.unit(look, 0.0, "z", &[]));
        // the shadow is 5 to the right of the model
        draw(plain).has(&[((192, 182), THING), ((208, 198), THING), ((213, 190), SHADE), ((192, 178), GROUND), ((216, 190), GROUND)]);
        // higher, over a shadow that stays
        draw(Look { up: 40.0, ..plain }).has(&[((192, 162), THING), ((208, 178), THING), ((192, 182), GROUND), ((197, 182), SHADE), ((213, 198), SHADE), ((213, 170), GROUND)]);
        draw(Look { shift: [40.0, 10.0], ..plain }).has(&[((232, 192), THING), ((248, 208), THING), ((253, 200), SHADE), ((200, 190), GROUND)]);
        // it lies to the right, and then towards the viewer, where a map's length is not halved
        draw(Look { lean: FRAC_PI_2, ..plain }).has(&[((202, 197), THING), ((238, 203), THING), ((242, 200), SHADE), ((200, 190), GROUND)]);
        draw(Look { lean: FRAC_PI_2, toward: FRAC_PI_2, ..plain }).has(&[((192, 202), THING), ((208, 238), THING), ((213, 220), SHADE), ((200, 198), GROUND)]);
        draw(Look { bend: [20.0, 0.0], ..plain }).has(&[((192, 199), THING), ((227, 181), THING), ((197, 181), GROUND), ((232, 181), SHADE)]);
        draw(Look { bend: [0.0, -10.0], ..plain }).has(&[((192, 199), THING), ((192, 172), THING)]);
        draw(Look { paint: Paint { tint: 0.5, ..BLUE }, ..plain }).has(&[((192, 182), [0, 100, 148]), ((213, 190), SHADE)]);
        // the shadow has its own strength
        draw(Look { paint: Paint { alpha: 0.5, ..Paint::default() }, ..plain }).has(&[((192, 182), HALF), ((213, 190), SHADE)]);
        draw(Look { paint: Paint { alpha: 0.0, ..Paint::default() }, ..plain }).has(&[((192, 182), GROUND), ((200, 182), SHADE)]);
        draw(Look { shadow: 0.5, ..plain }).has(&[((192, 182), THING), ((213, 190), [75, 30, 0])]);
        draw(Look { shadow: 0.0, ..plain }).has(&[((192, 182), THING), ((213, 190), GROUND)]);
    });
}

#[test]
fn a_part_of_a_models_height_has_a_paint_of_its_own() {
    at_scales(|s| {
        let glass = Paint { alpha: 0.5, ..BLUE };
        let half = Look { split: Some((0.5, glass)), ..Look::default() };
        // blue over the ground
        let over = [50, 20, 128];
        let mut draw = |look: Look, build, letters: &str| s.frame(|s| s.unit(look, build, letters, &[]));
        draw(half, 0.0, "nz").has(&[((192, 188), over), ((192, 192), THING)]);
        // the height is the model's own, whichever way it leans
        draw(Look { lean: FRAC_PI_2, ..half }, 0.0, "nz").has(&[((218, 200), THING), ((222, 200), over)]);
        let cut = Look { split: Some((0.5, Paint { alpha: 0.0, ..BLUE })), ..Look::default() };
        draw(cut, 0.0, "nz").has(&[((192, 188), GROUND), ((192, 192), THING)]);
        // it stands in for the game's effect on a building, which leaves most of it out at the start
        let built = draw(Look::default(), 0.97, "nslz");
        let ours = draw(half, 0.97, "nslz");
        ours.has(&[((192, 188), over), ((192, 192), THING)]);
        assert!(built.at(192, 192) != ours.at(192, 192));
        draw(Look { split: Some((1.0, BLUE)), ..half }, 0.97, "nslz").has(&[((192, 182), THING), ((192, 198), THING)]);
        // nothing is above a split of 1: not a piece that an animation raises, nor a flat roof
        let full = Look { split: Some((1.0, glass)), ..Look::default() };
        s.raised = 20;
        s.frame(|s| s.unit(full, 0.0, "nz", &[])).has(&[((192, 172), THING), ((192, 188), THING), ((192, 192), GROUND)]);
        s.raised = 0;
        s.model = "stack";
        s.frame(|s| s.unit(full, 0.0, "nz", &[])).has(&[((200, 170), THING), ((200, 210), [200, 0, 200])]);
    });
}

#[test]
fn a_cargo_goes_with_its_carrier_and_has_colours_of_its_own() {
    at_scales(|s| {
        let plain = Look::default();
        let blue = Look { paint: BLUE, ..plain };
        // 60 to the right of its carrier, on the ground too
        let at = "260 200 3932160 2621440 0 0 0 0 0";
        let mut draw = |own: Look, cargo: Look, build, letters: &str| s.frame(|s| s.unit(own, build, letters, &[(at, cargo)]));
        draw(plain, plain, 0.0, "nz").has(&[((200, 190), THING), ((260, 190), THING)]);
        for letters in ["nz", "n"] {
            draw(blue, plain, 0.0, letters).has(&[((200, 190), [0, 0, 255]), ((260, 190), THING)]);
            draw(plain, blue, 0.0, letters).has(&[((200, 190), THING), ((260, 190), [0, 0, 255])]);
            draw(plain, Look { paint: Paint { alpha: 0.5, ..Paint::default() }, ..plain }, 0.0, letters).has(&[((200, 190), THING), ((260, 190), HALF)]);
            // the carrier takes it along, and it has more of its own
            draw(Look { up: 40.0, shift: [10.0, 0.0], ..plain }, Look { up: 40.0, ..plain }, 0.0, letters).has(&[((210, 170), THING), ((270, 150), THING), ((270, 170), GROUND)]);
            // the carrier lies to the right, and what was beside it is under it now
            draw(Look { lean: FRAC_PI_2, ..plain }, plain, 0.0, letters).has(&[((230, 200), THING), ((230, 230), THING), ((260, 190), GROUND)]);
        }
        let split = Look { split: Some((0.5, Paint { alpha: 0.5, ..BLUE })), ..plain };
        draw(plain, split, 0.5, "nz").has(&[((252, 188), [50, 20, 128]), ((252, 192), THING)]);
    });
}

#[test]
fn a_cargo_shows_when_its_carrier_does_not_and_however_high_it_is() {
    at_scales(|s| {
        let plain = Look::default();
        let part = |alpha| Look { paint: Paint { alpha, ..Paint::default() }, ..plain };
        let at = "260 200 3932160 2621440 0 0 0 0 0";
        for letters in ["nz", "n"] {
            s.frame(|s| s.unit(part(0.0), 0.0, letters, &[(at, part(0.5))])).has(&[((200, 190), GROUND), ((260, 190), HALF)]);
        }
        // its upper face is over the lower one
        s.model = "stack";
        for up in [-60.0, 0.0, 100.0, 300.0] {
            let y = (185.0 - up / 2.0) as usize;
            s.frame(|s| s.unit(plain, 0.0, "nz", &[(at, Look { up, ..plain })])).has(&[((260, y), THING), ((260, y + 25), [200, 0, 200])]);
        }
    });
}

#[test]
fn the_sea_is_over_what_is_in_it() {
    at_scales(|s| {
        let plain = Look::default();
        let mut draw = |map, up: f32| {
            s.map = map;
            s.frame(|s| s.unit(Look { up, ..plain }, 0.0, "z", &[]))
        };
        // the ground is 20 under the sea, which half of the model stands out of
        draw("sea", 0.0).has(&[((192, 188), THING), ((192, 192), GROUND)]);
        draw("sea", 40.0).has(&[((192, 162), THING), ((192, 178), THING)]);
        draw("sea", -10.0).has(&[((192, 188), THING), ((192, 194), GROUND)]);
        draw("sea", -300.0).has(&[((192, 188), GROUND), ((192, 338), GROUND)]);
        // on land none of it is
        draw("shore", -30.0).has(&[((192, 198), THING), ((192, 212), THING), ((213, 185), SHADE), ((213, 199), SHADE)]);
    });
}

#[test]
fn a_leaned_model_is_lit_and_cut_as_it_lies() {
    at_scales(|s| {
        let down = |lean| Look { lean, toward: FRAC_PI_2, ..Default::default() };
        // the one that hovers is cut at its foot, and not where the ground is
        s.frame(|s| s.unit(Look { lean: FRAC_PI_2, ..Default::default() }, 0.0, "nh", &[])).has(&[((220, 197), THING), ((220, 203), THING)]);
        // the light comes from above: 5 of 14 steps on a face that lies, and none on one that stands
        s.model = "stack";
        s.frame(|s| s.unit(Look::default(), 0.0, "nsz", &[])).has(&[((200, 185), [0, 69, 14])]);
        s.frame(|s| s.unit(down(0.9), 0.0, "nsz", &[])).has(&[((200, 214), [0, 41, 8])]);
        s.frame(|s| s.unit(down(FRAC_PI_2), 0.0, "nsz", &[])).has(&[((200, 230), [0; 3])]);
    });
}

#[test]
fn a_picture_is_drawn_as_its_look_says_with_its_shadow() {
    at_scales(|s| {
        let plain = Look::default();
        let mut draw = |look: Look| s.frame(|s| s.tree(look));
        draw(plain).has(&[((396, 181), THING), ((404, 199), THING), ((407, 192), SHADE), ((407, 188), GROUND)]);
        draw(Look { up: 40.0, ..plain }).has(&[((396, 161), THING), ((404, 179), THING), ((402, 192), SHADE), ((396, 185), GROUND)]);
        draw(Look { shift: [40.0, 10.0], ..plain }).has(&[((436, 191), THING), ((444, 209), THING), ((447, 202), SHADE), ((400, 190), GROUND)]);
        // the shadow falls to where the picture does
        draw(Look { lean: FRAC_PI_2, ..plain }).has(&[((402, 196), THING), ((424, 203), THING), ((400, 185), GROUND)]);
        let shadow = s.frame(|s| {
            s.g.looks(VIEW, Look { lean: FRAC_PI_2, ..plain }, true, vec![]);
            s.item("sprite_blend screen 400 190 410 200 @shade 400 200");
        });
        shadow.has(&[((413, 200), SHADE), ((400, 190), GROUND)]);
        let mut draw = |look: Look| s.frame(|s| s.tree(look));
        draw(Look { lean: FRAC_PI_2, toward: FRAC_PI_2, ..plain }).has(&[((400, 203), THING), ((400, 222), THING), ((400, 190), GROUND)]);
        draw(Look { bend: [20.0, 0.0], ..plain }).has(&[((397, 199), THING), ((419, 181), THING), ((397, 181), GROUND), ((415, 191), SHADE), ((425, 191), GROUND)]);
        draw(Look { paint: Paint { tint: 0.5, ..BLUE }, ..plain }).has(&[((396, 181), [0, 100, 148]), ((407, 192), SHADE)]);
        draw(Look { paint: PALE, ..plain }).has(&[((396, 181), THING_PALE), ((407, 192), SHADE)]);
        draw(Look { paint: Paint { alpha: 0.5, ..Paint::default() }, ..plain }).has(&[((396, 181), HALF), ((407, 192), SHADE)]);
        draw(Look { paint: Paint { alpha: 0.0, ..Paint::default() }, ..plain }).has(&[((396, 181), GROUND), ((402, 192), SHADE)]);
        draw(Look { shadow: 0.5, ..plain }).has(&[((396, 181), THING), ((407, 192), [75, 30, 0])]);
        draw(Look { shadow: 0.0, ..plain }).has(&[((396, 181), THING), ((407, 192), GROUND)]);
        let split = Look { split: Some((0.25, Paint { alpha: 0.5, ..BLUE })), ..plain };
        draw(split).has(&[((396, 194), [50, 20, 128]), ((396, 196), THING)]);
        // the picture goes with its corners: one whose upper left quarter is black, at a quarter turn
        let pix = (0..200).map(|i| if i < 100 && i % 10 < 5 { 0 } else { 30 }).collect();
        s.r.pics.insert("@marked".into(), Rc::new(Picture { w: 10, h: 20, xo: 5, yo: 20, transparent: 9, pix, ..Default::default() }));
        let mut draw = |look: Look| s.frame(|s| {
            s.g.looks(VIEW, look, false, vec![]);
            s.item("sprite screen 395 180 405 200 @marked 400 200");
        });
        draw(Look { lean: FRAC_PI_2, ..plain }).has(&[((420, 197), [0; 3]), ((420, 203), THING), ((407, 197), THING), ((407, 203), THING)]);
        draw(Look { lean: FRAC_PI_2, toward: 2.0 * FRAC_PI_2, ..plain }).has(&[((380, 203), [0; 3]), ((380, 197), THING), ((393, 203), THING)]);
        // it is cut by the view and by nothing else
        draw(Look { shift: [-269.0, 0.0], ..plain }).has(&[((129, 195), THING), ((127, 195), [0; 3])]);
    });
}

#[test]
fn a_bend_goes_by_a_curve() {
    at_scales(|s| {
        // halfway up, 0.4 of the way
        let bent = |x| Look { bend: [x, 0.0], shadow: 0.0, ..Look::default() };
        s.frame(|s| s.tree(bent(100.0))).has(&[((394, 190), GROUND), ((437, 190), THING), ((443, 190), THING), ((447, 190), GROUND), ((492, 181), THING)]);
        // what a unit carries goes as far as its carrier's points there
        let at = "260 200 3932160 3932160 0 0 0 0 0";
        s.frame(|s| s.unit(bent(40.0), 0.0, "nz", &[(at, Look::default())])).has(&[((265, 175), GROUND), ((268, 175), THING), ((286, 175), THING), ((288, 175), GROUND)]);
        // the lower face is a third up
        s.model = "stack";
        s.frame(|s| s.unit(bent(30.0), 0.0, "nz", &[])).has(&[((187, 210), GROUND), ((189, 210), [200, 0, 200]), ((226, 210), [200, 0, 200]), ((228, 210), GROUND), ((212, 170), THING), ((248, 170), THING)]);
    });
}

#[test]
fn a_tint_can_keep_the_light_and_shade() {
    at_scales(|s| {
        // glass that shows what is behind it, in the light of the model
        let hue = [0.25, 0.75, 1.0];
        let glass = Paint { colour: hue, tint: 1.0, shade: 0.87, alpha: 0.38 };
        let bright = (0.587 * 200.0 + 0.114 * 40.0) / 255.0;
        let want = std::array::from_fn(|k| (GROUND[k] as f32 * 0.62 + 255.0 * hue[k] * (0.05 + 0.34 * bright)).round() as u8);
        let split = |above| Look { split: Some((0.5, above)), ..Look::default() };
        s.frame(|s| s.unit(split(glass), 0.0, "nz", &[])).has(&[((192, 188), want), ((192, 192), THING)]);
        s.frame(|s| s.unit(Look { paint: PALE, ..split(BLUE) }, 0.0, "nz", &[])).has(&[((192, 188), [0, 0, 255]), ((192, 192), THING_PALE)]);
        s.model = "stack";
        s.frame(|s| s.unit(Look { paint: PALE, ..Look::default() }, 0.0, "nz", &[])).has(&[((200, 170), THING_PALE), ((200, 210), [83; 3])]);
    });
}

#[test]
fn a_solid_thing_has_a_height_however_much_shows_through() {
    at_scales(|s| {
        let gray = |v: u8| [v; 3];
        let part = |alpha| Paint { alpha, ..Paint::default() };
        let at = "260 200 3932160 2621440 0 0 0 0 0";
        for alpha in [0.38, 0.0] {
            let solid = Look { paint: part(alpha), up: 40.0, solid: true, ..Look::default() };
            let mut draw = |look: Look, heights| s.frame_with(heights, |s| { s.unit(look, 0.0, "nz", &[(at, look)]); s.tree(look); });
            // the cargo is as much higher again, and a shadow stays without a height
            draw(solid, true).has(&[((192, 179), gray(82)), ((260, 159), gray(122)), ((396, 165), gray(80)), ((402, 192), gray(40))]);
            draw(Look { solid: false, ..solid }, true).has(&[((192, 179), gray(40)), ((260, 159), gray(40)), ((396, 165), gray(40))]);
            let seen = draw(solid, false);
            assert!(seen.0 == draw(Look { solid: false, ..solid }, false).0);
            let split = Look { split: Some((0.5, part(alpha))), solid: true, ..Look::default() };
            draw(split, true).has(&[((192, 181), gray(78)), ((192, 199), gray(41))]);

            // which unit and what it is, and which way that faces, come and go with the height: the card stands and faces down the map
            let mut draw = |shader, look: Look| s.frame_by(shader, |s| { s.unit(look, 0.0, "nz", &[(at, look)]); s.tree(look); });
            let clear = |look: Look| Look { solid: false, ..look };
            let ghost = [0, 10, if alpha == 0.0 { 0 } else { 70 }];
            draw(TOLD_SEEN, solid).has(&[((192, 179), [70, 20, 0]), ((260, 159), [80, 20, 0]), ((396, 165), [0, 30, 0]), ((402, 192), [0, 10, 10])]);
            draw(TOLD_SEEN, clear(solid)).has(&[((192, 179), ghost), ((260, 159), ghost), ((396, 165), ghost), ((402, 192), [0, 10, 10])]);
            draw(WAY_SEEN, solid).has(&[((192, 179), [128, 128, 255]), ((260, 159), [128, 128, 255]), ((396, 165), TO_VIEWER), ((402, 192), UPWARD)]);
            draw(WAY_SEEN, clear(solid)).has(&[((192, 179), UPWARD), ((260, 159), UPWARD), ((396, 165), UPWARD)]);
            draw(TOLD_SEEN, split).has(&[((192, 181), [70, 20, 0]), ((192, 199), [70, 20, 0]), ((396, 181), [0, 30, 0])]);
            draw(TOLD_SEEN, clear(split)).has(&[((192, 181), ghost), ((192, 199), [70, 20, 0]), ((396, 181), ghost), ((396, 199), [0, 30, 0])]);
            draw(WAY_SEEN, clear(split)).has(&[((192, 181), UPWARD), ((192, 199), [128, 128, 255])]);
        }
        // where some of it shows, or of its cargo behind it, that is what the height is of
        let clear = Look { paint: part(0.0), solid: true, ..Look::default() };
        let mut draw = |own: Look, cargo: Look| s.frame_with(true, |s| s.unit(own, 0.0, "nz", &[("204 196 262144 2621440 262144 0 0 0 0", cargo)]));
        draw(clear, Look::default()).has(&[((192, 181), gray(78)), ((208, 190), gray(68))]);
        draw(Look::default(), clear).has(&[((192, 181), gray(78)), ((212, 190), gray(68))]);
        s.cloak = true;
        for (solid, high) in [(false, 40), (true, 78)] {
            let mut draw = |shader| s.frame_by(shader, |s| s.unit(Look { solid, ..Look::default() }, 0.0, "nz", &[]));
            draw(HEIGHT_SEEN).has(&[((192, 181), gray(high))]);
            draw(TOLD_SEEN).has(&[((192, 181), if solid { [70, 20, 0] } else { [0, 10, 70] })]);
        }
    });
}

#[test]
fn a_solid_look_reaches_a_step_that_draws_into_a_picture() {
    at_scales(|s| {
        for solid in [true, false] {
            let look = Look { paint: Paint { alpha: 0.38, ..Paint::default() }, up: 40.0, solid, ..Look::default() };
            for seen in [HEIGHT_SEEN, TOLD_SEEN, WAY_SEEN] {
                let mut draw = |steps: &[&str]| s.frame_of(steps, |s| { s.unit(look, 0.0, "nz", &[]); s.tree(look); });
                let into = seen.replace("-> vec3<f32> { return ", "-> vec4<f32> { return vec4<f32>(").replace("; }", ", 1.0); }");
                let shown = draw(&[&into, "fn effect(at: vec2<f32>) -> vec3<f32> { return btm_picture(0, at).xyz; }"]);
                assert!(shown.0 == draw(&[seen]).0, "{seen}, solid: {solid}");
            }
            let told = s.frame_by(TOLD_SEEN, |s| { s.unit(look, 0.0, "nz", &[]); s.tree(look); });
            told.has(&[((192, 179), if solid { [70, 20, 0] } else { [0, 10, 70] })]);
        }
    });
}

#[test]
fn what_a_look_lets_through_lies_over_what_is_behind_it() {
    at_scales(|s| {
        let half = Paint { alpha: 0.5, ..Paint::default() };
        let whole = Look { paint: half, ..Look::default() };
        let split = Look { split: Some((0.5, half)), ..Look::default() };
        let (behind, own) = ([50, 20, 70], [70, 20, 0]);
        // a unit's number behind the look of another stays, also where a part of that one hides it
        let mut draw = |look: Look, cargo: &[(&str, Look)]| s.frame_by(TOLD_SEEN, |s| {
            s.g.units(vec![5]);
            s.item("fill screen 150 150 450 210 30");
            s.unit(look, 0.0, "nz", cargo);
            s.tree(look);
        });
        draw(whole, &[]).has(&[((192, 181), behind), ((192, 199), behind), ((396, 181), behind), ((170, 190), [50, 20, 0]), ((403, 196), behind)]);
        draw(split, &[]).has(&[((192, 181), behind), ((192, 199), own), ((396, 181), behind), ((396, 199), [0, 30, 0])]);
        // the same of a cargo, beside its carrier
        let at = "260 200 3932160 2621440 0 0 0 0 0";
        draw(Look::default(), &[(at, split)]).has(&[((192, 181), own), ((260, 181), behind), ((260, 199), [80, 20, 0])]);
        draw(split, &[(at, Look::default())]).has(&[((192, 181), behind), ((192, 199), own), ((260, 181), [80, 20, 0])]);
    });
}

#[test]
fn a_model_faces_as_its_look_has_turned_it() {
    at_scales(|s| {
        // the card leans away from the viewer, or its top is moved up the screen: both turn its face up
        let way = |v: [f32; 3]| v.map(|v| ((v * 0.5 + 0.5) * 255.0).round() as u8);
        let mut draw = |look: Look| s.frame_by(WAY_SEEN, |s| { s.unit(look, 0.0, "nz", &[]); s.tree(look); });
        let away = Look { lean: 0.6, toward: -FRAC_PI_2, ..Look::default() };
        // a picture faces the viewer however it lies
        draw(away).has(&[((192, 180), way([0.0, 0.6f32.sin(), 0.6f32.cos()])), ((400, 195), TO_VIEWER)]);
        let long = 40f32.hypot(8.0);
        draw(Look { bend: [0.0, -8.0], ..Look::default() }).has(&[((192, 185), way([0.0, 8.0 / long, 40.0 / long]))]);
        // a flat roof that leans to the east
        s.model = "stack";
        let mut draw = |look: Look| s.frame_by(WAY_SEEN, |s| s.unit(look, 0.0, "nz", &[]));
        draw(Look::default()).has(&[((200, 170), UPWARD)]);
        let turned = Look { lean: 0.4, ..Look::default() };
        draw(turned).has(&[((205, 185), way([0.4f32.sin(), 0.4f32.cos(), 0.0]))]);
    });
}

#[test]
fn a_solid_look_changes_no_colour() {
    at_scales(|s| {
        let part = |alpha| Paint { alpha, ..Paint::default() };
        let whole = |alpha| Look { paint: part(alpha), ..Look::default() };
        let split = |below, above| Look { split: Some((0.5, part(above))), ..whole(below) };
        // a cargo behind its carrier's right half, and all kinds of both
        let at = "210 200 655360 2621440 0 0 0 0 0";
        for (own, cargo) in [
            (whole(0.0), whole(1.0)),
            (whole(1.0), whole(0.0)),
            (whole(0.5), whole(0.0)),
            (whole(0.0), split(0.0, 0.5)),
            (split(1.0, 0.0), split(0.0, 1.0)),
            (split(0.0, 0.5), whole(0.5)),
        ] {
            for letters in ["z", "sz", "s", "h"] {
                let mut draw = |solid| s.frame_by(COLOURS_SEEN, |s| {
                    s.unit(Look { solid, ..own }, 0.0, letters, &[(at, Look { solid, ..cargo })]);
                    s.tree(Look { solid, ..own });
                }).0;
                assert!(draw(true) == draw(false), "{letters} {own:?} {cargo:?}");
                // nor does what the shaders read
                let mut by = |shader: &str, solid| s.frame_by(shader, |s| {
                    s.unit(Look { solid, ..own }, 0.0, letters, &[(at, Look { solid, ..cargo })]);
                    s.tree(Look { solid, ..own });
                }).0;
                let plain = by("", false);
                assert!(by(ALL_SEEN, false) == plain && by(ALL_SEEN, true) == plain, "{letters} {own:?} {cargo:?}");
            }
        }
    });
}

#[test]
fn the_heights_follow_what_is_drawn() {
    at_scales(|s| {
        let plain = Look::default();
        let gray = |v: u8| [v; 3];
        let clear = Look { paint: Paint { alpha: 0.5, ..Paint::default() }, ..plain };
        let mut draw = |look: Look| s.frame_with(true, |s| { s.unit(look, 0.0, "nz", &[]); s.tree(look); });
        // the top of the card, and the height of the tree's place
        draw(plain).has(&[((192, 199), gray(41)), ((192, 181), gray(78)), ((396, 185), gray(40))]);
        draw(Look { up: 40.0, ..plain }).has(&[((192, 179), gray(82)), ((192, 199), gray(40)), ((396, 165), gray(80)), ((396, 185), gray(40))]);
        draw(clear).has(&[((192, 181), gray(40)), ((396, 185), gray(40))]);
        draw(Look { split: Some((0.5, clear.paint)), ..plain }).has(&[((192, 181), gray(40)), ((192, 199), gray(41))]);
    });
}

#[test]
fn a_look_like_the_games_own_changes_no_pixel() {
    at_scales(|s| {
        // on the end of one that was another
        for heights in [false, true] {
            let mut frame = |look: Option<Look>| s.frame_with(heights, |s| {
                if let Some(look) = look {
                    s.unit(look, 0.4, "sz", &[("230 200 1966080 2621440 0 0 0 0 0", look)]);
                    s.tree(look);
                }
                s.unit(Look::default(), 0.4, "sz", &[("230 200 1966080 2621440 0 0 0 0 0", Look::default())]);
                s.tree(Look::default());
            }).0;
            let own = frame(None);
            assert!(frame(Some(Look { shadow: 0.0, paint: Paint { alpha: 0.0, ..Paint::default() }, ..Look::default() })) == own);
        }
    });
}
