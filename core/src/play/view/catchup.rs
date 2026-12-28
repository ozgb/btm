//! What a frame of many ticks is handed (specs/engine-play.md, 4.11 "A machine that is behind"), and what a machine that only
//! watches is shown of the whole map ("Watching"). All of it works on the frame's pieces and reads the state: nothing is written
//! to the simulation.
use super::{low, ViewCtl};
use crate::play::frame_types::{FPose, FRadar};
use crate::play::host::Host;
use crate::play::layout_gen as G;
use crate::play::machine::host;
use crate::wasm::AsContextMut;

/// The kinds that change what the module keeps, and so reach it from the ticks of a newcomer: the selection's orders (15), the
/// build menu (16), the selection's eligibility (17), a changed screen (18), the commander's focus (19), the way back to the game's
/// layout (20), 24, the watch prompt and notice (25, 26), a removed unit (32) and the radar's snapshots (34, 35). Every other
/// kind is a sound, a line, an effect or a shake of the moment it happened.
const LASTING: [u16; 12] = [15, 16, 17, 18, 19, 20, 24, 25, 26, 32, 34, 35];
const WATCH_PROMPTS: [u16; 2] = [25, 26];
const CONTINUATION: u16 = 0x8000;

impl ViewCtl {
    /// The events of the ticks gathered so far that have passed for good are dropped: a newcomer hears, reads and sees none of them.
    pub fn drop_passing_events(&mut self) {
        self.retain_events(|kind| LASTING.contains(&kind));
        self.cur_msgs.clear();
        self.carry_msgs.clear();
    }

    /// The prompts that ask the seat's player whether to watch on: a machine that only watches is not that player.
    pub fn drop_watch_prompts(&mut self) {
        self.retain_events(|kind| !WATCH_PROMPTS.contains(&kind));
    }

    /// `keep` is asked for the kind of each event; a continuation record goes the way of the record before it.
    fn retain_events(&mut self, keep: impl Fn(u16) -> bool) {
        let mut last = true;
        self.frame_events.retain(|e| {
            let (kind, flags) = (u16::from_le_bytes([e.msg[0], e.msg[1]]), u16::from_le_bytes([e.msg[2], e.msg[3]]));
            if flags & CONTINUATION == 0 {
                last = keep(kind);
            }
            last
        });
    }

    /// Of the ticks' poses each unit keeps its last (with the dropped picture of any before it), and of the radar's snapshots the
    /// last of each kind is kept: a frame of thousands of ticks takes no more room than the units and the map need.
    pub fn coalesce(&mut self) {
        coalesce_poses(&mut self.frame_poses);
        let radar = std::mem::take(&mut self.frame_radar);
        let last: Vec<bool> = radar.iter().enumerate().map(|(i, r)| radar[i + 1..].iter().all(|later| later.kind != r.kind)).collect();
        let mut renamed = vec![None; radar.len()];
        for (i, r) in radar.into_iter().enumerate() {
            if last[i] {
                renamed[i] = Some(self.frame_radar.len() as u32);
                self.frame_radar.push(r);
            }
        }
        self.frame_events.retain_mut(|e| {
            let kind = u16::from_le_bytes([e.msg[0], e.msg[1]]);
            if kind != super::events::KIND_RADAR_UNITS && kind != super::events::KIND_RADAR_MAPPED {
                return true;
            }
            let at = u32::from_le_bytes([e.msg[4], e.msg[5], e.msg[6], e.msg[7]]) as usize;
            match renamed.get(at).copied().flatten() {
                Some(new) => {
                    e.msg[4..8].copy_from_slice(&new.to_le_bytes());
                    true
                }
                None => false,
            }
        });
    }

    /// The radar's snapshots of the frame, which hold what the seat's radar has, made to show every unit and the whole map.
    pub fn reveal_radar<C: AsContextMut<Data = Host>>(&mut self, c: &mut C) {
        if self.frame_radar.is_empty() {
            return;
        }
        let h = host(c);
        let units = all_units(h);
        for r in &mut self.frame_radar {
            reveal(r, &units);
        }
    }
}

