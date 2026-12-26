//! The pictures of mods' own that their shaders draw into and read (`specs/client-lua.md`, section 4.16): the version 1.3 names.
use super::super::super::Size;
use super::*;

/// A mod with pictures, and its shaders.
struct Steps(&'static str, Vec<ModPicture<'static>>, Vec<Step>);

struct Step {
    name: String,
    text: Arc<Vec<u8>>,
    at: At,
    draws: Draws,
    into: Option<u8>,
    from: [Option<u8>; READS],
    data: Vec<u8>,
    on: bool,
}

const VIEW: Size = Size::View(1);
/// All of the world.
const ALL: [f32; 4] = [0.0, 0.0, 512.0, 416.0];

fn picture(name: &'static str, size: Size, wide: bool, keep: bool) -> ModPicture<'static> {
    ModPicture { name, size, wide, keep, repeat: false, levels: 1 }
}

fn all_of(from: &[u8]) -> [Option<u8>; READS] {
    std::array::from_fn(|i| from.get(i).copied())
}

/// An effect at the end that gives this.
fn effect(gives: &str, into: Option<u8>, from: &[u8]) -> Step {
    let kind = if into.is_some() { "vec4<f32>" } else { "vec3<f32>" };
    let text = format!("fn effect(at: vec2<f32>) -> {kind} {{ return {gives}; }}");
    Step { name: "a.wgsl".into(), text: Arc::new(text.into_bytes()), at: At::End, draws: Draws::Effect, into, from: all_of(from), data: vec![], on: true }
}

/// Rects at the end, of which `paint` gives this.
fn shapes(gives: &str, blend: Blend, into: Option<u8>, from: &[u8], all: &[([f32; 4], [f32; 4])]) -> Step {
    let r = rects("", &format!("fn paint(p: BtmPoint) -> vec4<f32> {{ return {gives}; }}"), At::End, blend, all);
    Step { text: r.1[0].clone(), draws: r.4[0].1, data: r.3, into, from: all_of(from), ..effect("", None, &[]) }
}

impl Steps {
    fn mod_of(&self) -> ModEffects<'_> {
        let shaders = self.2.iter().map(|s| {
            let shapes = if s.draws == Draws::Effect { 0 } else { s.data.len() as u32 / 32 };
            ModShader { name: &s.name, text: &s.text, on: s.on, at: s.at, draws: s.draws, into: s.into, from: s.from, data: &s.data, shapes }
        });
        ModEffects { name: self.0, settings: &[], shaders: shaders.collect(), pictures: self.1.clone() }
    }

    fn switch(&mut self, on: bool) -> &Steps {
        self.2.iter_mut().for_each(|s| s.on = on);
        self
    }
}

impl Stage {
    fn see(&mut self, scale: u32, mods: &[&Steps]) -> Vec<u8> {
        self.with(scale, &mods.iter().map(|m| m.mod_of()).collect::<Vec<_>>(), false, &mut |_, _| {})
    }

    /// No shader failed, and the adapter reported nothing.
    fn well(&mut self) {
        assert_eq!((self.g.messages(), crate::gpu::take_failure()), (vec![], None));
    }

    /// The pictures of the first mod that are made.
    fn made(&self) -> Vec<bool> {
        self.g.effects.as_ref().unwrap().mods[0].pictures.iter().map(|p| p.taken() > 0).collect()
    }
}

/// The colour that a frame has at a place of the world.
fn world_at(pic: &[u8], scale: u32, x: usize, y: usize) -> [u8; 3] {
    at(pic, scale as usize, 128 + x, 32 + y)
}

