//! The profile lines (`plan`, `weight` and `limit`) and the slots that run them.
use crate::block::{ai_of, game, sim, trait1, unit_type};
use crate::event::{limit_all, scale_all};
use crate::import::{add_to_type_set, file_size, get_name_slot, read_file, sim_alloc, sim_free};
use crate::vector::{limits_fixed, scales_fixed, Vector};
use btm_abi::{PlayerAi, PlayerId, Record, Static, UnitTypeSet};
use core::ffi::CStr;

const MAX_TOKENS: usize = 20;

fn is_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// A token equals the lower-case ASCII word, without case.
fn tok_is(t: &[u8], word: &[u8]) -> bool {
    t.eq_ignore_ascii_case(word)
}

const BIG: usize = 132;
static DIG: Static<[u8; 770]> = Static::new([0; 770]);
static BIG_A: Static<[u32; BIG]> = Static::new([0; BIG]);
static BIG_B: Static<[u32; BIG]> = Static::new([0; BIG]);

fn big_mul_add(a: &mut [u32; BIG], m: u32, add: u32) {
    let mut carry = add as u64;
    let mut i = 0;
    while i < BIG {
        let v = a[i] as u64 * m as u64 + carry;
        a[i] = v as u32;
        carry = v >> 32;
        i += 1;
    }
}

fn big_bits(a: &[u32; BIG]) -> i32 {
    let mut i = BIG;
    while i > 0 {
        i -= 1;
        if a[i] != 0 {
            return (i as i32) * 32 + 32 - a[i].leading_zeros() as i32;
        }
    }
    0
}

fn big_shl(a: &mut [u32; BIG], n: i32) {
    let w = (n / 32) as usize;
    let b = (n % 32) as u32;
    let mut i = BIG;
    while i > 0 {
        i -= 1;
        let lo = if i >= w { a[i - w] } else { 0 };
        let lower = if i > w { a[i - w - 1] } else { 0 };
        a[i] = if b == 0 { lo } else { (lo << b) | (lower >> (32 - b)) };
    }
}

fn big_shr1(a: &mut [u32; BIG]) {
    let mut i = 0;
    while i < BIG {
        let hi = if i + 1 < BIG { a[i + 1] } else { 0 };
        a[i] = (a[i] >> 1) | (hi << 31);
        i += 1;
    }
}

fn big_ge(a: &[u32; BIG], b: &[u32; BIG]) -> bool {
    let mut i = BIG;
    while i > 0 {
        i -= 1;
        if a[i] != b[i] {
            return a[i] > b[i];
        }
    }
    true
}

fn big_sub(a: &mut [u32; BIG], b: &[u32; BIG]) {
    let mut borrow = 0u64;
    let mut i = 0;
    while i < BIG {
        let v = (a[i] as u64).wrapping_sub(b[i] as u64).wrapping_sub(borrow);
        a[i] = v as u32;
        borrow = (v >> 63) & 1;
        i += 1;
    }
}

fn big_zero(a: &[u32; BIG]) -> bool {
    let mut i = 0;
    while i < BIG {
        if a[i] != 0 {
            return false;
        }
        i += 1;
    }
    true
}

/// 2^k as a double (past the range of a double it is 0 or infinity).
fn pow2(k: i32) -> f64 {
    let mut v = 1.0f64;
    let mut k = k;
    while k > 0 {
        v *= 2.0;
        k -= 1;
    }
    while k < 0 {
        v *= 0.5;
        k += 1;
    }
    v
}

