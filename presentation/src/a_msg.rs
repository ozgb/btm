//! Chapter 4.A.7 to 4.A.9: the message log, the glyph text, the debug text, the pause picture and the banners.
#![allow(dead_code)]

use crate::a::{st, UI};
use crate::display;
use crate::formats::Gaf;
use crate::mem::*;
use crate::view::*;

pub const MSG_SLOTS: usize = 30;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Msg {
    pub text: [u8; 64],
    pub time: i32,
    pub kind: u32,
    pub unit: i32,
    pub player: i32,
}

/// An added message (4.A.7): `key` is the kind bits, `last` the player slot of the logo (10 for none).
pub unsafe fn add(text: &[u8], key: u32, unit: i32, last: i32, time: i32) {
    let s = st();
    if text.is_empty() || s.text_lines <= 0 {
        return;
    }
    if (s.tail + 1) % s.text_lines == s.head {
        s.head = (s.head + 1) % MSG_SLOTS as i32;
    }
    let m = &mut s.msgs[s.tail as usize];
    let n = text.len().min(63);
    m.text = [0; 64];
    m.text[..n].copy_from_slice(&text[..n]);
    m.time = time;
    m.kind = (m.kind & 0xf0) | (key & 0xf);
    m.unit = unit;
    m.player = last;
    s.tail = (s.tail + 1) % MSG_SLOTS as i32;
}

/// The expiry of one frame that has ticks (after its ticks).
pub unsafe fn expire(tick: i32) {
    let s = st();
    if s.tail != s.head {
        let m = &s.msgs[s.head as usize];
        if m.time + (s.text_scroll + 1) * 30 < tick {
            s.head = (s.head + 1) % MSG_SLOTS as i32;
        }
    }
}

/// `GlyphText`: the text in the font `anims/hattfont12.gaf`, entry `Haettenschweiler (120)`, from (x, y).
pub unsafe fn glyph_text(x0: i32, y: i32, text: &[u8]) {
    glyph_text_in(b"hattfont12", x0, y, text)
}

/// The glyph text in another font file of `anims/` (`hattfont11` for the status panel).
pub unsafe fn glyph_text_in(font: &[u8], x0: i32, y: i32, text: &[u8]) {
    let mut fp = Sb::new();
    fp.s(b"anims\\").s(font).s(b".gaf");
    let gaf = match Gaf::open(fp.bytes()) {
        Some(g) => g,
        None => return,
    };
    let e = match gaf.entry(b"Haettenschweiler (120)") {
        Some(e) => e,
        None => return,
    };
    let hi = e.frame(&gaf, 73).map(|f| f.1).unwrap_or(0);
    let mut x = x0;
    for &c in text {
        if c < 32 {
            continue;
        }
        let f = match e.frame(&gaf, c as usize) {
            Some(f) => f,
            None => continue,
        };
        if c != 32 {
            let mut nb = Sb::new();
            nb.s(b"anims/").s(font).s(b".gaf:").s(e.name()).c(b':').i(c as i32).c(b':').i(f.2).c(b',').i(f.3 - hi);
            display::Sprite(nb.ptr(), x, y);
        }
        x += f.0;
    }
}

/// Stage 22: the message log.
pub unsafe fn draw_log() {
    let s = st();
    let n = s.text_lines;
    if n == 0 {
        return;
    }
    let view = view();
    let mut i = s.tail;
    for _ in 0..(n - 1) {
        if i == s.head {
            break;
        }
        i = (i + MSG_SLOTS as i32 - 1) % MSG_SLOTS as i32;
    }
    if i == s.tail {
        return;
    }
    let mut y = 52;
    while i != s.tail {
        let m = s.msgs[i as usize];
        let shown = s.screenchat != 0 || matches!(m.kind & 0xf, 1 | 4 | 8);
        if shown {
            let mut x = 138;
            if m.player != 10 {
                let t = 11;
                let p = view + V_PLAYERS + (m.player as usize & 15) * P_SIZE;
                let col = r8(p + P_COLOR) as i32;
                let mut nb = Sb::new();
                nb.s(b"textures/logos.gaf:32xlogos:").i(col);
                let corners = tmp_alloc(64);
                let src = corners + 32;
                let cv: [i32; 8] = [138, y, 138 + t, y, 138 + t, y + t, 138, y + t];
                let sv: [i32; 8] = [0, 0, 32, 0, 32, 32, 0, 32];
                for k in 0..8 {
                    wi32(corners + k * 4, cv[k]);
                    wi32(src + k * 4, sv[k]);
                }
                display::Quad(nb.ptr(), corners as i32, src as i32);
                x = 154;
            }
            let len = m.text.iter().position(|&c| c == 0).unwrap_or(64);
            glyph_text(x, y, &m.text[..len]);
            y += 14;
        }
        i = (i + 1) % MSG_SLOTS as i32;
    }
}