fn bytes(v: [f32; 3]) -> [u8; 3] {
    v.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

#[test]
fn a_picture_of_each_size_and_format_holds_what_is_drawn_into_it() {
    let Some(mut s) = Stage::new() else { return };
    for (size, places, pixels) in [
        (VIEW, "btm_view.size", [(512, 416), (1024, 832)]),
        (Size::View(2), "btm_view.size", [(256, 208), (512, 416)]),
        // rows that don't come out even
        (Size::View(64), "btm_view.size", [(8, 7), (16, 13)]),
        // as large at each scale
        (Size::World(1), "btm_view.size", [(512, 416); 2]),
        (Size::World(64), "btm_view.size", [(8, 7); 2]),
        (Size::Fixed(37, 300), "vec2<f32>(37.0, 300.0)", [(37, 300); 2]),
        (Size::Fixed(1, 1), "vec2<f32>(1.0, 1.0)", [(1, 1); 2]),
    ] {
        for (scale, wide) in [(1, false), (2, false), (1, true), (2, true)] {
            let (w, h): (u32, u32) = pixels[scale as usize - 1];
            // from -1 to 2 across it and down it
            let slope = format!("vec4<f32>(at / {places} * 3.0 - 1.0, 0.25, 0.75)");
            let mut show = |of: &str| {
                let m = Steps("M", vec![picture("p", size, wide, false)], vec![effect(&slope, Some(0), &[]), effect(of, None, &[0])]);
                s.see(scale, &[&m])
            };
            let held = |v: f32| if wide { v } else { v.clamp(0.0, 1.0) };
            let pixel = |i: f32, n: u32| held((i.clamp(0.0, n as f32 - 1.0) + 0.5) / n as f32 * 3.0 - 1.0);
            // at a part of the way across it, between the two pixels there
            let along = |v: f32, n: u32| {
                let p = v * n as f32 - 0.5;
                pixel(p.floor(), n) + (pixel(p.floor() + 1.0, n) - pixel(p.floor(), n)) * (p - p.floor())
            };
            let seen = |v: [f32; 3]| bytes(v.map(|v| (v + 1.0) / 3.0));
            let whole = show(&format!("(btm_picture(0, at / btm_view.size * {places}).xyw + 1.0) / 3.0"));
            for (x, y) in [(0, 0), (100, 300), (256, 208), (400, 60), (511, 415)] {
                let part = |v: usize, n: f32| (v as f32 + 0.5 / scale as f32) / n;
                let (got, want) = (world_at(&whole, scale, x, y), seen([along(part(x, 512.0), w), along(part(y, 416.0), h), 0.75]));
                assert!(near(got, want), "{size:?} wide {wide} at {scale}, {x} {y}: {got:?} {want:?}");
            }
            // its size, and that of one that isn't in "reads"
            let sizes = world_at(&show("vec3<f32>(btm_picture_size(0) / 2048.0, btm_picture_size(1).x / 4.0)"), scale, 100, 100);
            assert!(near(sizes, bytes([w as f32 / 2048.0, h as f32 / 2048.0, 0.25])), "{size:?}: {sizes:?}");
            // its pixels, past its edges too
            for (xy, x, y) in [("-9, -9", 0, 0), ("90000, 90000", w - 1, h - 1), ("0, 1", 0, 1u32.min(h - 1))] {
                let got = world_at(&show(&format!("(btm_picture_pixel(0, vec2<i32>({xy})).xyz + 1.0) / 3.0")), scale, 100, 100);
                let want = seen([pixel(x as f32, w), pixel(y as f32, h), 0.25]);
                assert!(near(got, want), "{size:?} wide {wide} {xy}: {got:?} {want:?}");
            }
        }
    }
    s.well();
}

#[test]
fn shapes_are_blended_into_a_picture_as_their_part_says() {
    let Some(mut s) = Stage::new() else { return };
    let first = [0.5, -0.5, 3.0, 0.5];
    let second = [2.0, 1.0, -0.25, 0.25];
    for (wide, size) in [(true, VIEW), (false, VIEW), (true, Size::Fixed(512, 416)), (true, Size::View(4))] {
        let held = |v: f32| if wide { v } else { v.clamp(0.0, 1.0) };
        for (scale, blend) in [1, 2].into_iter().flat_map(|scale| [Blend::Over, Blend::Add, Blend::Max, Blend::AddMax, Blend::Set].map(|b| (scale, b))) {
            // the first over the whole picture, the second on a part of it
            let both = [(ALL, first), ([100.0, 60.0, 200.0, 160.0], second)];
            let show = |of: &str| Steps("M", vec![picture("p", size, wide, false)], vec![shapes("p.a", blend, Some(0), &[], &both), effect(&format!("btm_picture(0, at).{of} * 0.2 + 0.4"), None, &[0])]);
            // what goes into 8 bits is cut before it is blended, and after. The alpha of what is added or compared is a number as the others
            let blended = |p: [f32; 4], c: [f32; 4]| -> [f32; 4] {
                std::array::from_fn(|i| {
                    held(match blend {
                        Blend::Over => p[i] * (1.0 - c[3]) + if i == 3 { c[3] } else { held(c[i] * c[3]) },
                        Blend::Add => p[i] + held(c[i]),
                        Blend::AddMax if i < 3 => p[i] + held(c[i]),
                        Blend::Set => c[i],
                        _ => p[i].max(held(c[i])),
                    })
                })
            };
            let one = blended([0.0; 4], first);
            let two = blended(one, second);
            for (of, k) in [("xyz", [0, 1, 2]), ("www", [3; 3])] {
                let pic = s.see(scale, &[&show(of)]);
                for ((x, y), v) in [((50, 50), one), ((150, 100), two)] {
                    let (got, want) = (world_at(&pic, scale, x, y), bytes(k.map(|k| v[k] * 0.2 + 0.4)));
                    assert!(near(got, want), "{blend:?} wide {wide} {size:?} at {scale} {of}: {got:?} {want:?}");
                }
            }
        }
    }
    s.well();
}

#[test]
fn a_shader_reads_four_pictures_that_effects_and_shapes_draw_into() {
    let Some(mut s) = Stage::new() else { return };
    let pictures = || vec![picture("a", VIEW, true, false), picture("b", Size::View(8), false, false), picture("c", Size::Fixed(9, 3), true, false), picture("d", Size::View(2), true, false)];
    let steps = || vec![
        // an effect and shapes in one, in their order; three numbers are a colour, whose alpha is 1
        effect("vec4<f32>(0.1, 0.0, 0.0, 0.0)", Some(0), &[]),
        shapes("p.a", Blend::Add, Some(0), &[], &[(ALL, [0.1, 0.0, 0.0, 0.0])]),
        Step { text: Arc::new(b"fn effect(at: vec2<f32>) -> vec3<f32> { return vec3<f32>(0.0, 0.2, 0.0); }".to_vec()), ..effect("", Some(1), &[]) },
        effect("vec4<f32>(0.0, 0.0, 0.3, 0.0)", Some(2), &[]),
        // reads in its own order, and what it draws can be read by the next
        effect("btm_picture(1, vec2<f32>(4.0, 1.0)) + btm_picture(0, at) * 2.0 * btm_picture(0, at).w", Some(3), &[1, 2]),
        effect("(btm_picture(0, at) + btm_picture(1, at) + btm_picture(2, at) + btm_picture(3, vec2<f32>(4.0, 1.0)) + btm_picture(4, at) + btm_picture(-1, at)).xyz", None, &[0, 1, 3, 2]),
    ];
    let see = |s: &mut Stage, change: &dyn Fn(&mut Vec<Step>)| {
        let mut m = Steps("M", pictures(), steps());
        change(&mut m.2);
        world_at(&s.see(1, &[&m]), 1, 100, 100)
    };
    let got = see(&mut s, &|_| {});
    assert!(near(got, bytes([0.2, 0.2 + 0.4, 0.3 + 0.3])), "{got:?}");
    // what is drawn after it isn't read, though its part comes first when the place is an earlier one
    let got = see(&mut s, &|m| { m[0].at = At::Ground; m.swap(0, 5) });
    assert!(near(got, bytes([0.1, 0.0, 0.0])), "{got:?}");
    // without a shader that draws it a picture is all 0
    let got = see(&mut s, &|m| m[3].on = false);
    assert!(near(got, bytes([0.2, 0.6, 0.0])), "{got:?}");
    // nothing of the frame before is in one that isn't kept
    let mut m = Steps("M", pictures(), steps());
    s.see(1, &[&m]);
    m.2[0].on = false;
    let got = world_at(&s.see(1, &[&m]), 1, 100, 100);
    assert!(near(got, bytes([0.1, 0.6, 0.6])), "{got:?}");
    s.well();
}

#[test]
fn a_shader_reads_eight_pictures_beside_all_that_btm_gives() {
    let Some(mut s) = Stage::new() else { return };
    s.r.maps.insert("m".into(), Some(Rc::new(inputs::hills())));
    const NAMES: [&str; 8] = ["a", "b", "c", "d", "e", "f", "g", "h"];
    let pictures: Vec<_> = NAMES.iter().enumerate().map(|(i, n)| ModPicture { repeat: i % 2 == 1, ..picture(n, Size::Fixed(1 + i as u32, 2), true, false) }).collect();
    let mut steps: Vec<_> = (0..8).map(|i| effect(&format!("vec4<f32>({}.0)", 1 << i), Some(i), &[])).collect();
    let sum: Vec<_> = (0..8).map(|k| format!("btm_picture({k}, vec2<f32>(0.5)).x")).collect();
    let btm = "btm_world(at) * 0.0 + btm_normal(at) * 0.0 + vec3<f32>(btm_height(at) + btm_ground(at), btm_map_height(at), f32(btm_kind(at))) * 0.0 + btm_map_colour(at)";
    // each by its own number, and all of them
    steps.push(effect(&format!("select({btm}, vec3<f32>({}) / 255.0, at.x > 200.0)", sum.join(" + ")), None, &[0, 1, 2, 3, 4, 5, 6, 7]));
    let m = Steps("M", pictures.clone(), steps);
    let pic = s.see(1, &[&m]);
    assert_eq!(world_at(&pic, 1, 300, 100), [255; 3]);
    let own = Steps("Own", vec![], vec![effect("btm_map_colour(at)", None, &[])]);
    assert!(near(world_at(&pic, 1, 100, 100), world_at(&s.see(1, &[&own]), 1, 100, 100)));
    for k in 0..8u8 {
        let mut m = Steps("M", pictures.clone(), (0..8).map(|i| effect(&format!("vec4<f32>({}.0)", 1 << i), Some(i), &[])).collect());
        let order: Vec<u8> = (0..8).map(|i| (i + k) % 8).collect();
        m.2.push(effect(&format!("vec3<f32>(btm_picture(0, at).x, btm_picture_pixel(7, vec2<i32>(at)).x, btm_picture_size({k}).x * 9.0) / 255.0"), None, &order));
        let want = [1 << k, 1 << ((7 + k) % 8), 9 * (1 + (2 * k) % 8)];
        assert_eq!(world_at(&s.see(1, &[&m]), 1, 100, 100), want);
    }
    s.well();
}

/// A stage has 16 textures on every adapter, and btm uses no more: 8 are its own, and 8 the mod's.
#[test]
fn a_shader_that_reads_all_there_is_uses_what_a_stage_has() {
    let Some(mut s) = Stage::new() else { return };
    s.r.maps.insert("m".into(), Some(Rc::new(inputs::hills())));
    let mut all = [
        "btm_world(at)",
        "vec3<f32>(fract(btm_height(at) / 64.0))",
        "btm_normal(at) * 0.5 + 0.5",
        "vec3<f32>(f32(btm_kind(at)), f32(btm_sight(at)), 0.0) / 60.0",
        "vec3<f32>(f32(btm_unit(at) + btm_over(at) + 9) / 20.0)",
        "vec3<f32>(fract(btm_ground(at) / 32.0))",
        "vec3<f32>(fract(btm_map_height(at) / 32.0))",
        "btm_map_colour(at)",
    ]
    .map(String::from)
    .to_vec();
    all.extend((0..8).map(|k| format!("btm_picture({k}, at).xyz")));
    const NAMES: [&str; 8] = ["a", "b", "c", "d", "e", "f", "g", "h"];
    let sizes = [VIEW, Size::View(2), Size::World(1), Size::Fixed(512, 416)];
    let pictures: Vec<_> = (0..8).map(|k| ModPicture { repeat: k % 2 == 1, levels: 1 + k as u32, ..picture(NAMES[k], sizes[k % 4], k > 3, false) }).collect();
    // the sixteen in stripes
    let rows: String = all.iter().enumerate().map(|(i, a)| format!("    if (i32(at.y) / 20 == {i}) {{ return {a}; }}\n")).collect();
    let stripes = format!("fn stripes(at: vec2<f32>) -> vec3<f32> {{\n{rows}    return vec3<f32>(0.0);\n}}\n");
    let from = [0, 1, 2, 3, 4, 5, 6, 7];
    let with_stripes = |mut m: Step| {
        m.text = Arc::new([stripes.as_bytes(), &m.text].concat());
        m
    };
    let whole = with_stripes(effect("stripes(at)", None, &from));
    let used = check(&whole.text, At::End, Draws::Effect, false, true).unwrap().used;
    let textures: Vec<_> = [0, 1, 6, 7, 8, 9, 10, 12].into_iter().chain(PICTURES..PICTURES + READS).collect();
    assert!(textures.iter().chain(&[2]).copied().chain(SAMPLERS..SAMPLERS + READS).all(|i| used >> i & 1 == 1));
    assert_eq!((textures.len() as u32, s.g.device.limits().max_sampled_textures_per_shader_stage), (16, 16));
    let mut see = |last: Step| {
        let mut steps: Vec<_> = (0..8).map(|k| effect(&format!("vec4<f32>(at / 512.0, {k}.0 / 8.0, 1.0)"), Some(k), &[])).collect();
        steps.push(last);
        let m = Steps("M", pictures.clone(), steps);
        let pic = s.with(1, &[m.mod_of()], false, &mut |s, at| {
            if at == At::World {
                s.g.shows(Shows::Thing(90, Is::Wreck));
                s.item("fill screen 200 40 260 360 30");
            }
        });
        s.well();
        pic
    };
    // of a shader of shapes the script's numbers are in a buffer of another kind
    let shown = [see(whole), see(with_stripes(shapes("vec4<f32>(stripes(p.at), 1.0)", Blend::Over, None, &from, &[(ALL, [0.0; 4])])))];
    let mut black = 0;
    for (i, a) in all.iter().enumerate() {
        // as a shader that reads one alone shows it
        let alone = see(effect(a, None, &from));
        for x in [20, 90, 160, 300, 500] {
            let y = 20 * i + 9;
            let want = world_at(&alone, 1, x, y);
            assert!(shown.iter().all(|s| near(world_at(s, 1, x, y), want)), "{a} at {x}: {want:?}");
            black += (want == [0; 3]) as i32;
        }
    }
    assert!(black < 12, "{black}");
}

#[test]
fn the_glow_puts_light_around_an_explosion_and_leaves_the_rest() {
    let Some(mut s) = Stage::new() else { return };
    let pictures = [("near", 2), ("mid", 8), ("far", 32), ("halo", 4)].map(|(name, part)| picture(name, Size::World(part), true, false));
    let step = |text: &str, into, from: &[u8]| Step { text: Arc::new(text.into()), ..effect("", into, from) };
    let steps = vec![
        step(include_str!("../../../mods/glow/bright.wgsl"), Some(0), &[]),
        step(include_str!("../../../mods/glow/mid.wgsl"), Some(1), &[0]),
        step(include_str!("../../../mods/glow/far.wgsl"), Some(2), &[1]),
        step(include_str!("../../../mods/glow/halo.wgsl"), Some(3), &[0, 1, 2]),
        step(include_str!("../../../mods/glow/glow.wgsl"), None, &[3]),
    ];
    let m = Steps("Glow", pictures.to_vec(), steps);
    s.r.pics.insert("@fire".into(), Rc::new(Picture { w: 20, h: 20, transparent: 9, pix: vec![255; 400], ..Default::default() }));
    let mut see = |settings: &[i32], blast: Option<&str>, scale| {
        let pic = s.with(scale, &[ModEffects { settings, ..m.mod_of() }], false, &mut |s, at| {
            if let (At::World, Some(blast)) = (at, blast) {
                s.g.shows(Shows::Thing(90, Is::Blast));
                s.item(blast);
            }
            if at == At::World {
                // black to the right of it
                s.g.shows(Shows::Fog);
                s.item("fill screen 290 32 400 300 0");
            }
        });
        s.well();
        pic
    };
    // and a half transparent one, which has no kind
    let blasts = [("fill screen 260 120 280 140 255", 60), ("sprite_blend screen 128 32 640 448 @fire 260 120", 15)];
    for (scale, (blast, least)) in [1, 2].into_iter().flat_map(|s| blasts.map(|b| (s, b))) {
        let (none, off, on) = (see(&[50, 75], None, scale), see(&[0, 75], Some(blast), scale), see(&[50, 75], Some(blast), scale));
        let sum = |p: &[u8], x| world_at(p, scale, x, 98).iter().map(|c| *c as i32).sum::<i32>();
        let ground = sum(&none, 100);
        assert!((sum(&off, 122) - ground).abs() <= 3, "{ground}");
        // less with every step away from it, over the ground that is the same everywhere, and none far off or on the black
        let away = [128, 120, 105, 90].map(|x| sum(&on, x) - sum(&off, x));
        assert!(away.is_sorted_by(|a, b| a > b) && away[0] > least && away[3] >= 0, "{blast}: {away:?}");
        assert!((sum(&on, 400) - sum(&off, 400)).abs() <= 3);
        assert_eq!(world_at(&on, scale, 165, 98), [0; 3]);
    }
}

#[test]
fn a_picture_that_repeats_goes_on_from_its_other_side() {
    let Some(mut s) = Stage::new() else { return };
    // 0.1, 0.2, 0.3 and 0.4 across and as much down, in the two numbers
    for (size, places) in [(Size::Fixed(4, 4), "vec2<f32>(4.0)"), (VIEW, "btm_view.size")] {
        for repeat in [true, false] {
            let mut show = |of: &str| {
                let p = ModPicture { repeat, ..picture("p", size, true, false) };
                let first = effect(&format!("vec4<f32>((floor(at / {places} * 4.0) + 1.0) * 0.1, 0.0, 1.0)"), Some(0), &[]);
                world_at(&s.see(1, &[&Steps("M", vec![p], vec![first, effect(of, None, &[0])])]), 1, 100, 100)
            };
            let q = |x: f32, y: f32| format!("btm_picture(0, vec2<f32>({x:?}, {y:?}) / 4.0 * {places}).xyz");
            let or = |a: [f32; 3], b| bytes(if repeat { a } else { b });
            assert!(near(show(&q(-0.5, 0.5)), or([0.4, 0.1, 0.0], [0.1, 0.1, 0.0])));
            assert!(near(show(&q(5.5, 9.5)), or([0.2, 0.2, 0.0], [0.4, 0.4, 0.0])));
            assert!(near(show(&q(-1003.5, 1.5)), or([0.1, 0.2, 0.0], [0.1, 0.2, 0.0])));
            // on the edge itself it is between the two sides
            assert!(near(show(&q(0.0, 4.0)), or([0.25, 0.25, 0.0], [0.1, 0.4, 0.0])));
            if size == VIEW {
                continue;
            }
            for (x, y, a, b) in [(-1, 4, [0.4, 0.1, 0.0], [0.1, 0.4, 0.0]), (-4, 7, [0.1, 0.4, 0.0], [0.1, 0.4, 0.0]), (-101, 2, [0.4, 0.3, 0.0], [0.1, 0.3, 0.0])] {
                let got = show(&format!("btm_picture_pixel(0, vec2<i32>({x}, {y})).xyz"));
                assert!(near(got, or(a, b)), "{x} {y} {repeat}: {got:?}");
            }
        }
    }
    s.well();
}

/// The next level of a picture of one number: the means of what its pixels cover.
fn half_of((w, h): (usize, usize), of: &[f64]) -> ((usize, usize), Vec<f64>) {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let part = |i: usize, n: usize, all: usize, q: usize| {
        let (from, to) = (i as f64 * all as f64 / n as f64, (i + 1) as f64 * all as f64 / n as f64);
        ((q + 1) as f64).min(to) - (q as f64).max(from)
    };
    let mean = |x: usize, y: usize| {
        let mut sum = 0.0;
        for (i, v) in of.iter().enumerate() {
            sum += v * part(x, nw, w, i % w).max(0.0) * part(y, nh, h, i / w).max(0.0);
        }
        sum * (nw * nh) as f64 / (w * h) as f64
    };
    ((nw, nh), (0..nw * nh).map(|i| mean(i % nw, i / nw)).collect())
}

#[test]
fn the_levels_of_a_picture_are_means_of_the_one_before() {
    let Some(mut s) = Stage::new() else { return };
    for (w, h, levels, wide) in [(8usize, 8usize, 4, true), (7, 5, 13, true), (13, 1, 3, false), (37, 22, 6, false), (6, 31, 2, true)] {
        let start: Vec<_> = (0..w * h).map(|i| ((i * 7919 + i / w * 31) % 101) as f64 / 100.0).collect();
        let mut held = ((w, h), start.clone());
        let p = ModPicture { levels, ..picture("p", Size::Fixed(w as u32, h as u32), wide, false) };
        // the numbers that `held` starts with
        let number = format!("vec4<f32>(f32(((i32(at.y) * {w} + i32(at.x)) * 7919 + i32(at.y) * 31) % 101) / 100.0, 0.0, 0.0, 1.0)");
        let made = (w.max(h).ilog2() + 1).min(levels) as usize;
        let mut pics = Vec::new();
        for l in 0..made + 1 {
            // each of its pixels as 8 by 8 places, and between it and the next one beside it
            let ((lw, lh), all) = &held;
            let place = format!("(floor(vec2<f32>(at.x % 256.0, at.y) / 8.0) + 0.5) / vec2<f32>({lw}.0, {lh}.0) * vec2<f32>({w}.0, {h}.0)");
            let level = format!("{l}.0 + select(0.0, 0.5, at.x >= 256.0)");
            let m = Steps("M", vec![p], vec![effect(&number, Some(0), &[]), effect(&format!("vec3<f32>(btm_picture_level(0, {place}, {level}).x)"), None, &[0])]);
            let pic = s.see(1, &[&m]);
            for i in 0..lw.min(&32) * lh {
                let (x, y) = (i % lw.min(&32), i / lw.min(&32));
                // the interface has a rectangle there
                if (21..27).contains(&x) && (21..24).contains(&y) {
                    continue;
                }
                let (got, want) = (world_at(&pic, 1, x * 8 + 4, y * 8 + 4)[0], all[y * lw + x] * 255.0);
                assert!((got as f64 - want).abs() < 2.0 + l as f64 * !wide as u8 as f64 * 0.5, "{w} {h}, level {l}, {x} {y}: {got} {want}");
            }
            pics.push(pic);
            // past the last level there is the last
            if l + 1 < made {
                held = half_of(held.0, &held.1);
            }
        }
        // between two levels it is between what they have there
        if (w, h) == (8, 8) {
            let (_, second) = half_of((w, h), &start);
            // the middle of the first pixel is a quarter of the way in, so its smooth read in the next level is that level's edge
            let (got, want) = (world_at(&pics[0], 1, 256 + 4, 4)[0], (second[0] + start[0]) * 127.5);
            assert!((got as f64 - want).abs() < 2.0, "{got} {want}");
        }
    }
    s.well();
}

#[test]
fn the_levels_go_with_what_is_drawn_and_cleared() {
    let Some(mut s) = Stage::new() else { return };
    for size in [VIEW, Size::View(4), Size::Fixed(100, 60)] {
        let p = |keep| ModPicture { levels: 13, ..picture("p", size, true, keep) };
        let one = || shapes("vec4<f32>(1.0)", Blend::Add, Some(0), &[], &[([-1000.0, -1000.0, 1000.0, 1000.0], [0.0; 4])]);
        let mean = |n: &str| effect(&format!("vec3<f32>(btm_picture_level(0, at, 99.0).x) * {n}"), None, &[0]);
        // a step reads the mean of what it draws into, and adds it
        let again = || effect("btm_picture(0, at) + btm_picture_level(0, at, 99.0)", Some(0), &[0]);
        let see = |s: &mut Stage, m: &Steps| world_at(&s.see(1, &[m]), 1, 100, 100)[0];
        let m = Steps("M", vec![p(false)], vec![one(), mean("0.1"), one(), mean("0.1"), again(), mean("0.1")]);
        for (n, want) in [(2, 0.1), (4, 0.2), (6, 0.4)] {
            let some = Steps("M", vec![p(false)], m.2[..n].iter().map(|s| Step { name: s.name.clone(), text: s.text.clone(), data: s.data.clone(), ..*s }).collect());
            assert!(see(&mut s, &some).abs_diff((want * 255.0) as u8) <= 1, "{size:?} {n}");
        }
        // none is left when the picture is cleared, and all of it when it is kept
        let mut m = Steps("M", vec![p(false)], vec![one(), mean("0.2")]);
        let mut in_turn = |m: &Steps, want: &[u8]| want.iter().for_each(|w| assert!(see(&mut s, m).abs_diff(*w) <= 1, "{size:?} {want:?}"));
        in_turn(&m, &[51]);
        m.2[0].on = false;
        in_turn(&m, &[0]);
        let mut m = Steps("M", vec![p(true)], vec![one(), mean("0.2")]);
        in_turn(&m, &[51, 102, 153]);
        m.2[0].on = false;
        in_turn(&m, &[153, 153]);
    }
    s.well();
}

#[test]
fn a_shader_reads_the_picture_that_it_draws_into_as_it_was() {
    let Some(mut s) = Stage::new() else { return };
    let show = || effect("btm_picture(0, at).xyz", None, &[0]);
    // to the right by 50 places and greener, three times
    let start = || shapes("p.a", Blend::Over, Some(0), &[], &[([0.0, 0.0, 50.0, 416.0], [1.0, 0.0, 0.0, 1.0])]);
    let again = || effect("btm_picture(0, at - vec2<f32>(50.0, 0.0)) + vec4<f32>(0.0, 0.1, 0.0, 0.0)", Some(0), &[0]);
    for size in [VIEW, Size::View(2)] {
        let mut see = |steps| {
            let m = Steps("M", vec![picture("p", size, true, false)], steps);
            let pic = s.see(1, &[&m]);
            assert!(s.see(1, &[&m]) == pic);
            [25, 75, 125, 175, 225].map(|x| world_at(&pic, 1, x, 50))
        };
        let are = |got: [[u8; 3]; 5], want: [[f32; 3]; 5]| assert!(got.iter().zip(want).all(|(g, w)| near(*g, bytes(w))), "{size:?}: {got:?} {want:?}");
        // what is past the edge is the edge's
        are(see(vec![start(), again(), again(), again(), show()]), [[1.0, 0.3, 0.0], [1.0, 0.3, 0.0], [1.0, 0.3, 0.0], [1.0, 0.3, 0.0], [0.0, 0.3, 0.0]]);
        // shapes see none of each other in it, and what they don't cover stays
        let twice = ([100.0, 0.0, 200.0, 416.0], [0.0; 4]);
        let add = shapes("btm_picture(0, p.at - vec2<f32>(100.0, 0.0)) + vec4<f32>(0.0, 0.2, 0.0, 0.0)", Blend::Add, Some(0), &[0], &[twice, twice]);
        are(see(vec![start(), add, show()]), [[1.0, 0.0, 0.0], [0.0; 3], [1.0, 0.4, 0.0], [0.0, 0.4, 0.0], [0.0; 3]]);
        // the first to draw into it reads zeros
        are(see(vec![again(), show()]), [[0.0, 0.1, 0.0]; 5]);
        let add = shapes("btm_picture(0, p.at) + vec4<f32>(0.0, 0.2, 0.0, 0.0)", Blend::Add, Some(0), &[0], &[twice]);
        are(see(vec![add, show()]), [[0.0; 3], [0.0; 3], [0.0, 0.2, 0.0], [0.0, 0.2, 0.0], [0.0; 3]]);
    }
    s.well();
}

#[test]
fn a_picture_that_is_kept_holds_what_earlier_frames_drew_until_it_is_cleared() {
    let Some(mut s) = Stage::new() else { return };
    // each frame adds a step to one that goes by the view and to one that doesn't
    let count = |keep| Steps("M", vec![picture("v", Size::View(2), true, keep), picture("f", Size::Fixed(4, 4), true, keep)], vec![
        effect("btm_picture(0, at) + 0.1", Some(0), &[0]),
        shapes("vec4<f32>(0.1)", Blend::Add, Some(1), &[], &[([0.0, 0.0, 4.0, 4.0], [0.0; 4])]),
        effect("vec3<f32>(btm_picture(0, at).x, btm_picture(1, vec2<f32>(2.0)).x, 0.0)", None, &[0, 1]),
    ]);
    let seen = |pic: &[u8], scale| world_at(pic, scale, 100, 100).map(|v| (v as f32 / 25.5).round() as u32);
    let once = count(false);
    assert_eq!([(); 3].map(|_| seen(&s.see(1, &[&once]), 1)), [[1, 1, 0]; 3]);
    let mut m = count(true);
    assert_eq!([(); 3].map(|_| seen(&s.see(1, &[&m]), 1)), [[1, 1, 0], [2, 2, 0], [3, 3, 0]]);
    assert_eq!([0, 1, 2].map(|i| s.g.take_made(0, i)), [1, 1, 0]);
    // a frame that the rasteriser draws changes nothing in them
    let palette = s.g.palette.clone();
    let kept = s.g.without_effects();
    s.g.leave(&mut s.r, kept);
    s.g.enter(&mut s.r, &palette, 1, 1);
    assert_eq!(seen(&s.see(1, &[&m]), 1), [4, 4, 0]);
    // another size of the view, or of its pixels
    assert_eq!(seen(&s.see(2, &[&m]), 2), [1, 5, 0]);
    assert_eq!([0, 1].map(|i| s.g.take_made(0, i)), [1, 0]);
    assert_eq!(seen(&s.see(2, &[&m]), 2), [2, 6, 0]);
    assert_eq!(seen(&s.see(1, &[&m]), 1), [1, 7, 0]);
    // the first frame of a match
    assert_eq!(seen(&s.with(1, &[m.mod_of()], true, &mut |_, _| {}), 1), [1, 1, 0]);
    // off and on again, with its memory given back in between
    s.see(1, &[&m]);
    assert_eq!(s.made(), [true, true]);
    s.see(1, &[m.switch(false)]);
    assert_eq!(s.made(), [false, false]);
    assert_eq!(seen(&s.see(1, &[m.switch(true)]), 1), [1, 1, 0]);
    // the one shader that is on needs only the second
    m.2[0].on = false;
    m.2[2].on = false;
    s.see(1, &[&m]);
    assert_eq!(s.made(), [false, true]);
    assert_eq!(seen(&s.see(1, &[m.switch(true)]), 1), [1, 3, 0]);
    s.well();
    // an error of a shader that isn't in use
    let mut m = count(true);
    m.2.push(Step { on: false, ..effect("btm_world(at)", None, &[]) });
    s.see(1, &[&m]);
    assert_eq!(seen(&s.see(1, &[&m]), 1), [2, 2, 0]);
    s.g.effects.as_mut().unwrap().fail("a fault", |_, _, s| s.reads.world);
    assert_eq!(seen(&s.see(1, &[&m]), 1), [1, 1, 0]);
    assert_eq!((s.g.messages(), crate::gpu::take_failure()), (vec!["mod M: the shader a.wgsl is off: a fault".to_string()], None));
}

#[test]
fn a_view_of_another_size_with_as_many_pixels_clears_a_picture() {
    let Ok((_, device, _)) = windowless() else { return };
    let view = |places, pixels| Drawn { places, pixels };
    for (size, places, pixels) in [(VIEW, false, false), (Size::View(4), false, false), (Size::World(1), false, true), (Size::Fixed(8, 8), true, true)] {
        let mut p = Own::new(&picture("p", size, false, true), false);
        assert!(!p.fits(view((100, 100), (200, 200))));
        p.make(&device, view((100, 100), (200, 200)), &mut None).unwrap();
        assert!(p.fits(view((100, 100), (200, 200))));
        assert_eq!((p.fits(view((200, 200), (200, 200))), p.fits(view((100, 100), (100, 100)))), (places, pixels));
    }
}

#[test]
fn shapes_are_put_where_a_picture_says() {
    let Some(mut s) = Stage::new() else { return };
    let text = "fn corner(shape: i32, corner: i32) -> BtmCorner {
    let place = btm_picture_pixel(0, vec2<i32>(shape, 0)).xy + btm_picture(0, vec2<f32>(0.5)).zw;
    let side = vec2<f32>(select(0.0, 20.0, corner == 1 || corner == 3 || corner == 4), select(0.0, 20.0, corner == 2 || corner == 4 || corner == 5));
    return BtmCorner(place + side, vec4<f32>(1.0), vec4<f32>(0.0), vec4<f32>(0.0));
}
fn paint(p: BtmPoint) -> vec4<f32> { return p.a; }";
    let two = [([0.0; 4], [0.0; 4]); 2];
    let place = effect("vec4<f32>(100.0 + 200.0 * floor(at.x), 50.0, 10.0, 5.0)", Some(0), &[]);
    let m = Steps("M", vec![picture("p", Size::Fixed(2, 1), true, false)], vec![place, Step { text: Arc::new(text.into()), from: all_of(&[0]), ..shapes("p.a", Blend::Over, None, &[0], &two) }]);
    let pic = s.see(1, &[&m]);
    for (x, y, there) in [(112, 57, true), (128, 73, true), (312, 57, true), (328, 73, true), (107, 57, false), (112, 52, false), (133, 60, false), (220, 60, false)] {
        assert_eq!(world_at(&pic, 1, x, y) == [255; 3], there, "{x} {y}");
    }
    s.well();
}

