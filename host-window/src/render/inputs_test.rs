//! What a mod's shader reads of the world beside its picture (`specs/client-lua.md`, section 4.16): the version 1.1 names, on made pictures.
use super::super::super::heights::Over;
use super::*;

/// A shader that shows this, a `vec3<f32>`.
fn seen(of: &str) -> Vec<String> {
    vec![format!("fn effect(at: vec2<f32>) -> vec3<f32> {{ return {of}; }}")]
}

const NORMAL: &str = "btm_normal(at) * 0.5 + 0.5";
/// The kind times 10, the sight times 50 and the ground's height, as bytes.
const KIND: &str = "vec3<f32>(f32(btm_kind(at)) * 10.0, f32(btm_sight(at)) * 50.0, btm_ground(at)) / 255.0";

fn mod_of(texts: &[String]) -> Files {
    files("Seen", &texts.iter().map(String::as_str).collect::<Vec<_>>())
}

/// A direction as `NORMAL` shows it.
fn shown(n: [f32; 3]) -> [u8; 3] {
    let long = n.iter().map(|v| v * v).sum::<f32>().sqrt();
    n.map(|v| ((v / long * 0.5 + 0.5) * 255.0).round() as u8)
}

/// How high the cells of `hills` are: up to the right, 4 a cell, and from cell 40 on down the map.
fn hill(x: usize, z: usize) -> u8 {
    if x < 40 { 4 * x as u8 } else { (3 * z) as u8 }
}

/// The colour number that the picture of `hills` has at a pixel.
fn picture(x: usize, y: usize) -> u8 {
    let tile = x / 32 % 2 + y / 32 % 3 * 2;
    (tile * 40 + x % 32 / 8 * 4 + y % 32 / 8) as u8
}

/// A map of 64 by 64 cells with slopes, and 6 tiles that differ.
fn hills() -> Tnt {
    let (cells, places) = (64 * 64, 32 * 32);
    let mut d = vec![0u8; 64];
    let at = [0x2000, 64, 64, 64, 64 + 2 * places, 64 + 2 * places + 4 * cells, 0, 0, 0, 75];
    for (i, v) in at.iter().enumerate() {
        d[4 * i..4 * i + 4].copy_from_slice(&(*v as i32).to_le_bytes());
    }
    d.extend((0..places).flat_map(|i| ((i % 32 % 2 + i / 32 % 3 * 2) as u16).to_le_bytes()));
    d.extend((0..cells).flat_map(|i| [hill(i % 64, i / 64), 0, 0, 0]));
    for t in 0..6 {
        d.extend((0..1024).map(|i| picture(t % 2 * 32 + i % 32, t / 2 * 32 + i / 32)));
    }
    Tnt::parse(d).unwrap()
}

/// The colour of an index in the palette of `Stage`.
fn colour(i: u8) -> [u8; 3] {
    [i, i / 2, i.wrapping_mul(7)]
}

fn hilly() -> Option<Stage> {
    let mut s = Stage::new()?;
    s.r.maps.insert("m".into(), Some(Rc::new(hills())));
    Some(s)
}

fn close(a: [u8; 3], b: [u8; 3], what: &str) {
    assert!(near(a, b), "{what}: {a:?} is not {b:?}");
}

#[test]
fn the_ground_has_its_height_its_slope_and_the_maps_picture() {
    let Some(mut s) = hilly() else { return };
    // the place (100, 200) shows the picture's (484, 200), whose ground is at x 484 / 16 = 30.25 cells
    let (x, y) = (228, 232);
    let high = 4.0 * 30.25;
    for scale in [1, 2] {
        let k = scale as usize;
        let mut see = |of: &str| s.frame(scale, &[(&mod_of(&seen(of)), true)], |_| {});
        let one = |v: f32| [v.round() as u8; 3];
        close(at(&see("vec3<f32>(btm_height(at) / 255.0)"), k, x, y), one(high), "height");
        let ground = see("vec3<f32>(btm_ground(at) / 255.0)");
        close(at(&ground, k, x, y), one(high), "ground");
        assert!(ground == see("vec3<f32>(btm_height(at) / 255.0)"));
        let normal = see(NORMAL);
        close(at(&normal, k, x, y), shown([-0.25, 1.0, 0.0]), "a slope to the right");
        // cell 50 is at the place (416, ..)
        close(at(&normal, k, 128 + 416, y), shown([0.0, 1.0, -3.0 / 16.0]), "a slope down the map");
        // the point of the ground that a place shows
        let point = "btm_view.camera + at + vec2<f32>(0.0, btm_ground(at) / 2.0)";
        close(at(&see(&format!("vec3<f32>(btm_map_height({point}) / 255.0)")), k, x, y), one(high), "the map's height");
        // off the view on every side, and past the map's edges
        let far = |x: f32, z: f32| format!("vec3<f32>(btm_map_height(vec2<f32>({x:.1}, {z:.1})) / 255.0)");
        for (x, z, want) in [(40.0, 900.0, 10.0), (-500.0, 5.0, 0.0), (900.0, 680.0, 127.5), (9000.0, 9000.0, 189.0)] {
            close(at(&see(&far(x, z)), k, 300, 300), one(want), "the map's height far off");
        }
        let picture_at = see("btm_map_colour(btm_view.camera + at)");
        assert!(picture_at == see("btm_world(at)") && picture_at == s.frame(scale, &[], |_| {}), "the map's picture is what is drawn");
        let mut see = |of: &str| s.frame(scale, &[(&mod_of(&seen(of)), true)], |_| {});
        for (x, y) in [(3, 5), (1000, 1010), (77, 700)] {
            let pic = see(&format!("btm_map_colour(vec2<f32>({x}.5, {y}.5))"));
            close(at(&pic, k, 300, 300), colour(picture(x, y)), "the map's picture far off");
        }
        close(at(&see("btm_map_colour(vec2<f32>(-9.0, 5000.0))"), k, 300, 300), colour(picture(0, 1023)), "past the edge");
        close(at(&see("vec3<f32>(btm_map_size() / vec2<f32>(1024.0, 2048.0), 0.0)"), k, 300, 300), [255, 128, 0], "the map's size");
    }
    assert_eq!(s.g.messages(), Vec::<String>::new());
    assert_eq!(crate::gpu::take_failure(), None);
}

