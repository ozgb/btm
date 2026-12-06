//! Chapter 4.A: the frame, its terrain and its overlays (specs/presentation-battle.md, 4.A).
#![allow(dead_code)]

use crate::a_msg::{self, Msg, MSG_SLOTS};
use crate::defs;
use crate::display;
use crate::frame;
use crate::mem::*;
use crate::view::*;
use crate::{b, c, d, e};

/// The palette indices the interface draws in (4.A, `UiColour[0..15]`).
pub const UI: [u8; 16] = [0, 4, 2, 6, 213, 5, 203, 85, 90, 9, 233, 32, 211, 253, 194, 255];

#[repr(C)]
pub struct A {
    // the debug keys (4.A.4)
    pub debug: u8,
    pub info: u8,
    pub overlay: u8,
    pub paused: u8,
    /// The options panel and the dialogs over it (#1289): 0 none, 1 the options panel, 2 its exit menu, 3 the confirmation
    pub dlg: u8,
    /// the page of the options panel: 0 the options, 1 preferences, 2 game speed
    pub opt_page: u8,
    /// the options when the options panel was last opened: bit 0 shadows, bit 1 feature shadows, bit 2 dithered fog, bit 3 unit shadows
    pub opt_backup: u8,
    /// the left button is down inside the options panel
    pub opt_down: u8,
    /// the unit panel is loaded
    pub panel_up: u8,
    /// the unit panel's page: 0 the general page, 1 to 3 the build pages
    pub panel_page: u8,
    pub panel_flip: u8,
    pub leaving: u8,
    pub sel_boxes: u8,
    pub dmg_bars: u8,
    pub clock: u8,
    pub show_ranges: u8,
    pub space: u8,
    pub slide: i32,
    pub text_lines: i32,
    pub text_scroll: i32,
    pub screenchat: i32,
    // the frame-rate counter
    pub fr_read: i32,
    pub fr_accum: i32,
    pub fr_frames: i32,
    pub fr_rate: i32,
    // the message log
    pub head: i32,
    pub tail: i32,
    pub msgs: [Msg; MSG_SLOTS],
    // the visible list of the frame being drawn and of the one before (unit ids)
    pub vis_n: u32,
    pub vis_prev_n: u32,
    pub vis_prev: [u16; 5008],
    pub vis: [u16; 5008],
    // the unit rows: 58 rows of at most 44 units (row address of each unit)
    pub row_n: [u16; 64],
    pub rows: [u32; 58 * 44 + 64],
    // the places the order markers saw their targets last (per order row of the view), allocated at the match start
    pub seen: u32,
    // the map overlay's state (4.A.4): the metal of each cell (mode 3), made when the first view comes, and a bit for each cell at
    // which a row of `features` has been anchored in a frame of the match
    pub metal: u32,
    pub anch: u32,
    // the frame that handled the inputs last, for the timing of the pause and the chat keys
    pub prev_steps: i32,
    pub prev_view: i32,
    // pending key and mouse input of the frame before (listed there, handled here)
    pub pend_n: u32,
    pub pend: [[i32; 3]; 48],
    // the chat line being typed
    pub chat_open: u8,
    pub chat_n: u8,
    pub chat: [u8; 128],
    // the game speed (4.A.8): the speed held, whether the first view has given it, whether the panel shows the held speed in this
    // and the stopped frames after it, and the speed whose line a speed key adds after the frame's expiry (0 for none)
    pub speed_held: i32,
    pub speed_first: u8,
    pub speed_use_held: u8,
    pub speed_line: i32,
}

#[inline(always)]
pub fn st() -> &'static mut A {
    unsafe { &mut *(R_A as *mut A) }
}

/// `Load`: the session's start: the options take their defaults.
pub unsafe fn load() {
    zero(R_A, core::mem::size_of::<A>());
    let s = st();
    s.sel_boxes = 1;
    s.text_lines = 10;
    s.text_scroll = 10;
    s.screenchat = 1;
}

/// A match is set up: the message log is emptied, the debug state kept (it is the session's).
pub unsafe fn match_start() {
    let s = st();
    s.head = 0;
    s.tail = 0;
    s.vis_n = 0;
    s.vis_prev_n = 0;
    s.paused = 0;
    s.dlg = 0;
    s.panel_up = 0;
    s.panel_page = 1;
    s.panel_flip = 0;
    s.leaving = 0;
    s.slide = 0;
    s.pend_n = 0;
    s.chat_open = 0;
    s.chat_n = 0;
    s.speed_first = 0;
    s.speed_use_held = 0;
    s.speed_line = 0;
    s.seen = alloc(65536 * 8 + 65536 + 8) as u32;
    s.prev_steps = 0;
    s.prev_view = 0;
}

