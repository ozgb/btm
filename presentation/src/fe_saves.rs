//! btm's saved games (the `mp` build only): the screens of frontend spec 4.G.8 over the import group `saves`, what a save keeps for
//! the module, and what a load does to the module. The core writes and reads the files (specs/saved-games.md).
//! A child of `fe_save`, whose dialog helpers it uses.

use super::*;
use crate::saves;

/// The codes of `Save` and `Load`.
const BAD_FILE: i32 = 1;

/// A row of `List`: the name, the game type, the players, the difficulty, the time, the side, the mission and the map.
const ENT: usize = 256;
const E_TYPE: usize = 32;
const E_PLAYERS: usize = 36;
const E_DIFF: usize = 40;
const E_TIME: usize = 44;
const E_SIDE: usize = 48;
const E_MISSION: usize = 80;
const E_MAP: usize = 144;
/// The listed saves are kept where the limit lists' files are (a btm run has no limit lists).
const LIST: usize = FILES;
const _: () = assert!(FILE_MAX * ENT <= FILE_MAX * FILE_ENT);

/// The most that `Keep` takes, and its layout's version.
const KEPT: usize = 1024;
const VERSION: u32 = 1;

/// What stays from the click to the end of the frame, and the strings a match record points to.
#[repr(C)]
struct S {
    /// 1 when a load was accepted: the module goes to the loading screen at the end of the frame.
    loading: i32,
    /// 1 once the main menu has opened.
    menu_seen: i32,
    /// 1 from an accepted load to the loaded match's first view.
    restoring: i32,
    /// The loaded row.
    row: [u8; ENT],
    /// The record of the end mission screen's save, and its map.
    next: [u8; 320],
    next_map: [u8; 128],
    /// The record of a loaded match, and its strings.
    rec: [u8; 320],
    camp: [u8; 64],
    map: [u8; 128],
    sides: [[u8; 32]; 10],
}

const AT: usize = R_FE + 0x2C_8000;
const _: () = assert!(FILES + FILE_MAX * FILE_ENT <= AT && AT + core::mem::size_of::<S>() <= ROWS_L);

unsafe fn k() -> &'static mut S {
    &mut *(AT as *mut S)
}

/// The core's reason for the last save or load that was not done, in a message box; false when it gives none.
unsafe fn say_why() -> bool {
    let m = tmp_mark();
    let p = tmp_alloc(256);
    let n = saves::Why(p as i32, 255);
    let said = n > 0 && n <= 255;
    if said {
        msg(bytes(p, n as usize), 320);
    }
    tmp_release(m);
    said
}

/// The main menu opens. The first opening after the module's `Load` says why, when the session is here because a saved game could
/// not be restored (4.G.8).
pub unsafe fn menu_opened() {
    let k = k();
    if k.menu_seen == 0 {
        k.menu_seen = 1;
        if g().at_menus != 0 {
            say_why();
        }
    }
}

/// The message of `Save` or `Load` that answered `code`: the core's reason, the original's words for a file that is no saved game.
unsafe fn refused(code: i32) {
    if code == BAD_FILE {
        return msg(t!("Invalid savegame file"), 320);
    }
    if !say_why() {
        msg(t!("btm can't do that with this saved game."), 320);
    }
}

/// The text of a fixed field of a row.
unsafe fn field(at: usize, cap: usize) -> &'static [u8] {
    let b = bytes(at, cap);
    let mut n = 0;
    while n < cap && b[n] != 0 {
        n += 1;
    }
    &b[..n]
}

// ---------------------------------------------------------------------------------------------------------------------
// The screens.

/// The list is read again: the rows of `GAMES` and their names. The number of rows.
unsafe fn refill(l: &mut Layer) -> usize {
    let m = tmp_mark();
    let mut n = 0usize;
    let len = saves::List(LIST as i32, (FILE_MAX * ENT) as i32);
    if len > 0 {
        let len = len as usize;
        if len > FILE_MAX * ENT {
            // more than the list holds: the newest
            let p = tmp_alloc(len);
            if saves::List(p as i32, len as i32) == len as i32 {
                copy(LIST, p, FILE_MAX * ENT);
                n = FILE_MAX;
            }
        } else {
            n = len / ENT;
        }
    }
    tmp_release(m);
    for i in 0..n {
        let name = field(LIST + i * ENT, 31);
        zero(ROWS_L + i * 32, 32);
        copy(ROWS_L + i * 32, name.as_ptr() as usize, name.len());
    }
    st().n_files = n as i32;
    games_fill(l, n);
    n
}