#[test]
fn the_ground_at_the_maps_last_cells_has_its_own_slope() {
    let Some(mut s) = hilly() else { return };
    let (normal, height) = (mod_of(&seen(NORMAL)), mod_of(&seen("vec3<f32>(btm_ground(at) / 255.0)")));
    let mut see = |m: &Files, scale, camera: (i32, i32)| {
        let mods = [ModEffects { name: m.0, settings: &[], shaders: m.1.iter().map(|t| ModShader { name: "a.wgsl", text: t, on: true, data: &[] }).collect() }];
        s.g.begin(&mut s.r, scale, 1);
        s.g.set_effects(&mods, false, "screen");
        s.item(&format!("terrain screen 128 32 640 448 m {} {}", camera.0, camera.1));
        s.g.run_effects(&World { rect: WORLD, camera, time: 2.0 });
        s.g.finish(None);
        s.g.read_shown()
    };
    // The point (x, z) of the ground, h high, shows at the picture's (x, z - h / 2). Between the last cells' corners and the map's edge
    // are 16 pixels more, over which it is as high as those corners.
    let across = |x: usize| (x / 4, shown([-0.25, 1.0, 0.0]));
    let down = |z: usize| (3 * z / 16, shown([0.0, 1.0, -3.0 / 16.0]));
    let bottom = [(200, 1012), (484, 1012), (484, 1020), (600, 1022)].map(|(x, z)| (x, z, across(x)));
    let right = [(1012, 200), (1020, 200), (1012, 500), (1022, 500)].map(|(x, z)| (x, z, down(z)));
    for scale in [1, 2] {
        for (x, z, (h, want)) in bottom.into_iter().chain(right) {
            let y = z - h / 2;
            let camera = (x.saturating_sub(300).min(1024 - 512), y.saturating_sub(200).min(1024 - 416));
            let place = (128 + x - camera.0, 32 + y - camera.1);
            let camera = (camera.0 as i32, camera.1 as i32);
            close(at(&see(&height, scale, camera), scale as usize, place.0, place.1), [h as u8; 3], &format!("the height at {x}, {z}"));
            close(at(&see(&normal, scale, camera), scale as usize, place.0, place.1), want, &format!("the slope at {x}, {z}"));
        }
    }
    assert_eq!(s.g.messages(), Vec::<String>::new());
    assert_eq!(crate::gpu::take_failure(), None);
}

/// A model of one face, given by its corners in a model file's axes: x to the left, y up and z down the map.
fn model_of(face: [[i32; 3]; 4]) -> Model {
    let mut d = vec![0u8; 52];
    let words = |at: &[(usize, i32)], d: &mut Vec<u8>| at.iter().for_each(|(o, v)| d[*o..*o + 4].copy_from_slice(&v.to_le_bytes()));
    let (vertices, faces, corners) = (52, 100, 164);
    words(&[(0, 1), (4, 4), (8, 2), (12, -1), (28, 180), (36, vertices), (40, faces)], &mut d);
    d.extend(face.iter().flatten().flat_map(|v| (v << 16).to_le_bytes()));
    for i in 0..2 {
        d.extend([30, 4, 0, corners + 8 * i, 0, 0, 0, 1].iter().flat_map(|v: &i32| v.to_le_bytes()));
    }
    d.extend([0u16, 1, 2, 3, 3, 2, 1, 0].iter().flat_map(|v| v.to_le_bytes()));
    d.extend(*b"p\0");
    Model::parse(&d).unwrap()
}

/// Draws the model at the screen's (200, 200), at a height of 60 and turned by this heading.
fn stand(s: &mut Stage, name: &str, turn: i32, cloak: u8) {
    s.g.shows(Shows::Thing(60, Is::Unit));
    let line = format!("model screen 128 32 640 448 x {name} 200 200 0 {} 0 0 {turn} 0 0 0 {cloak} 0,3f800000,0 {name}{turn}{cloak} n z p,1,0,0,0,0,0,0", 60 << 16);
    s.g.model(&mut s.r, &line.split(' ').collect::<Vec<_>>(), 0, &[]);
    s.g.shows(Shows::Other);
}

