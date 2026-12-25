//! The map's own dragon's teeth and fortification walls out of sight (`specs/client-lua.md`, section 4.17): the features that the game
//! draws only in sight (`specs/presentation-battle.md`, 4.B.7) and that were on the map, owned by nobody, when the match was loaded. A
//! script can have them drawn where they stood until the player has seen that they are gone, so that nothing the game hides is told.
use super::api::point_seen;
use super::Client;
use crate::play::host::{Host, VIEW_BASE};
use crate::play::layout_gen as L;
use crate::play::view::layout::{PlayerView as PV, ViewFeature as F};

/// The owner of a cell's feature that nobody owns (`specs/features.md`).
const NOBODY: u8 = 10;

struct Wall {
    cx: u16,
    cz: u16,
    feature: u16,
    height: i32,
    fx: i32,
    fz: i32,
    /// The player has seen that it is no longer there.
    gone: bool,
}

#[derive(Default)]
pub struct Walls(Vec<Wall>);

impl Walls {
    /// Those on the map of a match that is just loaded. A saved game's map is not the map from its start, so it has none.
    pub fn of(h: &Host) -> Walls {
        if h.g32(L::Game::ticks) > 1 {
            return Walls::default();
        }
        let (w, d) = (h.g32(L::Game::width), h.g32(L::Game::height));
        let (cells, defs, count) = (h.blk(h.g32(L::Game::cells)), h.blk(h.g32(L::Game::features)), h.g32(L::Game::featureCount));
        let n = (w as u64 * d as u64).min(PV::cells_N as u64) as u32;
        let mut walls = Vec::new();
        if cells == 0 || defs == 0 {
            return Walls(walls);
        }
        for i in 0..n {
            let c = cells + L::Cell::SIZE * i;
            let feature = h.mem.r16(c + L::Cell::feature);
            if feature as u32 >= count || (h.mem.r8(c + 12) >> 3) & 15 != NOBODY {
                continue;
            }
            let def = defs + L::Feature::SIZE * feature as u32;
            // drawn only in sight, and as a picture: a model has a spot, which a feature that is gone has not
            if h.mem.r8(def + L::Feature::flagsHigh) & 8 == 0 || h.mem.r16(def + L::Feature::flags16) & 1 == 0 {
                continue;
            }
            let size = |f: u32| h.mem.r16(def + f) as i16 as i32;
            walls.push(Wall { cx: (i % w) as u16, cz: (i / w) as u16, feature, height: h.mem.r8(c + L::Cell::height) as i32, fx: size(L::Feature::footprintX), fz: size(L::Feature::footprintZ), gone: false });
        }
        Walls(walls)
    }
}

/// A frame's view is filled and not yet drawn: what the player sees of the walls is noted, and while a script has them shown, those
/// that are out of sight are put where they stood.
pub fn frame(h: &mut Host) {
    let Some(Client { walls, mods, .. }) = h.client.as_deref_mut() else { return };
    if walls.0.is_empty() {
        return;
    }
    let shown = mods.iter().any(|m| m.map_features);
    let m = h.mem;
    let row = |i: usize| VIEW_BASE + (PV::features + F::SIZE * i) as u32;
    // by place in map order; the view's rows are in it
    let place = |cx: u16, cz: u16| (cz as u32) << 16 | cx as u32;
    let at = |i: usize| place(m.r16(row(i) + F::cellX as u32), m.r16(row(i) + F::cellZ as u32));
    let mut n = (m.r32(VIEW_BASE + PV::featureCount as u32) as usize).min(PV::features_N);
    for wall in walls.0.iter_mut().filter(|w| !w.gone) {
        let here = place(wall.cx, wall.cz);
        let (mut i, mut end) = (0, n);
        while i < end {
            let mid = (i + end) / 2;
            if at(mid) < here {
                i = mid + 1;
            } else {
                end = mid;
            }
        }
        let found = i < n && at(i) == here;
        let corner = |x: i32, z: i32| point_seen(&m, [(16 * x) << 16, wall.height << 16, (16 * z) << 16]);
        let seen = corner(wall.cx as i32, wall.cz as i32) || corner(wall.cx as i32 + wall.fx, wall.cz as i32 + wall.fz);
        let drawn = found && m.r8(row(i) + F::drawn as u32) != 0;
        if seen || drawn {
            // what the game draws there tells the player what is there now
            let still = drawn && m.r16(row(i) + F::featureIndex as u32) == wall.feature;
            wall.gone = !still;
            continue;
        }
        if !shown {
            continue;
        }
        if !found {
            if n >= PV::features_N {
                continue;
            }
            let moved = m.read(row(i), F::SIZE * (n - i));
            m.write(row(i + 1), &moved);
            m.write(row(i), &[0; F::SIZE]);
            m.w16(row(i) + F::cellX as u32, wall.cx);
            m.w16(row(i) + F::cellZ as u32, wall.cz);
            n += 1;
            m.w32(VIEW_BASE + PV::featureCount as u32, n as u32);
        }
        // a row that the game hides may be of what stands there now, which is not told
        m.w16(row(i) + F::featureIndex as u32, wall.feature);
        m.w8(row(i) + F::model as u32, 0);
        m.w8(row(i) + F::drawn as u32, 1);
    }
}