fn coalesce_poses(poses: &mut Vec<FPose>) {
    let mut dropped: std::collections::HashMap<i32, i16> = Default::default();
    for p in poses.iter() {
        *dropped.entry(p.unit).or_default() |= p.dropped;
    }
    // from the back, the first of a unit is its last
    let mut kept: Vec<FPose> = poses.iter().rev().filter_map(|p| dropped.remove(&p.unit).map(|d| FPose { dropped: d, ..*p })).collect();
    kept.reverse();
    *poses = kept;
}

/// A snapshot of the mapped cells (kind 35: width, height, count, a byte a cell) has every cell in sight. A snapshot of the units
/// (kind 34: two counts, 48 bytes a unit, 12 a projectile) takes `units` for its own and keeps its projectiles.
fn reveal(r: &mut FRadar, units: &[u8]) {
    let word = |b: &[u8], at: usize| b.get(at..at + 4).map(|w| u32::from_le_bytes(w.try_into().unwrap()) as usize);
    if r.kind == super::events::KIND_RADAR_MAPPED as i32 {
        if let Some(cells) = r.bytes.get_mut(12..) {
            cells.fill(1);
        }
    } else if let (Some(n), Some(shots)) = (word(&r.bytes, 0), word(&r.bytes, 4)) {
        let Some(projectiles) = r.bytes.get(8 + 48 * n..8 + 48 * n + 12 * shots) else { return };
        let mut out = Vec::with_capacity(8 + units.len() + projectiles.len());
        out.extend_from_slice(&((units.len() / 48) as u32).to_le_bytes());
        out.extend_from_slice(&(shots as u32).to_le_bytes());
        out.extend_from_slice(units);
        out.extend_from_slice(projectiles);
        r.bytes = out;
    }
}

