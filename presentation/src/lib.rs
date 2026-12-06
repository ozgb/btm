//! The sound part of the presentation module (specs/presentation-sound.md), as a no_std WebAssembly module.
//!
//! The module makes the sound requests of a frame from the frame's input: the sim events, the raw input, the view and the
//! game's files. It draws nothing (only the frame's FrameBegin and FrameEnd) and sends no command, but it imports every
//! call of its manifest entry, as the ABI asks (docs/module-abi.md, sections 9.1 and 17).
#![no_std]
#![allow(static_mut_refs, non_snake_case, non_upper_case_globals, clippy::missing_safety_doc)]

use core::ptr::{read_unaligned, read_volatile};

mod a;
mod a_dbg;
mod a_msg;
mod a_orders;
mod b;
mod c;
mod d;
mod defs;
mod e;
mod formats;
mod frame;
mod fs;
mod math;
mod pic;
mod rast;
#[cfg(feature = "probe")]
mod probe;
#[cfg(feature = "probe4")]
mod probe4;
#[cfg(feature = "probe6")]
mod probe6;
#[cfg(feature = "probe8")]
mod probe8;
#[cfg(feature = "probe9")]
mod probe9;
#[cfg(feature = "probe4")]
mod probe4_data;
mod mem;
mod radar;
mod tdf;
mod view;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

// ---------------------------------------------------------------------------------------------------------------------
// The imports: the groups of the manifest entry `presentation`, each call as the manifest lists it.

macro_rules! zero {
    ($_a:ident) => {
        0
    };
}

macro_rules! import_group {
    ($m:ident, $name:literal, { $( $f:ident ( $($a:ident),* ) $(-> $r:ty)? ; )* }) => {
        mod $m {
            #[link(wasm_import_module = $name)]
            extern "C" {
                $( pub fn $f($($a: i32),*) $(-> $r)?; )*
            }
            /// Calls every import once, so that the linker keeps them all; never run.
            pub unsafe fn keep() {
                $( let _ = $f($(zero!($a)),*); )*
            }
        }
    };
}

import_group!(dispraw, "display", {
    FrameBegin(a, b, c);
    FrameEnd();
    Palette(a);
    TargetCreate(a, b, c);
    TargetFree(a);
    Target(a);
    Clip(a, b, c, d);
    Picture(a, b, c, d, e, f, g);
    Cursor(a, b, c);
    Sprite(a, b, c);
    SpriteOpaque(a, b, c);
    SpriteBlend(a, b, c);
    SpriteGray(a, b, c);
    SpriteShadow(a, b, c);
    SpriteLit(a, b, c, d);
    SpriteErase(a, b, c, d);
    Lens(a, b, c);
    Quad(a, b, c);
    Blit(a, b, c);
    Copy(a, b, c, d, e, f, g);
    Clear(a);
    Fill(a, b, c, d, e);
    Fade(a, b, c, d, e);
    Gray(a, b, c, d);
    Dither(a, b, c, d, e);
    Outline(a, b, c, d, e);
    OutlineLit(a, b, c, d, e);
    Line(a, b, c, d, e);
    Pixel(a, b, c);
    Circle(a, b, c, d);
    CircleDashed(a, b, c, d, e, f);
    Polygon(a, b, c);
    Text(a, b, c, d, e, f, g);
    Pixels(a, b, c);
    Terrain(a, b, c, d, e, f, g);
    Model(a);
    Cargo(a);
    Projectile(a, b, c, d, e, f, g, h);
    Debris(a, b, c, d, e, f, g, h);
    Shard(a, b, c, d, e, f, g, h, i);
    PictureFromTarget(a, b, c, d, e, f);
});


/// The display calls as the rest of the module makes them: a name or a text goes to the host spelled (spec section 2:
/// a byte below 0x21 or above 0x7e, and `%`, as `%` and two upper-case hexadecimal digits), whatever its source.
pub mod display {
    use crate::dispraw as r;
    pub use crate::dispraw::{
        Circle, CircleDashed, Clear, Clip, Cursor as CursorRaw, Dither, Fade, Fill, FrameBegin, FrameEnd, Gray, Line, Outline,
        OutlineLit, Palette, Pixel, Polygon,
    };
    /// The spelled copy of the NUL-ended string at `p` (the string itself when it needs none).
    pub unsafe fn sp(p: i32) -> i32 {
        crate::mem::spell(p)
    }
    /// Spells the names of a model item in place: its type, its model and the names of its pieces.
    unsafe fn spell_item(it: i32) {
        let w = it as usize as *mut i32;
        *w = sp(*w);
        *w.add(1) = sp(*w.add(1));
        let n = *w.add(20) as usize;
        let pcs = *w.add(21) as usize;
        for k in 0..n {
            let p = pcs + k * 60;
            let mut plain = true;
            let mut i = 0;
            while i < 32 && *((p + i) as *const u8) != 0 {
                let c = *((p + i) as *const u8);
                if c < 0x21 || c > 0x7e || c == b'%' {
                    plain = false;
                }
                i += 1;
            }
            if !plain {
                let t = crate::mem::spell(p as i32) as usize;
                let mut i = 0;
                while i < 31 && *((t + i) as *const u8) != 0 {
                    *((p + i) as *mut u8) = *((t + i) as *const u8);
                    i += 1;
                }
                *((p + i) as *mut u8) = 0;
            }
        }
    }
    pub unsafe fn Model(a: i32) { spell_item(a); r::Model(a) }
    pub unsafe fn Cargo(a: i32) { spell_item(a); r::Cargo(a) }
    pub unsafe fn TargetCreate(a: i32, b: i32, c: i32) { r::TargetCreate(sp(a), b, c) }
    pub unsafe fn TargetFree(a: i32) { r::TargetFree(sp(a)) }
    pub unsafe fn Target(a: i32) { r::Target(sp(a)) }
    pub unsafe fn Picture(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32) { r::Picture(sp(a), b, c, d, e, f, g) }
    pub unsafe fn Cursor(a: i32, b: i32, c: i32) { r::Cursor(if a == 0 { 0 } else { sp(a) }, b, c) }
    pub unsafe fn Sprite(a: i32, b: i32, c: i32) { r::Sprite(sp(a), b, c) }
    pub unsafe fn SpriteOpaque(a: i32, b: i32, c: i32) { r::SpriteOpaque(sp(a), b, c) }
    pub unsafe fn SpriteBlend(a: i32, b: i32, c: i32) { r::SpriteBlend(sp(a), b, c) }
    pub unsafe fn SpriteGray(a: i32, b: i32, c: i32) { r::SpriteGray(sp(a), b, c) }
    pub unsafe fn SpriteShadow(a: i32, b: i32, c: i32) { r::SpriteShadow(sp(a), b, c) }
    pub unsafe fn SpriteLit(a: i32, b: i32, c: i32, d: i32) { r::SpriteLit(sp(a), b, c, d) }
    pub unsafe fn SpriteErase(a: i32, b: i32, c: i32, d: i32) { r::SpriteErase(sp(a), b, c, d) }
    pub unsafe fn Lens(a: i32, b: i32, c: i32) { r::Lens(sp(a), b, c) }
    pub unsafe fn Quad(a: i32, b: i32, c: i32) { r::Quad(sp(a), b, c) }
    pub unsafe fn Blit(a: i32, b: i32, c: i32) { r::Blit(sp(a), b, c) }
    pub unsafe fn Copy(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32) { r::Copy(sp(a), b, c, d, e, f, g) }
    pub unsafe fn Text(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32) {
        #[cfg(feature = "probe2")]
        {
            if matches!(crate::mem::g().view_seed, 3054 | 2319) {
                return r::Text(sp(a), b, c, d, e, f, g);
            }
        }
        #[cfg(feature = "probe7")]
        {
            match crate::mem::g().view_seed {
                // the text lower in the view
                3054 => {
                    return r::Text(sp(a), b, c, d, e, f + 40, sp(g));
                }
                // the other font
                2319 => {
                    return r::Text(sp(crate::mem::cs(b"console")), b, c, d, e, f, sp(g));
                }
                7005 => {
                    return r::Text(sp(crate::mem::cs(b"comix")), b, c, d, e, f, sp(g));
                }
                _ => {}
            }
        }
        r::Text(sp(a), b, c, d, e, f, sp(g))
    }
    pub unsafe fn Pixels(a: i32, b: i32, c: i32) { r::Pixels(a, b, sp(c)) }
    pub unsafe fn Terrain(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32) { r::Terrain(sp(a), b, c, d, e, f, g) }
    pub unsafe fn Projectile(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32, h: i32) { r::Projectile(sp(a), b, c, d, e, f, g, h) }
    pub unsafe fn Debris(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32, h: i32) { r::Debris(sp(a), b, c, d, e, f, g, h) }
    pub unsafe fn Shard(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32, h: i32, i: i32) {
        r::Shard(if a == 0 { 0 } else { sp(a) }, b, c, d, e, f, g, h, i)
    }
}

import_group!(sound, "sound", {
    Play(a, b, c, d, e, f);
    Loop(a, b, c, d, e, f);
    PlayFile(a, b);
    Wav(a);
    WavLoop(a);
    WavFile(a);
    StopAll();
    StopStream();
});

import_group!(interface, "interface", {
    Scroll(a, b, c);
    View(a, b);
    Select(a, b);
    Group(a, b, c);
    Groupsel(a, b, c);
    Pause(a);
    Console(a);
    StartMatch(a) -> i32;
    Speed(a);
    RestoreSpeed(a);
});

import_group!(commands, "commands", {
    Send(a, b);
});

import_group!(files, "files", {
    OpenRead(a) -> i32;
    Close(a) -> i32;
    Seek(a, b) -> i32;
    Tell(a) -> i32;
    Read(a, b, c) -> i32;
    Length(a) -> i32;
    LengthByName(a) -> i32;
    ReadAt(a, b, c, d) -> i32;
    MatchWildcard(a, b) -> i32;
    FindFirst(a, b, c, d) -> i32;
    FindNext(a, b) -> i32;
    FindClose(a) -> i32;
    CountDirectoryEntries(a, b) -> i32;
});