#[test]
fn a_number_that_is_none_is_0_in_a_picture() {
    let Some(mut s) = Stage::new() else { return };
    // a NaN, the infinities, and what is over a 16-bit float, made of the time, which is 2, and of a setting that it has none of, as a compiler knows other numbers
    let bad = "vec4<f32>(f32(btm_setting(1)), 1.0, -1.0, 1.0) / (btm_view.time - 2.0)";
    let show = "vec3<f32>(btm_picture(0, at).x + 0.5, btm_picture(0, at).yz / 131008.0 + 0.5)";
    let large = "vec4<f32>(0.0, btm_view.time * 1e6, btm_view.time * -1e6, 1.0)";
    for gives in [bad, large] {
        for draw in [effect(gives, Some(0), &[]), shapes(gives, Blend::Add, Some(0), &[], &[(ALL, [0.0; 4])])] {
            let m = Steps("M", vec![picture("p", VIEW, true, false)], vec![draw, effect(show, None, &[0])]);
            let got = world_at(&s.see(1, &[&m]), 1, 100, 100);
            assert!(near(got, bytes([0.5, 1.0, 0.0])), "{gives}: {got:?}");
        }
    }
    s.well();
}

#[test]
fn what_draws_into_pictures_alone_leaves_the_world_as_it_is() {
    let Some(mut s) = Stage::new() else { return };
    let p = || vec![picture("p", VIEW, true, false)];
    let step = |at, of: &str| Step { at, ..effect(of, Some(0), &[]) };
    let m = Steps("M", p(), vec![step(At::Ground, "vec4<f32>(btm_world(at), 1.0)"), step(At::World, "vec4<f32>(btm_height(at))"), step(At::End, "vec4<f32>(btm_world(at), 1.0)")]);
    for scale in [1, 2] {
        let plain = s.see(scale, &[]);
        assert!(s.see(scale, &[&m]) == plain);
        // so there is nothing to draw again for the rasteriser
        assert!(s.g.without_effects().is_none());
    }
    // others read the world before it and after it
    let (invert, bright) = (|| effect("1.0 - btm_world(at)", None, &[]), || effect("vec4<f32>(btm_world(at), 1.0)", Some(0), &[]));
    let only = s.see(1, &[&Steps("I", vec![], vec![invert()])]);
    for steps in [vec![bright(), invert()], vec![invert(), bright()], vec![bright(), invert(), bright()]] {
        assert!(s.see(1, &[&Steps("M", p(), steps)]) == only);
        assert!(s.g.without_effects().is_some());
    }
    s.well();
}