#[test]
fn a_model_faces_as_its_faces_do() {
    let Some(mut s) = hilly() else { return };
    let faces = [
        ("flat", [[-20, 20, -20], [20, 20, -20], [20, 20, 20], [-20, 20, 20]], [0.0, 1.0, 0.0], (200, 190)),
        ("roof", [[-20, 10, -20], [20, 30, -20], [20, 30, 20], [-20, 10, 20]], [0.5, 1.0, 0.0], (200, 190)),
        ("ramp", [[-20, 30, -20], [20, 30, -20], [20, 10, 20], [-20, 10, 20]], [0.0, 1.0, 0.5], (200, 190)),
        // its foot is at the row 200 and its top 20 above
        ("wall", [[-20, 0, 0], [20, 0, 0], [20, 40, 0], [-20, 40, 0]], [0.0, 0.0, 1.0], (200, 190)),
    ];
    for (name, corners, ..) in faces {
        s.r.models.insert(name.into(), Some(Rc::new(model_of(corners))));
    }
    let (normal, kind, height) = (mod_of(&seen(NORMAL)), mod_of(&seen(KIND)), files("Heights", &[HEIGHT_SEEN]));
    for scale in [1, 3] {
        let k = scale as usize;
        for (name, _, want, (x, y)) in faces {
            let pic = s.frame(scale, &[(&normal, true)], |s| stand(s, name, 0, 0));
            close(at(&pic, k, x, y), shown(want), name);
        }
        // a quarter turned, the roof leans along the map, to where its heights go down
        for turn in [16384, -16384] {
            let [ways, high] = [&normal, &height].map(|m| s.frame(scale, &[(m, true)], |s| stand(s, "roof", turn, 0)));
            let down = at(&high, k, 200, 186)[0] > at(&high, k, 200, 194)[0];
            close(at(&ways, k, 200, 190), shown([0.0, 1.0, if down { 0.5 } else { -0.5 }]), "turned");
        }
        // the ground under it goes on under it, and a cloaked one is not there
        let bare = s.frame(scale, &[(&kind, true)], |_| {});
        let (solid, cloaked) = ([0, 1].map(|c| s.frame(scale, &[(&kind, true)], |s| stand(s, "flat", 0, c)))).into();
        let (was, now) = (at(&bare, k, 200, 190), at(&solid, k, 200, 190));
        assert_eq!((was[0], now[0], was[1], now[1], was[2]), (10, 20, 100, 100, now[2]));
        assert!(cloaked == bare);
    }
    assert_eq!(crate::gpu::take_failure(), None);
}

#[test]
fn what_shows_is_told_by_its_kind_and_the_fog() {
    let Some(mut s) = hilly() else { return };
    let (kind, normal) = (mod_of(&seen(KIND)), mod_of(&seen(NORMAL)));
    s.r.pics.insert("@tree".into(), Rc::new(Picture { w: 20, h: 20, transparent: 9, pix: (0..400).map(|i| if i % 20 < 10 { 60 } else { 9 }).collect(), ..Default::default() }));
    s.r.pics.insert("@gray".into(), Rc::new(Picture { w: 20, h: 20, transparent: 9, pix: (0..400).map(|i| if i % 20 < 10 { 1 } else { 9 }).collect(), ..Default::default() }));
    // things in a row, each 20 wide with 20 between them; `unseen` are two that the player doesn't see, and one under the black
    let world = |s: &mut Stage, unseen: bool| {
        for (i, is) in [Is::Unit, Is::Shot, Is::Blast, Is::Wreck].into_iter().enumerate() {
            s.g.shows(Shows::Thing(90, is));
            s.item(&format!("fill screen {0} 100 {1} 120 30", 140 + 40 * i, 160 + 40 * i));
        }
        s.g.shows(Shows::Thing(90, Is::Feature));
        s.item("sprite screen 128 32 640 448 @tree 300 100");
        // half in the gray, and one over the edge of the black
        s.item("fill screen 390 100 410 120 30");
        s.item("fill screen 490 100 510 120 30");
        if unseen {
            s.g.shows(Shows::Other);
            s.item("fill screen 340 100 360 120 30");
            s.item("fill screen 430 100 450 120 30");
        }
        // half transparent, and only a brighter light: neither hides anything
        s.g.shows(Shows::Thing(90, Is::Blast));
        s.item("sprite_blend screen 128 32 640 448 @tree 300 240");
        s.item("fade screen 340 240 360 260 9");
        s.g.shows(Shows::Fog);
        s.item("gray screen 400 90 480 300");
        s.item("sprite_gray screen 128 32 640 448 @gray 400 320");
        s.item("fill screen 500 90 600 300 0");
        s.item("dither screen 200 300 240 340 0");
        s.g.shows(Shows::Other);
    };
    for scale in [1, 2] {
        let k = scale as usize;
        let pic = s.frame(scale, &[(&kind, true)], |s| world(s, false));
        let told = |x, y| { let c = at(&pic, k, x, y); (c[0], c[1]) };
        for (i, want) in [20, 40, 50, 60].into_iter().enumerate() {
            assert_eq!((told(150 + 40 * i, 110), told(170 + 40 * i, 110)), ((want, 100), (10, 100)));
        }
        // the picture's own shape
        assert_eq!((told(305, 110), told(315, 110)), ((30, 100), (10, 100)));
        // the two halves of the thing at the gray, the gray, and the thing at the black
        assert_eq!([told(395, 110), told(405, 110), told(450, 200), told(495, 110), told(505, 110), told(550, 200)], [(30, 100), (30, 50), (10, 50), (30, 100), (0, 0), (0, 0)]);
        // a mask of the fog's, and dots
        assert_eq!([told(405, 330), told(415, 330), told(220, 320), told(221, 320), told(250, 320)], [(10, 50), (10, 100), (10, 50), (10, 50), (10, 100)]);
        // under what hides nothing
        assert_eq!([told(305, 250), told(350, 250)], [(10, 100); 2]);
        // the ground is the map's under the black too: the place (422, 168) shows the picture's (806, 168), at 50.375 cells
        let z = |h: f32| 3.0 * (168.0 + h / 2.0) / 16.0;
        let high = (0..60).fold(0.0, |h, _| z(h));
        assert!(at(&pic, k, 550, 200)[2].abs_diff(high.round() as u8) <= 1, "{} {high}", at(&pic, k, 550, 200)[2]);
        // what the player doesn't see changes nothing
        assert!(s.frame(scale, &[(&kind, true)], |s| world(s, true)) == pic);

        let ways = s.frame(scale, &[(&normal, true)], |s| world(s, false));
        close(at(&ways, k, 150, 110), shown([0.0, 2.0, 1.0]), "a flat thing");
        close(at(&ways, k, 305, 110), shown([0.0, 2.0, 1.0]), "a picture");
        close(at(&ways, k, 170, 110), shown([-0.25, 1.0, 0.0]), "the ground between");
        close(at(&ways, k, 450, 200), shown([0.0, 1.0, -3.0 / 16.0]), "the ground in the gray");
        close(at(&ways, k, 550, 200), shown([0.0, 1.0, 0.0]), "the black");
        assert!(s.frame(scale, &[(&normal, true)], |s| world(s, true)) == ways);
    }
    assert_eq!(s.g.messages(), Vec::<String>::new());
    assert_eq!(crate::gpu::take_failure(), None);
}

