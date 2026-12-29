//! Things that are drawn in another way than the game's, as the scripts of client mods have them (`specs/client-lua.md`, section 4.19).

use super::mesh::Place;
use btm_raster::model::MItem;
use super::GpuRenderer;

/// How a unit or a feature is drawn. The default is the game's way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// To the right and down on the screen, in the frame's pixels.
    pub shift: [f32; 2],
    /// How much higher it is than its place. Its shadow stays on the ground.
    pub up: f32,
    /// The turn about its foot, in radians from upright, and the direction it goes to on the map: 0 is east and a quarter turn south.
    pub lean: f32,
    pub toward: f32,
    /// How far its top is moved to the right and down. What is lower goes less far (`bent`).
    pub bend: [f32; 2],
    pub paint: Paint,
    /// What is above this part of its height has a paint of its own, in place of the game's effect on what is under construction too.
    pub split: Option<(f32, Paint)>,
    /// How much is left of its shadow.
    pub shadow: f32,
    /// The shaders have its height, and what goes with that, where its alpha lets the world through too.
    pub solid: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    /// The colour that the thing's are mixed with, and how much of it there is.
    pub colour: [f32; 3],
    pub tint: f32,
    /// How much of the thing's light and shade that colour has.
    pub shade: f32,
    pub alpha: f32,
}

impl Default for Paint {
    fn default() -> Paint {
        Paint { colour: [1.0; 3], tint: 0.0, shade: 0.0, alpha: 1.0 }
    }
}

impl Default for Look {
    fn default() -> Look {
        Look { shift: [0.0; 2], up: 0.0, lean: 0.0, toward: 0.0, bend: [0.0; 2], paint: Paint::default(), split: None, shadow: 1.0, solid: false }
    }
}

impl Paint {
    /// As the shader's `tinted` takes it: four bytes, the last for how much. 0 leaves the colour as it is.
    pub(super) fn code(&self) -> u32 {
        let byte = |v: f32| (v * 255.0).round() as u32;
        let [r, g, b] = self.colour.map(byte);
        if byte(self.tint) == 0 { 0 } else { r | g << 8 | b << 16 | byte(self.tint) << 24 }
    }
}

/// How the next operation is drawn.
#[derive(Default)]
pub(super) struct Looks {
    pub own: Look,
    /// The operation draws the shadow of the thing alone.
    pub shadow: bool,
    /// Of the operations of a model's cargo, in their order.
    pub cargo: Vec<Look>,
    /// The battle view, x0, y0, x1, y1. A picture's operation has room for the picture where it stands, and no more.
    pub view: [i32; 4],
}

/// How far a lying picture reaches, for one drawn upright as 1. Heights are drawn at half their size, so a pole's would be 2; but the
/// game's trees are painted from well above, and at 2 one would grow as it falls.
const LYING: f32 = 1.3;
/// The least length of a picture that falls towards the viewer: what it shows is about as thick as this.
const THICK: f32 = 0.5;

/// How far a point goes with a bend, of 1 for the top, by the part of the height that it is at: a little less than its part, as a trunk
/// bends. shader.wgsl has the same.
pub(super) fn bent(high: f32) -> f32 {
    let h = high.max(0.0);
    h * (0.7 + 0.3 * h)
}

/// A picture whose top goes this far is drawn in so many parts of its height, each of them sheared: then it is nowhere more than a quarter
/// of a world pixel off the curve.
pub(super) fn parts(bend: [f32; 2]) -> i32 {
    // the most that a chord of the curve is off it is 0.075 of the way over the square of their number
    (bend[0].hypot(bend[1]) * 0.075 / 0.25).sqrt().ceil().max(1.0) as i32
}

impl Look {
    /// The model's turn about its foot. None: it stands as the game has it. The coordinates are a piece's: to the right, up, and up the map.
    pub(super) fn place(&self) -> Option<Place> {
        if self.lean == 0.0 {
            return None;
        }
        let ((s, c), (n, e)) = (self.lean.sin_cos(), (-self.toward).sin_cos());
        Some(Place([
            [e * e * c + n * n, e * s, e * n * (c - 1.0), 0.0],
            [-e * s, c, -n * s, 0.0],
            [e * n * (c - 1.0), n * s, n * n * c + e * e, 0.0],
        ]))
    }

