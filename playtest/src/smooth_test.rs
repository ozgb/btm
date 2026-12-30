use super::*;
use engine_core::play::present::display::LiveOp;
use engine_core::play::scene::View;

const ONE: i32 = 65536;

fn model(x: i32, turn: i32, gun: i32) -> LiveOp {
    LiveOp::Line(format!("model BATTLEVIEW 128 32 640 448 any ARMPW 5 6 {} 0 0 0 {turn} 0 1 3f800000 0 0,0,0 k n s base,1,0,0,0,0,0,0 gun,1,0,{gun},0,{gun},0,0", x * ONE))
}

/// A frame at `tick` with a unit at `x`, seen from `camera`.
fn frame(n: u32, tick: u32, x: i32, turn: i32, gun: i32, camera: i32) -> Packet {
    let thing = Thing { ops: 0..1, script: 0..0, kind: Kind::Unit, shadow: false, seen: true, id: 7, of: None, unit: None, at: [x * ONE, 0, 0], from: None };
    let view = View { target: "BATTLEVIEW".into(), rect: [128, 32, 768, 576], camera: (camera, 0), margin: 64 };
    let scene = Scene { view, layers: vec![(Layer::World, 0..1)], things: vec![thing], shaders: vec![], looks: vec![], shadows: true, looked: Default::default() };
    Packet {
        frame: n,
        tick,
        steps: 1,
        ops: vec![model(x, turn, gun)],
        scene: Some(Box::new(scene)),
        cursor: String::new(),
        sounds: vec![],
        player_colors: [None; 10],
        map: None,
        new_files: false,
        client_sounds: vec![],
        rate: 60,
        time: tick as f64,
    }
}

fn seen(of: &[Packet], left: f64) -> ([f32; 2], Option<Moved>, [f32; 2]) {
    let mut past = Past::default();
    of.iter().for_each(|p| past.follow(p, &crate::draw::items(&p.ops)));
    let b = past.between(left);
    let (by, item) = b.thing(&of.last().unwrap().scene.as_ref().unwrap().things[0], 1);
    (by, item, b.camera(64))
}

#[test]
fn a_thing_and_the_camera_are_part_of_the_way() {
    let of = [frame(1, 10, 100, 65000, 100, 500), frame(2, 11, 110, 1000, 300, 520)];
    let (by, item, camera) = seen(&of, 0.5);
    let item = item.unwrap();
    assert_eq!((by, camera), ([-5.0, 0.0], [-10.0, 0.0]));
    assert_eq!(item.w[0], 105 * ONE);
    // over the full turn, not back through all of it
    assert_eq!(item.a[1], 65000 + 768);
    assert_eq!((item.pieces[1][0][1], item.pieces[1][1][0]), (200, 200));
    // at the end it is the frame itself
    let (by, item, camera) = seen(&of, 0.0);
    assert!(by == [0.0; 2] && item.is_none() && camera == [0.0; 2]);
}

#[test]
fn what_a_script_draws_for_a_box_goes_as_its_layers() {
    let p = frame(1, 10, 100, 0, 0, 500);
    let thing = Thing { ops: 0..3, script: 1..2, ..p.scene.unwrap().things[0].clone() };
    let past = Past::default();
    let b = past.between(0.0);
    assert_eq!([0, 1, 2].map(|i| b.layer(Some(Layer::World), Some(&thing), i, 64)), [[0.0; 2], [64.0; 2], [0.0; 2]]);
}

#[test]
fn what_was_put_elsewhere_or_is_new_does_not_slide() {
    let of = [frame(1, 10, 100, 0, 0, 500), frame(2, 11, 900, 0, 0, 3000)];
    let (by, item, camera) = seen(&of, 0.5);
    assert!(by == [0.0; 2] && item.is_none() && camera == [0.0; 2]);
    let (by, item, camera) = seen(&of[1..], 0.5);
    assert!(by == [0.0; 2] && item.is_none() && camera == [0.0; 2]);
    // nor one after frames that were not drawn
    let (by, ..) = seen(&[frame(1, 10, 100, 0, 0, 0), frame(4, 13, 110, 0, 0, 0)], 0.5);
    assert_eq!(by, [0.0; 2]);
}

#[test]
fn a_frame_without_a_tick_moves_on_between_the_same_two() {
    // half speed: each tick is shown in two frames
    let mut of = [frame(1, 10, 100, 0, 0, 0), frame(2, 11, 110, 0, 0, 0), frame(3, 11, 110, 0, 0, 0)];
    (of[0].time, of[1].time, of[2].time) = (10.0, 10.5, 11.0);
    let at = |n: usize, left| 110.0 + seen(&of[..n], left).0[0];
    assert_eq!([at(2, 1.0), at(2, 0.0), at(3, 1.0), at(3, 0.6), at(3, 0.0)], [100.0, 105.0, 105.0, 107.0, 110.0]);
}

#[test]
fn the_box_of_a_drag_ends_at_the_pointer() {
    let l = "outline BATTLEVIEW 128 32 640 448 200 100 300 180 7";
    assert_eq!(drag(l, [300.0, 180.0], [6.0, -4.0]).unwrap(), "outline BATTLEVIEW 128 32 640 448 200 100 306 176 7");
    // drawn towards the left and up, and past the corner where it began
    assert_eq!(drag(l, [200.0, 100.0], [-6.0, 0.0]).unwrap(), "outline BATTLEVIEW 128 32 640 448 194 100 300 180 7");
    assert_eq!(drag(l, [200.0, 100.0], [110.0, 0.0]).unwrap(), "outline BATTLEVIEW 128 32 640 448 300 100 310 180 7");
    assert_eq!(drag("fill BATTLEVIEW 1 2 3 4 5", [0.0; 2], [1.0; 2]), None);
}