/// The C library's strtod on a token: sign, digits with an optional point, optional exponent; 0 without a digit.
/// The result is the decimal value correctly rounded to the nearest double (to even on a tie).
fn read_double(t: &[u8]) -> f64 {
    // SAFETY: the one borrow of the area, which `read_double` zeroes before it returns.
    let dig = unsafe { DIG.borrow() };
    let mut i = 0;
    let mut neg = false;
    if i < t.len() && (t[i] == b'-' || t[i] == b'+') {
        neg = t[i] == b'-';
        i += 1;
    }
    let mut nd = 0usize;
    let mut exp: i32 = 0;
    let mut any = false;
    let mut sticky = false;
    let mut frac = false;
    while i < t.len() {
        let c = t[i];
        if c == b'.' && !frac {
            frac = true;
        } else if c.is_ascii_digit() {
            any = true;
            let d = c - b'0';
            if nd == 0 && d == 0 {
                if frac {
                    exp -= 1;
                }
            } else if nd < 768 {
                dig[nd] = d;
                nd += 1;
                if frac {
                    exp -= 1;
                }
            } else {
                if d != 0 {
                    sticky = true;
                }
                if !frac {
                    exp += 1;
                }
            }
        } else {
            break;
        }
        i += 1;
    }
    if !any {
        return 0.0;
    }
    if i < t.len() && (t[i] == b'e' || t[i] == b'E') {
        let mut j = i + 1;
        let mut eneg = false;
        if j < t.len() && (t[j] == b'-' || t[j] == b'+') {
            eneg = t[j] == b'-';
            j += 1;
        }
        if j < t.len() && t[j].is_ascii_digit() {
            let mut e: i32 = 0;
            while j < t.len() && t[j].is_ascii_digit() {
                if e < 10000 {
                    e = e * 10 + (t[j] - b'0') as i32;
                }
                j += 1;
            }
            exp += if eneg { -e } else { e };
        }
    }
    let r = if nd == 0 {
        0.0
    } else {
        if sticky {
            dig[nd] = 1;
            nd += 1;
            exp -= 1;
        }
        let v = decimal_to_double(&dig[..nd], exp);
        // the statics are restored to zero before the call returns (ABI 12)
        let mut k = 0;
        while k < nd {
            dig[k] = 0;
            k += 1;
        }
        v
    };
    if neg {
        -r
    } else {
        r
    }
}

/// digits (no leading zero) x 10^exp, correctly rounded; below the double's normal range it gives a value that is 0 as a float.
fn decimal_to_double(digs: &[u8], exp: i32) -> f64 {
    let nd = digs.len() as i32;
    if nd <= 15 && exp.abs() <= 22 {
        let mut m: u64 = 0;
        for d in digs {
            m = m * 10 + *d as u64;
        }
        let mut p = 1.0f64;
        let mut j = 0;
        while j < exp.abs() {
            p *= 10.0;
            j += 1;
        }
        return if exp < 0 { m as f64 / p } else { m as f64 * p };
    }
    let mag = nd + exp;
    if mag > 310 {
        return f64::INFINITY;
    }
    if mag < -330 {
        return 0.0;
    }
    // SAFETY: the one borrow of each of the two areas, which are zeroed again below.
    let (a, b) = unsafe { (BIG_A.borrow(), BIG_B.borrow()) };
    *a = [0; BIG];
    *b = [0; BIG];
    b[0] = 1;
    for d in digs {
        big_mul_add(a, 10, *d as u32);
    }
    let mut k = 0;
    while k < exp.abs() {
        big_mul_add(if exp > 0 { a } else { b }, 10, 0);
        k += 1;
    }
    // shift so that the quotient has 66 or 67 bits
    let s = 66 + big_bits(b) - big_bits(a);
    if s > 0 {
        big_shl(a, s);
    } else if s < 0 {
        big_shl(b, -s);
    }
    big_shl(b, 67);
    let mut q: u128 = 0;
    let mut bit = 0;
    while bit <= 67 {
        q <<= 1;
        if big_ge(a, b) {
            big_sub(a, b);
            q |= 1;
        }
        big_shr1(b);
        bit += 1;
    }
    let sticky = !big_zero(a);
    *a = [0; BIG];
    *b = [0; BIG];
    let m = 128 - q.leading_zeros() as i32;
    let r = m - 53;
    let low = q & ((1u128 << r) - 1);
    let half = 1u128 << (r - 1);
    let mut mant = (q >> r) as u64;
    if low > half || (low == half && (sticky || mant & 1 == 1)) {
        mant += 1;
    }
    mant as f64 * pow2(r - s)
}

/// The C library's atoi on a token: sign and digits, wrapping at 32 bits.
fn read_int(t: &[u8]) -> i32 {
    let mut i = 0;
    let mut neg = false;
    if i < t.len() && (t[i] == b'-' || t[i] == b'+') {
        neg = t[i] == b'-';
        i += 1;
    }
    let mut v: u32 = 0;
    while i < t.len() && t[i].is_ascii_digit() {
        v = v.wrapping_mul(10).wrapping_add((t[i] - b'0') as u32);
        i += 1;
    }
    if neg {
        (v as i32).wrapping_neg()
    } else {
        v as i32
    }
}

/// Runs the bytes of a text as profile lines.
fn run_lines(text: &[u8]) {
    for line in text.split(|b| *b == b'\n') {
        run_line(line);
    }
}