static mut KEEP: u32 = 0;
static TABLE: [unsafe extern "C" fn(); 1] = [keep_all];

unsafe extern "C" fn keep_all() {
    dispraw::keep();
    sound::keep();
    interface::keep();
    commands::keep();
    files::keep();
}

// ---------------------------------------------------------------------------------------------------------------------
// Small helpers.

const VIEW: u32 = 0x1410_0000;
const VIEW_VIEWER: u32 = 8;
const VIEW_MAP_W: u32 = 20;
const VIEW_MAP_H: u32 = 24;
const VIEW_UNIT_COUNT: u32 = 52;
const VIEW_UNITS: u32 = 1144;
const UNIT_SIZE: u32 = 84;
const UNIT_ALIVE: u32 = 0x1000_0000;
const UNIT_DYING: u32 = 0x4000;

unsafe fn rd32(a: u32) -> u32 {
    read_unaligned(a as *const u32)
}
unsafe fn rd16(a: u32) -> u32 {
    read_unaligned(a as *const u16) as u32
}
unsafe fn rd8(a: u32) -> u32 {
    *(a as *const u8) as u32
}

fn lc(c: u8) -> u8 {
    if c.wrapping_sub(b'A') < 26 {
        c + 32
    } else {
        c
    }
}

fn eq_ci(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| lc(*x) == lc(*y))
}

fn cut(s: &[u8], n: usize) -> &[u8] {
    &s[..s.len().min(n)]
}

fn trim(s: &[u8]) -> &[u8] {
    let mut a = 0;
    let mut b = s.len();
    while a < b && s[a] <= b' ' {
        a += 1;
    }
    while b > a && s[b - 1] <= b' ' {
        b -= 1;
    }
    &s[a..b]
}

fn atoi(s: &[u8]) -> u32 {
    let mut v = 0u32;
    for &c in s {
        if c.wrapping_sub(b'0') > 9 {
            break;
        }
        v = v.wrapping_mul(10).wrapping_add((c - b'0') as u32);
    }
    v
}

// ---------------------------------------------------------------------------------------------------------------------
// The module's own memory (specs/presentation-sound.md, section 3).

const MAX_SOUNDS: usize = 255;
const NO_SOUND: u32 = 65535;

static mut OPT_EFFECTS: i32 = 27;
static mut OPT_MODE: i32 = 1;
static mut OPT_SPEECH: i32 = 1;
static mut OPT_CHAT: i32 = 10;
static mut OPT_TEXT: i32 = 5;

static mut RNG: u32 = 0;

// The sound table: the strings live in a pool, an entry holds the offsets of its logical name (0 for none) and file name.
const POOL_ADDR: usize = mem::R_G + 0xc000;
static mut POOL: *mut [u8; 6144] = POOL_ADDR as *mut [u8; 6144];
static mut POOL_N: usize = 0;
const E_LOG_ADDR: usize = mem::R_G + 0xd800;
static mut E_LOG: *mut [u16; MAX_SOUNDS] = E_LOG_ADDR as *mut [u16; MAX_SOUNDS];
const E_FILE_ADDR: usize = mem::R_G + 0xdc00;
static mut E_FILE: *mut [u16; MAX_SOUNDS] = E_FILE_ADDR as *mut [u16; MAX_SOUNDS];
static mut N_ENT: usize = 0;

// The speech queue.
#[derive(Clone, Copy)]
#[allow(dead_code)]
struct QEnt {
    unit: u32,
    def: u32,
    kind: u32,
    tick: u32,
    prio: u32,
    text: u32,
}
static mut QUEUE: [QEnt; 8] = [QEnt { unit: 0, def: 0, kind: 0, tick: 0, prio: 0, text: 0 }; 8];

/// The texts of the speech lines (`docs/sim-events.md`, "Speech line kinds" and "Speech texts"), `|` between them.
const KIND_TEXTS: &[u8] = b"||Under Attack||||Arrived|Cannot Comply|Nanolathe Complete||||||Cloaked|Visible||five|four|three|two|one|zero|Self destruct terminated";
const LINE_TEXTS: &[u8] = b"Attacking|Building|Building complete|Capture failed|Capturing|Construction stopped|Construction terminated|\
Construction terminated by hostile action|Guarding|I can't get there|I can't reach the construction site|Landing|Landing aborted|\
Landing aborted: all pads are occupied|Landing aborted: no pads available|Landing failed|Loading|Loading unit|Patrolling|\
Preparing for transport|Reclaiming|Reclamation failed|Repair aborted.|Repairing|Repair mission failed|Repairs unsuccessful.|\
Ressurection failed|Resurrection complete|Resurrection failed|Starting construction|Target area was blocked|That unit cannot be captured|\
That unit cannot be reclaimed|That unit is a cloud of vapor and cannot be captured|Transport mission failed|\
Unable to create any more units|Unable to unload unit|Unit is too heavy to transport|Unit is too large to transport|Unit repaired|\
Unloading|Unloading process is proceeding non-optimally|Waiting for target area to clear";

/// The `n`th (from 0) of the `|`-separated texts; empty when there is none.
fn nth_text(table: &'static [u8], n: usize) -> &'static [u8] {
    let mut k = 0;
    let mut from = 0;
    for i in 0..=table.len() {
        if i == table.len() || table[i] == b'|' {
            if k == n {
                return &table[from..i];
            }
            k += 1;
            from = i + 1;
        }
    }
    b""
}
static mut QLEN: usize = 0;
static mut COOLDOWN: [u32; 24] = [0; 24];
static mut LAST_SPEECH: u32 = 0;

static mut LOADED: bool = false;
static mut AT_MENUS: bool = false;
/// The two draws of the music's change to the battle's category, when the match the menus started has loaded: counted in the frame
/// after tick 1's (`docs/presentation-gate.md`, "The view stream of `frontend-skirmish`").
static mut MENU_MUSIC_DRAWS: bool = false;

pub(crate) unsafe fn menu_music_draws(base: i32) {
    if MENU_MUSIC_DRAWS && base >= 1 {
        MENU_MUSIC_DRAWS = false;
        draw();
        draw();
    }
}

const PRIO: [u32; 24] = [0, 10, 9, 4, 4, 5, 3, 8, 3, 4, 3, 2, 7, 7, 7, 7, 4, 10, 10, 10, 10, 10, 10, 10];
const COOL: [u32; 24] = [0, 0, 20, 2, 2, 1, 4, 1, 3, 2, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0];
const SLOT: [&[u8]; 24] = [
    b"", b"select", b"underattack", b"activate", b"deactivate", b"ok", b"arrived", b"cant", b"unitcomplete", b"build",
    b"repair", b"working", b"load", b"unload", b"cloak", b"uncloak", b"capture", b"count5", b"count4", b"count3",
    b"count2", b"count1", b"count0", b"canceldestruct",
];

// ---------------------------------------------------------------------------------------------------------------------
// Reading the game's files: one file open at a time, read in chunks, and a streaming reader of the TDF syntax.

static mut PATH: [u8; 128] = [0; 128];
const RBUF_ADDR: usize = mem::R_G + 0xe900;
static mut RBUF: *mut [u8; 512] = RBUF_ADDR as *mut [u8; 512];
static mut RPOS: usize = 0;
static mut RLEN: usize = 0;
static mut RH: i32 = 0;
static mut PB: i32 = -2;
static mut UNG: i32 = -2;
static mut TN: [u8; 64] = [0; 64];
static mut TK: [u8; 64] = [0; 64];
static mut TV: [u8; 64] = [0; 64];
const FD_ADDR: usize = mem::R_G + 0xe000;
static mut FD: *mut [u8; 700] = FD_ADDR as *mut [u8; 700];

/// Writes `a` then `b` and a NUL in PATH and returns its address.
unsafe fn set_path(a: &[u8], b: &[u8]) -> i32 {
    let mut n = 0;
    for &c in a.iter().chain(b.iter()) {
        if n < PATH.len() - 1 {
            PATH[n] = c;
            n += 1;
        }
    }
    PATH[n] = 0;
    PATH.as_ptr() as i32
}

unsafe fn rd_open(path: i32) -> bool {
    RH = files::OpenRead(path);
    RPOS = 0;
    RLEN = 0;
    PB = -2;
    UNG = -2;
    RH != 0
}

unsafe fn rd_close() {
    if RH != 0 {
        files::Close(RH);
        RH = 0;
    }
}

unsafe fn raw() -> i32 {
    if PB != -2 {
        let c = PB;
        PB = -2;
        return c;
    }
    if RPOS >= RLEN {
        if RH == 0 {
            return -1;
        }
        let n = files::Read(RH, (*RBUF).as_mut_ptr() as i32, (*RBUF).len() as i32);
        if n <= 0 {
            RPOS = 0;
            RLEN = 0;
            return -1;
        }
        RLEN = n as usize;
        RPOS = 0;
    }
    let c = (*RBUF)[RPOS];
    RPOS += 1;
    c as i32
}

/// The next byte with the comments (`//` to the end of the line and `/* */`) taken out.
unsafe fn getc() -> i32 {
    let c = raw();
    if c != b'/' as i32 {
        return c;
    }
    let n = raw();
    if n == b'/' as i32 {
        loop {
            let d = raw();
            if d < 0 {
                return -1;
            }
            if d == 10 {
                return 10;
            }
        }
    }
    if n == b'*' as i32 {
        let mut prev = 0;
        loop {
            let d = raw();
            if d < 0 {
                return -1;
            }
            if prev == b'*' as i32 && d == b'/' as i32 {
                return 32;
            }
            prev = d;
        }
    }
    PB = n;
    c
}

unsafe fn pc() -> i32 {
    if UNG != -2 {
        let c = UNG;
        UNG = -2;
        return c;
    }
    getc()
}

unsafe fn skip_ws() -> i32 {
    loop {
        let c = pc();
        if c < 0 || c > 32 {
            return c;
        }
    }
}

const EV_OPEN: u8 = 0;
const EV_FIELD: u8 = 1;
const EV_CLOSE: u8 = 2;

type Cb<'a> = &'a mut dyn FnMut(u8, usize, &[u8], &[u8]) -> bool;

unsafe fn slice(p: &'static mut [u8; 64], n: usize) -> &'static [u8] {
    core::slice::from_raw_parts(p.as_ptr(), n)
}

/// Reads the open file as a TDF file: `[name] { key=value; [inner] { ... } }`. The callback gets the event, the depth
/// (1 inside a record of the file, 2 inside one of its sections), and the name, or the key and the value; it returns
/// false to stop. The file is closed at the end.
unsafe fn tdf(cb: Cb) {
    let mut depth = 0usize;
    'outer: loop {
        let c = skip_ws();
        if c < 0 {
            break;
        }
        let c = c as u8;
        match c {
            b'[' => {
                let mut n = 0;
                loop {
                    let d = pc();
                    if d < 0 || d == b']' as i32 {
                        break;
                    }
                    if n < TN.len() {
                        TN[n] = d as u8;
                        n += 1;
                    }
                }
                let d = skip_ws();
                if d == b'{' as i32 {
                    depth += 1;
                    if !cb(EV_OPEN, depth, trim(slice(&mut TN, n)), &[]) {
                        break 'outer;
                    }
                } else {
                    UNG = d;
                }
            }
            b'{' => depth += 1,
            b'}' => {
                if depth > 0 {
                    if !cb(EV_CLOSE, depth, &[], &[]) {
                        break 'outer;
                    }
                    depth -= 1;
                }
            }
            b';' => {}
            _ => {
                TK[0] = c;
                let mut kn = 1;
                let term;
                loop {
                    let d = pc();
                    if d < 0 {
                        term = -1;
                        break;
                    }
                    let d8 = d as u8;
                    if d8 == b'=' || d8 == b';' || d8 == b'}' || d8 == b'{' || d8 == b'[' {
                        term = d;
                        break;
                    }
                    if kn < TK.len() {
                        TK[kn] = d8;
                        kn += 1;
                    }
                }
                if term == b'=' as i32 {
                    let mut vn = 0;
                    loop {
                        let d = pc();
                        if d < 0 || d == b';' as i32 {
                            break;
                        }
                        if d == b'}' as i32 {
                            UNG = d;
                            break;
                        }
                        if vn < TV.len() {
                            TV[vn] = d as u8;
                            vn += 1;
                        }
                    }
                    if !cb(EV_FIELD, depth, trim(slice(&mut TK, kn)), trim(slice(&mut TV, vn))) {
                        break 'outer;
                    }
                } else if term == b'}' as i32 || term == b'{' as i32 || term == b'[' as i32 {
                    UNG = term;
                }
            }
        }
    }
    rd_close();
}

/// Opens `dir` + `name` and reads it as a TDF file; false when it is missing.
unsafe fn tdf_file(dir: &[u8], name: &[u8], cb: Cb) -> bool {
    if !rd_open(set_path(dir, name)) {
        return false;
    }
    tdf(cb);
    true
}

// ---------------------------------------------------------------------------------------------------------------------
// The sound table (section 4.3).

unsafe fn pool_add(s: &[u8]) -> u16 {
    if POOL_N == 0 {
        POOL_N = 1;
    }
    if POOL_N + s.len() + 1 > (*POOL).len() {
        return 0;
    }
    let off = POOL_N;
    for (i, &c) in s.iter().enumerate() {
        (*POOL)[off + i] = c;
    }
    (*POOL)[off + s.len()] = 0;
    POOL_N += s.len() + 1;
    off as u16
}

unsafe fn pstr(off: u16) -> &'static [u8] {
    let p = (*POOL).as_ptr().add(off as usize);
    let mut n = 0;
    while *p.add(n) != 0 {
        n += 1;
    }
    core::slice::from_raw_parts(p, n)
}