#[test]
fn steps_of_all_kinds_read_the_world_as_it_is_so_far() {
    let Some(mut s) = Stage::new() else { return };
    type Does = fn([f32; 3], [f32; 3]) -> ([f32; 3], [f32; 3]);
    let kinds: [(fn() -> Step, Does); 6] = [
        (|| effect("1.0 - btm_world(at)", None, &[]), |w, p| (w.map(|v| 1.0 - v), p)),
        (|| shapes("vec4<f32>(btm_world(p.at) * 0.5 + p.a.rgb, 1.0)", Blend::Over, None, &[], &[(ALL, [0.2, 0.0, 0.1, 1.0])]), |w, p| ([w[0] * 0.5 + 0.2, w[1] * 0.5, w[2] * 0.5 + 0.1], p)),
        (|| shapes("p.a", Blend::Add, None, &[], &[(ALL, [0.2, 0.0, 0.1, 1.0])]), |w, p| ([(w[0] + 0.2).min(1.0), w[1], (w[2] + 0.1).min(1.0)], p)),
        (|| effect("btm_picture(0, at).xyz", None, &[0]), |_, p| (p, p)),
        (|| effect("vec4<f32>(btm_world(at) * 0.8, 1.0)", Some(0), &[]), |w, _| (w, w.map(|v| v * 0.8))),
        (|| effect("(btm_world(at) + btm_picture(0, at).xyz) * 0.5", None, &[0]), |w, p| (std::array::from_fn(|i| (w[i] + p[i]) * 0.5), p)),
    ];
    // orders of four of them, in one mod or in two, each with a picture of its own
    for order in (0..6usize.pow(4)).step_by(5).map(|i| [i % 6, i / 6 % 6, i / 36 % 6, i / 216]) {
        let parts = if order[0] == 4 { vec![&order[..2], &order[2..]] } else { vec![&order[..]] };
        let mods: Vec<_> = parts.iter().map(|of| Steps("M", vec![picture("p", VIEW, true, false)], of.iter().map(|&i| kinds[i].0()).collect())).collect();
        let mut world = [50.0, 25.0, 94.0].map(|v: f32| v / 255.0);
        for of in &parts {
            let mut own = [0.0; 3];
            of.iter().for_each(|&i| (world, own) = kinds[i].1(world, own));
        }
        let got = world_at(&s.see(1, &mods.iter().collect::<Vec<_>>()), 1, 100, 100);
        assert!(got.iter().zip(bytes(world)).all(|(a, b)| a.abs_diff(b) <= 3), "{order:?}: {got:?} {:?}", bytes(world));
    }
    s.well();
}

