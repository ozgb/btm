//! Which pixels of a target are in a player's colour that is replaced (`specs/host-display.md`, "Replaced player colours").
//!
//! The indexes of a target are drawn as if there were no such thing. The owners lie beside them, and only what draws an owned
//! pixel, or over one, looks at them: they are few, so the marks tell most of the drawing at once that it has nothing to do here.

/// An area: left, top, right and bottom, the last two not in it.
pub type Rect = [i32; 4];

/// The rows of a band, and the least columns of a stretch, as powers of two.
const BAND: u32 = 4;
const STEP: u32 = 5;

/// The owner of each pixel of a target: 1 + the player's colour, or 0.
pub struct Owners {
    w: i32,
    h: i32,
    cells: Vec<u8>,
    /// By band of rows, a bit for each stretch of columns that may have an owned pixel. A stretch with no bit has none.
    marks: Vec<u128>,
    /// The columns of a stretch, as a power of two.
    step: u32,
}

/// The areas that may have an owned pixel are few, and the memory of the others is not touched.
impl Clone for Owners {
    fn clone(&self) -> Owners {
        let mut to = Owners { w: self.w, h: self.h, cells: vec![0; self.cells.len()], marks: self.marks.clone(), step: self.step };
        for [l, t, r, b] in self.areas() {
            let n = (r - l) as usize;
            (t..b).for_each(|y| to.row(l, y, n).copy_from_slice(self.run(l, y, n)));
        }
        to
    }
}

impl Owners {
    pub fn new(w: i32, h: i32) -> Owners {
        let (w, h) = (w.max(0), h.max(0));
        let mut step = STEP;
        while w >> step >= 128 {
            step += 1;
        }
        Owners { w, h, cells: vec![0; w as usize * h as usize], marks: vec![0; (h as usize).div_ceil(1 << BAND)], step }
    }

    fn cut(&self, [l, t, r, b]: Rect) -> Option<Rect> {
        let a = [l.max(0), t.max(0), r.min(self.w), b.min(self.h)];
        (a[0] < a[2] && a[1] < a[3]).then_some(a)
    }

    /// The bits of the stretches that the columns from `l` to before `r` are in.
    fn bits(&self, l: i32, r: i32) -> u128 {
        let (first, last) = (l >> self.step, (r - 1) >> self.step);
        (u128::MAX >> (127 - (last - first))) << first
    }

    /// Whether an area may have an owned pixel.
    #[inline]
    pub fn any(&self, a: Rect) -> bool {
        let Some([l, t, r, b]) = self.cut(a) else { return false };
        let bits = self.bits(l, r);
        self.marks[(t >> BAND) as usize..=((b - 1) >> BAND) as usize].iter().any(|m| m & bits != 0)
    }

    /// An owned pixel may be put in this area.
    pub fn mark(&mut self, a: Rect) {
        let Some([l, t, r, b]) = self.cut(a) else { return };
        let bits = self.bits(l, r);
        self.marks[(t >> BAND) as usize..=((b - 1) >> BAND) as usize].iter_mut().for_each(|m| *m |= bits);
    }

    /// The pixel of cell `i` takes no owner.
    #[inline]
    pub fn free(&mut self, i: usize) {
        let (x, y) = (i % self.w as usize, i / self.w as usize);
        if self.marks[y >> BAND] >> (x >> self.step) & 1 != 0 {
            self.cells[i] = 0;
        }
    }

    /// `n` pixels of row `y` from `x` on, in an area that `mark` was called for.
    #[inline]
    pub fn row(&mut self, x: i32, y: i32, n: usize) -> &mut [u8] {
        &mut self.cells[(y * self.w + x) as usize..][..n]
    }

    /// Nothing in this area has an owner any more.
    pub fn wipe(&mut self, a: Rect) {
        let Some([l, t, r, b]) = self.cut(a) else { return };
        let (w, step) = (self.w, self.step);
        for band in t >> BAND..=(b - 1) >> BAND {
            let marks = self.marks[band as usize] & self.bits(l, r);
            if marks == 0 {
                continue;
            }
            let (top, bottom) = (t.max(band << BAND), b.min((band + 1) << BAND));
            let (from, to) = (l.max((marks.trailing_zeros() << step) as i32), r.min(((128 - marks.leading_zeros()) << step) as i32));
            for y in top..bottom {
                self.cells[(y * w + from) as usize..(y * w + to) as usize].fill(0);
            }
            // the stretches that are in the area as a whole
            if top == band << BAND && bottom == ((band + 1) << BAND).min(self.h) {
                let first = (l + (1 << step) - 1) >> step;
                let last = if r == w { (w - 1) >> step } else { (r >> step) - 1 };
                if first <= last {
                    self.marks[band as usize] &= !((u128::MAX >> (127 - (last - first))) << first);
                }
            }
        }
    }

