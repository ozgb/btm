//! The offsets of the mission record and of the `Game` fields the module reads or writes (`kit:layout.json`), and the helpers that put
//! texts into them.
use crate::imp;
use crate::mem::*;
use crate::tdf::Span;
use crate::{base, game};

pub const M_TYPE: u32 = 0;
pub const M_CAMPAIGN: u32 = 4;
pub const M_NAMES: u32 = 260;
pub const M_EXISTS: u32 = 2564;
/// The campaign file (a `TdfFile`: the root record's word, the current record's word and the flags).
pub const M_LIST: u32 = 2568;
pub const M_MISSION_NAME: u32 = 2580;
pub const M_TEXT_B14: u32 = 2836;
pub const M_BRIEFING: u32 = 3092;
pub const M_INDEX: u32 = 3096;
pub const M_TNT_CHECKSUM: u32 = 3100;
pub const M_HEADER_CHECKSUM: u32 = 3104;
pub const M_DESCRIPTION: u32 = 3108;
pub const M_PLANET: u32 = 3236;
pub const M_MAP_LIST: u32 = 3364;
pub const M_MAP_COUNT: u32 = 3368;
pub const M_MULTI: u32 = 3372;
pub const M_SURFACE_METAL: u32 = 3376;
pub const M_MIN_WIND: u32 = 3380;
pub const M_MAX_WIND: u32 = 3384;
pub const M_GRAVITY: u32 = 3388;
pub const M_TIDAL: u32 = 3392;
pub const M_LAVA: u32 = 3396;
pub const M_NO_SEA_LEVEL: u32 = 3400;
pub const M_WATER_DAMAGES: u32 = 3404;
pub const M_WATER_DAMAGE: u32 = 3408;
pub const M_KILL_MUL: u32 = 3412;
pub const M_TIME_MUL: u32 = 3416;
pub const M_START_METAL: u32 = 3420;
pub const M_START_ENERGY: u32 = 3460;
pub const M_UNITS: u32 = 3500;
pub const M_UNIT_COUNT: u32 = 3504;
pub const M_RULES: u32 = 3508;
pub const M_RULE_COUNT: u32 = 3512;
pub const M_FEATURES: u32 = 3516;
pub const M_FEATURE_COUNT: u32 = 3520;
pub const M_MEMORY: u32 = 3524;
pub const M_NUM_PLAYERS: u32 = 3652;
pub const M_SIZE: u32 = 3780;

pub const G_OPTIONS: u32 = 10656;
pub const G_NUM_PLAYERS: u32 = 10812;
pub const G_TABLE_2C28: u32 = 11304;
pub const G_MAX_UNITS: u32 = 229094;
pub const G_DIFFICULTY: u32 = 229102;
pub const G_SKIP: u32 = 233587;
pub const G_NET: u32 = 233961;
pub const G_CONDITIONS: u32 = 233965;
pub const G_SINGLE_COMMANDER_DEATH: u32 = 234009;
pub const G_SINGLE_MAPPING: u32 = 234013;
pub const G_SINGLE_LOS: u32 = 234017;
pub const G_SINGLE_LOS_TYPE: u32 = 234021;

/// The linear address of the record `Game.net` refers to.
pub fn record() -> u32 {
    base().wrapping_add(rd32(game() + G_NET))
}

/// The linear address a block offset in a field refers to, 0 for null.
pub fn follow_field(field: u32) -> u32 {
    match rd32(field) {
        0 => 0,
        off => base().wrapping_add(off),
    }
}

/// Stores the address in a `Ref` field: null for 0.
pub fn set_ref(field: u32, address: u32) {
    wr32(field, if address == 0 { 0 } else { address.wrapping_sub(base()) });
}

/// Frees what the `Ref` field refers to and makes it null.
pub fn free_ref(field: u32) {
    let a = follow_field(field);
    if a != 0 {
        imp::free(a);
    }
    wr32(field, 0);
}

/// A text of `n` bytes at `dst`: at most `n - 1` bytes of the source, then zeros.
pub fn put_text(dst: u32, n: u32, src: Span) {
    let k = src.len().min(n - 1);
    if k > 0 {
        copy(dst, src.s, k);
    }
    fill(dst + k, n - k, 0);
}

/// A key's text read into `n` bytes: the default's when the key is absent, and then only the default and its 0 are written.
pub fn put_key(dst: u32, n: u32, value: Span, default: &[u8]) {
    if value.present() {
        put_text(dst, n, value);
    } else {
        let src = Span::of(default);
        let k = src.len().min(n - 1);
        if k > 0 {
            copy(dst, src.s, k);
        }
        wr8(dst + k, 0);
    }
}

/// Makes the path `dir\name.ext` in the 256 bytes at `dst`, the name cut at its last `.`: empty when the name is. Whether it is not empty.
pub fn make_path(dst: u32, dir: &[u8], name: Span, ext: &[u8]) -> bool {
    fill(dst, 256, 0);
    if name.len() == 0 {
        return false;
    }
    let mut cut = name.len();
    let mut i = name.len();
    while i > 0 {
        i -= 1;
        if name.byte(i) == b'.' {
            cut = i;
            break;
        }
    }
    let mut n = 0u32;
    let mut put = |b: u8| {
        if n < 255 {
            wr8(dst + n, b);
            n += 1;
        }
    };
    for &b in dir {
        put(b);
    }
    put(b'\\');
    let mut i = 0;
    while i < cut {
        put(name.byte(i));
        i += 1;
    }
    put(b'.');
    for &b in ext {
        put(b);
    }
    true
}

/// "Slot `i` is named from (dir, name, ext)": the record's `names[i]`. Slot 1 also sets `exists`.
pub fn set_name(rec: u32, slot: u32, dir: &[u8], name: Span, ext: &[u8]) {
    let at = rec + M_NAMES + 256 * slot;
    let any = make_path(at, dir, name, ext);
    if slot == 1 {
        wr32(rec + M_EXISTS, if any { imp::file_length(at) as u32 } else { 0 });
    }
}