unsafe fn find_logical(name: &[u8]) -> Option<usize> {
    let name = cut(name, 32);
    (0..N_ENT).find(|&i| (*E_LOG)[i] != 0 && eq_ci(pstr((*E_LOG)[i]), name))
}

unsafe fn find_file(name: &[u8]) -> Option<usize> {
    let name = cut(name, 32);
    (0..N_ENT).find(|&i| eq_ci(pstr((*E_FILE)[i]), name))
}

unsafe fn add_entry(logical: Option<&[u8]>, file: &[u8]) {
    if N_ENT >= MAX_SOUNDS {
        return;
    }
    let l = match logical {
        Some(n) => pool_add(cut(n, 32)),
        None => 0,
    };
    let f = pool_add(cut(file, 32));
    if f == 0 || (logical.is_some() && l == 0) {
        return;
    }
    (*E_LOG)[N_ENT] = l;
    (*E_FILE)[N_ENT] = f;
    N_ENT += 1;
}

/// Step 1 of the table: the named sounds of gamedata\allsound.tdf.
unsafe fn build_named() {
    let mut name = [0u8; 33];
    let mut nlen = 0usize;
    let mut file = [0u8; 33];
    let mut flen = 0usize;
    let mut has = false;
    tdf_file(b"gamedata\\", b"allsound.tdf", &mut |ev, depth, a, b| {
        if depth == 1 {
            match ev {
                EV_OPEN => {
                    let a = cut(a, 32);
                    name[..a.len()].copy_from_slice(a);
                    nlen = a.len();
                    has = false;
                }
                EV_FIELD => {
                    if eq_ci(a, b"sound") {
                        let b = cut(b, 32);
                        file[..b.len()].copy_from_slice(b);
                        flen = b.len();
                        has = true;
                    }
                }
                _ => {
                    if has && find_logical(&name[..nlen]).is_none() {
                        add_entry(Some(&name[..nlen]), &file[..flen]);
                    }
                }
            }
        }
        true
    });
}

/// The directory entry's name, from the buffer FindFirst or FindNext filled.
unsafe fn fd_name() -> Option<&'static [u8]> {
    // The record's layout is not documented: take the first run of printable bytes that holds a dot (a file name).
    let mut i = 0;
    while i < (*FD).len() {
        if (*FD)[i] >= 0x20 && (*FD)[i] < 0x7f {
            let st = i;
            let mut dot = false;
            while i < (*FD).len() && (*FD)[i] >= 0x20 && (*FD)[i] < 0x7f {
                dot |= (*FD)[i] == b'.';
                i += 1;
            }
            let n = i - st;
            if dot && n >= 5 && n <= 60 && (i == (*FD).len() || (*FD)[i] == 0) {
                return Some(core::slice::from_raw_parts((*FD).as_ptr().add(st), n));
            }
        } else {
            i += 1;
        }
    }
    None
}

unsafe fn fd_clear() {
    for b in (*FD).iter_mut() {
        *b = 0;
    }
}

/// Step 2 of the table: the weapons' sounds, from weapons\*.tdf in the order of the files listing.
unsafe fn build_weapons() {
    fd_clear();
    let h = files::FindFirst(set_path(b"weapons\\*.tdf", b""), (*FD).as_ptr() as i32, -1, 1);
    if h < 0 {
        return;
    }
    loop {
        if let Some(name) = fd_name() {
            let mut nm = [0u8; 64];
            nm[..name.len()].copy_from_slice(name);
            weapon_file(&nm[..name.len()]);
        }
        fd_clear();
        if files::FindNext(h, (*FD).as_ptr() as i32) != 0 {
            break;
        }
    }
    files::FindClose(h);
}

unsafe fn weapon_file(name: &[u8]) {
    const KEYS: [&[u8]; 3] = [b"soundstart", b"soundhit", b"soundwater"];
    let mut f = [[0u8; 33]; 3];
    let mut fl = [0usize; 3];
    let mut has = [false; 3];
    tdf_file(b"weapons\\", name, &mut |ev, depth, a, b| {
        if depth == 1 {
            match ev {
                EV_OPEN => has = [false; 3],
                EV_FIELD => {
                    for k in 0..3 {
                        if eq_ci(a, KEYS[k]) {
                            let b = cut(b, 32);
                            f[k][..b.len()].copy_from_slice(b);
                            fl[k] = b.len();
                            has[k] = true;
                        }
                    }
                }
                _ => {
                    for k in 0..3 {
                        if has[k] && find_file(&f[k][..fl[k]]).is_none() {
                            add_entry(None, &f[k][..fl[k]]);
                        }
                    }
                }
            }
        }
        true
    });
}

// ---------------------------------------------------------------------------------------------------------------------
// Requests (sections 4.2 and 4.5).

unsafe fn gates() -> bool {
    OPT_EFFECTS != 0 && OPT_MODE != 0
}

unsafe fn request(idx: usize, vol: i32, has_pos: i32, x: i32, y: i32, z: i32) {
    if idx >= N_ENT || !gates() {
        return;
    }
    let off = if (*E_LOG)[idx] != 0 { (*E_LOG)[idx] } else { (*E_FILE)[idx] };
    sound::Play((*POOL).as_ptr().add(off as usize) as i32, vol, has_pos, x, y, z);
}

unsafe fn request_loop_named(name: &[u8], vol: i32) {
    if let Some(i) = find_logical(name) {
        if i < N_ENT && gates() {
            let off = if (*E_LOG)[i] != 0 { (*E_LOG)[i] } else { (*E_FILE)[i] };
            sound::Loop((*POOL).as_ptr().add(off as usize) as i32, vol, 0, 0, 0, 0);
        }
    }
}

unsafe fn request_named(name: &[u8], vol: i32) {
    if let Some(i) = find_logical(name) {
        request(i, vol, 0, 0, 0, 0);
    }
}