/// Two digits.
unsafe fn two(s: &mut Sb, v: i32) {
    if v < 10 {
        s.c(b'0');
    }
    s.i(v);
}

/// The selected row's description, picture and summary (4.G.8, "What the selected row shows").
#[inline(never)]
unsafe fn show(l: &mut Layer) {
    games_rule(l);
    let s = st();
    let sel = s.list_seen;
    let row = if sel >= 0 && sel < s.n_files { LIST + sel as usize * ENT } else { 0 };
    let mut kind = Sb::new();
    let mut time = Sb::new();
    let (mut mission, mut side, mut diff): (&[u8], &[u8], &[u8]) = (b"", b"", b"");
    let mut map: &[u8] = b"";
    if row != 0 {
        let players = ri32(row + E_PLAYERS);
        if players == 0 {
            kind.s(t!("???"));
        } else if ri32(row + E_TYPE) == 1 {
            kind.s(t!("Single"));
        } else {
            kind.s(t!("Skirmish (")).i(players).s(t!(" players)"));
        }
        let t = ri32(row + E_TIME).max(0);
        two(&mut time, t / 108000);
        time.c(b':');
        two(&mut time, t / 1800 % 60);
        time.c(b':');
        two(&mut time, t / 30 % 60);
        mission = field(row + E_MISSION, 64);
        side = field(row + E_SIDE, 32);
        diff = match ri32(row + E_DIFF) {
            0 => t!("Easy"),
            1 => t!("Medium"),
            _ => t!("Hard"),
        };
        map = field(row + E_MAP, 63);
    } else if let Some(i) = gui::find_exact(l, t!("GAMENAME")) {
        gui::set_text(l, i, b"", false);
    }
    set_txt(l, t!("GAMETYPE"), kind.bytes());
    set_txt(l, t!("MISSION"), mission);
    set_txt(l, t!("TIME"), time.bytes());
    set_txt(l, t!("SIDE"), side);
    set_txt(l, t!("DIFF"), diff);
    let mut drawn = false;
    if !map.is_empty() {
        if let Some(i) = gui::find_exact(l, t!("RADAR")) {
            // the picture is made for the hot spot `MAPPIC`, so the hot spot takes that name while it is made
            gad(l, i).set_name(t!("MAPPIC"));
            gad(l, i).hotspot_pic = 0;
            map_picture(l, map);
            drawn = gad(l, i).hotspot_pic != 0;
            gad(l, i).set_name(t!("RADAR"));
        }
    }
    set_active(l, t!("RADAR"), drawn);
    gui::w().changed = 1;
}

/// The load (`save` false) or the save screen. Always true: it takes the place of the screen that reads no saved game.
#[inline(never)]
pub unsafe fn open(save: bool) -> bool {
    let can = saves::Can();
    if save && (can & 1 == 0 || fe().mode == MODE_MATCH && can & 2 == 0) {
        msg(t!("btm can't save this game. Your game was not saved."), 320);
        return true;
    }
    let modes = if save { gui::M_DIM | gui::M_NOBG } else { gui::M_DIM | gui::M_CENTRED | gui::M_NOBG };
    if !gui::open(t!("LOADGAME.GUI"), modes, gui::LK_FE) {
        return true;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return true,
    };
    backing_target(l, if save { t!("DSAVEGAME2.PCX") } else { t!("DLOADGAME2.PCX") });
    st().load_flag = !save as i32;
    let n = refill(l);
    if !save && n == 0 {
        gui::close_top();
        msg(t!("There are no saved games to choose from"), 320);
        return true;
    }
    set_active(l, t!("DELETE"), save && n > 0);
    if save {
        if let Some(g) = by(l, t!("GAMENAME")) {
            g.attribs |= 2;
        }
    } else {
        set_active(l, t!("SaveGame"), false);
        set_active(l, t!("GAMENAME"), false);
    }
    show(l);
    if save {
        focus_input(l, t!("GAMENAME"));
    }
    gui::w().key_commands = 1;
    open_done(l);
    true
}

/// The selected row changed.
pub unsafe fn check(l: &mut Layer) {
    if l.is(t!("LOADGAME.GUI")) && by(l, t!("GAMES")).map(|g| g.sel).unwrap_or(-1) != st().list_seen {
        show(l);
    }
}

