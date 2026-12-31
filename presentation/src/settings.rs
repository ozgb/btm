//! The player's settings between runs (specs/presentation-frontend.md, 4.D.11), in the multiplayer build only: the one block the module
//! gives the host program to keep, through the import group `settings`. What is in it, when it is written and what is checked when it
//! is read are the spec's; the values themselves live where they always did.
//!
//! The block is one for every instance of the module: a match between people runs a second one, which reads it at its `Load` and may
//! write it, and the menus' instance takes what it finds changed at the start of its next frame.

use crate::fe::{fe, MODE_LOADING};
use crate::fe_skirm::Settings;
use crate::gui::Layer;
use crate::mem::{g, zero, R_FE};
use crate::{a, b, dlg, fe_camp, fe_end, fe_opt, fe_skirm, interface, keeper, music, pic, screen, ui};

const VERSION: i32 = 1;
/// The sections that have been written (`Block::has`).
pub const OPTIONS: i32 = 1;
pub const SKIRMISH: i32 = 2;
const CAMPAIGN: i32 = 4;

/// The option values of 4.D.2, the display size with the size the host gave when it was picked, and the tracks' categories.
#[repr(C)]
#[derive(Clone, Copy)]
struct Options {
    itype: i32,
    lines: i32,
    scroll: i32,
    scroll_speed: i32,
    speed: i32,
    effects: i32,
    mode: i32,
    speech: i32,
    chat: i32,
    chat_text: i32,
    ack: i32,
    build: i32,
    music_volume: i32,
    cd: i32,
    order: i32,
    locked: i32,
    track: i32,
    gamma: i32,
    antialias: i32,
    shading: i32,
    shadows: i32,
    unit_shadows: i32,
    feature_shadows: i32,
    fog: i32,
    width: i32,
    height: i32,
    host_width: i32,
    host_height: i32,
    categories: [u8; 104],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Campaign {
    side: i32,
    difficulty: i32,
    /// The mission to go on with.
    mission: i32,
    name: [u8; 64],
    /// 25 mission marks, then three 0s.
    marks: [u8; 28],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Block {
    version: i32,
    has: i32,
    any_mission: i32,
    options: Options,
    skirmish: Settings,
    campaign: Campaign,
}

const LEN: usize = core::mem::size_of::<Block>();
const _: () = assert!(LEN == 860);

#[repr(C)]
struct State {
    /// The block as this instance last read or wrote it, and the room a read goes to.
    block: Block,
    read: Block,
    /// The display size of `PresentationLoad`.
    host: [i32; 2],
    /// The display size the player picked, and whether this run changed the pick.
    picked: [i32; 2],
    touched: i32,
    /// `picked` and `touched` as the panel's backup has them.
    backup: ([i32; 2], i32),
    /// The new game screen has opened; it has the stored campaign to select.
    opened: i32,
    select: i32,
    /// The match that is loading was started by the menus.
    menus_match: i32,
    /// The host has yet to be told the screen's size.
    announce: i32,
}

const AT: usize = R_FE + 0xE_0000;
const _: () = assert!(core::mem::size_of::<State>() <= 0x1_0000);

unsafe fn st() -> &'static mut State {
    &mut *(AT as *mut State)
}

/// Reads the kept block into `read`; false when there is none of this version and length.
unsafe fn read() -> bool {
    let r = core::ptr::addr_of_mut!(st().read);
    keeper::Load(r as i32, LEN as i32) == LEN as i32 && (*r).version == VERSION
}

unsafe fn differs() -> bool {
    let s = st();
    let (a, b) = (core::ptr::addr_of!(s.block) as *const u32, core::ptr::addr_of!(s.read) as *const u32);
    let mut k = 0;
    while k < LEN / 4 {
        if *a.add(k) != *b.add(k) {
            return true;
        }
        k += 1;
    }
    false
}

/// `Load`, after every option has its first value: the kept settings, if any.
#[inline(never)]
pub unsafe fn load() {
    zero(AT, core::mem::size_of::<State>());
    let s = st();
    s.block.version = VERSION;
    s.block.options.speed = 10;
    let (w, h) = fe_opt::display_size();
    s.host = [w, h];
    if read() {
        s.block = s.read;
        apply();
    }
    // the host of a run that began in a match gives its `screen` its own size after `Load`, and the module tells it only of a size
    // other than 640 by 480: a kept 640 by 480 in the place of that size has to be said, in the first frame
    let menu = (screen::MENU_W, screen::MENU_H);
    s.announce = (g().at_menus == 0 && (w, h) != menu && fe_opt::display_size() == menu) as i32;
}

/// The start of a frame: another instance may have written the block.
#[inline(never)]
pub unsafe fn frame_start() {
    if st().announce != 0 {
        st().announce = 0;
        screen::loading_size();
    }
    if read() && differs() {
        st().block = st().read;
        apply();
    }
}

fn within(v: i32, lo: i32, hi: i32, to: &mut i32) {
    if v >= lo && v <= hi {
        *to = v;
    }
}

/// The unit chat levels are 0, 5 and 10.
fn level(v: i32, to: &mut i32) {
    if v == 0 || v == 5 || v == 10 {
        *to = v;
    }
}

/// The block's values where the screens keep them. A value out of its range is left as it is.
#[inline(never)]
unsafe fn apply() {
    let s = st();
    let k = s.block;
    if k.has & OPTIONS != 0 {
        apply_options(&k.options);
    }
    if k.has & SKIRMISH != 0 {
        fe_skirm::take_stored(&k.skirmish);
    }
    fe().any_mission = (k.any_mission == 1) as i32;
    // the menus' instance hands a match's its music options, saved or not (specs/host-display.md, 4.8)
    music::take_options();
}

#[inline(never)]
unsafe fn apply_options(o: &Options) {
    let d = dlg::d();
    let t = a::st();
    within(o.itype, 0, 1, &mut ui::u().itype);
    within(o.lines, 0, 30, &mut t.text_lines);
    within(o.scroll, 0, 20, &mut t.text_scroll);
    within(o.scroll_speed, 1, 65, &mut d.scroll_speed);
    if o.speed >= 1 && o.speed <= 21 {
        t.speed_held = o.speed.min(20);
    }
    within(o.effects, 0, 64, &mut crate::OPT_EFFECTS);
    within(o.mode, 0, 2, &mut crate::OPT_MODE);
    within(o.speech, 0, 1, &mut crate::OPT_SPEECH);
    level(o.chat, &mut crate::OPT_CHAT);
    level(o.chat_text, &mut crate::OPT_TEXT);
    within(o.ack, 0, 1, &mut d.ack_fx);
    within(o.build, 0, 1, &mut d.build_fx);
    within(o.music_volume, 0, 64, &mut d.music_vol);
    within(o.cd, 0, 1, &mut d.cd_music);
    within(o.order, 1, 4, &mut d.play_order);
    within(o.locked, 0, 103, &mut d.locked_track);
    within(o.track, 0, 103, &mut d.sel_track);
    let mut i = 0;
    while i < 104 {
        if o.categories[i] <= 4 {
            d.cat[i] = o.categories[i];
        }
        i += 1;
    }
    music::set_player(d.play_order, d.cd_music);
    within(o.gamma, 0, 20, &mut d.gamma);
    within(o.antialias, 0, 1, &mut d.antialias);
    within(o.shading, 0, 1, &mut d.shading);
    if o.shadows == 0 || o.shadows == 1 {
        pic::set_shadows(o.shadows != 0);
    }
    if o.unit_shadows == 0 || o.unit_shadows == 1 {
        pic::set_tshadows(o.unit_shadows != 0);
    }
    if o.feature_shadows == 0 || o.feature_shadows == 1 {
        b::set_feature_shadows(o.feature_shadows != 0);
    }
    if o.fog == 0 || o.fog == 1 {
        b::set_dither(o.fog != 0);
    }
    // a size picked on the visual page holds while the host gives the size it was picked beside: a change of btm's own setting wins
    let s = st();
    let size = (o.width, o.height);
    if [o.host_width, o.host_height] == s.host && (size == (640, 480) || size == (800, 600) || size == (1024, 768)) {
        fe_opt::set_display_size(o.width, o.height);
        s.picked = [o.width, o.height];
    }
}

/// The options from where the screens keep them.
#[inline(never)]
unsafe fn take_options() {
    let s = st();
    let d = dlg::d();
    let t = a::st();
    let size = fe_opt::display_size();
    let o = &mut s.block.options;
    o.itype = ui::u().itype;
    o.lines = t.text_lines;
    o.scroll = t.text_scroll;
    o.scroll_speed = d.scroll_speed;
    // the speed of a match between people, or of one watched, is not the player's choice
    if dlg::game_type() != 3 && !a::page_watching() {
        o.speed = t.speed_held;
    }
    o.effects = crate::OPT_EFFECTS;
    o.mode = crate::OPT_MODE;
    o.speech = crate::OPT_SPEECH;
    o.chat = crate::OPT_CHAT;
    o.chat_text = crate::OPT_TEXT;
    o.ack = d.ack_fx;
    o.build = d.build_fx;
    o.music_volume = d.music_vol;
    o.cd = d.cd_music;
    o.order = d.play_order;
    o.locked = d.locked_track;
    o.track = d.sel_track;
    o.gamma = d.gamma;
    o.antialias = d.antialias;
    o.shading = d.shading;
    o.shadows = pic::shadows_on() as i32;
    o.unit_shadows = pic::tshadows_on() as i32;
    o.feature_shadows = b::feature_shadows() as i32;
    o.fog = b::dither() as i32;
    o.categories = d.cat;
    if s.touched != 0 {
        let keep = s.picked == [size.0, size.1] && s.picked != s.host;
        (o.width, o.height) = if keep { size } else { (0, 0) };
        [o.host_width, o.host_height] = if keep { s.host } else { [0, 0] };
    }
}

/// Writes the block with the sections `what` taken anew: at the points where the spec saves the player's settings, and no other.
#[inline(never)]
pub unsafe fn save(what: i32) {
    if what & OPTIONS != 0 {
        take_options();
    }
    let s = st();
    if what & SKIRMISH != 0 {
        s.block.skirmish = fe_skirm::sk().st;
    }
    s.block.has |= what;
    s.block.any_mission = fe().any_mission;
    keeper::Store(core::ptr::addr_of!(s.block) as i32, LEN as i32);
}

/// The panel's backup is taken: the pick goes back with the size it stands for.
pub unsafe fn size_backup() {
    let s = st();
    s.backup = (s.picked, s.touched);
}

/// The panel's `CANCEL` and the visual page's `UNDO` put the size back.
pub unsafe fn size_undo() {
    let s = st();
    (s.picked, s.touched) = s.backup;
}

/// The new game screen was left without a start: its next opening preselects the progress again.
pub unsafe fn screen_left() {
    st().opened = 0;
}

/// The visual page's screen size slider, and its `RESTORE` with no size.
pub unsafe fn size_picked(w: i32, h: i32) {
    let s = st();
    s.picked = [w, h];
    s.touched = 1;
}

/// The end of a frame: a match the menus start takes the kept game speed with its first view.
#[inline(never)]
pub unsafe fn frame_end() {
    let s = st();
    if fe().mode == MODE_LOADING && fe().menus_match != 0 {
        s.menus_match = 1;
    }
    let t = a::st();
    if s.menus_match == 0 || g().view == 0 || t.speed_first == 0 {
        return;
    }
    s.menus_match = 0;
    let v = s.block.options.speed;
    if s.block.has & OPTIONS != 0 && v >= 1 && v <= 21 && v.min(20) != t.speed_held && dlg::game_type() != 3 {
        interface::RestoreSpeed(v.min(20));
        a::speed_asked(v.min(20));
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The campaign.

unsafe fn stored_name() -> &'static [u8] {
    fe_camp::cz(&st().block.campaign.name)
}

/// Whether progress is stored that the screens could have made.
unsafe fn progress() -> bool {
    let c = &st().block.campaign;
    st().block.has & CAMPAIGN != 0 && (0..=1).contains(&c.side) && (0..=2).contains(&c.difficulty) && c.mission >= 0 && !stored_name().is_empty()
}

/// The new game screen's first opening of the run, before its side and difficulty are set: those of the stored progress, when the
/// side's list still has its campaign.
#[inline(never)]
pub unsafe fn preselect_side() {
    let s = st();
    if s.opened != 0 {
        return;
    }
    s.opened = 1;
    if progress() && fe_camp::side_has(s.block.campaign.side, stored_name()) {
        fe().side = s.block.campaign.side;
        fe().difficulty = s.block.campaign.difficulty;
        s.select = 1;
    }
}

/// The same opening, once the lists are filled: the campaign and the mission.
#[inline(never)]
pub unsafe fn preselect_rows(l: &mut Layer) {
    let s = st();
    if s.select != 0 {
        s.select = 0;
        fe_camp::select_rows(l, stored_name(), s.block.campaign.mission);
    }
}

/// The new game screen's start of `mission`, after it has reset the marks: the stored campaign, gone on with at its mission, keeps them.
#[inline(never)]
pub unsafe fn campaign_start(mission: i32) {
    let c = &st().block.campaign;
    if progress() && c.mission == mission && stored_name() == fe_camp::loaded_name() {
        let e = fe_end::en();
        let mut i = 0;
        while i < 25 {
            let m = c.marks[i];
            if m == b'W' || m == b'L' {
                e.status[i] = m;
            }
            i += 1;
        }
    }
}

/// The statistics of a campaign match have been taken: the progress is stored.
#[inline(never)]
pub unsafe fn campaign_end(won: bool) {
    screen_left();
    let name = fe_camp::loaded_name();
    if name.is_empty() {
        return;
    }
    let e = fe_end::en();
    let s = st();
    let c = &mut s.block.campaign;
    c.side = fe().side & 1;
    c.difficulty = fe().difficulty.clamp(0, 2);
    c.mission = if won && e.mission + 1 < fe_camp::mission_count() { e.mission + 1 } else { e.mission };
    fe_skirm::copy_name(&mut c.name, name);
    c.marks = [0; 28];
    let mut i = 0;
    while i < 25 {
        c.marks[i] = e.status[i];
        i += 1;
    }
    save(CAMPAIGN);
}