fn run_line(line: &[u8]) {
    // the tokens, each cut at its first 0 byte
    let mut toks: [&[u8]; MAX_TOKENS] = [&[]; MAX_TOKENS];
    let mut n = 0;
    let mut i = 0;
    while i < line.len() && n < MAX_TOKENS {
        let b = line[i];
        if b == b'#' {
            break;
        }
        if is_ws(b) {
            i += 1;
            continue;
        }
        let start = i;
        while i < line.len() && !is_ws(line[i]) && line[i] != b'#' {
            i += 1;
        }
        let token = &line[start..i];
        toks[n] = token.split(|b| *b == 0).next().unwrap_or(&[]);
        n += 1;
    }
    if n == 0 {
        return;
    }
    let tok = |k: usize| if k < n { toks[k] } else { &[] };
    let first = tok(0);
    if tok_is(first, b"plan") {
        let mut bits = 0;
        if n > 1 && tok_is(tok(1), b"any") {
            bits |= 8;
        }
        for k in 1..n {
            if tok_is(tok(k), b"easy") {
                bits |= 1;
            } else if tok_is(tok(k), b"medium") {
                bits |= 2;
            } else if tok_is(tok(k), b"hard") {
                bits |= 4;
            }
        }
        let diff = game().difficulty().get();
        let on = bits & 8 != 0
            || (diff == 0 && bits & 1 != 0)
            || (diff == 1 && bits & 2 != 0)
            || (diff == 2 && bits & 4 != 0);
        sim().ai_commands_enabled().set(on as i32);
    } else if tok_is(first, b"weight") || tok_is(first, b"limit") {
        let weight = first.len() == 6;
        let mut set = [0u8; 64];
        let mut text = [0u8; 256];
        let t1 = tok(1);
        let l1 = t1.len().min(255);
        text[..l1].copy_from_slice(&t1[..l1]);
        let fix = add_to_type_set(&mut set, &text);
        if sim().ai_commands_enabled().get() != 0 {
            // SAFETY: the array has the bytes of a set, and lives past the call.
            let types = unsafe { UnitTypeSet::at(set.as_ptr() as usize as u32) };
            if weight {
                let scale = if n > 2 { read_double(tok(2)) } else { 0.0 };
                scale_all(types, scale as f32, fix);
            } else {
                let limit = if n > 2 { read_int(tok(2)) } else { 0 };
                limit_all(types, limit, fix);
            }
        }
    }
}

const DEFAULT_SCRIPT: &CStr = c"ai\\default.txt";

/// Reads a whole file into a fresh `SimAlloc` buffer: (buffer, size), or None for a missing or empty file.
fn read_script(name: &CStr) -> Option<(u32, u32)> {
    let size = file_size(name)?;
    let buffer = sim_alloc(size);
    if buffer == 0 {
        return None;
    }
    if !read_file(name, buffer, size) {
        sim_free(buffer);
        return None;
    }
    Some((buffer, size))
}

/// The `aiWeight` text of each downloadable type whose entry of the table is not 1, run as profile lines.
fn weight_scripts(player: i32, table: fn(PlayerAi) -> Vector<i32>) {
    sim().ai_commands_enabled().set(1);
    let Some(ai) = PlayerId::new(player).and_then(ai_of) else { return };
    let vector = table(ai);
    let entries = vector.values();
    // A table shorter than the type count (or not yet allocated) has no entry to read: stop at its length.
    let types = (game().unit_def_count().get().max(0) as u32).min(vector.count());
    for number in 1..types {
        let def = unit_type(number);
        if def.flags1().get() & trait1::DOWNLOADABLE != 0 && entries.nth(number).get() != 1 {
            let text = def.ai_weight().get();
            let length = text.iter().position(|b| *b == 0).unwrap_or(text.len());
            run_lines(&text[..length]);
        }
    }
}

pub fn parse_downloadable(player: i32) {
    weight_scripts(player, scales_fixed);
}

pub fn reparse_if_not_sticky(player: i32) {
    weight_scripts(player, limits_fixed);
}

pub fn load() {
    let name = get_name_slot(7);
    let mut file = None;
    if name != 0 {
        // SAFETY: the engine's name is a NUL-terminated text.
        file = read_script(unsafe { CStr::from_ptr(name as usize as *const _) });
    }
    if file.is_none() {
        file = read_script(DEFAULT_SCRIPT);
    }
    if let Some((buffer, size)) = file {
        // SAFETY: the buffer has the file's bytes, and nothing else uses it.
        run_lines(unsafe { core::slice::from_raw_parts(buffer as usize as *const u8, size as usize) });
        sim_free(buffer);
    }
    for player in PlayerId::all().filter(|player| game().player(*player).is_computer()) {
        parse_downloadable(player.index() as i32);
        reparse_if_not_sticky(player.index() as i32);
    }
}