#[test]
fn which_unit_shows_is_told_by_its_number() {
    let Some(mut s) = hilly() else { return };
    s.r.models.insert("flat".into(), Some(Rc::new(model_of([[-20, 20, -20], [20, 20, -20], [20, 20, 20], [-20, 20, 20]]))));
    s.r.pics.insert("@tree".into(), Rc::new(Picture { w: 20, h: 20, transparent: 9, pix: vec![60; 400], ..Default::default() }));
    // the number's two bytes, alone and with the kind, which is drawn on another target
    let alone = mod_of(&seen("vec3<f32>(f32(btm_unit(at) / 256), f32(btm_unit(at) % 256), 0.0) / 255.0"));
    let kinds = mod_of(&seen("vec3<f32>(f32(btm_unit(at) / 256), f32(btm_unit(at) % 256), f32(btm_kind(at)) * 10.0) / 255.0"));
    let world = |s: &mut Stage, cloak: u8| {
        let unit = |s: &mut Stage, numbers: &[u16]| {
            s.g.shows(Shows::Thing(90, Is::Unit));
            s.g.units(numbers.to_vec());
        };
        for (i, n) in [1, 255, 256, 0x1234, 65535, 7, 8, 9].into_iter().enumerate() {
            unit(s, &[n]);
            s.item(&format!("fill screen {} 60 {} 80 30", 140 + 40 * i, 160 + 40 * i));
        }
        // one whose number isn't told, one that isn't seen, and things that are no units
        s.g.shows(Shows::Thing(90, Is::Unit));
        s.item("fill screen 460 60 480 80 30");
        s.g.shows(Shows::Other);
        s.g.units(vec![5]);
        s.item("fill screen 500 60 520 80 30");
        s.g.shows(Shows::Thing(90, Is::Wreck));
        s.g.units(vec![5]);
        s.item("fill screen 540 60 560 80 30");
        // over the sixth a blast, over the seventh what is half transparent, and over the eighth an edge of the black
        s.g.shows(Shows::Thing(90, Is::Blast));
        s.item("fill screen 340 60 350 80 30");
        s.item("sprite_blend screen 128 32 640 448 @tree 380 60");
        // a model that carries another, 80 to its right
        unit(s, &[300, 301]);
        let line = |x: i32, key: &str| format!("model screen 128 32 640 448 x flat 200 200 {} {} 0 0 0 0 0 0 {cloak} 0,3f800000,0 {key} n z p,1,0,0,0,0,0,0", x << 16, 60 << 16);
        let (carrier, cargo) = (line(0, "a"), line(80, "b"));
        s.g.model(&mut s.r, &carrier.split(' ').collect::<Vec<_>>(), 0, &[cargo.split(' ').collect()]);
        s.g.shows(Shows::Fog);
        s.item("fill screen 434 50 445 90 0");
        s.item("gray screen 130 50 200 90");
        s.item("dither screen 260 50 280 90 0");
        s.g.shows(Shows::Other);
    };
    for scale in [1, 2] {
        let k = scale as usize;
        for m in [&alone, &kinds] {
            let pic = s.frame(scale, &[(m, true)], |s| world(s, 0));
            let told = |x, y| { let c = at(&pic, k, x, y); c[0] as u32 * 256 + c[1] as u32 };
            assert_eq!(std::array::from_fn(|i| told(150 + 40 * i, 70)), [1, 255, 256, 0x1234, 65535, 7, 8, 9, 0, 0, 0]);
            assert_eq!([told(170, 70), told(345, 70), told(355, 70), told(385, 70), told(437, 70), told(265, 70), told(266, 70)], [0, 0, 7, 8, 0, 0x1234, 0x1234]);
            assert_eq!([told(200, 190), told(280, 190), told(240, 190)], [300, 301, 0]);
            let cloaked = s.frame(scale, &[(m, true)], |s| world(s, 1));
            assert_eq!((at(&cloaked, k, 200, 190)[1], at(&cloaked, k, 280, 190)[1]), (0, 0));
        }
        let pic = s.frame(scale, &[(&kinds, true)], |s| world(s, 0));
        assert_eq!([460, 500, 540].map(|x| at(&pic, k, x + 10, 70)[2]), [20, 10, 60]);
    }
    assert_eq!(s.g.messages(), Vec::<String>::new());
    assert_eq!(crate::gpu::take_failure(), None);
}