#[test]
fn a_zoomed_view_has_the_pictures_on_its_own_pixels() {
    let Some(mut s) = Stage::new() else { return };
    let view = [128, 32, 384, 240];
    let m = Steps("M", vec![picture("p", Size::View(2), true, true), picture("sizes", Size::Fixed(3, 3), true, false)], vec![
        effect("vec4<f32>(at / btm_view.size, btm_picture(0, at).z + 0.25, 1.0)", Some(0), &[0]),
        effect("vec4<f32>(btm_picture_size(0) / 512.0, 0.0, 0.0)", Some(1), &[0]),
        effect("select(btm_picture(0, at).xyz, btm_picture(1, vec2<f32>(1.5)).xyz, at.y < 50.0)", None, &[0, 1]),
    ]);
    let mut zoomed = |scale| {
        s.g.begin(&mut s.r, 1, scale);
        s.g.set_effects(&[m.mod_of()], false, "view");
        s.item("fill screen 0 0 640 480 200");
        s.g.view("view", 384, 272);
        s.g.draw_on("view");
        s.item("terrain view 128 32 384 240 m 384 0");
        for at in [At::Ground, At::World, At::End] {
            s.g.run_effects(at, &World { rect: view, camera: (384, 0), time: 2.0 });
        }
        s.g.show_view("view", view, WORLD);
        s.item("fill screen 300 200 340 220 77");
        s.g.finish(None);
        s.g.read_shown()
    };
    for scale in [1, 2] {
        for frame in 1..3 {
            let pic = zoomed(scale);
            // the screen shows the view's places twice as large
            let got = world_at(&pic, 1, 401, 301);
            assert!(near(got, bytes([200.5 / 256.0, 150.5 / 208.0, 0.25 * frame as f32])), "{scale}: {got:?}");
            let got = world_at(&pic, 1, 401, 51);
            assert!(near(got, bytes([128.0 * scale as f32 / 512.0, 104.0 * scale as f32 / 512.0, 0.0])), "{scale}: {got:?}");
            assert_eq!((at(&pic, 1, 310, 210), at(&pic, 1, 5, 5)), ([77, 38, 27], [200, 100, 120]));
        }
    }
    s.well();
}

