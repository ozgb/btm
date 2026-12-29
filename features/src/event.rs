//! The events of the inbox (`specs/features.md`, "Arguments outside the block").
use crate::block::{cell, cell_at, content, game, is_on_map, marker, Content, Vec3};
use crate::felling::{hit, pool_unit, reclaim};
use crate::placing::{place, remove, Pose};
use crate::update::SINKING;
use btm_abi::{record, BlockRef, Record, Unit};

record! {
    pub struct Header: 4 {
        kind: i32 = 0,
    }

    pub struct Placement: 48 {
        x: i32 = 4,
        z: i32 = 8,
        feature: i32 = 12,
        flags: i32 = 16,
        owner: i32 = 20,
        pos: Vec3 = 24,
        rotation: Vec3 = 36,
    }

    struct Removal: 16 {
        x: i32 = 4,
        z: i32 = 8,
        force: i32 = 12,
    }

    struct Damage: 16 {
        x: i32 = 4,
        z: i32 = 8,
        weapon: i32 = 12,
    }

    struct Reclaim: 20 {
        unit: BlockRef<Unit> = 4,
        pos: Vec3 = 8,
    }
}

/// The bits of `Placement.flags`.
mod placement_flags {
    pub const HAS_POS: i32 = 1;
    pub const HAS_ROTATION: i32 = 1 << 1;
    pub const SINK: i32 = 1 << 2;
}

impl Header {
    /// The event as the record of its kind, when it is long enough.
    fn payload<R: Record>(self, size: i32) -> Option<R> {
        // SAFETY: the engine gives an event of `size` bytes, and the record's are among them.
        (size >= R::SIZE as i32).then(|| unsafe { R::at(self.addr()) })
    }
}

/// Applies an event. Its outcome is false for one that is unknown, malformed or without effect.
pub fn apply(event: Header, size: i32) -> bool {
    apply_known(event, size).unwrap_or(false)
}

fn apply_known(event: Header, size: i32) -> Option<bool> {
    if size < Header::SIZE as i32 {
        return None;
    }
    match event.kind().get() {
        32 => Some(place_event(event.payload(size)?)),
        33 => {
            let event: Removal = event.payload(size)?;
            let (x, z) = (event.x().get(), event.z().get());
            is_on_map(x, z).then(|| remove(cell_at(x, z), event.force().get() != 0))
        }
        34 => {
            let event: Damage = event.payload(size)?;
            let (x, z) = (event.x().get(), event.z().get());
            let weapon = u8::try_from(event.weapon().get()).ok()?;
            is_on_map(x, z).then(|| hit(x, z, weapon))
        }
        35 => {
            let event: Reclaim = event.payload(size)?;
            let [x, _, z] = event.pos().get();
            Some(reclaim(pool_unit(event.unit().get())?, x, z))
        }
        36 => {
            remove_all();
            Some(true)
        }
        _ => None,
    }
}

/// Places what the event says. Whether that took a spot.
pub fn place_event(event: Placement) -> bool {
    let (x, z) = (event.x().get(), event.z().get());
    let number = event.feature().get();
    let known = (0..game().feature_count().get()).contains(&number) || number == marker::NONE as i32 || number == marker::BLANK as i32;
    let owner = event.owner().get();
    if !is_on_map(x, z) || !known || !(0..=10).contains(&owner) {
        return false;
    }
    let flags = event.flags().get();
    let pose = Pose {
        pos: (flags & placement_flags::HAS_POS != 0).then(|| event.pos().get()),
        rotation: (flags & placement_flags::HAS_ROTATION != 0).then(|| event.rotation().get().map(|angle| angle as i16)),
    };
    let Some(id) = place(cell_at(x, z), number as u16, pose, owner as u8) else { return false };
    if flags & placement_flags::SINK != 0 {
        let velocity = id.spot().velocity();
        velocity.item(1).set(SINKING);
        velocity.item(2).set(0);
    }
    true
}

fn remove_all() {
    let count = game().width().get().wrapping_mul(game().height().get());
    for cell in (0..count).map(cell) {
        if !matches!(content(cell), Content::Marker) {
            remove(cell, true);
        }
    }
}