/// What lies over a place times 10, the unit's number and the kind times 10, as bytes.
const OVER: &str = "vec3<f32>(f32(btm_over(at)) * 10.0, f32(btm_unit(at)), f32(btm_kind(at)) * 10.0) / 255.0";

/// The model "flat" of `model_of` at the screen's (200, 200) and 60 high, whose shadow has its middle at (205, 220). `build` is what is left of it.
fn with_shadow(s: &mut Stage, draw: &str, build: f32, cloak: u8) {
    let line = format!("model screen 128 32 640 448 x flat 200 200 0 {} 0 0 0 0 0 {:x} {cloak} 0,3f800000,0 k{draw}{build}{cloak} n {draw} p,3,0,0,0,0,0,0", 60 << 16, build.to_bits());
    s.g.model(&mut s.r, &line.split(' ').collect::<Vec<_>>(), 0, &[]);
}

#[test]
fn what_lies_over_a_place_is_what_was_drawn_there_last() {
    let Some(mut s) = hilly() else { return };
    let m = mod_of(&seen(OVER));
    s.r.pics.insert("@puff".into(), Rc::new(Picture { w: 20, h: 20, transparent: 9, pix: (0..400).map(|i| if i % 20 < 10 { 60 } else { 9 }).collect(), ..Default::default() }));
    let puff = |s: &mut Stage, x: i32| s.item(&format!("sprite_blend screen 128 32 640 448 @puff {x} 60"));
    let world = |s: &mut Stage, unseen: bool| {
        let fill = |s: &mut Stage, x: i32| s.item(&format!("fill screen {x} 60 {} 80 30", x + 20));
        // a unit under each of the first four
        for (i, what) in [Over::Smoke, Over::Spark, Over::Light, Over::Shadow].into_iter().enumerate() {
            let x = 140 + 40 * i as i32;
            s.g.shows(Shows::Thing(90, Is::Unit));
            s.g.units(vec![9]);
            fill(s, x);
            s.g.shows(Shows::Over(what));
            match what {
                // one that hides the unit's colour, and one that makes it brighter
                Over::Spark => s.item(&format!("fill screen {x} 60 {} 80 44", x + 10)),
                Over::Light => s.item(&format!("fade screen {x} 60 {} 80 9", x + 10)),
                _ => puff(s, x),
            }
        }
        // what hides the shadow's own left quarter again
        s.g.shows(Shows::Thing(90, Is::Feature));
        s.item("fill screen 260 60 265 80 30");
        // on the ground: a half transparent flame with smoke over a part of it, a shot, a unit, and foam
        s.g.shows(Shows::Thing(90, Is::Blast));
        puff(s, 300);
        s.g.shows(Shows::Over(Over::Smoke));
        puff(s, 305);
        s.g.shows(Shows::Thing(90, Is::Shot));
        puff(s, 340);
        s.g.shows(Shows::Thing(90, Is::Unit));
        s.g.units(vec![9]);
        puff(s, 380);
        s.g.shows(Shows::Over(Over::Foam));
        s.item("fill screen 420 60 430 80 44");
        // the fog: gray over smoke, dots over smoke, and the black over smoke
        for x in [460, 500, 540] {
            s.g.shows(Shows::Over(Over::Smoke));
            puff(s, x);
        }
        // what the player doesn't see, over the ground and over the foam
        if unseen {
            s.g.shows(Shows::Other);
            puff(s, 580);
            puff(s, 420);
            s.item("fade screen 580 90 600 110 9");
        }
        s.g.shows(Shows::Fog);
        s.item("gray screen 450 50 480 90");
        s.item("dither screen 490 50 520 90 0");
        s.item("fill screen 530 50 560 90 0");
        s.g.shows(Shows::Other);
    };
    for scale in [1, 2] {
        let k = scale as usize;
        let pic = s.frame(scale, &[(&m, true)], |s| world(s, false));
        let told = |x| at(&pic, k, x, 70);
        assert_eq!([145, 185, 225, 267].map(told), [[20, 9, 20], [40, 9, 20], [60, 9, 20], [10, 9, 20]]);
        // beside the picture, which is only half there, and on what was drawn over the shadow
        assert_eq!([155, 195, 235, 275, 262].map(told), [[0, 9, 20], [0, 9, 20], [0, 9, 20], [0, 9, 20], [0, 0, 30]]);
        assert_eq!([302, 307, 312, 345, 385, 425].map(told), [[30, 0, 10], [20, 0, 10], [20, 0, 10], [30, 0, 10], [70, 0, 10], [50, 0, 10]]);
        assert_eq!([465, 503, 504, 545, 585].map(told), [[20, 0, 10], [20, 0, 10], [20, 0, 10], [0, 0, 0], [0, 0, 10]]);
        assert!(s.frame(scale, &[(&m, true)], |s| world(s, true)) == pic);
    }
    assert_eq!(s.g.messages(), Vec::<String>::new());
    assert_eq!(crate::gpu::take_failure(), None);
}