#[test]
fn mods_with_pictures_of_one_name_have_each_their_own() {
    let Some(mut s) = Stage::new() else { return };
    let of = |name, keep, colour: &str| Steps(name, vec![picture("p", VIEW, true, keep)], vec![
        shapes(colour, Blend::Add, Some(0), &[], &[(ALL, [0.0; 4])]),
        shapes("btm_picture(0, p.at)", Blend::Add, None, &[0], &[(ALL, [0.0; 4])]),
    ]);
    let (a, b) = (of("A", true, "vec4<f32>(0.1, 0.0, 0.0, 1.0)"), of("B", false, "vec4<f32>(0.0, 0.1, 0.0, 1.0)"));
    let black = Steps("0", vec![], vec![effect("vec3<f32>(0.0)", None, &[])]);
    // the alpha gathers in the one that is kept, and is cut when it is put on the world
    for frame in 1..4 {
        let got = world_at(&s.see(1, &[&black, &a, &b]), 1, 100, 100);
        assert!(near(got, bytes([0.1 * frame as f32, 0.1, 0.0])), "{got:?}");
    }
    s.well();
}

#[test]
fn an_error_in_one_step_switches_off_what_counts_on_it() {
    let Some(mut s) = Stage::new() else { return };
    let named = |name: &str, s: Step| Step { name: name.into(), ..s };
    let steps = |second: &str| vec![
        named("first", effect("vec4<f32>(btm_world(at), 1.0)", Some(0), &[])),
        named("second", effect(second, Some(1), &[0])),
        named("third", effect("btm_picture(0, at)", Some(2), &[1])),
        named("last", effect("btm_picture(0, at).xyz", None, &[2])),
        named("other", effect("btm_world(at) + 0.2", None, &[])),
    ];
    let pictures = || vec![picture("p", VIEW, true, false), picture("q", VIEW, true, false), picture("r", VIEW, true, true)];
    let half = Steps("Half", vec![], vec![effect("btm_world(at) * 0.5", None, &[])]);
    let (plain, only_half) = (s.see(1, &[]), s.see(1, &[&half]));
    let other = s.see(1, &[&Steps("O", vec![], vec![effect("btm_world(at) + 0.2", None, &[])]), &half]);
    // one that isn't valid: those run that read nothing of what it draws
    let bad = Steps("Bad", pictures(), steps("oops"));
    assert!(s.see(1, &[&bad, &half]) == other);
    let said = s.g.messages();
    assert!(said.len() == 3 && said[0].starts_with("mod Bad: the shader second is off: line 1: "), "{said:?}");
    assert_eq!(said[1..], ["mod Bad: the shader third is off: it reads the picture q, and second, which draws into it, is off", "mod Bad: the shader last is off: it reads the picture r, and third, which draws into it, is off"]);
    assert_eq!([0, 1, 2, 3, 4].map(|i| s.g.became(0, i) == Some(Became::Runs)), [true, false, false, false, true]);
    // one while they run: all of the mod's that are in use
    let good = Steps("Good", pictures(), steps("btm_picture(0, at)"));
    for faulty in 0..5 {
        s.see(1, &[]);
        s.see(1, &[&good, &half]);
        assert_eq!(s.g.messages(), Vec::<String>::new());
        s.g.effects.as_mut().unwrap().mods[0].shaders[faulty].pipes.as_ref().unwrap().own.destroy();
        assert!(s.see(1, &[&good, &half]) == plain, "{faulty}");
        let said = s.g.messages();
        assert!(said.len() == 5 && said.iter().all(|m| m.contains("is off: the graphics adapter ")), "{said:?}");
        assert!(s.see(1, &[&good, &half]) == only_half, "{faulty}");
        assert_eq!(s.made(), [false; 3]);
    }
    assert_eq!(crate::gpu::take_failure(), None);
}