/// The first frame with a view: the metal of every cell (4.A.4, mode 3) and the anchor memory.
pub unsafe fn first_view() {
    let s = st();
    let v = view();
    let mw = r32(v + V_MAP_WIDTH) as usize;
    let mh = r32(v + V_MAP_HEIGHT) as usize;
    if mw == 0 || mh == 0 || mw * mh > (1 << 24) {
        return;
    }
    let n = mw * mh;
    s.metal = alloc(n) as u32;
    s.anch = alloc(n / 8 + 1) as u32;
    // 1. every cell takes the low 8 bits of the schema's `SurfaceMetal`
    let mut base = 0u32;
    let dd = defs::d();
    if dd.schema != 0 {
        if let Some(t) = defs::ota() {
            if let Some(m) = t.get(dd.schema, b"surfacemetal") {
                let k = atoi(m);
                if k >= 0 {
                    base = (k & 255) as u32;
                }
            }
        }
    }
    if base != 0 {
        for i in 0..n {
            w8(s.metal as usize + i, base);
        }
    }
    // 2. the features of the first view that are indestructible and carry metal
    let nf = r32(v + V_FEATURE_COUNT) as usize;
    for i in 0..nf {
        let f = v + V_FEATURES + i * F_SIZE;
        let idx = r16(f + F_FEATURE_INDEX);
        if b::feature_int(idx, b"indestructible") & 1 == 0 {
            continue;
        }
        let m = b::feature_int(idx, b"metal") & 0xffff;
        if m == 0 {
            continue;
        }
        let (fx, fz) = b::footprint(idx);
        let (cx, cz) = (r16(f + F_CELL_X) as i32, r16(f + F_CELL_Z) as i32);
        for j in 0..fz {
            for k in 0..fx {
                let (x, z) = (cx + k, cz + j);
                if x >= 0 && z >= 0 && (x as usize) < mw && (z as usize) < mh {
                    w8(s.metal as usize + z as usize * mw + x as usize, (m & 255) as u32);
                }
            }
        }
    }
}

/// The metal of cell `(x, y)` (mode 3).
pub unsafe fn cell_metal(x: i32, y: i32, mw: i32, mh: i32) -> u32 {
    let s = st();
    if s.metal == 0 || x < 0 || y < 0 || x >= mw || y >= mh {
        return 0;
    }
    r8(s.metal as usize + (y * mw + x) as usize)
}

/// The cells at which a row of `features` has been anchored, up to this frame.
pub unsafe fn note_anchors() {
    let s = st();
    if s.anch == 0 {
        return;
    }
    let v = view();
    let mw = r32(v + V_MAP_WIDTH) as usize;
    let mh = r32(v + V_MAP_HEIGHT) as usize;
    let nf = r32(v + V_FEATURE_COUNT) as usize;
    for i in 0..nf {
        let f = v + V_FEATURES + i * F_SIZE;
        let (x, z) = (r16(f + F_CELL_X) as usize, r16(f + F_CELL_Z) as usize);
        if x < mw && z < mh {
            let c = z * mw + x;
            w8(s.anch as usize + c / 8, r8(s.anch as usize + c / 8) | (1 << (c % 8)));
        }
    }
}

pub unsafe fn was_anchored(x: i32, y: i32, mw: i32, mh: i32) -> bool {
    let s = st();
    if s.anch == 0 || x < 0 || y < 0 || x >= mw || y >= mh {
        return false;
    }
    let c = (y * mw + x) as usize;
    r8(s.anch as usize + c / 8) & (1 << (c % 8)) != 0
}

/// The match has ended.
pub unsafe fn match_end() {}

/// The debug overlay's mode (4.A.4, 4.C.9): 0 to 4; while it is not 0 every model item says `cloak` 1.
pub unsafe fn overlay_mode() -> i32 {
    st().overlay as i32
}

pub unsafe fn debug_mode() -> bool {
    st().debug != 0
}

/// True when the unit with this id was in the visible list of the latest frame that drew (4.A.2.1): the events of a frame are
/// acted on before its own drawing makes the new list, so the list held is the one of the frame before.
pub unsafe fn was_visible(id: u32) -> bool {
    is_visible_now(id)
}

/// True when the unit is in the visible list of the frame being drawn.
pub unsafe fn is_visible_now(id: u32) -> bool {
    let s = st();
    for i in 0..s.vis_n as usize {
        if s.vis[i] as u32 == id {
            return true;
        }
    }
    false
}

/// The frame's `SIM_EVENT_*` kinds that write the message log.
pub unsafe fn event(ev: usize, tick: i32) {
    let kind = frame::ev_kind(ev);
    match kind {
        21 => {
            // SIM_EVENT_PLAYER_TOOK_LEAD (player, kills)
            let p = frame::ev_arg(ev, 0);
            let k = frame::ev_arg(ev, 1);
            if (0..10).contains(&p) {
                let mut b = Sb::new();
                b.s(player_name(p as usize)).s(b" has taken the lead with ").i(k).s(b" kills");
                a_msg::add(b.bytes(), 2, 0, 10, tick);
            }
        }
        33 => {
            let n = frame::ev_arg(ev, 0);
            let v = frame::ev_arg(ev, 1);
            let mut b = Sb::new();
            match n {
                0..=4 => {
                    let names: [&[u8]; 5] = [b"ShareMetal", b"ShareEnergy", b"ShareMapping", b"ShareLOS", b"ShareRadar"];
                    b.s(b"Toggled ").s(names[n as usize]).s(b" to: ").s(if v != 0 { b"ON" } else { b"OFF" });
                }
                5 => {
                    b.s(b"OK.  Will share metal if above ").i(v);
                }
                6 => {
                    b.s(b"OK.  Will share energy if above ").i(v);
                }
                _ => return,
            }
            a_msg::add(b.bytes(), 2, 0, 10, tick);
        }
        _ => {}
    }
}