#[test]
fn a_shadow_tells_only_of_a_unit_that_the_player_sees() {
    let Some(mut s) = hilly() else { return };
    s.r.models.insert("flat".into(), Some(Rc::new(model_of([[-20, 20, -20], [20, 20, -20], [20, 20, 20], [-20, 20, 20]]))));
    let (m, sight) = (mod_of(&seen(OVER)), mod_of(&seen(KIND)));
    // the shadow lies on the ground at (205, 230), and the model hides it at (200, 190)
    let world = |s: &mut Stage, what: Shows, cloak: u8, gray: &str| {
        s.g.shows(what);
        s.g.units(vec![7]);
        with_shadow(s, "z", 0.0, cloak);
        s.g.shows(Shows::Fog);
        s.item(&format!("gray screen {gray}"));
        s.g.shows(Shows::Other);
    };
    let unit = Shows::Thing(60, Is::Unit);
    for scale in [1, 2] {
        let k = scale as usize;
        let mut told = |of: &Files, what, cloak, gray: &str| {
            let pic = s.frame(scale, &[(of, true)], |s| world(s, what, cloak, gray));
            [at(&pic, k, 200, 190), at(&pic, k, 205, 230)]
        };
        // a unit in sight, whose shadow reaches into the gray
        let below = "128 215 640 448";
        assert_eq!(told(&m, unit, 0, below), [[0, 7, 20], [10, 0, 10]]);
        assert_eq!(told(&sight, unit, 0, below).map(|c| c[1]), [100, 50]);
        // one that the player doesn't see in the gray, whose shadow reaches out of it
        let above = "128 32 640 215";
        assert_eq!(told(&sight, Shows::Other, 0, above).map(|c| c[1]), [50, 100]);
        assert_eq!(told(&m, Shows::Other, 0, above), [[0, 0, 10]; 2]);
        // a cloaked one is no unit to a shader, and lies over the ground
        assert_eq!(told(&m, unit, 1, below)[0], [70, 0, 10]);
        assert_eq!(told(&m, Shows::Other, 1, above), [[0, 0, 10]; 2]);
    }
    // the outline of a building that is not finished lies over it, and there is none of a finished one
    let outline = [0.5, 0.0].map(|left| {
        let pic = s.frame(1, &[(&m, true)], |s| {
            s.g.shows(unit);
            with_shadow(s, "szn", left, 0);
        });
        pic.chunks(4).filter(|c| c[0] == 70).count()
    });
    assert!(outline[0] > 0 && outline[1] == 0, "{outline:?}");
    assert_eq!(s.g.messages(), Vec::<String>::new());
    assert_eq!(crate::gpu::take_failure(), None);
}

#[test]
fn a_flying_face_faces_as_it_has_turned() {
    let Some(mut s) = hilly() else { return };
    let normal = mod_of(&seen(NORMAL));
    // a box 40 wide and deep and 20 high, whose top is the first of the faces; at the map's (300, 60, 200) from the frame's corner
    let corner = |x: i32, y: i32, z: i32| format!("{},{},{}", x << 16, y << 16, z << 16);
    let corners = [[-20, 20, 20], [20, 20, 20], [20, 20, -20], [-20, 20, -20], [-20, 0, -20], [20, 0, -20], [20, 0, 20], [-20, 0, 20]].map(|[x, y, z]| corner(x, y, z)).join(" ");
    let fly = |s: &mut Stage, lean: i32| {
        s.g.shows(Shows::Thing(60, Is::Wreck));
        s.item(&format!("shard screen 128 32 640 448 #30 {} {} {} {lean} 0 0 {corners}", 300 << 16, 60 << 16, 200 << 16));
        s.g.shows(Shows::Other);
    };
    // the middle of the top is at the row 32 + 200 - 80 / 2
    let flat = s.frame(1, &[(&normal, true)], |s| fly(s, 0));
    close(at(&flat, 1, 428, 192), shown([0.0, 1.0, 0.0]), "the top");
    // the side that is turned to the viewer
    close(at(&flat, 1, 428, 217), shown([0.0, 0.0, 1.0]), "the front");
    // an eighth of a turn, over to one side
    let leant = s.frame(1, &[(&normal, true)], |s| fly(s, 8192));
    let c = at(&leant, 1, 428, 192);
    let side = shown([1.0, 1.0, 0.0]);
    let other = shown([-1.0, 1.0, 0.0]);
    let about = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 5);
    assert!(about(c, side) || about(c, other), "{c:?}");
    assert_eq!(crate::gpu::take_failure(), None);
}