/// A gadget of `LOADGAME.GUI` was selected: `Some(true)` when the layer stays. Always some.
#[inline(never)]
pub unsafe fn selected(l: &mut Layer, gi: usize) -> Option<bool> {
    let name = gad(l, gi).name();
    if name == t!("CANCEL") {
        play(t!("PREVIOUS"));
        return Some(false);
    }
    let s = st();
    let save = s.load_flag == 0;
    let sel = by(l, t!("GAMES")).map(|g| g.sel).unwrap_or(-1);
    let row = if sel >= 0 && sel < s.n_files { LIST + sel as usize * ENT } else { 0 };
    if name == t!("LOAD") || name == t!("GAMES") || save && name == t!("GAMENAME") {
        if save {
            let text: &[u8] = match gui::find_exact(l, t!("GAMENAME")) {
                Some(i) => gad(l, i).text(),
                None => b"",
            };
            let code = write(text);
            if code == 0 {
                play(t!("SMLBUTTON"));
                return Some(false);
            }
            refused(code);
        } else if row != 0 {
            let name = field(row, 31);
            let code = saves::Load(name.as_ptr() as i32, name.len() as i32);
            if code == 0 {
                play(t!("SMLBUTTON"));
                let k = k();
                copy(k.row.as_mut_ptr() as usize, row, ENT);
                k.loading = 1;
                return Some(false);
            }
            refused(code);
        }
    } else if name == t!("DELETE") && save && row != 0 {
        play(t!("SMALLBUTTON"));
        let name = field(row, 31);
        saves::Delete(name.as_ptr() as i32, name.len() as i32);
        let n = refill(l);
        set_active(l, t!("DELETE"), n > 0);
        show(l);
    }
    gui::w().hot = -1;
    Some(true)
}

// ---------------------------------------------------------------------------------------------------------------------
// Saving: the record and what is kept.

/// Saves under `name` the match that runs, or, on the end mission screen, the start of the selected mission. The code of `Save`.
#[inline(never)]
unsafe fn write(name: &[u8]) -> i32 {
    let mut rec = 0usize;
    let mut mission = -1;
    if fe().mode == MODE_END {
        for i in 0..gui::count() {
            let l = gui::layer(i);
            if let Some(m) = gui::find_exact(l, t!("Missions")) {
                mission = gad(l, m).sel;
            }
        }
        rec = next_record(mission);
    }
    let m = tmp_mark();
    let p = tmp_alloc(KEPT);
    let n = keep(p, rec, mission);
    saves::Keep(p as i32, n as i32);
    tmp_release(m);
    let (x, z) = if rec == 0 { (crate::e::SCROLL[0], crate::e::SCROLL[1]) } else { (0, 0) };
    saves::Save(name.as_ptr() as i32, name.len() as i32, x, z, rec as i32)
}

/// The `PresentationMatch` of mission `n` of the campaign, as the briefing's `Start` makes it (4.B.9).
#[inline(never)]
unsafe fn next_record(n: i32) -> usize {
    let k = k();
    let rec = k.next.as_mut_ptr() as usize;
    zero(rec, 320);
    wi32(rec, 1);
    wi32(rec + 4, crate::fe_camp::campaign().0.as_ptr() as i32);
    k.next_map = [0; 128];
    strcopy(&mut k.next_map, crate::fe_skirm::settings_map());
    wi32(rec + 8, k.next_map.as_ptr() as i32);
    wi32(rec + 12, fe().difficulty);
    wi32(rec + 28, n.max(0) + 1);
    rec
}

/// Writes into the `KEPT` bytes at `p`.
struct Out {
    p: usize,
    n: usize,
}

impl Out {
    unsafe fn byte(&mut self, v: u32) {
        if self.n < KEPT {
            w8(self.p + self.n, v);
            self.n += 1;
        }
    }
    unsafe fn bytes(&mut self, b: &[u8]) {
        for &c in b {
            self.byte(c as u32);
        }
    }
    /// A string of at most `max` bytes, with its length before it.
    unsafe fn text(&mut self, b: &[u8], max: usize) {
        let b = &b[..b.len().min(max)];
        self.byte(b.len() as u32);
        self.bytes(b);
    }
}