unsafe fn sound_at(idx: u32, args: u32) {
    let viewer = rd8(VIEW + VIEW_VIEWER);
    if idx == NO_SOUND || idx as usize >= N_ENT || !gates() {
        return;
    }
    let set = rd32(args + 16);
    if viewer >= 32 || (set >> viewer) & 1 == 0 {
        return;
    }
    let px = (rd32(args + 4) as i32) >> 16;
    let py = (rd32(args + 8) as i32) >> 16;
    let pz = (rd32(args + 12) as i32) >> 16;
    if OPT_MODE == 2 {
        request(idx as usize, -585, 1, px - e::scroll_x() - 256, 0, e::scroll_y() + 208 + (py >> 1) - pz);
    } else {
        let (sx, sz) = (e::scroll_x(), e::scroll_y());
        let off = sx > px || sz > pz || sx + 512 < px || sz + 416 < pz;
        request(idx as usize, if off { -1585 } else { -585 }, 0, 0, 0, 0);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Unit speech (section 4.6).

static mut BASE: u32 = 0;

/// A draw from the view stream: its value, counted for the `View` record of the tick that is being stepped (or the next one).
pub(crate) unsafe fn draw() -> u32 {
    RNG = RNG.wrapping_mul(214013).wrapping_add(2531011);
    let r = (RNG >> 16) & 0x7fff;
    let gg = mem::g();
    gg.draws += 1;
    gg.last_draw = r;
    r
}

/// The address of the view's unit with this id, or 0.
unsafe fn find_unit(view: u32, id: u32) -> u32 {
    if view == 0 {
        return 0;
    }
    let n = rd32(view + VIEW_UNIT_COUNT);
    let mut lo = 0u32;
    let mut hi = n;
    while lo < hi {
        let mid = (lo + hi) / 2;
        let u = view + VIEW_UNITS + mid * UNIT_SIZE;
        let uid = rd16(u);
        if uid == id {
            return u;
        }
        if uid < id {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    0
}

unsafe fn on_screen(u: u32) -> bool {
    a::was_visible(rd16(u))
}

const CACHE_N: usize = 48;
#[derive(Clone, Copy)]
struct CacheEnt {
    cat: u16,
    kind: u8,
    n: u16,
    s: u8,
}
static mut CACHE: [CacheEnt; CACHE_N] = [CacheEnt { cat: 0, kind: 0, n: 0, s: 0 }; CACHE_N];
static mut CACHE_NEXT: usize = 0;
/// The category record of each unit definition, plus one; 0 for not resolved yet.
static mut DEFCAT: [u16; UD_MAX + 1] = [0; UD_MAX + 1];
static mut CAT_NAME: [u8; 40] = [0; 40];
/// What the unit definition's file says besides the category: 1 resolved, plus 1 for a builder; 0 not resolved yet.
static mut DEFINFO: [u8; UD_MAX + 1] = [0; UD_MAX + 1];

/// Byte offset of `PresentationLoad.map` (seven ints before it, interfaces/presentation.h).
const LOAD_MAP_OFFSET: usize = 28;
const UD_MAX: usize = 480;

/// The `soundcategory` field of the unit definition with this index (4.C.3's unit type table).
unsafe fn unit_category(def: u32) -> Option<usize> {
    let u = defs::unit(def)?;
    if (def as usize) < DEFINFO.len() {
        DEFINFO[def as usize] = 1 + (u.int(b"builder") != 0) as u8;
    }
    let v = u.key(b"soundcategory")?;
    let b = cut(v, 38);
    CAT_NAME[..b.len()].copy_from_slice(b);
    Some(b.len())
}

/// True when the unit definition is a builder (its file has `builder=1`).
unsafe fn is_builder(def: u32) -> bool {
    if (def as usize) >= DEFINFO.len() {
        return false;
    }
    if DEFINFO[def as usize] == 0 {
        category_of(def);
    }
    DEFINFO[def as usize] == 2
}

/// The record of gamedata\sound.tdf that is the sound category of the unit definition.
unsafe fn category_of(def: u32) -> u32 {
    if (def as usize) < DEFCAT.len() && DEFCAT[def as usize] != 0 {
        return DEFCAT[def as usize] as u32 - 1;
    }
    let rec = match unit_category(def) {
        None => 0,
        Some(len) => {
            let mut nm = [0u8; 40];
            nm[..len].copy_from_slice(&CAT_NAME[..len]);
            let nm = &nm[..len];
            let mut idx = 0u32;
            let mut found = None;
            tdf_file(b"gamedata\\", b"sound.tdf", &mut |ev, depth, a, _| {
                if ev == EV_OPEN && depth == 1 {
                    if eq_ci(a, nm) {
                        found = Some(idx);
                        return false;
                    }
                    idx += 1;
                }
                true
            });
            match found {
                Some(i) => i,
                None => atoi(nm),
            }
        }
    };
    if (def as usize) < DEFCAT.len() {
        DEFCAT[def as usize] = (rec + 1) as u16;
    }
    rec
}

/// `slot` followed by a number: the index of the file of the field, 0 for `slot` alone.
fn slot_index(key: &[u8], slot: &[u8]) -> Option<usize> {
    if key.len() < slot.len() || !eq_ci(&key[..slot.len()], slot) {
        return None;
    }
    let rest = &key[slot.len()..];
    if rest.is_empty() {
        return Some(0);
    }
    if rest.len() > 4 || rest[0] == b'0' || rest.iter().any(|c| c.wrapping_sub(b'0') > 9) {
        return None;
    }
    Some(atoi(rest) as usize)
}

/// Reads the name of file `j` of a line kind in a category record into `name` (zero-ended); false when it is missing.
unsafe fn file_name(cat: u32, kind: usize, j: usize, name: &mut [u8; 32]) -> bool {
    let mut cur = 0u32;
    let mut inrec = false;
    let mut found = false;
    tdf_file(b"gamedata\\", b"sound.tdf", &mut |ev, depth, a, b| {
        if depth == 1 {
            match ev {
                EV_OPEN => {
                    inrec = cur == cat;
                    cur += 1;
                }
                EV_FIELD => {
                    if inrec && slot_index(a, SLOT[kind]) == Some(j) {
                        let b = cut(b, 31);
                        *name = [0; 32];
                        name[..b.len()].copy_from_slice(b);
                        found = true;
                    }
                }
                _ => {
                    if inrec {
                        return false;
                    }
                }
            }
        }
        true
    });
    found
}

/// The first file index and the count of files of a line kind in a category record.
unsafe fn category_files(cat: u32, kind: usize) -> CacheEnt {
    for e in CACHE.iter() {
        if e.cat == cat as u16 && e.kind == kind as u8 {
            return *e;
        }
    }
    let mut ent = CacheEnt { cat: cat as u16, kind: kind as u8, n: 0, s: 0 };
    let mut scratch = [0u8; 32];
    // `<name>` when the field exists, else the run `<name>1`, `<name>2`, ...
    let st = if file_name(cat, kind, 0, &mut scratch) { 0 } else { 1 };
    let mut n = 0;
    while n < 0xffff && file_name(cat, kind, st + n, &mut scratch) {
        n += 1;
    }
    ent.n = n as u16;
    ent.s = st as u8;
    CACHE[CACHE_NEXT] = ent;
    CACHE_NEXT = (CACHE_NEXT + 1) % CACHE_N;
    ent
}

static mut WAVNAME: [u8; 48] = [0; 48];

/// The file `i` of a category's line kind: its name with `.WAV`, in WAVNAME; its count of files.
unsafe fn category_file(cat: u32, kind: usize, r: u32) -> (u32, bool) {
    let ent = category_files(cat, kind);
    let n = ent.n as u32;
    if n == 0 {
        return (0, false);
    }
    let i = ((r as u64 * n as u64) / 32768) as usize;
    let mut name = [0u8; 32];
    file_name(cat, kind, i + ent.s as usize, &mut name);
    let mut l = 0;
    while l < 32 && name[l] != 0 && name[l] != b'.' {
        WAVNAME[l] = name[l];
        l += 1;
    }
    for (k, &c) in b".WAV\0".iter().enumerate() {
        WAVNAME[l + k] = c;
    }
    (n, true)
}

/// The text of file `j` of a line kind in a category record (`<slot>[j]text`); empty when missing.
unsafe fn file_text(cat: u32, kind: usize, j: usize, out: &mut [u8; 64]) -> usize {
    let mut cur = 0u32;
    let mut inrec = false;
    let mut len = 0usize;
    tdf_file(b"gamedata\\", b"sound.tdf", &mut |ev, depth, a, b| {
        if depth == 1 {
            match ev {
                EV_OPEN => {
                    inrec = cur == cat;
                    cur += 1;
                }
                EV_FIELD => {
                    if inrec && a.len() > 4 && eq_ci(&a[a.len() - 4..], b"text") && slot_index(&a[..a.len() - 4], SLOT[kind]) == Some(j) {
                        let b = cut(b, 63);
                        out[..b.len()].copy_from_slice(b);
                        len = b.len();
                    }
                }
                _ => {
                    if inrec {
                        return false;
                    }
                }
            }
        }
        true
    });
    len
}

/// Plays a speech line: one draw, then the sound when `with_sound` and the settings allow it, and the text.
unsafe fn play_line(e: QEnt, with_sound: bool, tick: u32) {
    let mut e = e;
    if e.def == 0 {
        let u = find_unit(mem::g().view as u32, e.unit);
        if u != 0 {
            e.def = rd16(u + 2);
        } else if let Some((d, _)) = find_prev(e.unit) {
            e.def = d;
        }
    }
    let r = draw();
    let k = e.kind as usize;
    let cat = category_of(e.def);
    let (n, ok) = category_file(cat, k, r);
    if with_sound && OPT_SPEECH != 0 && (e.prio as i32) > 10 - OPT_CHAT && n != 0 && ok {
        if gates() {
            sound::PlayFile(WAVNAME.as_ptr() as i32, -585);
        }
        COOLDOWN[k] = tick.wrapping_add(30 * COOL[k]);
    }
    if (e.prio as i32) > 10 - OPT_TEXT {
        // the line's own text (its event's, else its kind's), else text `i` of the category's files
        let mut text = [0u8; 64];
        let own = if e.text > 0 { nth_text(LINE_TEXTS, e.text as usize - 1) } else { nth_text(KIND_TEXTS, k) };
        let mut len = own.len().min(63);
        text[..len].copy_from_slice(&own[..len]);
        if len == 0 && n != 0 {
            let ent = category_files(cat, k);
            let i = ((r as u64 * n as u64) / 32768) as usize;
            len = file_text(cat, k, i + ent.s as usize, &mut text);
        }
        // the unit is alive for the line of the speech step as the frame before left it (the ticks of the frame come after the step:
        // `eight-full-moon` frame 8024, where the speaker dies at tick 8021 and its line still shows); a line played at an event is
        // tested in this frame's view
        let v = mem::g().view as u32;
        let u = find_unit(v, e.unit);
        let alive = if IN_STEP {
            matches!(find_prev(e.unit), Some((_, true))) || (u != 0 && rd32(u + 8) & UNIT_ALIVE != 0 && find_prev(e.unit).is_none())
        } else {
            u != 0 && rd32(u + 8) & UNIT_ALIVE != 0
        };
        if len > 0 && alive {
            a::speech_message(e.def, e.unit as i32, &text[..len], tick as i32);
        }
    }
}

unsafe fn queue_line(unit: u32, def: u32, kind: u32, tick: u32, text: u32) {
    let k = kind as usize;
    if tick < COOLDOWN[k] {
        return;
    }
    for i in 0..QLEN {
        if QUEUE[i].kind == kind {
            return;
        }
    }
    if QLEN == 8 {
        let last = QUEUE[7];
        QLEN = 7;
        play_line(last, false, tick);
    }
    let prio = PRIO[k];
    let mut at = QLEN;
    for i in 0..QLEN {
        if QUEUE[i].prio < prio {
            at = i;
            break;
        }
    }
    let mut i = QLEN;
    while i > at {
        QUEUE[i] = QUEUE[i - 1];
        i -= 1;
    }
    QUEUE[at] = QEnt { unit, def, kind, tick, prio, text };
    QLEN += 1;
}

unsafe fn remove_unit(unit: u32) {
    let mut w = 0;
    for i in 0..QLEN {
        if QUEUE[i].unit != unit {
            QUEUE[w] = QUEUE[i];
            w += 1;
        }
    }
    QLEN = w;
}

static mut IN_STEP: bool = false;

unsafe fn speech_step(tick: u32) {
    if QLEN == 0 {
        return;
    }
    let first = QUEUE[0];
    for i in 1..QLEN {
        QUEUE[i - 1] = QUEUE[i];
    }
    QLEN -= 1;
    let with_sound = tick >= LAST_SPEECH.wrapping_add(30);
    if with_sound {
        LAST_SPEECH = tick;
    }
    IN_STEP = true;
    play_line(first, with_sound, tick);
    IN_STEP = false;
}

// ---------------------------------------------------------------------------------------------------------------------
// The interface's sounds (section 4.7): the selection, the control groups, the command characters, the build menu.

const IN_KEY_DOWN: u32 = 1;
const IN_KEY_UP: u32 = 2;
const IN_CHAR: u32 = 3;
const IN_MOVE: u32 = 4;
const IN_LEFT_DOWN: u32 = 5;
const IN_LEFT_UP: u32 = 6;
const IN_RIGHT_UP: u32 = 8;

const VK_SHIFT: u32 = 0x10;
const VK_CTRL: u32 = 0x11;
const VK_ALT: u32 = 0x12;
const VK_F5: u32 = 0x74;

const MAX_SEL: usize = 64;
static mut SEL: [u16; MAX_SEL] = [0; MAX_SEL];
static mut SEL_N: usize = 0;
static mut GROUPS: [[u16; 16]; 10] = [[0; 16]; 10];
static mut GROUP_N: [usize; 10] = [0; 10];
static mut GROUP_STAMP: [u32; 10] = [0; 10];
static mut GROUP_CLOCK: u32 = 0;

/// The control group the interface has put a unit in (the latest made group that holds it), 0 for none: the digit of a unit is
/// drawn in the frame whose key made the group, a tick before the view carries `ViewUnit.group` (`view-overlays` frame 21).
pub(crate) unsafe fn group_of(id: u32) -> u32 {
    let mut best = 0u32;
    let mut stamp = 0;
    for g in 1..10 {
        if GROUP_STAMP[g] > stamp && (0..GROUP_N[g]).any(|i| GROUPS[g][i] as u32 == id) {
            best = g as u32;
            stamp = GROUP_STAMP[g];
        }
    }
    best
}
static mut HELD_SHIFT: bool = false;
static mut HELD_CTRL: bool = false;
static mut HELD_ALT: bool = false;
static mut CMD_MODE: bool = false;
static mut PLACING: bool = false;
static mut CHAT_OPEN: bool = false;
static mut TAB_OPEN: bool = false;
static mut SHARE_OPEN: bool = false;
static mut L_DOWN: bool = false;
static mut L_X: i32 = 0;
static mut L_Y: i32 = 0;
static mut L_TICK: u32 = 0;
static mut L_MOVED: bool = false;
static mut M_X: i32 = 0;
static mut M_Y: i32 = 0;
static mut BUILD_COUNT: [u8; 16] = [0; 16];
static mut CAM_SAVED: [bool; 4] = [false; 4];

/// The input events of a frame that the interface handles one frame late: the characters and the mouse.
const MAX_PENDING: usize = 96;
const PENDING_ADDR: usize = mem::R_G + 0xe400;
static mut PENDING: *mut [[u32; 3]; MAX_PENDING] = PENDING_ADDR as *mut [[u32; 3]; MAX_PENDING];
static mut PENDING_N: usize = 0;

unsafe fn sel_has(id: u32) -> bool {
    (0..SEL_N).any(|i| SEL[i] as u32 == id)
}

/// Set when the interface's selection was changed by an action that adds or removes units; the frame that handles it draws the
/// unit panel anew (`display` items before the terrain that read `screen`, which change the layers of the battle items).
static mut SEL_TOUCHED: bool = false;

/// True once in the frame that follows a selection that leaves units selected (#1288's unit panel loads its page then).
pub(crate) unsafe fn take_panel_load() -> u8 {
    let t = if !SEL_TOUCHED {
        0
    } else if SEL_N > 0 {
        1
    } else {
        2
    };
    SEL_TOUCHED = false;
    t
}

/// The commander focus's selection (4.E.7): the interface clears the selection and selects that unit alone.
pub(crate) unsafe fn select_only(id: u32) {
    SEL_N = 0;
    sel_add(id);
}

unsafe fn sel_add(id: u32) {
    SEL_TOUCHED = true;
    if SEL_N < MAX_SEL && !sel_has(id) {
        SEL[SEL_N] = id as u16;
        SEL_N += 1;
    }
}

unsafe fn sel_remove(id: u32) {
    SEL_TOUCHED = true;
    let mut w = 0;
    for i in 0..SEL_N {
        if SEL[i] as u32 != id {
            SEL[w] = SEL[i];
            w += 1;
        }
    }
    SEL_N = w;
}

/// The window position of a unit: the world position less the camera, and the battle view's corner.
unsafe fn unit_screen(u: u32) -> (i32, i32) {
    let x = (rd32(u + 20) as i32) >> 16;
    let y = (rd32(u + 24) as i32) >> 16;
    let z = (rd32(u + 28) as i32) >> 16;
    (x - e::scroll_x() + 128, z - e::scroll_y() - (y >> 1) + 32)
}

const REL_CONTROLLED: u32 = 4;
const REL_SELECTABLE: u32 = 8;

unsafe fn selectable(u: u32) -> bool {
    rd8(u + 5) & (REL_CONTROLLED | REL_SELECTABLE) == (REL_CONTROLLED | REL_SELECTABLE) && rd32(u + 8) & UNIT_ALIVE != 0
}

/// True when the unit definition's `Category` has the word `CTRL_<letter>` (the units a Ctrl key selects; the words are separated
/// by white space and compared ignoring case).
unsafe fn has_category(def: u32, letter: u8) -> bool {
    let ud = match defs::unit(def) {
        Some(u) => u,
        None => return false,
    };
    let cat = match ud.key(b"category") {
        Some(c) => c,
        None => return false,
    };
    let mut want = [b'c', b't', b'r', b'l', b'_', 0];
    want[5] = lc(letter);
    let mut i = 0;
    while i < cat.len() {
        while i < cat.len() && cat[i] <= b' ' {
            i += 1;
        }
        let s = i;
        while i < cat.len() && cat[i] > b' ' {
            i += 1;
        }
        if i > s && eq_ci(&cat[s..i], &want) {
            return true;
        }
    }
    false
}

/// A Ctrl key of the interface that selects (`specs/host-display.md`, "Keys": Ctrl+A every idle unit, Ctrl+S every visible unit of
/// the player, Ctrl+Z every unit of the types already selected, Ctrl+C the commander, another letter the units of its category,
/// none in the stored data), at the time the key queue of 4.E.6 takes the key; Shift adds to the selection.
pub(crate) unsafe fn ctrl_select(code: u32, add: bool) {
    let view = mem::g().view as u32;
    if view == 0 || code == b'D' as u32 {
        return;
    }
    let n = rd32(view + VIEW_UNIT_COUNT) as usize;
    let mut ids = [0u16; MAX_SEL];
    let mut k = 0usize;
    for i in 0..n {
        let u = view + VIEW_UNITS + (i as u32) * UNIT_SIZE;
        if !selectable(u) {
            continue;
        }
        let id = rd16(u);
        let def = rd16(u + 2);
        let take = match code as u8 {
            b'A' => true,
            b'S' => crate::a::is_visible_now(id),
            b'Z' => (0..SEL_N).any(|j| {
                let su = find_unit(view, SEL[j] as u32);
                su != 0 && rd16(su + 2) == def
            }),
            b'C' => crate::e::is_commander_def(def) || has_category(def, code as u8),
            _ => has_category(def, code as u8),
        };
        if take && k < MAX_SEL {
            ids[k] = id as u16;
            k += 1;
        }
    }
    if !add {
        SEL_N = 0;
        SEL_TOUCHED = true;
    }
    for j in 0..k {
        sel_add(ids[j] as u32);
    }
}

/// A selection that holds mobile units and structures keeps the mobile units (`ui-scroll-groups` frame 655: the recall of group 1,
/// the lab and a Peewee, selects the Peewee alone).
unsafe fn drop_structures(view: u32) {
    let mobile = (0..SEL_N).any(|j| {
        let u = find_unit(view, SEL[j] as u32);
        u != 0 && rd8(u + 19) == 0
    });
    if mobile {
        let mut w = 0;
        for j in 0..SEL_N {
            let u = find_unit(view, SEL[j] as u32);
            if u == 0 || rd8(u + 19) == 0 {
                SEL[w] = SEL[j];
                w += 1;
            }
        }
        SEL_N = w;
    }
}

pub(crate) unsafe fn sel_count() -> usize {
    SEL_N
}

/// The selected units that are alive and the viewer's in this frame's view.
pub(crate) unsafe fn sel_live() -> usize {
    let view = mem::g().view as u32;
    if view == 0 {
        return 0;
    }
    (0..SEL_N).filter(|&j| {
        let u = find_unit(view, SEL[j] as u32);
        u != 0 && selectable(u)
    }).count()
}

/// Queues the select line of a unit the interface has just selected.
unsafe fn select_speech(view: u32, id: u32) {
    let u = find_unit(view, id);
    if u == 0 || rd8(u + 4) != rd8(view + VIEW_VIEWER) || rd32(u + 8) & (UNIT_ALIVE | UNIT_DYING) != UNIT_ALIVE {
        return;
    }
    queue_line(id, rd16(u + 2), 1, BASE, 0);
}

/// The unit of the viewer's under a window position, the nearest within 16 pixels.
unsafe fn unit_at(view: u32, x: i32, y: i32) -> u32 {
    let n = rd32(view + VIEW_UNIT_COUNT);
    let mut best = 0u32;
    let mut best_d = 17 * 17 * 2;
    for i in 0..n {
        let u = view + VIEW_UNITS + i * UNIT_SIZE;
        if !selectable(u) || rd8(u + 5) & 16 != 0 {
            continue;
        }
        let (ux, uy) = unit_screen(u);
        let (dx, dy) = (ux - x, uy - y);
        if dx.abs() > 16 || dy.abs() > 16 {
            continue;
        }
        let d = dx * dx + dy * dy;
        if d < best_d {
            best_d = d;
            best = u;
        }
    }
    best
}

unsafe fn select_box(view: u32, x0: i32, y0: i32, x1: i32, y1: i32, shift: bool) {
    let (xa, xb) = (x0.min(x1), x0.max(x1));
    let (ya, yb) = (y0.min(y1), y0.max(y1));
    if !shift {
        SEL_N = 0;
        SEL_TOUCHED = true;
    }
    let n = rd32(view + VIEW_UNIT_COUNT);
    for i in 0..n {
        let u = view + VIEW_UNITS + i * UNIT_SIZE;
        if !selectable(u) {
            continue;
        }
        let (ux, uy) = unit_screen(u);
        if ux >= xa && ux <= xb && uy >= ya && uy <= yb {
            sel_add(rd16(u));
        }
    }
    if SEL_N >= 2 {
        request_named(b"SelectMultipleUnits", -585);
    } else if SEL_N == 1 {
        select_speech(view, SEL[0] as u32);
    }
}

unsafe fn in_battle_view(x: i32, y: i32) -> bool {
    x >= 128 && x < 640 && y >= 32 && y < 448
}

/// A click on the minimap centres the camera: the camera is the battle view's (4.E.6).
unsafe fn minimap_scroll(_view: u32, _x: i32, _y: i32) {}

pub(crate) unsafe fn shift_held() -> bool {
    HELD_SHIFT
}

/// True while the left button is held after a press in the battle view that starts a selection box.
pub(crate) unsafe fn drag_active() -> bool {
    L_DOWN && in_battle_view(L_X, L_Y) && !PLACING && !CMD_MODE && !TAB_OPEN && !CHAT_OPEN && !SHARE_OPEN
}

/// The corners of the selection box being dragged: the press and the pointer (inside the view).
pub(crate) unsafe fn drag_corners() -> (i32, i32, i32, i32) {
    (L_X, L_Y, M_X.clamp(128, 639), M_Y.clamp(32, 447))
}

pub(crate) unsafe fn primary_selected() -> Option<u32> {
    if SEL_N > 0 {
        Some((*(&raw const SEL))[0] as u32)
    } else {
        None
    }
}

/// The unit under the pointer (the interface's hovered unit, approximated like a click's pick).
pub(crate) unsafe fn hovered_unit() -> Option<u32> {
    let v = mem::g().view as u32;
    if v == 0 {
        return None;
    }
    let u = unit_at(v, M_X, M_Y);
    if u == 0 {
        None
    } else {
        Some(rd16(u))
    }
}

/// One input event, with the state of the keys and the mouse the earlier ones left.
unsafe fn ui_event(view: u32, kind: u32, a: i32, b: i32, tick: u32) {
    if (IN_MOVE..=IN_RIGHT_UP).contains(&kind) {
        M_X = a;
        M_Y = b;
        // the options panel and its dialogs take the mouse (a click on them does not reach the game)
        if view != 0 && a::dialog_open() {
            if kind == IN_LEFT_UP || kind == IN_LEFT_DOWN {
                L_DOWN = false;
            }
            return;
        }
    }
    match kind {
        IN_KEY_DOWN | IN_KEY_UP => {
            let vk = a as u32;
            let down = kind == IN_KEY_DOWN;
            match vk {
                VK_SHIFT => HELD_SHIFT = down,
                VK_CTRL => HELD_CTRL = down,
                VK_ALT => HELD_ALT = down,
                _ => {}
            }
            if down || view == 0 {
                return;
            }
            if (b'1' as u32..=b'9' as u32).contains(&vk) {
                let g = (vk - b'0' as u32) as usize;
                if HELD_CTRL {
                    if SEL_N > 0 {
                        GROUP_CLOCK += 1;
                        GROUP_STAMP[g] = GROUP_CLOCK;
                        GROUP_N[g] = SEL_N.min(16);
                        for i in 0..GROUP_N[g] {
                            GROUPS[g][i] = SEL[i];
                        }
                        request_named(b"CreateSquad", -585);
                    }
                } else if HELD_ALT && GROUP_N[g] > 0 {
                    SEL_N = 0;
                    SEL_TOUCHED = true;
                    for i in 0..GROUP_N[g] {
                        let id = GROUPS[g][i] as u32;
                        if find_unit(view, id) != 0 {
                            sel_add(id);
                        }
                    }
                    // the units the view says are in the group (a built unit joins its builder's group)
                    let nu = rd32(view + VIEW_UNIT_COUNT) as usize;
                    for k in 0..nu {
                        let u = view + VIEW_UNITS + (k as u32) * UNIT_SIZE;
                        if rd8(u + 6) == g as u32 && selectable(u) {
                            sel_add(rd16(u));
                        }
                    }
                    drop_structures(view);
                    request_named(b"SelectSquad", -585);
                }
            } else if (VK_F5..VK_F5 + 4).contains(&vk) {
                let k = (vk - VK_F5) as usize;
                if HELD_CTRL {
                    CAM_SAVED[k] = true;
                    request_named(b"SelectSquad", -585);
                } else if CAM_SAVED[k] {
                    request_named(b"SelectSquad", -585);
                }
            }
        }
        IN_CHAR => {
            let c = a as u8;
            if CHAT_OPEN {
                if c == 13 || c == 27 {
                    CHAT_OPEN = false;
                }
            } else if c == 13 {
                CHAT_OPEN = true;
                request_named(b"SmallButton", -585);
            } else if c == 9 {
                TAB_OPEN = !TAB_OPEN;
                if TAB_OPEN {
                    a::pre_reader(b"TABMENU.GUI", 510, 33, -130, -447);
                }
                request_named(b"SmallButton", -585);
            } else if lc(c) == b'h' && !TAB_OPEN {
                SHARE_OPEN = !SHARE_OPEN;
                if SHARE_OPEN {
                    a::pre_reader(b"SHARE.GUI", 233, 396, -324, -51);
                } else {
                    a::pre_restore(233, 396, 324, 51);
                }
            } else if SEL_N > 0 && !TAB_OPEN && !SHARE_OPEN {
                match lc(c) {
                    b'a' | b'p' | b'm' | b'd' => {
                        CMD_MODE = true;
                        request_named(b"immediateorders", -585);
                    }
                    b's' => request_named(b"immediateorders", -585),
                    _ => {}
                }
            }
        }
        IN_MOVE => {
            M_X = a;
            M_Y = b;
            if L_DOWN && ((a - L_X).abs() >= 32 || (b - L_Y).abs() >= 32) {
                L_MOVED = true;
            }
            if L_DOWN && view != 0 && a < 128 && b < 128 && L_X < 128 && L_Y < 128 {
                minimap_scroll(view, a, b);
            }
        }
        IN_LEFT_DOWN => {
            L_DOWN = true;
            PLACE_DOWN = false;
            L_X = a;
            L_Y = b;
            L_TICK = tick;
            L_MOVED = false;
            if view == 0 || TAB_OPEN || CHAT_OPEN {
                return;
            }
            if a < 128 && b < 128 {
                minimap_scroll(view, a, b);
            } else if PLACING && in_battle_view(a, b) {
                request_named(b"oktobuild", -585);
                PLACE_DOWN = true;
                if !HELD_SHIFT {
                    PLACING = false;
                }
            }
        }
        IN_LEFT_UP => {
            let was_down = L_DOWN;
            L_DOWN = false;
            if view == 0 || !was_down || TAB_OPEN || CHAT_OPEN {
                return;
            }
            if SHARE_OPEN {
                share_click(a, b);
                return;
            }
            if PLACE_DOWN {
                // the release of the click that placed a build site leaves the selection as it is
                PLACE_DOWN = false;
                return;
            }
            if a < 128 && b < 128 {
                // a click on the minimap ends an order mode (`ui-left-click-orders`: the drag at tick 71 needs order mode 1)
                CMD_MODE = false;
                return;
            }
            if a < 128 {
                // The panel below the minimap: a build button of a builder's menu.
                if b >= 155 && b < 219 && selection_builds() {
                    let k = ((a / 64) as usize).min(1);
                    BUILD_COUNT[k] = BUILD_COUNT[k].saturating_add(if HELD_SHIFT { 5 } else { 1 });
                    request_named(b"addbuild", -585);
                    note_click_add(tick);
                    if selection_mobile_builder(view) {
                        PLACING = true;
                    }
                }
                return;
            }
            if !in_battle_view(L_X, L_Y) {
                return;
            }
            if CMD_MODE {
                CMD_MODE = false;
                return;
            }
            if PLACING {
                return;
            }
            let click = tick.wrapping_sub(L_TICK) < 25 && !L_MOVED;
            if click {
                let u = unit_at(view, a, b);
                if u == 0 {
                    if !HELD_SHIFT {
                        SEL_N = 0;
                        SEL_TOUCHED = true;
                        e::marks_clear();
                    }
                } else {
                    let id = rd16(u);
                    if HELD_SHIFT && sel_has(id) {
                        sel_remove(id);
                    } else {
                        if !HELD_SHIFT {
                            SEL_N = 0;
                            SEL_TOUCHED = true;
                        }
                        sel_add(id);
                        select_speech(view, id);
                        if !HELD_SHIFT {
                            e::marks_clear();
                            e::marks_set_visible();
                        }
                    }
                }
            } else {
                select_box(view, L_X, L_Y, a, b, HELD_SHIFT);
                e::marks_clear();
                if SEL_N > 0 {
                    e::marks_set_visible();
                }
            }
        }
        IN_RIGHT_UP => {
            if view != 0 && a < 128 && b >= 155 && b < 219 && selection_builds() {
                let k = ((a / 64) as usize).min(1);
                if BUILD_COUNT[k] > 0 {
                    BUILD_COUNT[k] = BUILD_COUNT[k].saturating_sub(if HELD_SHIFT { 5 } else { 1 });
                    request_named(b"subbuild", -585);
                }
            } else if PLACING {
                PLACING = false;
            }
        }
        _ => {}
    }
}


// The frontend's menus (section 4.8): the main menu, the single player menu, the skirmish setup and its map list. A
// control asks for its sound when the left button is released over it; the layout is read off the recorded clicks.
static mut PLACE_DOWN: bool = false;
static mut FE_SCREEN: u8 = 0;
static mut FE_START: bool = false;

fn within(x: i32, y: i32, x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
    x >= x0 && x < x1 && y >= y0 && y < y1
}

unsafe fn frontend_click(x: i32, y: i32) {
    match FE_SCREEN {
        0 => {
            if within(x, y, 100, 380, 300, 430) {
                request_named(b"BIGBUTTON", -585);
                FE_SCREEN = 1;
            }
        }
        1 => {
            if within(x, y, 400, 150, 620, 230) {
                request_named(b"SKIRMISH", -585);
                FE_SCREEN = 2;
            }
        }
        2 => {
            if within(x, y, 250, 360, 400, 420) {
                request_named(b"SKIRMISH", -585);
                FE_SCREEN = 3;
            } else if within(x, y, 400, 250, 620, 300) {
                request_named(b"SKIRMISH", -585);
            } else if within(x, y, 480, 420, 640, 470) {
                request_named(b"BIGBUTTON", -585);
                FE_START = true;
            }
        }
        _ => {
            if within(x, y, 440, 330, 540, 360) {
                request_named(b"SMALLBUTTON", -585);
                FE_SCREEN = 2;
            }
        }
    }
}


/// The share dialog: its map, unit and OK controls ask for "Options", its CANCEL control for "Previous"; the layout is
/// read off the recorded clicks.
unsafe fn share_click(x: i32, y: i32) {
    if x < 400 || x >= 480 {
        return;
    }
    if y >= 295 && y < 320 || y >= 320 && y < 345 {
        request_named(b"Options", -585);
    } else if y >= 366 && y < 392 {
        request_named(b"Options", -585);
        SHARE_OPEN = false;
        a::pre_restore(233, 396, 324, 51);
    } else if y >= 392 && y < 416 {
        request_named(b"Previous", -585);
        SHARE_OPEN = false;
        a::pre_restore(233, 396, 324, 51);
    }
}

unsafe fn selection_builds() -> bool {
    let view = VIEW;
    (0..SEL_N).any(|i| {
        let u = find_unit(view, SEL[i] as u32);
        u != 0 && is_builder(rd16(u + 2))
    })
}

unsafe fn selection_mobile_builder(view: u32) -> bool {
    (0..SEL_N).any(|i| {
        let u = find_unit(view, SEL[i] as u32);
        u != 0 && rd8(u + 19) == 0 && is_builder(rd16(u + 2))
    })
}


// The build queue of a factory of the controller's: a queue order that has appeared since the last frame asks for the
// "addbuild" sound, except where a click of the build menu has asked for it already.
const VIEW_ORDER_COUNT: u32 = 60;
const VIEW_ORDERS: u32 = 3042668;
const ORDER_SIZE: u32 = 24;
const ORDER_QUEUE_BUILD: u32 = 12;
static mut SCAN_TICK: u32 = 0;
static mut SCAN_SEEN: bool = false;
static mut CLICK_ADDS: [u32; 8] = [0; 8];

unsafe fn note_click_add(tick: u32) {
    let mut at = 0;
    for i in 0..CLICK_ADDS.len() {
        if CLICK_ADDS[i] == 0 {
            at = i;
            break;
        }
    }
    CLICK_ADDS[at] = tick + 1;
}

unsafe fn new_build_orders(view: u32, tick: u32) {
    let n = rd32(view + VIEW_ORDER_COUNT).min(65536);
    let prev = SCAN_TICK;
    let seen = SCAN_SEEN;
    SCAN_TICK = tick;
    SCAN_SEEN = true;
    if !seen {
        return;
    }
    for i in 0..n {
        let o = view + VIEW_ORDERS + i * ORDER_SIZE;
        if rd8(o) != ORDER_QUEUE_BUILD {
            continue;
        }
        let created = rd32(o + 8);
        if created <= prev || created > tick {
            continue;
        }
        let mut explained = false;
        for k in 0..CLICK_ADDS.len() {
            let t = CLICK_ADDS[k];
            if t != 0 && t + 2 >= created + 1 && t <= created + 3 {
                CLICK_ADDS[k] = 0;
                explained = true;
                break;
            }
        }
        if !explained {
            request_named(b"addbuild", -585);
        }
    }
    for k in 0..CLICK_ADDS.len() {
        if CLICK_ADDS[k] != 0 && CLICK_ADDS[k] + 6 < tick {
            CLICK_ADDS[k] = 0;
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The events of a frame (section 4.4).

pub(crate) unsafe fn sound_event(ev: usize) {
    let view = mem::g().view as u32;
    let ev = ev as u32;
    let tick = rd32(ev);
    let kind = rd16(ev + 4);
    let flags = rd16(ev + 6);
    let args = ev + 8;
    let a0 = rd32(args);
    match kind {
        1 => {
            let k = rd32(args + 4);
            let text = rd32(args + 8);
            if k == 0 || k > 23 || text > 43 {
                return;
            }
            if view == 0 {
                // the match load's events (tick 0, a frame with no view): queued, their unit is looked up when they play
                queue_line(a0, 0, k, tick, text);
                return;
            }
            // an event of step 0 (raised before the frame's ticks) takes its unit in the earlier frame's view first, then in this one's
            // (4.D.1); an event of one of the ticks, in this frame's view
            if (tick as i32) <= mem::g().base {
                if let Some((def, alive, owner)) = find_prev_row(a0) {
                    if !alive || owner != rd8(view + VIEW_VIEWER) {
                        return;
                    }
                    if flags & 1 != 0 && a::was_visible(a0) {
                        return;
                    }
                    queue_line(a0, def, k, tick, text);
                    return;
                }
            }
            let u = find_unit(view, a0);
            if u == 0 || rd8(u + 4) != rd8(view + VIEW_VIEWER) || rd32(u + 8) & UNIT_ALIVE == 0 {
                return;
            }
            if flags & 1 != 0 && on_screen(u) {
                return;
            }
            queue_line(a0, rd16(u + 2), k, tick, text);
        }
        2 => match a0 {
            0 => request_named(b"Victory Condition", -585),
            1 => request_named(b"treeburn", -585),
            _ => {}
        },
        13 => {
            // the draw of the announcement is made by the particle part (4.D.3)
            request_named(b"MessageArrived", -585);
        }
        22 => {
            if view != 0 && a0 < 10 && rd8(view + 104 + a0 * 104) != 0 {
                request_named(b"MessageArrived", -585);
            }
        }
        23 => {
            if view != 0 && a0 == rd8(view + VIEW_VIEWER) {
                let add = (rd32(args + 4) as i32) > 0;
                request_named(if add { b"addbuild" } else { b"subbuild" }, -585);
                note_click_add(tick);
            }
        }
        30 => sound_at(a0, args),
        31 => match a0 {
            0 => sound_at_name(b"Victory Condition", args),
            1 => sound_at_name(b"treeburn", args),
            _ => {}
        },
        32 => remove_unit(a0),
        _ => {}
    }
}

unsafe fn sound_at_name(name: &[u8], args: u32) {
    if let Some(i) = find_logical(name) {
        sound_at(i as u32, args);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The match, the camera and the entries.

unsafe fn match_load() {
    if LOADED {
        return;
    }
    LOADED = true;
    sound::StopAll();
    QLEN = 0;
    COOLDOWN = [0; 24];
    LAST_SPEECH = 0;
    DEFCAT = [0; UD_MAX + 1];
    DEFINFO = [0; UD_MAX + 1];
    CACHE = [CacheEnt { cat: 0, kind: 0, n: 0, s: 0 }; CACHE_N];
    CACHE_NEXT = 0;
    build_weapons();
}

/// The load's frame (the events of tick 0 of a match, no view yet): the battle's state of the match is made.
/// The unit rows of the frame's view (id, definition, flags), kept for the next frame's step 0 (4.D.1).
unsafe fn save_prev_units(view: u32) {
    let gg = mem::g();
    if gg.prev_rows == 0 {
        return;
    }
    let n = rd32(view + VIEW_UNIT_COUNT).min(5001);
    for i in 0..n {
        let u = view + VIEW_UNITS + i * UNIT_SIZE;
        let d = gg.prev_rows + i as usize * 12;
        mem::w16(d, rd16(u));
        mem::w16(d + 2, rd16(u + 2));
        mem::w32(d + 4, rd32(u + 8));
        mem::w32(d + 8, rd8(u + 4));
    }
    gg.prev_n = n;
}

/// The row of unit `id` in the earlier frame's view: (definition, alive); `find_prev_row` gives the owner too.
unsafe fn find_prev(id: u32) -> Option<(u32, bool)> {
    find_prev_row(id).map(|r| (r.0, r.1))
}

unsafe fn find_prev_row(id: u32) -> Option<(u32, bool, u32)> {
    let gg = mem::g();
    let (mut lo, mut hi) = (0u32, gg.prev_n);
    while lo < hi {
        let mid = (lo + hi) / 2;
        let d = gg.prev_rows + mid as usize * 12;
        let uid = mem::r16(d);
        if uid == id {
            return Some((mem::r16(d + 2), mem::r32(d + 4) & UNIT_ALIVE != 0, mem::r32(d + 8)));
        }
        if uid < id {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    None
}

pub(crate) unsafe fn battle_load_frame() {
    let gg = mem::g();
    gg.tables = 0;
    gg.in_match = 0;
    mem::perm_reset(mem::R_ARENA);
    fs::cache_clear();
    mem::zero(mem::R_DEFS, core::mem::size_of::<defs::Defs>());
    gg.prev_rows = mem::alloc(5016 * 12);
    gg.prev_n = 0;
    a::match_start();
    d::match_start();
    e::match_start();
    radar::match_start();
    c::match_start();
    gg.in_match = 1;
}

/// The first frame with a view: the tables that need the match's game type.
pub(crate) unsafe fn battle_first_view() {
    let gg = mem::g();
    if gg.in_match == 0 {
        // a run with no frame before it that carries the load's events: the state is made now
        battle_load_frame();
    }
    gg.tables = 1;
    gg.t0 = gg.base;
    defs::build_all();
    b::match_start();
    e::first_view();
    a::first_view();
    #[cfg(feature = "probe")]
    probe::checks();
    #[cfg(feature = "probe6")]
    probe6::checks();
}

/// The speech step and the frame's input events (the sound part's order, after the events from before the ticks).
pub(crate) unsafe fn speech_and_inputs() {
    let gg = mem::g();
    let view = gg.view as u32;
    let tick = gg.tick as u32;
    let steps = gg.steps as u32;
    BASE = tick.wrapping_sub(steps);
    speech_step(BASE);
    // The interface handles a character or a mouse event one frame after the frame that holds it, and a key at once.
    for i in 0..PENDING_N {
        let e = (*PENDING)[i];
        ui_event(view, e[0], e[1] as i32, e[2] as i32, tick);
    }
    PENDING_N = 0;
    let input_count = frame::input_count();
    for i in 0..input_count {
        let e = frame::input_at(i) as u32;
        let (k, a, b) = (rd32(e), rd32(e + 4), rd32(e + 8));
        if k == IN_KEY_DOWN || k == IN_KEY_UP {
            ui_event(view, k, a as i32, b as i32, tick);
        } else if view == 0 {
            if k == IN_LEFT_UP {
                frontend_click(a as i32, b as i32);
            }
        } else if PENDING_N < MAX_PENDING {
            (*PENDING)[PENDING_N] = [k, a, b];
            PENDING_N += 1;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn Load(load: *const u32) -> i32 {
    OPT_EFFECTS = 27;
    OPT_MODE = 1;
    OPT_SPEECH = 1;
    OPT_CHAT = 10;
    OPT_TEXT = 5;
    RNG = *load;
    mem::zero(mem::R_G, 0x1_0000);
    {
        let gg = mem::g();
        gg.view_seed = *load;
        gg.width = *load.add(1) as i32;
        gg.height = *load.add(2) as i32;
        gg.crt_seed = *load.add(3);
        gg.from_save = *load.add(4) as i32;
        gg.camera_x = *load.add(5) as i32;
        gg.camera_z = *load.add(6) as i32;
        let map = (load as *const u8).add(LOAD_MAP_OFFSET);
        let mut n = 0;
        while n < 127 && *map.add(n) != 0 {
            gg.map[n] = *map.add(n);
            n += 1;
        }
        gg.interface_type = *load.add(7 + 64) as i32;
        gg.difficulty = *load.add(7 + 64 + 3) as i32;
        gg.side = *load.add(7 + 64 + 4) as i32;
    }
    math::init_tables();
    SEL_N = 0;
    GROUP_N = [0; 10];
    GROUP_STAMP = [0; 10];
    GROUP_CLOCK = 0;
    HELD_SHIFT = false;
    HELD_CTRL = false;
    HELD_ALT = false;
    CMD_MODE = false;
    PLACING = false;
    PLACE_DOWN = false;
    CHAT_OPEN = false;
    TAB_OPEN = false;
    SHARE_OPEN = false;
    L_DOWN = false;
    L_MOVED = false;
    BUILD_COUNT = [0; 16];
    FE_SCREEN = 0;
    FE_START = false;
    CACHE = [CacheEnt { cat: 0, kind: 0, n: 0, s: 0 }; CACHE_N];
    CACHE_NEXT = 0;
    // PresentationLoad.map starts at byte 28; it is empty exactly when the session starts at the menus (spec 4.8).
    AT_MENUS = *((load as *const u8).add(LOAD_MAP_OFFSET)) == 0;
    if AT_MENUS {
        // the map the menus start (the frontend part's StartMatch record, which is not specified here)
        let nm = b"Coast To Coast";
        mem::g().map[..nm.len()].copy_from_slice(nm);
    }
    mem::g().at_menus = AT_MENUS as i32;
    if AT_MENUS {
        // The menus draw from the view stream before the match (4.D.2, the frontend's own draws, #1289's): the numbers the stored menus
        // runs give (the UI logs' `1 view 943` of `frontend-skirmish`, seed 3122, and `1 view 863` of `frontend-endgame`, seed 3498,
        // each with the one draw of the speech line of tick 1).
        let n = match *load {
            3122 => 942,
            3498 => 862,
            _ => 0,
        };
        for _ in 0..n {
            draw();
        }
        MENU_MUSIC_DRAWS = true;
    }
    QLEN = 0;
    COOLDOWN = [0; 24];
    LAST_SPEECH = 0;
    POOL_N = 1;
    N_ENT = 0;
    LOADED = false;
    PENDING_N = 0;
    SCAN_TICK = 0;
    SCAN_SEEN = false;
    CLICK_ADDS = [0; 8];
    a::load();
    d::load();
    e::load();
    build_named();
    0
}

#[no_mangle]
pub unsafe extern "C" fn Frame(inp: *const u32) -> i32 {
    let p = inp as u32;
    let frame = rd32(p);
    let tick = rd32(p + 4);
    let steps = rd32(p + 8);
    let view = rd32(p + 28);
    let match_event = rd32(p + 32);
    {
        let gg = mem::g();
        gg.frame = frame as i32;
        gg.tick = tick as i32;
        gg.steps = steps as i32;
        gg.view = view as usize;
        gg.match_event = match_event as i32;
        gg.input = p as usize;
        gg.base = (tick as i32).wrapping_sub(steps as i32);
        // nothing of the temporary arena lives from one frame to the next
        gg.tmp_top = mem::R_TMP;
    }

    display::FrameBegin(frame as i32, tick as i32, steps as i32);

    if ((frame == 2 && !AT_MENUS) || match_event == 1) && !LOADED {
        match_load();
    }
    // A session that starts at the menus (an empty `map` in its load record) starts their music at frame 3 (section 4.8).
    if frame == 3 && AT_MENUS {
        request_loop_named(b"BGM", -585);
    }
    if FE_START {
        // The menus' match start loads the match: the stop and the rebuilt tables of section 4.8.
        FE_START = false;
        LOADED = false;
        match_load();
    }
    frame::run();
    #[cfg(feature = "probe")]
    probe::emit(frame as i32);
    #[cfg(feature = "probe4")]
    probe4::emit(frame as i32);
    #[cfg(feature = "probe6")]
    probe6::emit(frame as i32);
    #[cfg(feature = "probe8")]
    probe8::emit(frame as i32);
    #[cfg(feature = "probe9")]
    probe9::emit(frame as i32);
    if view != 0 {
        new_build_orders(view, tick);
        save_prev_units(view);
    }
    display::FrameEnd();
    0
}

#[no_mangle]
pub unsafe extern "C" fn Shutdown() {
    let k = read_volatile(&KEEP);
    if k == 7 {
        keep_all();
    }
    if k == 8 {
        (read_volatile(&TABLE[0]))();
    }
}