    /// Areas that hold all the owned pixels: runs of marked stretches in each band of rows. No two overlap.
    pub fn areas(&self) -> impl Iterator<Item = Rect> + '_ {
        self.marks.iter().enumerate().flat_map(move |(band, &marks)| {
            // a gap of one stretch costs less than another area
            let mut left = marks | (marks << 1 & marks >> 1);
            let (top, bottom) = ((band as i32) << BAND, ((band as i32 + 1) << BAND).min(self.h));
            std::iter::from_fn(move || {
                let first = left.trailing_zeros();
                if first == 128 {
                    return None;
                }
                let n = (!(left >> first)).trailing_zeros();
                left &= if first + n == 128 { 0 } else { u128::MAX << (first + n) };
                Some([(first << self.step) as i32, top, (((first + n) << self.step) as i32).min(self.w), bottom])
            })
        })
    }

    /// Puts the owned pixels of an area of `from`, moved by `(dx, dy)`, over what is here. The others leave it as it is.
    pub fn take(&mut self, from: &Owners, a: Rect, (dx, dy): (i32, i32)) {
        let Some(a) = from.cut(a) else { return };
        for b in from.areas() {
            let [l, t, r, b] = [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])];
            if l >= r || t >= b {
                continue;
            }
            let to = [l.saturating_add(dx), t.saturating_add(dy), r.saturating_add(dx), b.saturating_add(dy)];
            let Some([x0, y0, x1, y1]) = self.cut(to) else { continue };
            self.mark([x0, y0, x1, y1]);
            let n = (x1 - x0) as usize;
            for y in y0..y1 {
                let s = ((y - dy) * from.w + (x0 - dx)) as usize;
                let d = &mut self.cells[(y * self.w + x0) as usize..][..n];
                d.iter_mut().zip(&from.cells[s..s + n]).for_each(|(d, &s)| *d = if s != 0 { s } else { *d });
            }
        }
    }

    /// The owners of an area, a byte a pixel, or nothing when the marks say that none has one. Beyond the target there are none.
    pub fn of(&self, a: Rect) -> Vec<u8> {
        let (true, Some([l, t, r, b])) = (self.any(a), self.cut(a)) else { return Vec::new() };
        let w = (a[2] - a[0]) as usize;
        let mut out = vec![0; w * (a[3] - a[1]) as usize];
        for y in t..b {
            let to = (y - a[1]) as usize * w + (l - a[0]) as usize;
            out[to..to + (r - l) as usize].copy_from_slice(&self.cells[(y * self.w + l) as usize..(y * self.w + r) as usize]);
        }
        out
    }

    /// The owners of a run of pixels in row `y`, which is in the target.
    #[inline]
    pub fn run(&self, x: i32, y: i32, n: usize) -> &[u8] {
        &self.cells[(y * self.w + x) as usize..][..n]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cells are the plain plane's, and the marks hold every owned pixel.
    fn check(o: &Owners, plain: &[u8]) {
        assert!(o.cells == plain);
        for (i, _) in plain.iter().enumerate().filter(|(_, c)| **c != 0) {
            let (x, y) = (i as i32 % o.w, i as i32 / o.w);
            assert!(o.any([x, y, x + 1, y + 1]), "{x},{y}");
            assert!(o.areas().any(|[l, t, r, b]| (l..r).contains(&x) && (t..b).contains(&y)));
        }
    }

    #[test]
    fn the_marks_follow_what_is_drawn() {
        let mut seed = 7u32;
        let mut next = |n: i32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            ((seed >> 8) % n as u32) as i32
        };
        // a width with stretches of 32 columns, and one that needs longer ones
        for (w, h) in [(200, 90), (5000, 40)] {
            let (mut o, mut plain) = (Owners::new(w, h), vec![0u8; (w * h) as usize]);
            for k in 0..300 {
                let (l, t) = (next(w + 40) - 20, next(h + 40) - 20);
                let a = [l, t, l + next(w), t + next(h)];
                let inside: Vec<usize> = (a[1].max(0)..a[3].min(h)).flat_map(|y| (a[0].max(0)..a[2].min(w)).map(move |x| (y * w + x) as usize)).collect();
                match k % 3 {
                    0 => {
                        o.mark(a);
                        for i in inside.into_iter().step_by(7) {
                            (o.cells[i], plain[i]) = (3, 3);
                        }
                    }
                    1 => {
                        o.wipe(a);
                        inside.into_iter().for_each(|i| plain[i] = 0);
                    }
                    _ => inside.into_iter().step_by(3).for_each(|i| {
                        o.free(i);
                        plain[i] = 0;
                    }),
                }
                check(&o, &plain);
                check(&o.clone(), &plain);
            }
            o.wipe([0, 0, w, h]);
            assert!(!o.any([0, 0, w, h]) && o.areas().next().is_none());
        }
    }

    #[test]
    fn owned_pixels_are_taken_to_another_target() {
        let (mut a, mut b) = (Owners::new(100, 80), Owners::new(90, 70));
        a.mark([30, 30, 70, 60]);
        a.row(30, 31, 40).fill(4);
        b.mark([0, 0, 90, 70]);
        b.row(0, 1, 90).fill(2);
        b.take(&a, [40, 0, 200, 200], (-35, -30));
        let want: Vec<u8> = (0..90 * 70).map(|i| if i / 90 != 1 { 0 } else if (5..35).contains(&(i % 90)) { 4 } else { 2 }).collect();
        check(&b, &want);
        assert_eq!((b.of([4, 1, 6, 3]), b.of([88, 1, 91, 2])), (vec![2, 4, 0, 0], vec![2, 2, 0]));
        assert!(b.of([0, 70, 90, 90]).is_empty() && a.of([0, 64, 100, 80]).is_empty());
    }
}
