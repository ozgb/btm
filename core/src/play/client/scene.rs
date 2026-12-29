//! The import group `scene` (`specs/client-lua.md`, section 4.15): the presentation's mods builds say what they are about to draw, and the
//! core adds what tells one thing from another between frames.
use super::api::{rows, unit_rows};
use super::{look, shader, Client};
use crate::play::host::{Host, VIEW_BASE};
use crate::play::layout_gen as L;
use crate::play::machine::{ai32, host, Native};
use crate::play::mem::Mem;
use crate::play::scene::{Kind, Layer, Scene, Status, Thing, View};
use crate::play::view::layout::{PlayerView as PV, ViewDebris as VD, ViewExplodedPiece as VE, ViewFeature as VF, ViewProjectile as VP, ViewUnit as VU};
use std::collections::HashMap;

/// The bits of `Thing`'s flags.
const SHADOW: i32 = 1;
const SEEN: i32 = 2;

/// Ids of features and of the presentation's own particles; the others are counted from 1.
const FEATURE: u64 = 1 << 62;
const PARTICLE: u64 = 1 << 63;

/// How far a piece or a shard may be from where it was going, for each tick, and still be the same one; and a shot, which is faster.
const REACH: i64 = 64 << 16;
const SHOT_REACH: i64 = 256 << 16;

/// The bit of `WeaponDef.flags` for `cruise`: the match keeps such a shot's aim point where the others have their start.
pub const CRUISE: u32 = 1 << 25;

type Place = [i32; 3];

/// A row of a view's table that has no number of its own.
#[derive(Clone, Copy)]
struct Row {
    /// What stays the same as long as it lives.
    key: u64,
    at: Place,
    /// The picture and its frame, of one that stays in place and plays once.
    anim: Option<(u16, u16)>,
}

struct Followed {
    row: Row,
    /// How far it went in a tick.
    step: [i64; 3],
    id: u64,
}

/// The things of the last frame's view, to find them again: the match moves the rows of its tables up as things end.
#[derive(Default)]
struct Ids {
    last: u64,
    frame: u32,
    /// By unit number: the frame it was last in the view, its type, whether it was finished, and its id.
    units: Vec<(u32, u16, bool, u64)>,
    shots: Vec<Followed>,
    debris: Vec<Followed>,
    pieces: Vec<Followed>,
}

#[derive(Default)]
pub struct Scenes {
    ids: Ids,
    now: Option<Box<Scene>>,
}

fn place(m: &Mem, at: u32) -> Place {
    [0, 4, 8].map(|o| m.r32(at + o) as i32)
}

/// How far a row is from where one of the last frame was going, if it can be the same thing.
fn gap(f: &Followed, row: &Row, steps: i64, reach: i64) -> Option<i64> {
    match (f.row.anim, row.anim) {
        // the picture of an explosion ends before its shadow does
        (Some(was), Some(is)) => (f.row.at == row.at && (is.0 == 0xffff || (is.0 == was.0 && is.1 >= was.1))).then_some(0),
        (None, None) => {
            let far = (0..3).map(|k| (row.at[k] as i64 - f.row.at[k] as i64 - f.step[k] * steps).abs()).max().unwrap_or(0);
            (far <= reach).then_some(far)
        }
        _ => None,
    }
}

/// For each row the one of the last frame that it was, both of one key. The tables keep their order, though a new piece can come before
/// older ones, so pairs never cross. A pair costs the root of its distance, so that rows that are just where they should be outweigh a
/// shift of them all by one, and two rows left alone cost what a pair at `reach` does.
fn pair(old: &[&Followed], rows: &[&Row], steps: i64, reach: i64) -> Vec<Option<usize>> {
    let (n, w) = (old.len(), rows.len() + 1);
    let alone = reach.isqrt();
    // the least cost of what is left from old one i and row j on
    let mut best = vec![0i64; (n + 1) * w];
    let with = |best: &[i64], i: usize, j: usize| gap(old[i], rows[j], steps, reach).map(|d| best[(i + 1) * w + j + 1] + 2 * d.isqrt());
    for i in (0..=n).rev() {
        for j in (0..w).rev() {
            best[i * w + j] = if i == n || j == w - 1 {
                (n - i + w - 1 - j) as i64 * alone
            } else {
                let skip = best[(i + 1) * w + j].min(best[i * w + j + 1]) + alone;
                with(&best, i, j).map_or(skip, |p| p.min(skip))
            };
        }
    }
    let mut was = vec![None; rows.len()];
    let (mut i, mut j) = (0, 0);
    while i < n && j < w - 1 {
        let here = best[i * w + j];
        if with(&best, i, j) == Some(here) {
            was[j] = Some(i);
            (i, j) = (i + 1, j + 1);
        } else if best[(i + 1) * w + j] + alone == here {
            i += 1;
        } else {
            j += 1;
        }
    }
    was
}

