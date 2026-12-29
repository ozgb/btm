//! Explosion effects, and the update of what flies about after one.
use crate::block::{copy_records, game, known, move_by, plus, sea_level, sim_globals, whole, Vec3};
use crate::import::{cell_mean_height, start_animation, step_animation, MissionParams, SimEvent};
use btm_abi::{BlockRef, Debris, ExplodedPiece, LoadRef, Sequence};

/// The debris that the table has room for, and the pieces it can be.
pub const CAPACITY: i32 = 300;
/// The places for exploded pieces.
pub const EXPLODED_PIECES: usize = 100;

/// The bits of `ExplodedPiece.bits`.
pub mod piece_bits {
    /// Falls to debris at once.
    pub const SHATTERS: u32 = 1 << 2;
    pub const FALLS: u32 = 1 << 3;
    /// Explodes where it lands, or splashes.
    pub const EXPLODES: u32 = 1 << 4;
    /// The same, of the debris that it shatters to.
    pub const DEBRIS_EXPLODES: u32 = 1 << 5;
}

/// Bit 0 of `Debris.flags`: it explodes where it lands, or splashes.
pub const DEBRIS_EXPLODES: u16 = 1;

/// The flash that an explosion has beside its own animation, of the three in `Game.flashes`.
#[derive(Clone, Copy)]
pub enum Flash {
    None,
    Small,
    Large,
}

impl Flash {
    fn sequence(self) -> Option<LoadRef<Sequence>> {
        match self {
            Flash::None => None,
            Flash::Small => Some(game().flashes().item(0).get()),
            Flash::Large => Some(game().flashes().item(2).get()),
        }
    }
}

/// The debris in use.
fn count() -> i32 {
    game().debris_count().get().min(CAPACITY)
}

fn debris(index: i32) -> Debris {
    game().debris().nth(index as u32)
}

/// The next free entry of the debris, now in use, or `None` in a full table.
pub fn allocate() -> Option<Debris> {
    let count = game().debris_count().get();
    if count >= CAPACITY {
        return None;
    }
    game().debris_count().set(count + 1);
    Some(debris(count))
}

/// Adds an explosion effect, which above the water can come with smoke.
pub fn add_explosion(pos: &Vec3, sequence: LoadRef<Sequence>, flash: Flash, smokes: bool) {
    let Some(entry) = allocate() else { return };
    entry.pos().set(*pos);
    entry.piece().set(BlockRef::new(0));
    start_animation(entry.anim(), Some(sequence).filter(|sequence| !sequence.is_null()));
    start_animation(entry.second_anim(), flash.sequence());
    if smokes && whole(pos[1]) > sea_level() {
        SimEvent::Smoke(*pos).record();
    }
}

/// The explosion of a piece where it lands.
fn add_landing(pos: &Vec3) {
    add_explosion(pos, game().piece_explosions().item(0).get(), Flash::Small, true);
}

/// Shows a piece's fall in the sea.
fn add_splash(pos: &Vec3, has_lava: bool) {
    let sequence = if has_lava { game().lava_splash() } else { game().water_splash() };
    add_explosion(pos, sequence.get(), Flash::None, false);
}

pub fn update() {
    for slot in 0..EXPLODED_PIECES {
        let slot = sim_globals().exploded_pieces().item(slot);
        if !slot.get().is_null() && !update_piece(known(slot.get())) {
            slot.set(BlockRef::new(0));
        }
    }
    // what lands adds explosions to the table that is walked
    let mut index = 0;
    while index < count() {
        let entry = debris(index);
        if !entry.piece().get().is_null() {
            update_debris(entry);
        }
        step_animation(entry.anim());
        step_animation(entry.second_anim());
        index += 1;
    }
    remove_ended();
}

/// Removes the empty entries one by one, each by moving all after it down: what that leaves past the count is state, so one pass that
/// closes all the gaps won't do.
fn remove_ended() {
    let mut index = 0;
    let mut count = count();
    while index < count {
        let entry = debris(index);
        let is_shown = !entry.piece().get().is_null() || !entry.anim().sequence().get().is_null() || !entry.second_anim().sequence().get().is_null();
        if is_shown {
            index += 1;
            continue;
        }
        count -= 1;
        // SAFETY: the entries up to the count lie in the table.
        unsafe { copy_records(debris(index + 1), entry, (count - index) as u32) };
        game().debris_count().set(count);
    }
}

/// Moves an exploded piece. False when it is done.
fn update_piece(exploded: ExplodedPiece) -> bool {
    /// A piece that bounces slower than this rests.
    const SLOWEST_BOUNCE: i32 = 2 << 16;
    let ticks_left = exploded.ticks().get();
    exploded.ticks().set(ticks_left.wrapping_sub(1));
    if ticks_left == 0 {
        return false;
    }
    let piece = known(exploded.piece().get());
    let explodes = exploded.bits().get() & piece_bits::EXPLODES != 0;
    let height = piece.offset().item(1).get();
    if height <= sea_level() << 16 {
        if explodes {
            let params = MissionParams::now();
            if !params.ignores_sea() {
                add_splash(&piece.offset().get(), params.has_lava());
            }
        }
        return false;
    }
    let ground = cell_mean_height(piece.offset()) << 16;
    let [x, y, z] = exploded.velocity().get();
    if y.wrapping_add(height) <= ground {
        let bounce = (y >> 1).wrapping_neg();
        exploded.velocity().set([x >> 1, bounce, z >> 1]);
        if bounce < SLOWEST_BOUNCE {
            if explodes {
                add_landing(&piece.offset().get());
            }
            return false;
        }
    }
    move_by(piece.offset(), exploded.velocity().get());
    let spin = [exploded.spin_x().get(), exploded.spin_y().get(), exploded.spin_z().get()];
    piece.rotation().update(|angles| turned(angles, spin));
    if exploded.bits().get() & piece_bits::FALLS != 0 {
        exploded.velocity().item(1).update(|y| y.wrapping_sub(game().gravity().get()));
    }
    true
}

fn turned(angles: [u16; 3], spin: Vec3) -> [u16; 3] {
    [angles[0].wrapping_add(spin[0] as u16), angles[1].wrapping_add(spin[1] as u16), angles[2].wrapping_add(spin[2] as u16)]
}

/// Moves a piece of debris, which bounces and ends on the ground, and ends in the sea.
fn update_debris(entry: Debris) {
    let old = entry.pos().get();
    entry.pos().set(plus(plus(old, entry.drift().get()), entry.velocity().get()));
    let fall = entry.velocity().item(1);
    fall.update(|y| y.wrapping_sub(game().gravity().get()));
    entry.angles().update(|angles| turned(angles, entry.spin().get()));
    let ground = cell_mean_height(entry.pos());
    let height = entry.pos().item(1).get();
    let explodes = entry.flags().get() & DEBRIS_EXPLODES != 0;
    if height <= sea_level() << 16 && ground < sea_level() {
        if explodes {
            let params = MissionParams::now();
            if !params.ignores_sea() {
                add_splash(&entry.pos().get(), params.has_lava());
            }
        }
        end_piece(entry);
    } else if whole(height) <= ground {
        entry.pos().set(old);
        fall.update(|y| (y / 2).wrapping_neg());
        if whole(fall.get()) <= 0 {
            if explodes {
                add_landing(&old);
            }
            end_piece(entry);
        }
    }
}

/// Gives the debris's piece back to the pool.
fn end_piece(entry: Debris) {
    known(entry.piece().get()).state().set(-1);
    entry.piece().set(BlockRef::new(0));
}