/// What the play of some seconds looked like, after the first four of them.
#[derive(Debug)]
struct Look {
    /// Pictures a second, on the screen.
    rate: f64,
    /// How far the times at which pictures were seen are from an even movement, in ms: the mean, and what 95 of 100 are under.
    off: [f64; 2],
    /// How far behind the game, in ms.
    behind: f64,
}

/// Plays with a made clock: `game`, `cpu` and `gpu` are the times in ms that a frame, and the pictures of a frame and between two, take, each
/// up to half more by chance. It does what `draw_smooth` and `give_in_time` do.
fn play(hertz: f64, known: bool, rate: u32, game: f64, cpu: [f64; 2], gpu: [f64; 2]) -> Look {
    let zero = Instant::now() + Duration::from_secs(1);
    let t = |s: f64| add(zero, s);
    let mut seed = 7u32;
    let mut some = |ms: f64| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ms / 1000.0 * (0.9 + 0.6 * ((seed >> 16) as f64 / 65536.0).powi(3))
    };
    let every = 1.0 / hertz;
    let mut pace = Pace::new();
    let frames: Vec<(f64, f64)> = (0..600).map(|k| (k as f64 / 30.0, k as f64 / 30.0 + some(game))).collect();
    let (mut now, mut adapter, mut window) = (frames[0].1, 0.0f64, 0.0f64);
    let (mut came, mut waiting, mut shown) = (0, VecDeque::new(), None);
    let mut told: VecDeque<(f64, Went)> = VecDeque::new();
    let mut seen: Vec<(f64, f64)> = vec![];
    while came < frames.len() {
        while told.front().is_some_and(|(at, _)| *at <= now) {
            pace.went(&told.pop_front().unwrap().1, every);
        }
        // the start of a picture of the screen that is not long ago
        let beat = Beat { every, at: known.then(|| t((now / every).floor() * every)) };
        let at = pace.next(beat, rate, t(now));
        let mut due = 0;
        for between in [false, true] {
            now = now.max(away(pace.starts(at, between), zero));
            while came < frames.len() && frames[came].1 <= now {
                waiting.push_back((pace.came(t(frames[came].0), t(frames[came].1)), came));
                came += 1;
            }
            due = waiting.iter().take_while(|(s, _)| pace.left(*s, at) < 1.0).count();
            if due > 0 {
                break;
            }
        }
        let from = now;
        for _ in 0..due {
            shown = waiting.pop_front();
            now += some(cpu[0]);
        }
        let Some((start, k)) = shown else { continue };
        let left = pace.left(start, at).clamp(0.0, 1.0);
        if due == 0 {
            now += some(cpu[1]);
        }
        adapter = adapter.max(now) + some(gpu[(due == 0) as usize]);
        let given = adapter.max(away(at, zero)).max(window);
        // no more than one waits for the one before it to be given
        let drawn = now;
        now = now.max(window);
        window = given;
        told.push_back((given, Went { between: due == 0, from: t(from), drawn: t(drawn), done: t(adapter), over: given - away(at, zero) }));
        // the next picture of the screen has it
        seen.push((((given + 0.0005) / every).ceil() * every, k as f64 / 30.0 - left / 30.0));
    }
    let seen: Vec<_> = seen.into_iter().filter(|s| s.0 > 4.0).collect();
    let behind: Vec<f64> = seen.iter().map(|(at, world)| (at - world) * 1e3).collect();
    let mean = behind.iter().sum::<f64>() / behind.len() as f64;
    let mut off: Vec<f64> = behind.iter().map(|b| (b - mean).abs()).collect();
    off.sort_by(f64::total_cmp);
    Look { rate: (seen.len() - 1) as f64 / (seen[seen.len() - 1].0 - seen[0].0), off: [off.iter().sum::<f64>() / off.len() as f64, off[off.len() * 95 / 100]], behind: mean }
}

#[test]
fn pictures_come_as_even_as_the_screen_lets_them() {
    // the times are those of the frames of a usual match and of 300 units in a fight, on a small adapter
    let (usual, fight) = (([5.0, 1.2], [9.0, 6.0]), ([13.0, 6.0], [12.0, 11.0]));
    let fast = ([1.0, 0.5], [2.0, 1.0]);
    for (what, hertz, known, rate, game, (cpu, gpu), least) in [
        ("usual, 143", 143.0, true, 60, 5.0, usual, 70.0),
        ("usual, 60", 60.0, true, 60, 5.0, usual, 59.0),
        ("usual, 144, its phase unknown", 144.0, false, 60, 5.0, usual, 70.0),
        ("fight, 143", 143.0, true, 60, 14.0, fight, 47.0),
        ("fight, 60", 60.0, true, 60, 14.0, fight, 39.0),
        ("fast, 240", 240.0, true, 60, 3.0, fast, 59.0),
        ("the screen's, 60", 60.0, true, u32::MAX, 5.0, usual, 59.0),
        ("the screen's, 144", 144.0, true, u32::MAX, 3.0, fast, 142.0),
        ("the screen's, 240", 240.0, true, u32::MAX, 3.0, fast, 236.0),
        ("the screen's, 144, on a small adapter", 144.0, true, u32::MAX, 5.0, usual, 70.0),
    ] {
        let l = play(hertz, known, rate, game, cpu, gpu);
        println!("{what}: {:.1} a second, off by {:.2} ms, 95 of 100 under {:.2}, {:.0} ms behind", l.rate, l.off[0], l.off[1], l.behind);
        assert!(l.rate >= least, "{what}: {l:?}");
        assert!(l.off[1] <= 1000.0 / hertz * 0.75 && l.behind < 110.0, "{what}: {l:?}");
    }
}