/// Stage 23: the debug text (debug mode on). `frame` is the frame's number.
pub unsafe fn draw_debug(frame: i32) {
    let s = st();
    // the frame rate: counted in frames of 33 ms, read when the text is drawn
    let clock = 33 * (frame - 1);
    s.fr_accum += clock - s.fr_read;
    s.fr_read = clock;
    s.fr_frames += 1;
    if s.fr_accum > 2000 {
        s.fr_accum = 1000;
    }
    if s.fr_accum > 1000 {
        s.fr_rate = s.fr_frames;
        s.fr_accum -= 1000;
        s.fr_frames = 0;
    }
    let font = cs(b"comix");
    let mut t = Sb::new();
    t.s(b"FRATE: ").i(s.fr_rate).c(10);
    display::Text(font, UI[15] as i32, 254, 254, 131, 32, t.ptr());
    display::Text(font, UI[15] as i32, 254, 254, 188, 32, cs(b"[Release]"));
    let info: &[u8] = if s.info != 0 { b"MODE DEBUG INFO ON" } else { b"MODE DEBUG INFO OFF" };
    display::Text(font, UI[15] as i32, 254, 254, 494, 32, cs(info));
}

/// Stage 24: the pause picture and the banners.
pub unsafe fn draw_banners() {
    let s = st();
    if s.paused != 0 || s.dlg != 0 {
        display::Sprite(cs(b"anims/igtitles.gaf:igpaused:0"), 384, 240);
    }
    let end = r16(view() + V_END_FLAGS);
    if end & 0x20 != 0 {
        display::Sprite(cs(b"anims/igtitles.gaf:igvictory:0"), 384, 240);
    }
    if end & 0x40 != 0 {
        display::Sprite(cs(b"anims/igtitles.gaf:igdefeat:0"), 384, 240);
    }
}

/// The game clock (stage 24, the option "clock" on): `Game Time : HH:MM:SS` of the view's tick.
pub unsafe fn draw_clock() {
    if st().clock == 0 {
        return;
    }
    let tick = r32(view() + V_TICK) as i32;
    let mut t = Sb::new();
    t.s(b"Game Time : ");
    clock_digits(&mut t, tick);
    display::Text(cs(b"comix"), UI[15] as i32, 254, 254, 130, 432, t.ptr());
}

/// `HH:MM:SS` of a tick (30 ticks to the second).
pub unsafe fn clock_digits(t: &mut Sb, tick: i32) {
    let hh = tick / 108000;
    let mm = (tick % 108000) / 1800;
    let ss = ((tick % 108000) % 1800) / 30;
    for (k, v) in [hh, mm, ss].iter().enumerate() {
        if k > 0 {
            t.c(b':');
        }
        t.c(b'0' + (v / 10 % 10) as u8).c(b'0' + (v % 10) as u8);
    }
}

/// Stage 20: the status panel (4.A.8): the slide steps once in every battle frame; while it is not 0 the panel is drawn.
pub unsafe fn draw_status_panel() {
    let s = st();
    if s.space != 0 && s.chat_open == 0 {
        if s.slide > -31 {
            s.slide -= 1.max((s.slide + 31) / 3);
        }
    } else if s.slide < 0 {
        s.slide += 1.max((-s.slide) / 3);
    }
    if s.slide == 0 {
        return;
    }
    let bottom = 447 + s.slide;
    display::Sprite(cs(b"anims/commongui.gaf:LIGHTBAR:1:0,0"), 128, bottom);
    let v = view();
    let y = bottom + 10;
    let mut t = Sb::new();
    t.s(b"Game Time : ");
    clock_digits(&mut t, r32(v + V_TICK) as i32);
    glyph_text_in(b"hattfont11", 153, y, t.bytes());
    let ctrl = (r8(v + V_CONTROLLER) as usize).min(9);
    let n = r16(v + V_PLAYERS + ctrl * P_SIZE + P_UNIT_COUNT) as i32;
    let m = r16(v + V_MAX_UNITS) as i32;
    let mut t = Sb::new();
    t.s(b"Total Units : ").i(n).s(b"  (Max ").i(m).c(b')');
    glyph_text_in(b"hattfont11", 318, y, t.bytes());
    glyph_text_in(b"hattfont11", 508, y, b"Game Speed Normal");
}
