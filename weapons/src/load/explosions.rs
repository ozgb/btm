//! The pictures of the explosions' flashes, the pieces of debris and the cache of the exploded pieces.
use super::text::keep;
use crate::block::{game, reference, sim_globals};
use crate::explosion::CAPACITY;
use crate::import::{allocate_tagged, load_rand, load_record, load_slice};
use crate::kmath::sqrt;
use crate::math::truncate;
use btm_abi::{CacheChunk, Frame, LoadRef, Record, Sequence, SequenceFrame};

/// The frames of a flash, which shrink from the width of the first one toward a last one that isn't reached.
struct FlashSizes {
    count: u16,
    first: u16,
    last: u16,
}

const FLASHES: [FlashSizes; 3] =
    [FlashSizes { count: 12, first: 64, last: 8 }, FlashSizes { count: 15, first: 128, last: 16 }, FlashSizes { count: 15, first: 200, last: 32 }];

/// The color of the pixels that aren't drawn.
const TRANSPARENT: u8 = 0xff;

/// The corners of the six faces that each piece of debris has.
const FACE_CORNERS: [[u16; 4]; 6] = [[0, 1, 2, 3], [2, 1, 6, 5], [0, 3, 4, 7], [1, 0, 7, 6], [3, 2, 5, 4], [4, 5, 6, 7]];

pub fn set_up_explosions() {
    const FULL_SHADE: u8 = 100;
    game().debris_count().set(0);
    game().shade().set(FULL_SHADE);
    for (number, sizes) in FLASHES.iter().enumerate() {
        game().flashes().item(number).set(LoadRef::to(make_flash(sizes)));
    }
    set_up_debris_pieces();
    set_up_debris_cache();
}

fn make_flash(sizes: &FlashSizes) -> Sequence {
    const TICKS: u16 = 2;
    let sequence: Sequence = load_record(SequenceFrame::SIZE * sizes.count as u32);
    sequence.count().set(sizes.count);
    let step = (sizes.first - sizes.last) / sizes.count;
    for index in 0..sizes.count {
        let frame = make_frame(sizes.first - index * step);
        let place = sequence.frames().nth(index as u32);
        place.frame().set(LoadRef::to(frame));
        place.duration().set(TICKS);
    }
    sequence
}

fn make_frame(width: u16) -> Frame {
    let size = width as u32 * width as u32;
    let frame: Frame = load_record(size);
    frame.width().set(width);
    frame.height().set(width);
    frame.x_offset().set(width / 2);
    frame.y_offset().set(width / 2);
    frame.transparent().set(TRANSPARENT);
    let picture = frame.addr() + Frame::SIZE;
    frame.data().set(LoadRef::new(picture));
    // SAFETY: the record was allocated with the picture after it.
    draw_flash(unsafe { core::slice::from_raw_parts_mut(picture as usize as *mut u8, size as usize) }, width);
    frame
}

/// Draws a disc that is brightest in the middle, with a ragged edge: one draw of the load's stream for each pixel.
fn draw_flash(picture: &mut [u8], width: u16) {
    /// The colors from the middle out, and the one of the edge.
    const FIRST_COLOR: u8 = 0x4f;
    const EDGE_COLOR: u8 = 0x6e;
    let middle = (width / 2) as f64;
    for (y, row) in picture.chunks_exact_mut(width as usize).enumerate() {
        let down = middle - y as f64;
        let down_squared = down * down * 1.33;
        for (x, pixel) in row.iter_mut().enumerate() {
            let ragged = (load_rand() * 10 / 32768) as f64;
            let across = middle - x as f64;
            let distance = ragged + sqrt(across * across + down_squared);
            let color = 32i32.wrapping_sub(truncate(distance / middle * 32.0)) as u8;
            *pixel = match color {
                0..0x20 => color + FIRST_COLOR,
                0x20..0x22 => EDGE_COLOR,
                _ => TRANSPARENT,
            };
        }
    }
}

fn set_up_debris_pieces() {
    const VERTICES: u32 = 8;
    const FACES: u32 = FACE_CORNERS.len() as u32;
    const COLOR: i32 = 200;
    const NOT_DRAWN: u32 = 1;
    let corners = load_slice(FACE_CORNERS.len());
    corners.copy_from_slice(&FACE_CORNERS);
    let name = keep(b"explodepiece");
    for index in 0..CAPACITY as u32 {
        let piece = game().debris_pieces().nth(index);
        piece.state().set(-1);
        piece.vertex_count().set(VERTICES as i32);
        piece.face_count().set(FACES as i32);
        piece.first_face().set(-1);
        piece.name().set(name);
        piece.active().set(0);
        piece.vertices().set(reference(game().debris_vertices().nth(VERTICES * index)));
        piece.faces().set(reference(game().debris_faces().nth(FACES * index)));
        for (side, corners) in corners.iter().enumerate() {
            let face = game().debris_faces().nth(FACES * index + side as u32);
            face.flags().update(|flags| flags | NOT_DRAWN);
            face.fill().set(COLOR);
            face.vertex_count().set(4);
            face.indices().set(corners.as_ptr() as usize as u32);
        }
    }
}

fn set_up_debris_cache() {
    const SIZE: i32 = 100_000;
    let first: CacheChunk = allocate_tagged(c"CMemoryCache CCH", SIZE);
    let cache = sim_globals().debris_cache();
    cache.capacity().set(SIZE);
    cache.base().set(reference(first));
    cache.cursor().set(reference(first));
    first.owner().set(0);
    first.size().set(SIZE);
}