/// The rows of now with the ids of the ones they were.
fn follow(old: &mut Vec<Followed>, rows: impl Iterator<Item = Row>, steps: i64, reach: i64, last: &mut u64) {
    let rows: Vec<Row> = rows.collect();
    let mut keys: HashMap<u64, (Vec<usize>, Vec<usize>)> = HashMap::new();
    for (i, f) in old.iter().enumerate() {
        keys.entry(f.row.key).or_default().0.push(i);
    }
    for (j, r) in rows.iter().enumerate() {
        keys.entry(r.key).or_default().1.push(j);
    }
    let mut was = vec![None; rows.len()];
    for (o, r) in keys.values().filter(|(o, r)| !o.is_empty() && !r.is_empty()) {
        let found = pair(&o.iter().map(|i| &old[*i]).collect::<Vec<_>>(), &r.iter().map(|j| &rows[*j]).collect::<Vec<_>>(), steps, reach);
        for (j, i) in r.iter().zip(found) {
            was[*j] = i.map(|i| o[i]);
        }
    }
    let now = rows.into_iter().zip(was).map(|(row, i)| match i.map(|i| &old[i]) {
        Some(f) => {
            let step = if steps > 0 { std::array::from_fn(|k| (row.at[k] as i64 - f.row.at[k] as i64) / steps) } else { f.step };
            Followed { row, step, id: f.id }
        }
        None => {
            *last += 1;
            Followed { row, step: [0; 3], id: *last }
        }
    });
    *old = now.collect();
}

impl Scenes {
    /// The next match's things are others, whose ids go on from here.
    pub(super) fn end_match(&mut self) {
        *self = Scenes { ids: Ids { last: self.ids.last, ..Default::default() }, now: None };
    }
}

impl Ids {
    fn see(&mut self, m: &Mem, steps: i64) {
        self.frame += 1;
        for r in unit_rows(m) {
            let n = m.r16(r + VU::id as u32) as usize;
            if self.units.len() <= n {
                self.units.resize(n + 1, (0, 0, false, 0));
            }
            let (def, done) = (m.r16(r + VU::unitDefIndex as u32), f32::from_bits(m.r32(r + VU::buildLeft as u32)) == 0.0);
            let was = self.units[n];
            // a number is given again when its unit is gone, and a finished unit is never under construction again
            let same = was.3 != 0 && was.0 + 1 == self.frame && was.1 == def && (done || !was.2);
            let id = if same {
                was.3
            } else {
                self.last += 1;
                self.last
            };
            self.units[n] = (self.frame, def, done, id);
        }
        let shots = rows(m, PV::projectileCount, PV::projectiles_N, PV::projectiles, VP::SIZE).into_iter().map(|r| Row {
            key: (m.r32(r + VP::spawnTick as u32) as u64) << 32 | (m.r16(r + VP::weaponIndex as u32) as u64) << 8 | m.r8(r + VP::owner as u32) as u64,
            at: place(m, r + VP::x as u32),
            anim: None,
        });
        follow(&mut self.shots, shots, steps, SHOT_REACH * steps.max(1), &mut self.last);
        let reach = REACH * steps.max(1);
        let debris = rows(m, PV::debrisCount, PV::debris_N, PV::debris, VD::SIZE).into_iter().map(|r| {
            let shape = m.r32(r + VD::vertexCount as u32) as u64;
            Row { key: shape, at: place(m, r + VD::x as u32), anim: (shape == 0).then(|| (m.r16(r + VD::sprite as u32), m.r16(r + VD::frame as u32))) }
        });
        follow(&mut self.debris, debris, steps, reach, &mut self.last);
        let pieces = rows(m, PV::explodedPieceCount, PV::explodedPieces_N, PV::explodedPieces, VE::SIZE).into_iter().map(|r| Row {
            // not the owner, which is read from the unit's row that another unit can have by now
            key: (m.r16(r + VE::unitDefIndex as u32) as u64) << 32 | m.r16(r + VE::piece as u32) as u64,
            at: place(m, r + VE::x as u32),
            anim: None,
        });
        follow(&mut self.pieces, pieces, steps, reach, &mut self.last);
    }
}