/// A step that failed counts for those that read its picture only while it is switched on and no other that works draws into it.
#[test]
fn a_step_that_failed_takes_others_along_while_it_is_in_use() {
    let Some(mut s) = Stage::new() else { return };
    let named = |name: &str, s: Step| Step { name: name.into(), ..s };
    let steps = vec![
        named("bad", effect("oops", Some(0), &[])),
        named("good", effect("vec4<f32>(0.4)", Some(0), &[])),
        named("next", effect("btm_picture(0, at) * 0.5", Some(1), &[0])),
        named("last", effect("btm_picture(0, at).xyz", None, &[1])),
    ];
    let mut m = Steps("M", vec![picture("p", VIEW, true, false), picture("q", VIEW, true, false)], steps);
    let mut see = |bad: bool, good: bool| {
        (m.2[0].on, m.2[1].on) = (bad, good);
        let pic = s.see(1, &[&m]);
        let runs = [2, 3].map(|i| s.g.became(0, i) == Some(Became::Runs));
        (world_at(&pic, 1, 100, 100), runs, s.g.messages())
    };
    let ground = see(true, true);
    assert_eq!((ground.0, ground.1, ground.2.len()), ([51; 3], [true; 2], 1));
    assert!(ground.2[0].starts_with("mod M: the shader bad is off: line 1: "));
    // the player's setting has it off
    assert_eq!(see(false, true), ([51; 3], [true; 2], vec![]));
    // none draws into the picture, and none that failed should have
    assert_eq!(see(false, false), ([0; 3], [true; 2], vec![]));
    let (shown, runs, said) = see(true, false);
    assert_eq!((shown, runs), ([50, 25, 94], [false; 2]));
    assert_eq!(said, ["mod M: the shader next is off: it reads the picture p, and bad, which draws into it, is off", "mod M: the shader last is off: it reads the picture q, and next, which draws into it, is off"]);
    // they run again when that is over, and the player is told once
    assert_eq!(see(false, true), ([51; 3], [true; 2], vec![]));
    assert_eq!(see(true, false), ([50, 25, 94], [false; 2], vec![]));
    assert_eq!(see(true, true), ([51; 3], [true; 2], vec![]));
    assert_eq!(crate::gpu::take_failure(), None);
}

#[test]
fn pictures_that_take_too_much_are_not_made() {
    let Some(mut s) = Stage::new() else { return };
    let view = Drawn { places: (1920, 1080), pixels: (3840, 2160) };
    let own = |size, wide, twice| Own::new(&picture("p", size, wide, false), twice).bytes(view);
    assert_eq!((own(VIEW, false, false), own(Size::World(1), true, false), own(Size::View(2), false, true)), (3840 * 2160 * 4, 1920 * 1080 * 8, 1920 * 1080 * 8));
    assert_eq!((own(Size::Fixed(10, 5), false, false), own(Size::Fixed(4096, 4096), true, true)), (200, 256 << 20));
    let levels = |size, levels| Own::new(&ModPicture { levels, ..picture("p", size, true, false) }, false).bytes(view);
    assert_eq!((levels(Size::Fixed(4, 2), 2), levels(Size::Fixed(4, 2), 13), levels(Size::Fixed(5, 1), 3)), (10 * 8, 11 * 8, 8 * 8));
    // 8 of the pictures below for a mod, and 16 for all
    s.g.effects.as_mut().unwrap().most = [8, 16].map(|n| n * 512 * 416 * 8);

    const NAMES: [&str; 9] = ["a", "b", "c", "d", "e", "f", "g", "h", "i"];
    let many = |name, n: usize| {
        let mut steps: Vec<_> = (0..n).map(|i| effect("vec4<f32>(0.0, 0.1, 0.0, 1.0)", Some(i as u8), &[])).collect();
        steps.push(effect("btm_world(at) + btm_picture(0, at).xyz", None, &[n as u8 - 1]));
        steps.push(effect("btm_world(at) + vec3<f32>(0.1, 0.0, 0.0)", None, &[]));
        Steps(name, NAMES[..n].iter().map(|n| picture(n, VIEW, true, false)).collect(), steps)
    };
    let ground = [50, 25, 94].map(|v| v as f32 / 255.0);
    let plus = |r: f32, g: f32| bytes([ground[0] + r, ground[1] + g, ground[2]]);
    let see = |s: &mut Stage, mods: &[&Steps]| world_at(&s.see(1, mods), 1, 100, 100);
    let (mut eight, nine, more, one) = (many("Eight", 8), many("Nine", 9), many("More", 8), many("One", 1));
    assert!(near(see(&mut s, &[&eight, &more]), plus(0.2, 0.2)));
    s.well();
    // the frame in which it shows has no effects of that place
    assert!(near(see(&mut s, &[&nine]), plus(0.0, 0.0)));
    let why = "there is no memory for the picture i: with it the mod's pictures take 15 MiB in a view of 512 by 416 pixels, and may take 13";
    assert_eq!(s.g.messages(), [(); 2].map(|_| format!("mod Nine: the shader a.wgsl is off: {why}")));
    assert!(near(see(&mut s, &[&nine]), plus(0.1, 0.0)));
    assert_eq!([7, 8, 9, 10].map(|i| s.g.became(0, i) == Some(Became::Runs)), [true, false, false, true]);
    // of all mods together, of which one that is off has none
    see(&mut s, &[&eight, &more, &one]);
    let why = "there is no memory for the picture a: with it the pictures of all mods take 28 MiB in a view of 512 by 416 pixels, and may take 26";
    assert_eq!(s.g.messages(), [(); 2].map(|_| format!("mod One: the shader a.wgsl is off: {why}")));
    assert!(near(see(&mut s, &[&eight, &more, &one]), plus(0.3, 0.2)));
    see(&mut s, &[]);
    eight.switch(false);
    assert!(near(see(&mut s, &[&eight, &more, &one]), plus(0.2, 0.2)));
    s.well();
}