#[test]
fn a_zoomed_view_has_all_of_it() {
    let Some(mut s) = hilly() else { return };
    let view = [128, 32, 384, 240];
    let mut zoomed = |of: &str, scale| {
        let m = mod_of(&seen(of));
        let mods = [ModEffects { name: m.0, settings: &[], shaders: m.1.iter().map(|t| ModShader { name: "a.wgsl", text: t, on: true, data: &[] }).collect() }];
        s.g.begin(&mut s.r, 1, scale);
        s.g.set_effects(&mods, false, "view");
        // the interface's own, on the screen, where the view shows
        s.g.shows(Shows::Thing(200, Is::Shot));
        s.item("fill screen 0 0 640 480 200");
        s.g.shows(Shows::Other);
        s.g.view("view", 384, 272);
        s.g.draw_on("view");
        s.item("terrain view 128 32 384 240 m 384 0");
        s.g.shows(Shows::Thing(90, Is::Unit));
        s.g.units(vec![0x1234]);
        s.item("fill view 200 100 220 120 30");
        s.g.shows(Shows::Fog);
        s.item("gray view 210 90 300 130");
        s.item("fill view 300 90 340 130 0");
        s.g.shows(Shows::Other);
        s.g.run_effects(&World { rect: view, camera: (384, 0), time: 2.0 });
        s.g.show_view("view", view, WORLD);
        s.g.finish(None);
        assert_eq!(s.g.messages(), Vec::<String>::new());
        s.g.read_shown()
    };
    // a pixel of the view is on 2 by 2 of the screen's
    let on = |x: usize, y: usize| (128 + (x - 128) * 2 + 1, 32 + (y - 32) * 2 + 1);
    for scale in [1, 2] {
        let kind = zoomed(KIND, scale);
        let told = |x, y| { let c = at(&kind, 1, on(x, y).0, on(x, y).1); (c[0], c[1]) };
        assert_eq!([told(205, 110), told(215, 110), told(250, 110), told(320, 110), told(180, 200)], [(20, 100), (20, 50), (10, 50), (0, 0), (10, 100)]);
        let unit = zoomed("vec3<f32>(f32(btm_unit(at) / 256), f32(btm_unit(at) % 256), 0.0) / 255.0", scale);
        assert_eq!([(205, 110), (215, 110), (180, 200), (320, 110)].map(|(x, y)| at(&unit, 1, on(x, y).0, on(x, y).1)), [[18, 52, 0], [18, 52, 0], [0; 3], [0; 3]]);
        let normal = zoomed(NORMAL, scale);
        close(at(&normal, 1, on(180, 200).0, on(180, 200).1), shown([-0.25, 1.0, 0.0]), "the ground");
        close(at(&normal, 1, on(205, 110).0, on(205, 110).1), shown([0.0, 2.0, 1.0]), "the thing");
        // the place (52, 168) shows the picture's (436, 168), at 27.25 cells
        let ground = zoomed("vec3<f32>(btm_ground(at), btm_map_height(btm_view.camera + at), 0.0) / 255.0", scale);
        close(at(&ground, 1, on(180, 200).0, on(180, 200).1), [109, 109, 0], "the ground's height");
        let picture = zoomed("btm_map_colour(btm_view.camera + at)", scale);
        assert!(picture != kind);
        let there = at(&picture, 1, on(210, 110).0, on(210, 110).1);
        close(there, colour(super::inputs::picture(384 + 82, 78)), "the map's picture under a thing");
    }
    assert_eq!(crate::gpu::take_failure(), None);
}

#[test]
fn only_what_a_running_shader_reads_is_drawn() {
    let reads = |of: &str| check(seen(of)[0].as_bytes()).unwrap().reads;
    let none = Reads::default();
    assert_eq!(reads("btm_world(at) + btm_view.time"), none);
    assert_eq!(reads("vec3<f32>(btm_height(at))"), Reads { heights: true, ..none });
    for of in ["btm_normal(at)", "vec3<f32>(f32(btm_kind(at) + BTM_WRECK))", "vec3<f32>(f32(btm_sight(at)))"] {
        assert_eq!(reads(of), Reads { faces: true, ..none });
    }
    assert_eq!(reads("vec3<f32>(btm_ground(at))"), Reads { ground: true, ..none });
    // one picture has both
    for of in ["vec3<f32>(f32(btm_unit(at)))", "vec3<f32>(f32(btm_over(at) + BTM_GHOST))"] {
        assert_eq!(reads(of), Reads { units: true, ..none });
    }
    assert_eq!(reads("vec3<f32>(btm_map_height(at))"), Reads { cells: true, ..none });
    assert_eq!((reads("btm_map_colour(at)"), reads("btm_map_size().xyx")), (Reads { map: true, ..none }, Reads { map: true, ..none }));

    let Some(mut s) = hilly() else { return };
    s.r.models.insert("flat".into(), Some(Rc::new(model_of([[-20, 20, -20], [20, 20, -20], [20, 20, 20], [-20, 20, 20]]))));
    s.r.pics.insert("@puff".into(), Rc::new(Picture { w: 20, h: 20, transparent: 9, pix: (0..400).map(|i| if i % 20 < 10 { 60 } else { 9 }).collect(), ..Default::default() }));
    let plain = s.frame(1, &[], |s| stand(s, "none", 0, 0));
    let same = files("Same", &[SAME]);
    assert!(s.frame(1, &[(&same, true)], |_| {}) == plain);
    assert!(s.g.heights.is_none());
    // one that reads all of it and shows nothing of it: the world's own pixels are drawn with the other targets, and are the same
    let all = "select(btm_world(at), vec3<f32>(btm_height(at) + btm_ground(at) + btm_map_height(at) + f32(btm_kind(at) + btm_unit(at) + btm_over(at)), btm_map_size()) + btm_normal(at) + btm_map_colour(at), at.x < -1.0)";
    let world = |s: &mut Stage| {
        s.g.shows(Shows::Thing(90, Is::Unit));
        s.item("fill screen 200 100 220 120 30");
        for (draw, build, cloak) in [("z", 0.0, 0), ("z", 0.0, 1), ("sz", 0.5, 0)] {
            with_shadow(s, draw, build, cloak);
        }
        for (i, what) in [Over::Spark, Over::Light, Over::Smoke].into_iter().enumerate() {
            s.g.shows(Shows::Over(what));
            let line = ["fill screen 205 95 215 105 44", "fade screen 180 180 230 200 9", "sprite_blend screen 128 32 640 448 @puff 190 190"][i];
            s.item(line);
        }
        s.g.shows(Shows::Fog);
        s.item("gray screen 210 90 300 130");
        s.item("dither screen 200 300 240 340 1");
        s.item("fill screen 300 90 340 130 0");
        s.g.shows(Shows::Other);
    };
    for scale in [1, 2] {
        let plain = s.frame(scale, &[], world);
        for of in [all, "btm_world(at) + 0.0 * btm_normal(at)", "btm_world(at) + 0.0 * btm_ground(at)", "btm_world(at) + 0.0 * f32(btm_over(at))"] {
            assert!(s.frame(scale, &[(&mod_of(&seen(of)), true)], world) == plain, "{of}");
        }
        // two mods that read different ones, and one of them alone after that
        let (a, b) = (mod_of(&seen("vec3<f32>(btm_height(at) / 255.0)")), mod_of(&seen(KIND)));
        let (only_a, only_b) = (s.frame(scale, &[(&a, true), (&b, false)], world), s.frame(scale, &[(&a, false), (&b, true)], world));
        assert!(s.frame(scale, &[(&b, true), (&a, true)], world) == only_a);
        assert!(s.frame(scale, &[(&a, true), (&b, true)], world) == only_b);
        assert!(only_a != only_b);
    }
    assert_eq!(s.g.messages(), Vec::<String>::new());
    assert_eq!(crate::gpu::take_failure(), None);
}