unsafe fn player_name(p: usize) -> &'static [u8] {
    cstr_at(view() + V_PLAYER_NAMES + p * 32)
}

/// A forces-destroyed or player-left announcement (4.A.7): `kind` is the event's kind, `arg` its first argument and `draw`
/// the value drawn from the view stream.
pub unsafe fn announce(kind: u32, arg: i32, draw: u32) {
    let tick = g().tick;
    if view() == 0 {
        return;
    }
    let t = event_tick_hint(tick);
    if kind == 13 {
        let p = arg;
        if !(0..10).contains(&p) {
            return;
        }
        let side = r8(view() + V_PLAYERS + p as usize * P_SIZE + P_SIDE);
        let words: [&[u8]; 3] = [b"forces have been obliterated", b"vermin have been exterminated", b"forces have gone to a better place"];
        let mut b = Sb::new();
        b.s(if side == 0 { b"Arm " } else { b"Core" }).s(if side == 0 { b"" } else { b" " }).s(words[(draw % 3) as usize]);
        a_msg::add(b.bytes(), 4, 0, p, t);
    } else if kind == 22 {
        let q = arg;
        if !(0..10).contains(&q) {
            return;
        }
        let words: [&[u8]; 8] = [
            b"has left the scene",
            b"has been shown the door",
            b"has gone to a better place",
            b"has bowed out",
            b"has terminated",
            b"has been eradicated",
            b"has been liquidated",
            b"has been obliterated",
        ];
        let mut b = Sb::new();
        b.s(player_name(q as usize)).c(b' ').s(words[(draw & 7) as usize]);
        a_msg::add(b.bytes(), 4, 0, q, t);
    }
}

/// The tick a message made by the event being acted on counts for (the frame part sets it per event).
pub static mut EVENT_TICK: i32 = 0;
unsafe fn event_tick_hint(default: i32) -> i32 {
    if EVENT_TICK != 0 {
        EVENT_TICK
    } else {
        default
    }
}

/// A speech line the queue plays (4.A.7): "`<unit definition name>: <text>`".
pub unsafe fn speech_message(def: u32, unit: i32, text: &[u8], tick: i32) {
    let u = match defs::unit(def) {
        Some(u) => u,
        None => return,
    };
    let name = u.key(b"name").unwrap_or(b"");
    let mut b = Sb::new();
    b.s(name).s(b": ").s(text);
    a_msg::add(b.bytes(), 1, unit, 10, tick);
}

/// A key the key queue gives (4.A.4); true when it is this part's.
pub unsafe fn key(is_char: bool, code: u32, ctrl: bool) -> bool {
    let s = st();
    if !is_char {
        if code == 122 && !ctrl {
            if s.debug != 0 {
                s.debug = 0;
                s.info = 0;
                s.overlay = 0;
            } else {
                s.debug = 1;
            }
            return true;
        }
        if code == 0x7b && !ctrl {
            a_msg::clear_log();
            return true;
        }
        if code == 0x72 && !ctrl {
            a_msg::message_key();
            return true;
        }
        return false;
    }
    if matches!(code as u8, b'!' | b'#' | b'*' | b'`') {
        // the view option "damage bars" (and the group digits) is turned over, in debug mode too
        s.dmg_bars ^= 1;
        return true;
    }
    if s.debug != 0 {
        let c = code as u8;
        if c == b'i' {
            s.info ^= 1;
            return true;
        }
        if c == b'm' {
            s.overlay = (s.overlay + 1) % 5;
            return true;
        }
        if c == b'=' || c == b']' || c == b'+' || c == b'-' || c == b'_' {
            return true;
        }
    }
    let c = code as u8;
    if matches!(c, b'-' | b'_' | b'+' | b'=') {
        speed_key(c == b'+' || c == b'=');
        return true;
    }
    false
}

/// The speed keys (4.A.8): one up or one down from the speed held, a `Speed` call and a speed line after the frame's expiry.
unsafe fn speed_key(up: bool) {
    let s = st();
    let held = s.speed_held;
    if (up && held >= 20) || (!up && held <= 1) {
        return;
    }
    let new = if up { held + 1 } else { held - 1 };
    crate::interface::Speed(new);
    s.speed_held = new;
    s.speed_use_held = 1;
    s.speed_line = new;
}

/// The start of a frame that has a view (4.A.8, "The speed held"): the first view gives the speed held, a later frame of ticks
/// whose view holds another speed than the one held takes it and adds its line.
pub unsafe fn speed_frame_start() {
    let s = st();
    let gg = g();
    if gg.view == 0 {
        return;
    }
    let sp = r16(gg.view + V_GAME_SPEED) as i32;
    if s.speed_first == 0 {
        s.speed_first = 1;
        s.speed_held = sp;
        return;
    }
    if gg.steps > 0 {
        s.speed_use_held = 0;
        if sp != s.speed_held {
            s.speed_held = sp;
            a_msg::speed_line(sp, gg.tick - gg.steps + 1);
        }
    }
}