    /// Takes a picture's point to where it is drawn, both from its foot, for one that reaches `top` above the foot. A shadow's picture
    /// lies on the ground, where the top's shadow falls as far to the right and up as half its drawn height; so a bend takes it half as far.
    pub(super) fn pose(&self, shadow: bool, top: f32) -> impl Fn([f32; 2]) -> [f32; 2] + use<> {
        let (lean, bend) = (self.lean, self.bend.map(|b| if top <= 0.0 { 0.0 } else if shadow { b / 2.0 } else { b }));
        let ((s, c), (ey, ex)) = (lean.sin_cos(), self.toward.sin_cos());
        // straight at the viewer the picture would turn over at once: it goes by one side
        let ex = if ex.abs() < 0.12 { 0.12f32.copysign(ex) } else { ex };
        let up = [LYING * s * ex, LYING * s * ey - c];
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let (from, v) = if shadow { ([half, -half], [(up[0] + c * 0.5) / half, (LYING * s * ey - c * 0.5) / half]) } else { ([0.0, -1.0], up) };
        let length = v[0].hypot(v[1]).max(1e-6);
        let to = [v[0] / length, v[1] / length];
        let length = length.max(THICK);
        move |[u, v]| {
            let by = bent(-v / top.max(1.0));
            let [x, y] = if lean == 0.0 {
                [u, v]
            } else {
                let (along, across) = ((u * from[0] + v * from[1]) * length, v * from[0] - u * from[1]);
                [along * to[0] - across * to[1], along * to[1] + across * to[0]]
            };
            [x + bend[0] * by, y + bend[1] * by]
        }
    }
}

/// What gives the part of its height that a point of a model has, from where the turn has taken it. None are 0.
pub(super) fn height_of(place: Option<&Place>, top: f32) -> [f32; 3] {
    if top <= 0.0 {
        return [0.0; 3];
    }
    let Some(Place(m)) = place else { return [0.0, 1.0 / top, 0.0] };
    // the second row of the inverse
    let column = |k: usize| [m[0][k], m[1][k], m[2][k]];
    let (a, b, c) = (column(0), column(1), column(2));
    let row = [c[1] * a[2] - c[2] * a[1], c[2] * a[0] - c[0] * a[2], c[0] * a[1] - c[1] * a[0]];
    let by = (0..3).map(|k| b[k] * row[k]).sum::<f32>() * top;
    if by.abs() < 1e-6 { [0.0; 3] } else { row.map(|v| v / by) }
}

impl GpuRenderer {
    /// Everything is drawn this far to the right and down from here on: what the operations show and where they are cut alike. `own` is
    /// how much further what they show goes, which doesn't move where they are cut. A place is made whole in pixels of the target.
    pub fn move_by(&mut self, layer: [f32; 2], own: [f32; 2]) {
        let s = self.on.scale as f32;
        let whole = |v: f32| (v * s).round() / s;
        self.own_by = own.map(whole);
        self.by = [0, 1].map(|k| whole(layer[k]) + self.own_by[k]);
    }

    /// The models of the next `model` operation, its own and those of its cargo, in place of what its words say.
    pub fn posed(&mut self, items: Vec<Option<MItem>>) {
        self.posed = items;
    }

    /// Where an operation is cut, in the places that what it shows has.
    pub(super) fn cut_of(&self, a: [i32; 4]) -> [i32; 4] {
        let [x, y] = self.own_by;
        if self.own_by == [0.0; 2] {
            return a;
        }
        [(a[0] as f32 - x).floor(), (a[1] as f32 - y).floor(), (a[2] as f32 - x).ceil(), (a[3] as f32 - y).ceil()].map(|v| v as i32)
    }

    /// The whole of the target, in those places.
    pub(super) fn all(&self) -> [i32; 4] {
        let ([x, y], (w, h)) = (self.by, self.on.size);
        [(-x).floor(), (-y).floor(), (w as f32 - x).ceil(), (h as f32 - y).ceil()].map(|v| v as i32)
    }

    /// An area of those places on the target.
    pub(super) fn placed(&self, a: [i32; 4]) -> [i32; 4] {
        let [x, y] = self.by;
        if self.by == [0.0; 2] {
            return a;
        }
        [(a[0] as f32 + x).floor(), (a[1] as f32 + y).floor(), (a[2] as f32 + x).ceil(), (a[3] as f32 + y).ceil()].map(|v| v as i32)
    }

    /// How the next operation of the battle's `view` is drawn, until this is called again: one that draws a thing's `shadow` alone, or a
    /// model with the looks of its cargo.
    pub fn looks(&mut self, view: [i32; 4], own: Look, shadow: bool, cargo: Vec<Look>) {
        self.looks = Looks { own, shadow, cargo, view };
    }