/// Each direction comes back from the two numbers that keep it, and the CPU's way of keeping one agrees.
#[test]
fn a_direction_is_kept_in_two_numbers() {
    for (a, b, c, want) in [
        ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        ([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 5.0, 0.0], [0.0, 0.0, 1.0]),
        ([3.0, 0.0, 0.0], [3.0, 0.0, 2.0], [7.0, 3.0, 0.0], [-0.6, 0.8, 0.0]),
        // leans over to the viewer
        ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 2.0, 1.0], [0.0, -0.4472, 0.8944]),
    ] {
        let f = super::super::super::heights::facing([a, b, c]);
        let p = [f & 63, f >> 6].map(|v| v as f32 / 31.0 - 1.0);
        let y = 1.0 - p[0].abs() - p[1].abs();
        let t = (-y).max(0.0);
        let q = p.map(|v| v - if v >= 0.0 { t } else { -t });
        let long = (q[0] * q[0] + y * y + q[1] * q[1]).sqrt();
        let got = [q[0], y, q[1]].map(|v| v / long);
        assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 0.04), "{got:?} {want:?}");
    }
    assert_eq!(super::super::super::heights::facing([[1.0; 3]; 3]), 0);
}

#[test]
fn the_low_sun_lights_what_faces_it_and_hills_throw_shadows() {
    let text = include_str!("../../../mods/low-sun/sun.wgsl");
    assert_eq!(check(text.as_bytes()).unwrap().reads, Reads { heights: true, faces: true, units: true, cells: true, ..Reads::default() });
    let Some(mut s) = hilly() else { return };
    s.r.pics.insert("@puff".into(), Rc::new(Picture { w: 20, h: 20, transparent: 9, pix: vec![60; 400], ..Default::default() }));
    let mut lit = |settings: [i32; 5]| {
        let mut m = files("Low Sun", &[text]);
        m.2 = settings.to_vec();
        s.frame(1, &[(&m, true)], |s| {
            s.g.shows(Shows::Thing(90, Is::Shot));
            s.item("fill screen 300 100 320 120 200");
            // on the hill's dark side: a flame that is half transparent, the light of an explosion, and smoke
            s.g.shows(Shows::Thing(90, Is::Blast));
            s.item("sprite_blend screen 128 32 640 448 @puff 400 222");
            s.g.shows(Shows::Over(Over::Light));
            s.item("fade screen 400 250 410 260 9");
            s.g.shows(Shows::Over(Over::Smoke));
            s.item("sprite_blend screen 128 32 640 448 @puff 400 272");
            s.g.shows(Shows::Fog);
            s.item("fill screen 500 90 600 300 0");
            s.g.shows(Shows::Other);
        })
    };
    let bright = |pic: &[u8], x, y| at(pic, 1, x, y).iter().map(|&c| c as u32).sum::<u32>();
    let day = lit([0, 300, 32, 100, 0]);
    let [left, right] = [270, 90].map(|from| lit([100, from, 32, 0, 0]));
    // the slope of `hill` faces the left
    assert!(bright(&left, 228, 232) > bright(&day, 228, 232) && bright(&right, 228, 232) < bright(&day, 228, 232));
    // the low ground right behind its top
    let shadow = lit([100, 270, 32, 100, 0]);
    assert!(bright(&shadow, 408, 215) < bright(&left, 408, 215));
    // what gives light of its own keeps it there, and smoke has none
    assert_eq!([225, 255].map(|y| at(&shadow, 1, 405, y)), [225, 255].map(|y| at(&day, 1, 405, y)));
    assert!(bright(&shadow, 405, 275) < bright(&day, 405, 275));
    assert_eq!((at(&shadow, 1, 310, 110), at(&shadow, 1, 550, 200)), (colour(200), [0; 3]));
    assert_eq!(s.g.messages(), Vec::<String>::new());
    assert_eq!(crate::gpu::take_failure(), None);
}