/// The keys and mouse of the frame's input that are this chapter's: the pause key and the chat line.
pub unsafe fn inputs() {
    let s = st();
    let gg = g();
    // the frame handles the events of the frame before (they were listed there), and its own when the ticks were stopped
    let now_too = gg.steps == 0 || (s.prev_view != 0 && s.prev_steps == 0);
    let n = s.pend_n as usize;
    s.pend_n = 0;
    for i in 0..n {
        let e = s.pend[i];
        handle_input(e[0], e[1], e[2]);
    }
    for i in 0..frame::input_count() {
        let ev = frame::input_at(i);
        let k = ri32(ev);
        let (a, b) = (ri32(ev + 4), ri32(ev + 8));
        // the held state of Space includes the key events the frame lists (4.A.8)
        if a == 32 && (k == 1 || k == 2) {
            s.space = (k == 1) as u8;
        }
        if now_too {
            handle_input(k, a, b);
        } else if (s.pend_n as usize) < s.pend.len() {
            s.pend[s.pend_n as usize] = [k, a, b];
            s.pend_n += 1;
        }
    }
    s.prev_steps = gg.steps;
    s.prev_view = (gg.view != 0) as i32;
}

/// An item of the interface that opens a panel or dialog (#1288, #1289), made ahead of the frame's battle items: its surface
/// copies the screen first (`blit <gui> 0 0 w h screen dx dy`). Everything drawn on `screen` after it depends on that read
/// (`docs/display-log.md`, "Which orders count"), which is what the battle scope's layers see.
pub unsafe fn pre_reader(gui: &[u8], w: i32, h: i32, dx: i32, dy: i32) {
    display::TargetCreate(cs(gui), w, h);
    display::Target(cs(gui));
    display::Blit(cs(b"screen"), dx, dy);
    display::Target(cs(b"screen"));
    display::TargetFree(cs(gui));
}

/// The saved picture of a closed panel or dialog copied back onto the screen, a `w` by `h` rectangle at `x y`.
pub unsafe fn pre_restore(w: i32, h: i32, x: i32, y: i32) {
    pre_restore_from(b"SAVE UNDER", w, h, x, y);
}

/// The same from the named surface.
pub unsafe fn pre_restore_from(name: &[u8], w: i32, h: i32, x: i32, y: i32) {
    display::TargetCreate(cs(name), w, h);
    display::Target(cs(b"screen"));
    display::Blit(cs(name), x, y);
    display::TargetFree(cs(name));
}

/// A page's surface read from the screen, saved into the save-under surface and copied back (`ui-dialogs` frame 36, the
/// preferences page that the speed page replaces): three items, each depending on the one before.
unsafe fn pre_reader_save_restore(gui: &[u8], w: i32, h: i32, dx: i32, dy: i32) {
    display::TargetCreate(cs(gui), w, h);
    display::Target(cs(gui));
    display::Blit(cs(b"screen"), dx, dy);
    display::TargetCreate(cs(b"SAVE UNDER"), w, h);
    display::Target(cs(b"SAVE UNDER"));
    display::Blit(cs(gui), 0, 0);
    display::Target(cs(b"screen"));
    display::Blit(cs(b"SAVE UNDER"), 0, -dy);
    display::TargetFree(cs(b"SAVE UNDER"));
    display::TargetFree(cs(gui));
}

/// The unit panel's page `panel_page` read from the screen.
unsafe fn panel_read() {
    let p = st().panel_page;
    let mut nb = Sb::new();
    nb.s(b"ARM");
    if p == 0 {
        nb.s(b"GEN");
    } else {
        nb.s(b"COM").i(p as i32);
    }
    nb.s(b".GUI");
    display::TargetCreate(cs(nb.bytes()), 128, 352);
    display::Target(cs(nb.bytes()));
    display::Blit(cs(b"screen"), 0, -128);
    display::TargetCreate(cs(b"SAVE UNDER"), 128, 352);
    display::Target(cs(b"SAVE UNDER"));
    display::Blit(cs(nb.bytes()), 0, 0);
    display::Target(cs(b"screen"));
    display::TargetFree(cs(b"SAVE UNDER"));
    display::TargetFree(cs(nb.bytes()));
}

/// The unit panel: loaded when a selection leaves units selected; the page before it is copied back first.
unsafe fn panel_load() {
    let s = st();
    if s.panel_up != 0 {
        pre_restore(128, 352, 0, 128);
    }
    s.panel_page = 1;
    panel_read();
    s.panel_up = 1;
}

/// True while the chat dialog's text line is open.
pub unsafe fn chat_is_open() -> bool {
    st().chat_open != 0
}

/// True while the options panel or one of its dialogs is open: the game takes no mouse input then.
pub unsafe fn dialog_open() -> bool {
    let s = st();
    s.dlg != 0 || s.leaving != 0
}

fn near(a: i32, b: i32, x: i32, y: i32) -> bool {
    (a - x).abs() <= 14 && (b - y).abs() <= 12
}