fn scenes(h: &mut Host) -> Option<(&mut Scenes, Mem, usize)> {
    let at = h.present.as_deref_mut()?.disp.mark()?;
    let m = h.mem;
    h.client.as_deref_mut().map(|cl: &mut Client| (&mut cl.scenes, m, at))
}

fn view(h: &mut Host, rect: [i32; 4], camera: (i32, i32)) {
    let Some(d) = h.present.as_deref().map(|p| &p.disp) else { return };
    let (target, steps) = (d.cur_name(), d.frame.steps as i64);
    let Some((s, m, _)) = scenes(h) else { return };
    s.ids.see(&m, steps);
    s.now = Some(Box::new(Scene { view: View { target, rect, camera, margin: 0 }, layers: Vec::new(), things: Vec::new(), shaders: Vec::new(), looks: Vec::new(), shadows: true, looked: Status::default() }));
}

fn set_margin(h: &mut Host, margin: i32) {
    if let Some((Scenes { now: Some(s), .. }, ..)) = scenes(h) {
        s.view.margin = margin;
    }
}

/// The room round the view of the frame that is being drawn.
pub fn margin(h: &mut Host) -> i32 {
    scenes(h).and_then(|(s, ..)| s.now.as_ref()).map_or(0, |s| s.view.margin)
}

/// Ends what is open at the operation `at`, and leaves out what drew nothing.
fn close(s: &mut Scene, at: usize, layer: bool) {
    if let Some(t) = s.things.pop_if(|t| t.ops.end == usize::MAX) {
        if t.ops.start < at {
            s.things.push(Thing { ops: t.ops.start..at, ..t });
        }
    }
    if let Some((_, l)) = s.layers.last_mut().filter(|_| layer) {
        l.end = at;
        if l.start == at {
            s.layers.pop();
        }
    }
}

fn layer(h: &mut Host, n: i32) {
    let Some((Scenes { now: Some(s), .. }, _, at)) = scenes(h) else { return };
    let Some(&l) = usize::try_from(n).ok().and_then(|n| Layer::ALL.get(n)) else { return };
    close(s, at, true);
    match s.layers.last_mut() {
        Some((last, r)) if *last == l => r.end = usize::MAX,
        _ => s.layers.push((l, at..usize::MAX)),
    }
}