/// Has wgpu refuse what would take more of the adapter's memory than a part of it, as the adapter does when it has no more, and in the same way.
#[test]
fn an_adapter_without_memory_for_a_picture_goes_on_without_its_shaders() {
    // what a device reports is kept for the whole process, where other tests look at it: this one has a process of its own
    const ALONE: &str = "BTM_TEST_ALONE";
    if std::env::var_os(ALONE).is_none() {
        let name = concat!(module_path!(), "::an_adapter_without_memory_for_a_picture_goes_on_without_its_shaders").split_once("::").unwrap().1;
        let out = std::process::Command::new(std::env::current_exe().unwrap()).args([name, "--exact", "--nocapture"]).env(ALONE, "1").output().unwrap();
        let said = [out.stdout, out.stderr].map(|s| String::from_utf8_lossy(&s).into_owned()).concat();
        eprintln!("{said}");
        return assert!(out.status.success() && said.contains("1 passed"));
    }
    let half = Steps("Half", vec![picture("small", VIEW, true, false)], vec![effect("vec4<f32>(btm_world(at) * 0.5, 1.0)", Some(0), &[]), effect("btm_picture(0, at).xyz", None, &[0])]);
    let large = |name| ModPicture { levels: 13, ..picture(name, Size::Fixed(4096, 4096), true, true) };
    // each is there twice, as a shader reads the one it draws into: 2 times 341 MiB
    let again = |k| effect("btm_picture(0, at) + 0.1", Some(k), &[k]);
    let m = Steps("Large", vec![large("one"), large("two"), picture("p", VIEW, false, false)], vec![effect("vec4<f32>(1.0)", Some(2), &[]), again(0), again(1), effect("btm_picture(0, at).xyz + btm_picture(1, at).xyz", None, &[0, 1])]);
    // the least part with which the small one runs, as the frame and the other programs need some too
    let made = (5..100).step_by(5).find_map(|part| {
        let thresholds = wgpu::MemoryBudgetThresholds { for_resource_creation: Some(part), for_device_loss: None };
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { memory_budget_thresholds: thresholds, ..wgpu::InstanceDescriptor::new_without_display_handle_from_env() });
        let gpu = crate::gpu::Gpu::new(instance, None).ok()?;
        let mut s = Stage::on((gpu.adapter.clone(), gpu.device.clone(), gpu.queue.clone()))?;
        let (plain, only_half) = (s.see(1, &[]), s.see(1, &[&half]));
        let refused = crate::gpu::take_failure().is_some() || !s.g.messages().is_empty();
        (!refused).then_some((s, plain, only_half, part))
    });
    let Some((mut s, plain, only_half, part)) = made else { return eprintln!("no adapter: not checked") };
    // the small pictures are made first, so that they have their place before the large ones find none
    let shown = s.see(1, &[&half, &m]);
    let said = s.g.messages();
    eprintln!("with {part} % of the memory: {said:?}");
    if said.is_empty() {
        return eprintln!("all of it had a place, or this adapter tells no memory budget: not checked");
    }
    // no shader of that place runs in this frame. In the next the other mod's do, and none of this one: what its pictures took is free again
    assert!(shown == plain);
    for _ in 0..4 {
        s.see(1, &[&half, &m]);
    }
    assert!(s.see(1, &[&half, &m]) == only_half);
    let why = |k: &str| format!("mod Large: the shader a.wgsl is off: there is no memory for the picture {k}: the graphics adapter refuses it: ");
    assert!(said.len() == 4 && ["one", "two"].iter().any(|k| said.iter().all(|m| m.starts_with(&why(k)))), "{said:?}");
    assert_eq!(s.g.messages(), [""; 0]);
    assert_eq!([0, 1].map(|i| s.g.became(0, i)), [Some(Became::Runs); 2]);
    assert_eq!([0, 1, 2, 3].map(|i| s.g.became(1, i)), [Some(Became::Failed); 4]);
    assert_eq!(crate::gpu::take_failure(), None);
}

#[test]
fn a_file_that_draws_into_a_picture_is_checked_for_it() {
    let checked = |text: &str, draws, into, from| check(text.as_bytes(), At::End, draws, into, from).map(|_| ());
    let of = |kind: &str, gives: &str| format!("fn effect(at: vec2<f32>) -> {kind} {{ return {gives}; }}");
    let (three, four) = (of("vec3<f32>", "vec3<f32>(1.0)"), of("vec4<f32>", "vec4<f32>(1.0)"));
    assert_eq!((checked(&three, Draws::Effect, true, false), checked(&four, Draws::Effect, true, false), checked(&three, Draws::Effect, false, false)), (Ok(()), Ok(()), Ok(())));
    assert_eq!(checked(&four, Draws::Effect, false, false).unwrap_err(), "it has no fn effect(at: vec2<f32>) -> vec3<f32>");
    assert_eq!(checked(&of("vec2<f32>", "at"), Draws::Effect, true, false).unwrap_err(), "it has no fn effect(at: vec2<f32>) -> vec3<f32> or vec4<f32>");
    let solid = format!("{RECTS}fn paint(p: BtmPoint) -> BtmSolid {{ return BtmSolid(p.a, 9.0, vec3<f32>(0.0, 0.0, 1.0)); }}");
    assert_eq!(checked(&solid, Draws::Shapes(6, Blend::Solid), true, false).unwrap_err(), "solid shapes have a height, and a picture has none");
    // whichever function it calls, it can read one only if its part names one
    for call in ["btm_picture(0, at).xyz", "btm_picture_pixel(0, vec2<i32>(0)).xyz", "vec3<f32>(btm_picture_size(0), 0.0)"] {
        let text = of("vec3<f32>", call);
        assert_eq!(checked(&text, Draws::Effect, false, true), Ok(()));
        assert_eq!(checked(&text, Draws::Effect, false, false).unwrap_err(), "it reads btm_picture, and its part has no \"reads\" that names one");
    }
    assert!(checked(&format!("{RECTS}fn paint(p: BtmPoint) -> vec4<f32> {{ return oops; }}"), Draws::Shapes(6, Blend::Max), true, false).unwrap_err().starts_with("line 7: "));
    // what it doesn't use isn't bound: btm's textures and its mod's may be more than a stage has
    let used = |gives: &str| check(of("vec3<f32>", gives).as_bytes(), At::End, Draws::Effect, false, true).unwrap().used;
    assert_eq!(used("vec3<f32>(at, 0.0)").count_ones(), 1);
    let (one, two) = (used("btm_picture(0, at).xyz"), used("btm_picture_pixel(0, vec2<i32>(at)).xyz + btm_world(at)"));
    assert_eq!([one >> PICTURES, two >> PICTURES, one & 1, two & 1], [0xffff, 0xff, 0, 1]);
}