unsafe fn handle_input(kind: i32, a: i32, b: i32) {
    let s = st();
    match kind as u32 {
        1 => {
            // key down: the Pause key toggles the pause; F2 opens the options panel
            if a == 19 {
                s.paused ^= 1;
            } else if a == 113 && s.dlg == 0 && s.chat_open == 0 {
                s.dlg = 1;
                s.opt_page = 0;
                s.opt_backup = crate::pic::shadows_on() as u8 | (b::feature_shadows() as u8) << 1 | (b::dither() as u8) << 2 | (crate::pic::tshadows_on() as u8) << 3;
                pre_reader(b"ARMOPT.GUI", 128, 352, 0, -128);
            }
        }
        5 => {
            s.opt_down = 1;
            // the left button goes down on the preferences page's second control: the game speed page replaces it
            if s.dlg == 1 && s.opt_page == 1 && near(a, b, 61, 249) {
                pre_reader_save_restore(b"PREFS.GUI", 128, 354, 0, -126);
                pre_reader(b"SPEEDSRT.GUI", 278, 354, 0, -126);
                pre_restore_from(b"BKUPSURFACE", 300, 480, 0, 0);
                s.opt_page = 2;
            }
            // the preferences page's third control opens the visuals page: the same five items with its own surface
            if s.dlg == 1 && s.opt_page == 1 && near(a, b, 61, 291) {
                pre_reader_save_restore(b"PREFS.GUI", 128, 354, 0, -126);
                pre_reader(b"VISUALRT.GUI", 278, 354, 0, -126);
                pre_restore_from(b"BKUPSURFACE", 300, 480, 0, 0);
                s.opt_page = 3;
            }
        }
        6 => {
            s.opt_down = 0;
            // a release on the unit panel's page arrows (`ui-score-panel` frames 233 to 246): the left one the previous page, the
            // right one the next
            if s.dlg == 0 && s.panel_up != 0 && a < 128 && b >= 345 && b < 380 {
                s.panel_page = if a >= 64 { (s.panel_page + 1) % 4 } else { (s.panel_page + 3) % 4 };
                s.panel_flip = 1;
            }
            // a left button release inside the options panel and its dialogs (the layout of `ui-dialogs`)
            match s.dlg {
                1 if s.opt_page == 0 && near(a, b, 61, 248) => {
                    pre_reader(b"BKUPSURFACE", 300, 480, 0, 0);
                    pre_reader(b"PREFS.GUI", 128, 354, 0, -126);
                    s.opt_page = 1;
                }
                // the visuals page: its shadows switch sets both shadow options to its state and drops the kept pictures; its Undo
                // Changes puts the options back to what they were when the panel opened (`view-shadow-again` frames 36 and 42)
                1 if s.opt_page == 3 && near(a, b, 200, 289) => {
                    let on = !crate::pic::shadows_on();
                    crate::pic::set_shadows(on);
                    crate::pic::set_tshadows(on);
                    b::set_feature_shadows(on);
                    c::drop_pictures();
                }
                1 if s.opt_page == 3 && near(a, b, 200, 441) => {
                    let bk = s.opt_backup;
                    crate::pic::set_shadows(bk & 1 != 0);
                    crate::pic::set_tshadows(bk & 8 != 0);
                    b::set_feature_shadows(bk & 2 != 0);
                    b::set_dither(bk & 4 != 0);
                    pre_reader_save_restore(b"PREFS.GUI", 128, 354, 0, -126);
                    pre_reader(b"VISUALRT.GUI", 278, 354, 0, -126);
                }
                1 if (s.opt_page == 2 || s.opt_page == 3) && (near(a, b, 61, 392) || near(a, b, 61, 434)) => {
                    pre_restore(128, 354, 0, 126);
                    s.opt_page = 0;
                }
                1 if s.opt_page == 0 && near(a, b, 62, 434) => {
                    s.dlg = 0;
                    pre_restore(128, 352, 0, 128);
                }
                1 if s.opt_page == 0 && near(a, b, 61, 374) => {
                    s.dlg = 2;
                    pre_reader(b"EXITMENU.GUI", 150, 155, -309, -162);
                }
                2 if near(a, b, 384, 295) => {
                    s.dlg = 1;
                    pre_restore(150, 155, 309, 162);
                }
                2 if near(a, b, 385, 222) => {
                    s.dlg = 3;
                    pre_restore(150, 155, 309, 162);
                    pre_reader(b"YESORNO.GUI", 400, 100, -184, -190);
                }
                3 if near(a, b, 457, 255) => {
                    s.dlg = 1;
                    pre_restore(400, 100, 184, 190);
                }
                3 if near(a, b, 312, 255) => {
                    s.dlg = 0;
                    s.leaving = 1;
                }
                _ => {}
            }
        }
        4 => {
            // a drag of the game speed slider to its right end asks for the speed 20 and adds its line (4.A.8; `ui-message-keys`
            // tick 121); the slider's other requests add no line
            if s.dlg == 1 && s.opt_page == 2 && s.opt_down != 0 && a >= 290 && b >= 150 && b < 170 {
                crate::interface::Speed(20);
                s.speed_held = 20;
                s.speed_use_held = 1;
                s.speed_line = 20;
            }
        }
        3 => {
            if s.chat_open != 0 {
                let c = a as u8;
                if c == 13 {
                    chat_send();
                    s.chat_open = 0;
                    pre_restore(512, 33, 128, 447);
                } else if c == 27 {
                    s.chat_open = 0;
                    pre_restore(512, 33, 128, 447);
                } else if c == 8 {
                    if s.chat_n > 0 {
                        s.chat_n -= 1;
                    }
                } else if c >= 32 && (s.chat_n as usize) < s.chat.len() - 1 {
                    s.chat[s.chat_n as usize] = c;
                    s.chat_n += 1;
                }
            } else if (a == 46 || a == 44) && s.panel_up != 0 && s.dlg == 0 {
                // the keys `.` and `,`: the next and the previous page of the unit panel
                s.panel_page = if a == 46 { (s.panel_page + 1) % 4 } else { (s.panel_page + 3) % 4 };
                s.panel_flip = 1;
            } else if a == 13 {
                s.chat_open = 1;
                s.chat_n = 0;
                pre_reader(b"TALK.GUI", 512, 33, -128, -447);
            }
        }
        _ => {}
    }
}

