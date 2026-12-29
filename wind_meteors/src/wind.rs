//! `UpdateWind`.
use crate::angle::{cosine, sine};
use crate::block::game;
use crate::import::{random_int, Stream};

pub fn update(stream: Stream) {
    let game = game();
    let changes = game.wind_counter().get() < game.ticks().get();
    if changes {
        change(stream);
    }
    game.wind_enabled().set(changes as i32);
}

fn change(stream: Stream) {
    let game = game();
    let delay = (stream.draw(10) + 5).wrapping_mul(30);
    game.wind_counter().set(game.wind_counter().get().wrapping_add(delay as u32));

    let min = game.wind_speed_min().get();
    let speed = min.wrapping_add(random_int(game.wind_speed_max().get().wrapping_sub(min)));
    game.wind_speed().set(speed);
    if speed != 0 {
        game.wind_direction().set(random_int(0x10000) as u16);
    }

    let direction = game.wind_direction().get() as i32;
    game.wind_x().set(sine(direction, speed).wrapping_mul(2).wrapping_neg());
    game.wind_z().set(cosine(direction, speed).wrapping_mul(2).wrapping_neg());

    let strength = speed as f32 / game.wind_speed_denominator().get() as f32;
    game.wind_strength().set(if strength > 1.0 { 1.0 } else { strength });
}