    /// How far it is drawn from its place, in whole pixels of the target, so that its texture doesn't shimmer as it moves. `up` moves it as
    /// the view shows heights, at half their size.
    pub(super) fn moved(&self, look: &Look, up: f32) -> [f32; 2] {
        let s = self.on.scale as f32;
        [look.shift[0], look.shift[1] - up / 2.0].map(|v| (v * s).round() / s)
    }
}

#[cfg(test)]
#[path = "looks_test.rs"]
mod drawn;

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    fn near(a: &[f32], b: &[f32]) {
        assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3), "{a:?} {b:?}");
    }

    fn apply(m: &Place, v: [f32; 3]) -> [f32; 3] {
        m.0.map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2] + r[3])
    }

    #[test]
    fn a_model_falls_towards_a_direction_of_the_map() {
        let fall = |lean, toward| Look { lean, toward, ..Default::default() }.place().unwrap();
        near(&apply(&fall(FRAC_PI_2, 0.0), [0.0, 40.0, 0.0]), &[40.0, 0.0, 0.0]);
        // south is down the map, which the third coordinate goes up
        near(&apply(&fall(FRAC_PI_2, FRAC_PI_2), [0.0, 40.0, 0.0]), &[0.0, 0.0, -40.0]);
        // it turns: lengths stay
        let p = apply(&fall(0.7, 2.0), [3.0, 4.0, 12.0]);
        assert!((p.iter().map(|v| v * v).sum::<f32>() - 169.0).abs() < 1e-3);
        assert!(Look { up: 9.0, bend: [3.0; 2], ..Default::default() }.place().is_none());
    }

    #[test]
    fn a_bend_moves_the_top_whole_and_the_foot_not() {
        let look = Look { bend: [8.0, 6.0], ..Default::default() };
        near(&look.pose(false, 20.0)([1.0, -20.0]), &[9.0, -14.0]);
        near(&look.pose(false, 20.0)([1.0, 0.0]), &[1.0, 0.0]);
        near(&look.pose(false, 20.0)([1.0, 5.0]), &[1.0, 5.0]);
        // the middle goes less than half as far
        near(&look.pose(false, 20.0)([1.0, -10.0]), &[4.4, -7.45]);
        near(&look.pose(true, 10.0)([1.0, -10.0]), &[5.0, -7.0]);
        // the parts of a picture stay close to the curve
        assert_eq!([0.0, 3.0, 12.0, 100.0].map(|by| parts([by, 0.0])), [1, 1, 2, 6]);
        for far in [1.0, 3.3, 13.0, 100.0, 4096.0] {
            let part = 1.0 / parts([far * 0.6, far * -0.8]) as f32;
            for k in 0..1000 {
                let (h, from) = (k as f32 / 1000.0, (k as f32 / 1000.0 / part).floor() * part);
                let even = bent(from) + (h - from) / part * (bent(from + part) - bent(from));
                assert!((even - bent(h)).abs() * far < 0.26, "{far} {h}");
            }
        }
    }

    #[test]
    fn a_leaned_point_keeps_its_part_of_the_height() {
        let of = |lean, toward| Look { lean, toward, ..Default::default() }.place().unwrap();
        let (own, outer) = (of(0.9, 1.1), of(-0.4, 0.3));
        for place in [own, own.within(&outer)] {
            let row = height_of(Some(&place), 40.0);
            for v in [[0.0, 40.0, 0.0], [9.0, 10.0, -7.0], [5.0, 0.0, 7.0]] {
                let p = apply(&place, v);
                near(&[(0..3).map(|k| p[k] * row[k]).sum()], &[v[1] / 40.0]);
            }
        }
        near(&height_of(None, 40.0), &[0.0, 0.025, 0.0]);
    }

    #[test]
    fn a_picture_and_its_shadow_fall_to_one_place() {
        let top = |look: &Look| (look.pose(false, 20.0)([0.0, -20.0]), look.pose(true, 10.0)([10.0, -10.0]));
        let (picture, shadow) = top(&Look::default());
        assert_eq!((picture, shadow), ([0.0, -20.0], [10.0, -10.0]));
        for toward in [0.0, 0.5, 2.5, -2.0] {
            let (picture, shadow) = top(&Look { lean: FRAC_PI_2, toward, ..Default::default() });
            near(&picture, &shadow);
            near(&picture, &[26.0 * toward.cos(), 26.0 * toward.sin()]);
        }
        // the foot stays
        assert_eq!(Look { lean: 1.0, bend: [3.0, 4.0], ..Default::default() }.pose(false, 20.0)([0.0, 0.0]), [0.0, 0.0]);
    }
}