/// What a load needs that the core does not restore: version, side, difficulty, the kind of the map's file name, the mission, the
/// mission status table, the match's map and file, and the match record with its strings. `next` is the record of the next mission
/// and `sel` that mission, or 0 for the match that runs.
#[inline(never)]
unsafe fn keep(p: usize, next: usize, sel: i32) -> usize {
    let gg = g();
    let mut o = Out { p, n: 0 };
    let (camp, mission) = crate::fe_camp::campaign();
    let (side, diff, mission) = if next != 0 { (fe().side & 1, fe().difficulty, sel) } else { (gg.side, gg.difficulty, mission) };
    o.byte(VERSION);
    o.byte(side as u32);
    o.byte(diff as u32);
    o.byte(if next != 0 { 1 } else { gg.file_kept as u32 });
    o.byte(mission.clamp(0, 255) as u32);
    let status = crate::fe_end::en().status;
    o.bytes(&status);
    let settings = crate::fe_skirm::settings_map();
    if next != 0 {
        o.text(settings, 127);
        o.text(crate::fe_camp::mission_file(sel), 127);
    } else {
        o.text(field(gg.map.as_ptr() as usize, 128), 127);
        o.text(field(gg.map_file.as_ptr() as usize, 128), 127);
    }
    let rec = if next != 0 { Some(next) } else { crate::fe_opt::kept_record() };
    let rec = match rec {
        Some(r) => r,
        None => {
            o.byte(0);
            return o.n;
        }
    };
    o.byte(1);
    o.bytes(bytes(rec, 320));
    let text = |at: usize| -> &'static [u8] {
        let p = r32(at) as usize;
        if p == 0 {
            b""
        } else {
            cstr_at(p)
        }
    };
    o.text(if camp.is_empty() || r32(rec) != 1 { text(rec + 4) } else { camp }, 63);
    o.text(text(rec + 8), 127);
    for i in 0..(r32(rec + 36) as usize).min(10) {
        o.text(text(rec + 44 + i * 24 + 4), 31);
    }
    o.n
}

// ---------------------------------------------------------------------------------------------------------------------
// Loading.

/// Reads the kept bytes; `None` from any read past their end.
struct In {
    p: usize,
    len: usize,
    n: usize,
}

impl In {
    unsafe fn take(&mut self, k: usize) -> Option<&'static [u8]> {
        if k > self.len - self.n {
            return None;
        }
        let b = bytes(self.p + self.n, k);
        self.n += k;
        Some(b)
    }
    unsafe fn byte(&mut self) -> Option<u32> {
        self.take(1).map(|b| b[0] as u32)
    }
    unsafe fn text(&mut self, max: usize) -> Option<&'static [u8]> {
        let n = self.byte()? as usize;
        if n > max {
            return None;
        }
        self.take(n)
    }
}

fn set<const N: usize>(dst: &mut [u8; N], s: &[u8]) {
    *dst = [0; N];
    let n = s.len().min(N - 1);
    dst[..n].copy_from_slice(&s[..n]);
}

/// Puts back what `keep` kept. Nothing changes when the bytes are not whole or a number is out of range.
#[inline(never)]
unsafe fn restore(p: usize, len: usize) -> Option<()> {
    let mut i = In { p, len, n: 0 };
    if i.byte()? != VERSION {
        return None;
    }
    let (side, diff, file_kept, mission) = (i.byte()?, i.byte()?, i.byte()?, i.byte()?);
    if side > 9 || diff > 2 || file_kept > 2 || mission as usize >= crate::fe_camp::NM {
        return None;
    }
    let status = i.take(26)?;
    let map = i.text(127)?;
    let map_file = i.text(127)?;
    let has_rec = i.byte()?;
    let mut rec: &[u8] = b"";
    let (mut camp, mut rec_map): (&[u8], &[u8]) = (b"", b"");
    let mut sides: [&[u8]; 10] = [b""; 10];
    let mut n = 0usize;
    if has_rec != 0 {
        rec = i.take(320)?;
        let kind = u32::from_le_bytes([rec[0], rec[1], rec[2], rec[3]]);
        n = u32::from_le_bytes([rec[36], rec[37], rec[38], rec[39]]) as usize;
        if kind < 1 || kind > 2 || n > 10 {
            return None;
        }
        camp = i.text(63)?;
        rec_map = i.text(127)?;
        for s in sides.iter_mut().take(n) {
            *s = i.text(31)?;
        }
    }
    let gg = g();
    gg.side = side as i32;
    gg.difficulty = diff as i32;
    gg.map = [0; 256];
    gg.map[..map.len()].copy_from_slice(map);
    gg.map_file = [0; 256];
    gg.map_file[..map_file.len()].copy_from_slice(map_file);
    gg.file_kept = file_kept as _;
    let st = &mut crate::fe_end::en().status;
    for (d, &c) in st.iter_mut().zip(status) {
        *d = if c == b'W' || c == b'L' || c == b'U' { c } else { 0 };
    }
    st[25] = 0;
    fe().difficulty = diff as i32;
    if has_rec == 0 {
        crate::fe_opt::forget_record();
        return Some(());
    }
    let k = k();
    set(&mut k.camp, camp);
    set(&mut k.map, rec_map);
    let r = k.rec.as_mut_ptr() as usize;
    copy(r, rec.as_ptr() as usize, 320);
    let campaign = r32(r) == 1;
    wi32(r + 4, if camp.is_empty() { 0 } else { k.camp.as_ptr() as i32 });
    wi32(r + 8, k.map.as_ptr() as i32);
    wi32(r + 36, n as i32);
    for j in 0..10 {
        let at = r + 44 + j * 24 + 4;
        if j < n {
            set(&mut k.sides[j], sides[j]);
            wi32(at, k.sides[j].as_ptr() as i32);
        } else if 44 + j * 24 + 24 <= 320 {
            wi32(at, 0);
        }
    }
    crate::fe_opt::keep_record(r);
    if campaign {
        fe().side = side as i32 & 1;
        crate::fe_camp::restore_campaign(field(k.camp.as_ptr() as usize, 64), mission as i32);
        crate::fe_end::en().mission = mission as i32;
    }
    Some(())
}