fn thing(h: &mut Host, kind: i32, key: i32, flags: i32, at: Place) {
    let weapons = h.game + L::Game::weapons;
    let Some((Scenes { ids, now: Some(s) }, m, start)) = scenes(h) else { return };
    close(s, start, false);
    let Some(&kind) = usize::try_from(kind).ok().and_then(|k| Kind::ALL.get(k)) else { return };
    let i = key as u32 as usize;
    let row = |at: usize, size: usize| VIEW_BASE + (at + i * size) as u32;
    let known = |f: &[Followed]| f.get(i).map(|f| f.id);
    let (mut of, mut unit, mut from) = (None, None, None);
    let id = match kind {
        Kind::Unit | Kind::Selection => ids.units.get(i).filter(|u| u.0 == ids.frame).map(|u| {
            (of, unit) = (Some(u.1), Some(i as u16));
            u.3
        }),
        Kind::Feature => (i < PV::features_N).then(|| {
            let r = row(PV::features, VF::SIZE);
            let def = m.r16(r + VF::featureIndex as u32);
            of = Some(def);
            FEATURE | (def as u64) << 32 | m.r32(r + VF::cellX as u32) as u64
        }),
        Kind::Shot => known(&ids.shots).inspect(|_| {
            let r = row(PV::projectiles, VP::SIZE);
            let weapon = m.r16(r + VP::weaponIndex as u32);
            of = Some(weapon);
            let flags = m.r32(weapons + weapon as u32 * L::WeaponDef::SIZE + L::WeaponDef::flags);
            from = (flags & CRUISE == 0).then(|| place(&m, r + VP::startX as u32));
        }),
        Kind::Blast | Kind::Shard => known(&ids.debris),
        Kind::Piece => known(&ids.pieces).inspect(|_| of = Some(m.r16(row(PV::explodedPieces, VE::SIZE) + VE::unitDefIndex as u32))),
        Kind::Bar => ids.units.get(i).filter(|u| u.0 == ids.frame).map(|u| u.3),
        Kind::Smoke | Kind::Flame | Kind::Nano | Kind::Wake | Kind::Site | Kind::Drag => Some(PARTICLE | key as u32 as u64),
    };
    if let Some(id) = id {
        s.things.push(Thing { ops: start..usize::MAX, script: 0..0, kind, shadow: flags & SHADOW != 0, seen: flags & SEEN != 0, id, of, unit, at, from });
    }
}

/// What a script drew for the thing that is being drawn, from the operation `start` on.
pub fn drew(h: &mut Host, start: usize) {
    let Some((Scenes { now: Some(s), .. }, _, at)) = scenes(h) else { return };
    if let Some(t) = s.things.last_mut().filter(|t| t.ops.end == usize::MAX) {
        t.script = start..at;
    }
}

/// How many operations the frame has so far, in a frame with a scene.
pub fn so_far(h: &mut Host) -> Option<usize> {
    scenes(h).map(|(_, _, at)| at)
}

/// The scene of the frame that is over, before its operations are taken.
pub fn take(h: &mut Host) -> Option<Box<Scene>> {
    let (s, _, at) = scenes(h)?;
    let mut now = s.now.take();
    if let Some(now) = &mut now {
        close(now, at, true);
    }
    // what a script sent for a frame with no scene is gone with it
    let (shaders, looked) = h.client.as_deref_mut().map_or(Default::default(), |cl| (shader::of_frame(cl), cl.looked.clone()));
    let (looks, shadows) = look::of_frame(h, now.as_ref().map_or(&[], |s| &s.things));
    now.map(|s| Box::new(Scene { shaders, looks, shadows, looked, ..*s }))
}

/// A call of the group as the presentation makes it.
#[cfg(test)]
pub fn call(h: &mut Host, name: &str, a: &[i32]) {
    match name {
        "View" => view(h, [a[0], a[1], a[2], a[3]], (a[4], a[5])),
        "Layer" => layer(h, a[0]),
        "Margin" => set_margin(h, a[0]),
        _ => thing(h, a[0], a[1], a[2], [a[3], a[4], a[5]]),
    }
}

pub fn declare(core: &mut serde_json::Value) {
    core["majors"]["scene"] = serde_json::json!(1);
    core["signatures"]["scene"] = serde_json::json!({
        "View": [["int", "int", "int", "int", "int", "int"], "void"],
        "Layer": [["int"], "void"],
        "Thing": [["int", "int", "int", "int", "int", "int"], "void"],
        "Margin": [["int"], "void"],
    });
}