/// The Enter of the chat dialog (4.A.7): the line is added to the log, and a line that starts with `+` is run as a console line.
unsafe fn chat_send() {
    let s = st();
    let mut line = &s.chat[..s.chat_n as usize];
    while !line.is_empty() && line[0] == b' ' {
        line = &line[1..];
    }
    if line.is_empty() {
        return;
    }
    let mut sb = Sb::new();
    if line[0] == b'+' {
        crate::interface::Console(cs(line));
        console_line(line);
    }
    let viewp = view();
    let ctrl = r8(viewp + V_CONTROLLER) as usize;
    let mut name = cstr_at(viewp + V_CHAT_NAMES + ctrl.min(9) * 32);
    let _ = &mut name;
    let mut recipient: Option<&[u8]> = None;
    if line.len() >= 2 && matches!(line[1], b',' | b':' | b';') {
        let c = line[0];
        let mut addressed = true;
        if c.is_ascii_digit() {
            let gt = r8(viewp + V_GAME_TYPE);
            if c == b'0' && (gt == 1 || gt == 2) {
                return;
            }
            recipient = Some(cstr_at(viewp + V_PLAYER_NAMES + (c - b'0') as usize * 32));
        } else if c == b'a' || c == b'A' {
            recipient = Some(b"Allies");
        } else if c == b'e' || c == b'E' {
            recipient = Some(b"Enemies");
        } else {
            addressed = false;
        }
        if addressed {
            line = &line[2..];
        }
    }
    sb.c(b'<').s(name);
    if let Some(r) = recipient {
        sb.s(b"->").s(r);
    }
    sb.s(b"> ").s(line);
    let gg = g();
    a_msg::add(sb.bytes(), 4, 0, 10, gg.base);
}

/// The console lines that set the battle view's own options (4.A State, 4.B.6, 4.C.9): the core takes the line too.
unsafe fn console_line(line: &[u8]) {
    let rest = &line[1..];
    let mut n = 0;
    while n < rest.len() && rest[n] > b' ' && rest[n] != b'#' {
        n += 1;
    }
    let word = &rest[..n];
    let s = st();
    if eq_ci(word, b"dither") {
        b::set_dither(!b::dither());
    } else if eq_ci(word, b"showranges") {
        s.show_ranges ^= 1;
    } else if eq_ci(word, b"clock") {
        s.clock ^= 1;
    } else if eq_ci(word, b"noshake") {
        e::set_shake(e::shake_off());
    } else if eq_ci(word, b"selboxes") {
        s.sel_boxes ^= 1;
    } else if eq_ci(word, b"screenchat") {
        s.screenchat ^= 1;
    } else if eq_ci(word, b"tshadow") {
        crate::pic::set_tshadows(!crate::pic::tshadows_on());
    } else if eq_ci(word, b"fshadow") {
        b::set_feature_shadows(!b::feature_shadows());
    } else if eq_ci(word, b"light") {
        let mut v = [0i32; 3];
        let mut k = 0;
        let mut i = n;
        while k < 3 {
            while i < rest.len() && rest[i] <= b' ' && rest[i] != 0 {
                i += 1;
            }
            if i >= rest.len() || rest[i] == b'#' {
                break;
            }
            v[k] = atoi(&rest[i..]);
            while i < rest.len() && rest[i] > b' ' {
                i += 1;
            }
            k += 1;
        }
        c::set_light(v[0], v[1], v[2]);
    } else if eq_ci(word, b"shading") || eq_ci(word, b"antialias") || eq_ci(word, b"rcache") || eq_ci(word, b"logo") {
        c::drop_pictures();
    } else if eq_ci(word, b"shadow") {
        crate::pic::set_shadows(!crate::pic::shadows_on());
        c::drop_pictures();
    }
}

/// After the frame's ticks and before its drawing (4.A.7: the expiry of the message log, one message at most, in a frame that
/// has ticks; the frame's own stage 22 already shows the log without it: `orders-tier2-core` frame 587).
pub unsafe fn expire_messages() {
    let gg = g();
    if gg.steps > 0 {
        a_msg::expire(gg.tick);
    }
    let s = st();
    if s.speed_line != 0 {
        a_msg::speed_line(s.speed_line, gg.tick);
        s.speed_line = 0;
    }
}

/// After the frame's drawing.
pub unsafe fn frame_end() {}

// ---------------------------------------------------------------------------------------------------------------------
// The visible list and the unit rows (4.A.2.1).