/// The end of the frame in which a load was accepted: the match or the menus are left, and the module is as an accepted `StartMatch`
/// leaves it (4.A.6), so that the loading screen and the battle follow.
#[inline(never)]
pub unsafe fn after_frame() {
    let k = k();
    if k.loading == 0 {
        return;
    }
    k.loading = 0;
    k.restoring = 1;
    let in_match = fe().mode == MODE_MATCH;
    while gui::count() > 0 {
        gui::close_top();
    }
    if crate::cap::on() {
        crate::cap::end();
    }
    gui::w().key_commands = 0;
    crate::ui::fe_clear_input();
    crate::fe_end::en().state = -1;
    if in_match {
        // the match is left (4.F.1) without the sounds and the lost mission of a player who gives up
        crate::d::match_end();
        crate::interface::LeaveMatch();
        crate::screen::set(crate::screen::MENU_W, crate::screen::MENU_H);
    }
    // the loaded row, for a save that keeps nothing
    let row = k.row.as_ptr() as usize;
    {
        let gg = g();
        gg.difficulty = ri32(row + E_DIFF).clamp(0, 2);
        gg.side = eq_ci(field(row + E_SIDE, 32), t!("CORE")) as i32;
        let map = field(row + E_MAP, 63);
        gg.map = [0; 256];
        gg.map[..map.len()].copy_from_slice(map);
        gg.map_file = gg.map;
        gg.file_kept = if ri32(row + E_TYPE) == 1 { 1 } else { 2 };
    }
    let m = tmp_mark();
    let p = tmp_alloc(KEPT);
    let n = saves::Kept(p as i32, KEPT as i32);
    if n > 0 && n as usize <= KEPT {
        let _ = restore(p, n as usize);
    }
    tmp_release(m);
    set_game_palette();
    crate::ui::unpause_for_match();
    crate::music::match_started();
    {
        let gg = g();
        gg.left = 0;
        gg.from_save = 0;
        // nothing of a match before this one is kept: the loaded match's first frames make its state
        gg.tables = 0;
        gg.in_match = 0;
        gg.ending = 0;
    }
    blank();
    begin_loading(true);
}

/// Whether the frames are a loaded game's loading frames: the battle's state is made in the first of them, with or without events
/// of tick 0 (a save's load sends none of the match's start), so that what it does send, the radar's pictures, finds the state.
pub unsafe fn loading() -> bool {
    k().restoring != 0
}

/// A match's first frame with a view: a save gives the camera's place, and what `PresentationLoad.fromSave` turns on (4.G.8).
pub unsafe fn first_view() {
    k().restoring = 0;
    let m = tmp_mark();
    let p = tmp_alloc(12);
    if saves::Loaded(p as i32, 12) == 12 && ri32(p) > 0 {
        let gg = g();
        gg.from_save = 1;
        gg.camera_x = ri32(p + 4);
        gg.camera_z = ri32(p + 8);
    }
    tmp_release(m);
}