/// The 48 bytes of every unit, as `los_radar` records a shown unit (specs/los_radar.md, "The radar snapshots").
fn all_units(h: &Host) -> Vec<u8> {
    let (mem, game) = (h.mem, h.game);
    let rd = low(&mem);
    let blk = |off: u32| if off == 0 { 0 } else { crate::play::host::BLOCK_BASE + off };
    let base = blk(rd.r32(game + G::Game::units));
    let pool = if base == 0 { 0 } else { rd.r16(game + G::Game::poolCount) as u32 };
    let mut out = Vec::new();
    for slot in 0..pool {
        let u = base + slot * G::Unit::SIZE;
        if rd.r16(u + G::Unit::unitDefIndex) == 0 {
            continue;
        }
        let d = blk(rd.r32(u + G::Unit::def));
        let owner = rd.r8(u + G::Unit::playerIndex) as u32;
        let player = game + G::Game::players + G::Player::SIZE * owner.min(10);
        let mut a = [0u8; 48];
        a[0..2].copy_from_slice(&(slot as u16).to_le_bytes());
        a[2..4].copy_from_slice(&rd.r16(u + G::Unit::id).to_le_bytes());
        a[4..6].copy_from_slice(&rd.r16(u + G::Unit::pos + 2).to_le_bytes());
        let row = rd.r16(u + G::Unit::pos + 10) as i16 as i32 - (rd.r16(u + G::Unit::pos + 6) as i16 as i32 >> 1);
        a[8..12].copy_from_slice(&row.to_le_bytes());
        a[12] = rd.r8(blk(rd.r32(player + G::Player::info)) + G::PlayerInfo::color);
        let flags1 = rd.r32(d + G::UnitDef::flags1);
        let armed = flags1 & 0x2000_0000 != 0;
        a[13] = (rd.r8(u + G::Unit::recentlyDamagedTimer) != 0) as u8
            | ((rd.r8(u + G::Unit::activateFlags) & 1 != 0 || rd.r8(d + G::UnitDef::flags2) & 4 == 0) as u8) << 1
            | (armed as u8) << 2;
        for (at, field) in [(14, G::UnitDef::radardistance), (16, G::UnitDef::sonardistance), (18, G::UnitDef::radardistancejam), (20, G::UnitDef::sonardistancejam)] {
            a[at..at + 2].copy_from_slice(&rd.r16(d + field).to_le_bytes());
        }
        if armed {
            for w in 0..3u32 {
                let weapon = blk(rd.r32(u + G::Unit::weapon + 28 * w));
                if weapon != 0 {
                    let r = 24 + 8 * w as usize;
                    a[r..r + 4].copy_from_slice(&rd.r32(weapon + G::WeaponDef::coverage).to_le_bytes());
                    a[r + 4] = (rd.r32(weapon + G::WeaponDef::flags) >> 30) as u8 & 1;
                    a[r + 5] = (rd.r8(u + G::Unit::weapon + 14 + 28 * w) != 0) as u8;
                }
            }
        }
        out.extend_from_slice(&a);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::frame_types::FEvent;

    fn event(kind: u16, flags: u16, arg: u32) -> FEvent {
        let mut msg = [0u8; 28];
        msg[0..2].copy_from_slice(&kind.to_le_bytes());
        msg[2..4].copy_from_slice(&flags.to_le_bytes());
        msg[4..8].copy_from_slice(&arg.to_le_bytes());
        FEvent { tick: 1, msg }
    }

    fn kinds(v: &ViewCtl) -> Vec<(u16, u32)> {
        v.frame_events.iter().map(|e| (u16::from_le_bytes([e.msg[0], e.msg[1]]), u32::from_le_bytes([e.msg[4], e.msg[5], e.msg[6], e.msg[7]]))).collect()
    }

    #[test]
    fn a_newcomer_is_handed_only_what_lasts() {
        let mut v = ViewCtl::new();
        // a speech, a nano stream in two records, a removed unit, a sound, a shake
        v.frame_events = vec![event(1, 0, 0), event(3, 0, 0), event(3, CONTINUATION, 0), event(32, 0, 7), event(30, 0, 0), event(11, 0, 0)];
        v.drop_passing_events();
        assert_eq!(kinds(&v), [(32, 7)]);
    }

    #[test]
    fn a_frame_of_many_ticks_keeps_the_last_pose_and_snapshot() {
        let mut v = ViewCtl::new();
        let pose = |tick, unit, heading, dropped| FPose { tick, unit, heading, dropped, ..Default::default() };
        v.frame_poses = vec![pose(1, 4, 10, 1), pose(1, 5, 20, 0), pose(2, 4, 11, 0), pose(3, 4, 12, 0)];
        let radar = |tick, kind| FRadar { tick, kind, bytes: vec![tick as u8] };
        v.frame_radar = vec![radar(1, 34), radar(1, 35), radar(2, 34), radar(3, 34)];
        v.frame_events = vec![event(34, 0, 0), event(35, 0, 1), event(34, 0, 2), event(30, 0, 9), event(34, 0, 3)];
        v.coalesce();
        assert_eq!(v.frame_poses, [pose(1, 5, 20, 0), pose(3, 4, 12, 1)]);
        assert_eq!(v.frame_radar, [radar(1, 35), radar(3, 34)]);
        assert_eq!(kinds(&v), [(35, 0), (30, 9), (34, 1)]);
    }

    #[test]
    fn a_revealed_snapshot_has_every_cell_and_unit() {
        let mut mapped = FRadar { tick: 1, kind: 35, bytes: [vec![9; 12], vec![0, 2, 1, 0]].concat() };
        reveal(&mut mapped, &[]);
        assert_eq!(mapped.bytes[12..], [1, 1, 1, 1]);
        assert_eq!(mapped.bytes[..12], [9; 12]);
        // no unit of the seat's radar and one projectile
        let mut units = FRadar { tick: 1, kind: 34, bytes: [&0u32.to_le_bytes()[..], &1u32.to_le_bytes(), &[5; 12]].concat() };
        reveal(&mut units, &[3; 96]);
        assert_eq!(units.bytes, [&2u32.to_le_bytes()[..], &1u32.to_le_bytes(), &[3; 96], &[5; 12]].concat());
    }
}