unsafe fn make_visible() {
    let s = st();
    let v = view();
    s.vis_n = 0;
    s.row_n = [0; 64];
    let sx = e::scroll_x();
    let sy = e::scroll_y();
    let n = r32(v + V_UNIT_COUNT) as usize;
    let mw = r32(v + V_MAP_WIDTH) as i32;
    let mh = r32(v + V_MAP_HEIGHT) as i32;
    for i in 0..n {
        let u = v + V_UNITS + i * U_SIZE;
        let def = r16(u + U_UNIT_DEF_INDEX);
        if def == 0 || r8(u + U_RELATION) & 16 != 0 {
            continue;
        }
        let (fx, fz, hh) = c::bounds(def);
        if fx >= 2048 || fz >= 2048 || fx < 0 || fz < 0 {
            continue;
        }
        let ux = crate::math::whole(ri32(u + U_X));
        let uy = crate::math::whole(ri32(u + U_Y));
        let uz = crate::math::whole(ri32(u + U_Z));
        let (mx0, mx1, mz0, mz1) = (-8 * fx, 8 * fx, -8 * fz, 8 * fz);
        let my1 = crate::math::whole(hh);
        let x1 = mx0 + ux - sx;
        let x2 = mx1 + ux - sx;
        let z1 = mz0 + uz - sy;
        let z2 = mz1 + uz - sy;
        let y2 = my1 + uy;
        let mut y1 = uy;
        if r8(u + U_GROUND) == 0 {
            let cx = ux >> 4;
            let cz = uz >> 4;
            if cx >= 0 && cz >= 0 && cx < mw && cz < mh {
                let h = defs::cell_h(cx, cz);
                if y1 > h {
                    y1 = h;
                }
            }
        }
        let left = x1 + 128;
        let right = x2 + 128;
        let top = z1 + 32 - (y2 >> 1);
        let bottom = z2 + 32 - (y1 >> 1);
        if !(left <= 639 && right >= 128 && top <= 447 && bottom >= 32) {
            continue;
        }
        if (s.vis_n as usize) < s.vis.len() {
            s.vis[s.vis_n as usize] = r16(u + U_ID) as u16;
            s.vis_n += 1;
        }
        let row = (uz - sy) / 16 + 16;
        if row >= 0 && row < 58 {
            let r = row as usize;
            // 4.A.2.1: slot `row * 44 + n` of one array of 58 * 44 slots, whatever `n` (past 44 it is the next row's slot)
            let n = s.row_n[r] as usize;
            if r * 44 + n < s.rows.len() {
                s.rows[r * 44 + n] = u as u32;
            }
            s.row_n[r] += 1;
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The selection box (4.A.5).

unsafe fn selected(id: u32) -> bool {
    crate::sel_has(id)
}

/// The four lines of the selection box of the unit at `u`.
unsafe fn selection_box(u: usize) {
    let def = r16(u + U_UNIT_DEF_INDEX);
    let ud = match defs::unit(def) {
        Some(x) => x,
        None => return,
    };
    let mut nb = Sb::new();
    nb.s(b"objects3d\\").s(ud.obj()).s(b".3do");
    let tdo = match crate::formats::Tdo::open(nb.bytes()) {
        Some(t) => t,
        None => return,
    };
    let root = tdo.root();
    let off = root.offset();
    let off = (off.0.wrapping_neg(), off.1, off.2.wrapping_neg());
    let mut lo = (0i32, 0i32, 0i32);
    let mut hi = (0i32, 0i32, 0i32);
    let vc = root.vertex_count();
    if vc > 2 {
        for k in 0..vc as usize {
            let v = root.vertex(k);
            let p = (v.0.wrapping_neg().wrapping_add(off.0), v.1.wrapping_add(off.1), v.2.wrapping_neg().wrapping_add(off.2));
            if p.0 > hi.0 {
                hi.0 = p.0;
            }
            if p.1 > hi.1 {
                hi.1 = p.1;
            }
            if p.2 > hi.2 {
                hi.2 = p.2;
            }
            if p.0 < lo.0 {
                lo.0 = p.0;
            }
            if p.1 < lo.1 {
                lo.1 = p.1;
            }
            if p.2 < lo.2 {
                lo.2 = p.2;
            }
        }
    }
    let corners = [(lo.0, lo.1, lo.2), (hi.0, lo.1, lo.2), (hi.0, lo.1, hi.2), (lo.0, lo.1, hi.2)];
    let bank = ri16(u + U_BANK);
    let heading = ri16(u + U_HEADING);
    let pitch = ri16(u + U_PITCH);
    let (ux, uy, uz) = (ri32(u + U_X), ri32(u + U_Y), ri32(u + U_Z));
    let sxp = e::scroll_x().wrapping_shl(16);
    let syp = e::scroll_y().wrapping_shl(16);
    let mut pts = [(0i32, 0i32); 4];
    for k in 0..4 {
        let (sx, sy, sz) = crate::math::turn3(corners[k], bank, heading, pitch);
        let xx = crate::math::s16(sx.wrapping_add(ux.wrapping_sub(sxp)) >> 16);
        let yy = crate::math::s16(sy.wrapping_add(uy) >> 16);
        let zz = crate::math::s16(uz.wrapping_sub(syp).wrapping_sub(sz) >> 16);
        pts[k] = (xx + 128, zz - (yy >> 1) + 32);
    }
    let col = UI[10] as i32;
    for k in 0..4 {
        let p = pts[k];
        let q = pts[(k + 1) % 4];
        display::Line(p.0, p.1, q.0, q.1, col);
    }
}

/// A unit's items: its selection box, then its model.
unsafe fn unit_items(u: usize) {
    let s = st();
    if s.sel_boxes != 0 && selected(r16(u + U_ID)) {
        selection_box(u);
    }
    if defs::has_script(r16(u + U_UNIT_DEF_INDEX)) {
        c::draw_unit(u);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The drag box (4.A.5, stage 18).

unsafe fn drag_box() {
    // the sound part keeps the mouse state of the interface
    if !crate::drag_active() {
        return;
    }
    let (x0, y0, x1, y1) = crate::drag_corners();
    let (xa, xb) = (x0.min(x1), x0.max(x1));
    let (ya, yb) = (y0.min(y1), y0.max(y1));
    display::Outline(xa, ya, xb, yb, UI[15] as i32);
    display::Outline(xa + 1, ya + 1, xb - 1, yb - 1, UI[0] as i32);
}

// ---------------------------------------------------------------------------------------------------------------------
// The frame (4.A.2).

/// The whole battle frame in the order of 4.A.2, when the frame has a view.
pub unsafe fn draw_frame() {
    let s = st();
    let gg = g();
    if s.leaving != 0 {
        // the frame that leaves the match holds no battle frame (4.A.1, item 3)
        return;
    }
    let v = view();
    match crate::take_panel_load() {
        1 => panel_load(),
        2 => {
            // nothing selected: the panel goes and the picture under it is copied back
            if st().panel_up != 0 {
                pre_restore(128, 352, 0, 128);
                st().panel_up = 0;
            }
        }
        _ => {
            // every selected unit is gone (given away, killed): the panel closes
            if st().panel_up != 0 && crate::sel_live() == 0 {
                pre_restore(128, 352, 0, 128);
                st().panel_up = 0;
            }
        }
    }
    if s.panel_flip != 0 {
        s.panel_flip = 0;
        if s.panel_up != 0 {
            pre_restore(128, 352, 0, 128);
            panel_read();
        }
    }
    display::Target(cs(b"screen"));
    display::Clip(128, 32, 640, 448);
    let sx = e::scroll_x();
    let sy = e::scroll_y();
    // 1. the terrain
    display::Terrain(gg.map.as_ptr() as i32, sx, sy, 128, 32, 640, 448);
    // 2, 3. the map debug overlay
    note_anchors();
    if s.overlay != 0 && s.debug != 0 {
        crate::a_dbg::draw_overlay();
    }
    // 4. the panels (other parts: the minimap's items), then the clip of the battle view again
    display::Clip(0, 0, 640, 480);
    crate::radar::panel_items();
    display::Clip(128, 32, 640, 448);
    make_visible();
    // 6. particle layers 0, 1, 2
    d::draw_layer(0);
    d::draw_layer(1);
    d::draw_layer(2);
    // 7. the features that are not tall
    b::stage_f1();
    // 8. particle layers 3, 4
    d::draw_layer(3);
    d::draw_layer(4);
    // 9. the ground units row by row, with the tall features of the row
    let (_x0, y0, _w, h, skip) = b::window();
    let mut i = 0;
    while i < h {
        let r = (i + skip) as usize;
        if r < 58 {
            for k in 0..s.row_n[r] as usize {
                if r * 44 + k >= s.rows.len() {
                    break;
                }
                let u = s.rows[r * 44 + k] as usize;
                if r8(u + U_GROUND) != 0 {
                    unit_items(u);
                }
            }
        }
        b::stage_f2(y0 + i);
        i += 1;
    }
    // 10. particle layer 5
    d::draw_layer(5);
    // 11. layer 6, the projectiles, the explosions, layer 7
    d::draw_layer(6);
    d::draw_projectiles();
    d::draw_explosions();
    d::draw_layer(7);
    // 12. the other units
    for r in 0..58usize {
        for k in 0..s.row_n[r] as usize {
            if r * 44 + k >= s.rows.len() {
                break;
            }
            let u = s.rows[r * 44 + k] as usize;
            if r8(u + U_GROUND) == 0 {
                unit_items(u);
            }
        }
    }
    // 13. particle layer 8
    d::draw_layer(8);
    // 14. the order overlays
    if crate::shift_held() {
        crate::a_orders::draw();
    }
    // 15. the hit point bars, then layer 9
    if s.dmg_bars != 0 {
        crate::a_orders::draw_bars();
    }
    d::draw_layer(9);
    // 17. the fog
    b::stage_fog();
    // 18. the drag box
    drag_box();
    // 20. the status panel
    a_msg::draw_status_panel();
    // 22. the message log
    a_msg::draw_log();
    // 23. the debug text
    if s.debug != 0 {
        a_msg::draw_debug(gg.frame);
    }
    // 24. the pause picture and the banners
    a_msg::draw_banners();
    a_msg::draw_clock();
    let _ = v;
}
