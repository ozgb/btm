//! Captured output: the display and sound calls an input pass makes at the end of a frame are kept and made at the start of the
//! next frame, where the reference's display list and sound column have them (interface spec 4.1, "Input passes": "The items the pass
//! of step 6 draws come first in the next frame's display list, ... and the sounds it asks for are in the next frame's sound
//! column"). Commands, records and requests that no list holds (`Send`, `Speed`, `Pause`, ...) are made at once.

use crate::display;
use crate::mem::*;

const ENT_MAX: usize = 4096;
const STR_MAX: usize = 160 * 1024;
const BASE: usize = R_UI + 0x4_0000;
const STRS: usize = R_UI + 0x8_0000;

#[repr(C)]
struct C {
    on: i32,
    n: i32,
    str_n: i32,
}

#[inline(always)]
unsafe fn st() -> &'static mut C {
    &mut *((BASE - 32) as *mut C)
}

pub const SP: u8 = 1;
pub const SPLIT: u8 = 2;
pub const FADE: u8 = 3;
pub const GRAY: u8 = 4;
pub const FILL: u8 = 5;
pub const BLIT: u8 = 6;
pub const COPY: u8 = 7;
pub const LINE: u8 = 8;
pub const OUTLINE: u8 = 9;
pub const OUTLINELIT: u8 = 10;
pub const TEXT: u8 = 11;
pub const PIXELS: u8 = 13;
pub const PFT: u8 = 14;
pub const TARGET: u8 = 15;
pub const TCREATE: u8 = 16;
pub const TFREE: u8 = 17;
pub const CLIP: u8 = 18;
pub const DITHER: u8 = 19;
pub const CLEAR: u8 = 20;
pub const PLAY: u8 = 21;
pub const PLAYFILE: u8 = 22;
pub const PIC: u8 = 23;

#[inline(always)]
pub fn on() -> bool {
    unsafe { st().on != 0 }
}

pub unsafe fn begin() {
    let s = st();
    s.on = 1;
}

pub unsafe fn end() {
    st().on = 0;
}

/// Keeps a call: `op`, its eight arguments, and a mask of the arguments that are NUL-ended strings (copied). A full buffer is made
/// now, in order, and then emptied: the calls come out of the pass a little early rather than being lost.
pub unsafe fn rec(op: u8, a: [i32; 8], strmask: u32) {
    let mut need = 0usize;
    for k in 0..8 {
        if strmask & (1 << k) != 0 && a[k] != 0 {
            need += cstr_at(a[k] as usize).len() + 1;
        }
    }
    if st().n as usize >= ENT_MAX || st().str_n as usize + need > STR_MAX {
        flush(false);
    }
    let s = st();
    let e = BASE + s.n as usize * 40;
    w32(e, op as u32);
    for k in 0..8 {
        let mut v = a[k];
        if strmask & (1 << k) != 0 {
            if v == 0 {
                w32(e + 4 + 4 * k, 0);
                continue;
            }
            let src = cstr_at(v as usize);
            let dst = STRS + s.str_n as usize;
            copy(dst, src.as_ptr() as usize, src.len());
            w8(dst + src.len(), 0);
            s.str_n += src.len() as i32 + 1;
            v = (dst - STRS) as i32 + 1;
        }
        wi32(e + 4 + 4 * k, v);
    }
    w32(e + 36, strmask);
    s.n += 1;
}

/// Makes the kept calls (the capture is off), and forgets them. The target is the screen afterwards.
pub unsafe fn replay() {
    flush(true);
}

/// Makes the kept calls; the capture stays as it was. `to_screen` ends with the screen as the target and the capture off.
unsafe fn flush(to_screen: bool) {
    let s = st();
    if to_screen {
        s.on = 0;
    }
    let was_on = s.on;
    s.on = 0;
    let n = s.n as usize;
    s.n = 0;
    s.str_n = 0;
    for i in 0..n {
        let e = BASE + i * 40;
        let op = r32(e) as u8;
        let mask = r32(e + 36);
        let mut a = [0i32; 8];
        for k in 0..8 {
            let v = ri32(e + 4 + 4 * k);
            a[k] = if mask & (1 << k) != 0 {
                if v == 0 { 0 } else { (STRS + (v as usize - 1)) as i32 }
            } else {
                v
            };
        }
        match op {
            SP => display::Sprite(a[0], a[1], a[2]),
            SPLIT => display::SpriteLit(a[0], a[1], a[2], a[3]),
            FADE => display::Fade(a[0], a[1], a[2], a[3], a[4]),
            GRAY => display::Gray(a[0], a[1], a[2], a[3]),
            FILL => display::Fill(a[0], a[1], a[2], a[3], a[4]),
            BLIT => display::Blit(a[0], a[1], a[2]),
            COPY => display::Copy(a[0], a[1], a[2], a[3], a[4], a[5], a[6]),
            LINE => display::Line(a[0], a[1], a[2], a[3], a[4]),
            OUTLINE => display::Outline(a[0], a[1], a[2], a[3], a[4]),
            OUTLINELIT => display::OutlineLit(a[0], a[1], a[2], a[3], a[4]),
            TEXT => display::Text(a[0], a[1], a[2], a[3], a[4], a[5], a[6]),
            PIXELS => display::Pixels(a[0], a[1], a[2]),
            PFT => display::PictureFromTarget(a[0], a[1], a[2], a[3], a[4], a[5]),
            TARGET => display::Target(a[0]),
            TCREATE => display::TargetCreate(a[0], a[1], a[2]),
            TFREE => display::TargetFree(a[0]),
            CLIP => display::Clip(a[0], a[1], a[2], a[3]),
            DITHER => display::Dither(a[0], a[1], a[2], a[3], a[4]),
            CLEAR => display::Clear(a[0]),
            PLAY => crate::sound::Play(a[0], a[1], a[2], a[3], a[4], a[5]),
            PLAYFILE => crate::sound::PlayFile(a[0], a[1]),
            _ => {}
        }
    }
    st().on = was_on;
    if to_screen {
        display::Target(cs(b"screen"));
    }
}
