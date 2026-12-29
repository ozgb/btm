//! Eyeballs: sights of the viewed player that last until a tick.
use crate::block::{above_sea, follow, game, has_map_flag, map_flags, offset_of, player_at, reference, table, viewed_player, Vec3};
use crate::sight::Sight;
use btm_abi::{Eye, Field, Record};

const CAPACITY: i32 = 20;

/// The offsets that an eye has of its own fields.
fn refer_to_itself(eye: Eye) {
    eye.cell_ref().set(offset_of(eye.cell().addr()));
    eye.frame_ref().set(offset_of(eye.frame().addr()));
}

/// Adds an eyeball, or returns `None` where sight isn't counted or the table is full.
pub fn add([x, y, z]: Vec3, sight_distance: i16, eye_height: u8, lifetime: u32) -> Option<()> {
    let count = game().eye_count().get();
    if !has_map_flag(map_flags::LINE_OF_SIGHT) || !(0..CAPACITY).contains(&count) {
        return None;
    }
    let eye = table(game().eyes().get()).nth(count as u32);
    eye.player().set(reference(player_at(viewed_player())));
    refer_to_itself(eye);
    eye.sight_distance().set(sight_distance);
    eye.eye_height().set(eye_height);
    eye.pos().set([x, above_sea(y), z]);
    eye.expires().set(game().ticks().get().wrapping_add(lifetime));
    Sight::of_eye(eye)?.place();
    game().eye_count().set(count + 1);
    Some(())
}

fn whole(eye: Eye) -> Field<[u8; Eye::SIZE as usize]> {
    // SAFETY: the bytes are the record's.
    unsafe { Field::at(eye.addr()) }
}

/// Takes the sights of the eyeballs whose time is over off the map, and closes the gaps in the table.
pub fn expire() {
    let count = game().eye_count().get();
    if !(0..=CAPACITY).contains(&count) {
        return;
    }
    let Some(first) = follow(game().eyes().get()) else { return };
    let eyes = table(reference(first));
    let ticks = game().ticks().get();
    for index in 0..count as u32 {
        let eye = eyes.nth(index);
        if eye.expires().get() < ticks {
            if let Some(sight) = Sight::of_eye(eye) {
                sight.take_off();
            }
        }
    }
    let mut kept = 0;
    for index in 0..count as u32 {
        let eye = eyes.nth(index);
        if eye.expires().get() >= ticks {
            let place = eyes.nth(kept);
            if kept != index {
                whole(place).set(whole(eye).get());
            }
            refer_to_itself(place);
            kept += 1;
        }
    }
    game().eye_count().set(kept as i32);
}