pub fn resolve(name: &str) -> Option<Native> {
    Some(match name {
        "View" => |c, p, _| {
            view(host(c), std::array::from_fn(|i| ai32(p, i)), (ai32(p, 4), ai32(p, 5)));
            Ok(())
        },
        "Layer" => |c, p, _| {
            layer(host(c), ai32(p, 0));
            Ok(())
        },
        "Margin" => |c, p, _| {
            set_margin(host(c), ai32(p, 0));
            Ok(())
        },
        "Thing" => |c, p, _| {
            thing(host(c), ai32(p, 0), ai32(p, 1), ai32(p, 2), std::array::from_fn(|i| ai32(p, 3 + i)));
            Ok(())
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moving(key: u64, x: i32) -> Row {
        Row { key, at: [x << 16, 0, 0], anim: None }
    }

    fn still(x: i32, sprite: u16, frame: u16) -> Row {
        Row { key: 0, at: [x << 16, 0, 0], anim: Some((sprite, frame)) }
    }

    fn ids(old: &mut Vec<Followed>, last: &mut u64, reach: i64, rows: &[Row]) -> Vec<u64> {
        follow(old, rows.iter().copied(), 1, reach, last);
        old.iter().map(|f| f.id).collect()
    }

    #[test]
    fn a_row_that_moves_up_the_table_keeps_its_id() {
        let (mut old, mut last) = (Vec::new(), 0);
        let mut see = |rows: &[Row]| ids(&mut old, &mut last, i64::MAX, rows);
        assert_eq!(see(&[moving(1, 0), moving(2, 10), moving(2, 50)]), [1, 2, 3]);
        assert_eq!(see(&[moving(2, 20), moving(2, 40)]), [2, 3]);
        // they pass each other, in the same rows
        assert_eq!(see(&[moving(2, 30), moving(2, 30)]), [2, 3]);
        assert_eq!(see(&[moving(2, 40), moving(2, 20)]), [2, 3]);
        assert_eq!(see(&[moving(1, 20)]), [4]);
    }

    #[test]
    fn alike_rows_keep_their_order_from_their_second_frame_on() {
        let (mut old, mut last) = (Vec::new(), 0);
        let mut see = |rows: &[Row]| ids(&mut old, &mut last, SHOT_REACH, rows);
        assert_eq!(see(&[moving(1, 0), moving(1, 10)]), [1, 2]);
        // the first is now nearer to where the second was
        assert_eq!(see(&[moving(1, 20), moving(1, 30)]), [1, 2]);
        assert_eq!(see(&[moving(1, 50)]), [2]);
    }

    #[test]
    fn a_new_piece_before_an_older_one_does_not_take_its_id() {
        let (mut old, mut last) = (Vec::new(), 0);
        let mut see = |rows: &[Row]| ids(&mut old, &mut last, REACH, rows);
        assert_eq!(see(&[moving(1, 0)]), [1]);
        assert_eq!(see(&[moving(1, 40), moving(1, 0)]), [2, 1]);
    }

    #[test]
    fn an_end_and_a_start_in_one_frame_do_not_shift_the_others() {
        let (mut old, mut last) = (Vec::new(), 0);
        let mut see = |rows: &[Row]| ids(&mut old, &mut last, REACH, rows);
        assert_eq!(see(&[moving(1, 0), moving(1, 20), moving(1, 40)]), [1, 2, 3]);
        assert_eq!(see(&[moving(1, 20), moving(1, 40), moving(1, 60)]), [2, 3, 4]);
    }

    #[test]
    fn a_piece_out_of_reach_is_another_one() {
        let (mut old, mut last) = (Vec::new(), 0);
        let mut see = |rows: &[Row]| ids(&mut old, &mut last, REACH, rows);
        assert_eq!(see(&[moving(1, 0)]), [1]);
        assert_eq!(see(&[moving(1, 60)]), [1]);
        assert_eq!(see(&[moving(1, 300)]), [2]);
    }

    #[test]
    fn an_explosion_that_starts_over_is_another_one() {
        let (mut old, mut last) = (Vec::new(), 0);
        let mut see = |rows: &[Row]| ids(&mut old, &mut last, REACH, rows);
        assert_eq!(see(&[still(5, 7, 0), still(9, 7, 3)]), [1, 2]);
        assert_eq!(see(&[still(5, 7, 1), still(9, 0xffff, 0)]), [1, 2]);
        assert_eq!(see(&[still(5, 7, 0)]), [3]);
        assert_eq!(see(&[still(5, 8, 1)]), [4]);
    }
}
