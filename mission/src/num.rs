//! The kit's text-to-number rule for a double (`runtime/vectors/README.md`, "Text to a number"): the scanner, the 80-bit products and the
//! rounding of `atof`. It reads the text through a byte reader, so a host test can run it on the vectors.

use crate::pow10;

const KEEP: usize = 25;

/// An 80-bit value: the mantissa (top bit worth 2^0) and the exponent biased by 16383.
#[derive(Clone, Copy)]
struct Ext {
    m: u128,
    e: i32,
}

const INF: Ext = Ext { m: 1 << 79, e: 32767 };
const ZERO: Ext = Ext { m: 0, e: 0 };

fn mul(x: Ext, y: Ext) -> Ext {
    let (ex, ey) = (x.e, y.e);
    if ex == 32767 || ey == 32767 || ex + ey > 49149 {
        return INF;
    }
    if ex + ey <= 16319 {
        return ZERO;
    }
    let mut s = ex + ey;
    if ex == 0 {
        s += 1;
        if x.m == 0 {
            return ZERO;
        }
    }
    if ey == 0 {
        s += 1;
        if y.m == 0 {
            return ZERO;
        }
    }
    let word = |v: u128, k: usize| ((v >> (16 * k)) & 0xffff) as u32;
    let mut a = [0u32; 7];
    for i in 0..5 {
        for j in 0..(5 - i) {
            let p = word(x.m, i + j) * word(y.m, 4 - j);
            let n = a[i] | (a[i + 1] << 16);
            let (t, c) = n.overflowing_add(p);
            a[i] = t & 0xffff;
            a[i + 1] = t >> 16;
            if c {
                a[i + 2] = (a[i + 2] + 1) & 0xffff;
            }
        }
    }
    let mut w: u128 = 0;
    for (k, &v) in a.iter().take(6).enumerate() {
        w |= (v as u128) << (16 * k);
    }
    let mut exp = s - 16382;
    while exp > 0 && (w >> 95) & 1 == 0 {
        w <<= 1;
        exp -= 1;
    }
    if exp <= 0 {
        exp -= 1;
        let mut lost = false;
        while exp < 0 {
            lost |= w & 1 != 0;
            w >>= 1;
            exp += 1;
        }
        if lost {
            w |= 1;
        }
    }
    let low = (w & 0xffff) as u32;
    let mut m = w >> 16;
    if low > 0x8000 || (low == 0x8000 && m & 1 != 0) {
        m += 1;
        if m >> 80 != 0 {
            m = 1 << 79;
            exp += 1;
        }
    }
    if exp >= 32767 {
        return INF;
    }
    Ext { m, e: exp }
}

/// Rule R: the top `n` bits of the `w`-bit value `v`, one up when the first dropped bit is 1 and a dropped bit from the third on is 1.
fn round_r(v: u128, w: u32, n: u32) -> u128 {
    let s = w - n;
    let top = v >> s;
    let first = (v >> (s - 1)) & 1;
    let rest = v & ((1u128 << (s - 2)) - 1);
    if first != 0 && rest != 0 {
        top + 1
    } else {
        top
    }
}

/// An 80-bit result as the bits of a double.
fn to_double(x: Ext) -> u64 {
    if x.e == 0 {
        return 0;
    }
    if x.e == 32767 {
        return 0x7ff0_0000_0000_0000;
    }
    let mut e = x.e - 16383;
    let mut r = round_r(x.m, 80, 53);
    if r >> 53 != 0 {
        r = 1 << 52;
        e += 1;
    }
    if e >= 1024 {
        0x7ff0_0000_0000_0000
    } else if e >= -1022 {
        (((e + 1023) as u64) << 52) | (r as u64 & ((1 << 52) - 1))
    } else if e < -1076 {
        0
    } else {
        let sh = (-1023 - e) as u32;
        let d = round_r((x.m << 16) >> sh, 96, 53) & ((1u128 << 53) - 1);
        (d >> 1) as u64
    }
}

/// The double `atof` gives for the `len` bytes `at(0)..at(len - 1)`, as its 64 bits.
pub fn atof_bits(len: u32, at: impl Fn(u32) -> u8) -> u64 {
    let get = |i: u32| if i < len { at(i) } else { 0 };
    let mut p = 0;
    while matches!(get(p), 9..=13 | 32) {
        p += 1;
    }
    let mut neg = false;
    if matches!(get(p), b'+' | b'-') {
        neg = get(p) == b'-';
        p += 1;
    }
    if !(get(p).is_ascii_digit() || (get(p) == b'.' && get(p + 1).is_ascii_digit())) {
        return 0;
    }
    let sign = (neg as u64) << 63;
    let mut dig = [0u8; KEEP];
    let mut nk = 0;
    let mut pw: i32 = 0;
    let mut started = false;
    while get(p).is_ascii_digit() {
        let d = get(p) - b'0';
        p += 1;
        if !started && d == 0 {
            continue;
        }
        started = true;
        if nk < KEEP {
            dig[nk] = d;
            nk += 1;
        } else {
            pw += 1;
        }
    }
    if get(p) == b'.' {
        p += 1;
        while get(p).is_ascii_digit() {
            let d = get(p) - b'0';
            p += 1;
            if nk >= KEEP {
                continue;
            }
            if !started && d == 0 {
                pw -= 1;
                continue;
            }
            started = true;
            dig[nk] = d;
            nk += 1;
            pw -= 1;
        }
    }
    if matches!(get(p), b'e' | b'E' | b'd' | b'D') {
        let mut q = p + 1;
        let mut eneg = false;
        if matches!(get(q), b'+' | b'-') {
            eneg = get(q) == b'-';
            q += 1;
        }
        if get(q).is_ascii_digit() {
            let mut v: i32 = 0;
            while get(q).is_ascii_digit() {
                if v <= 5200 {
                    v = (v * 10 + (get(q) - b'0') as i32).min(5201);
                }
                q += 1;
            }
            pw += if eneg { -v } else { v };
        }
    }
    if nk == KEEP {
        if dig[KEEP - 1] >= 5 {
            dig[KEEP - 2] += 1;
        }
        nk = KEEP - 1;
        pw += 1;
    }
    while nk > 0 && dig[nk - 1] == 0 {
        nk -= 1;
        pw += 1;
    }
    if nk == 0 {
        return sign;
    }
    if pw > 5200 {
        return sign | 0x7ff0_0000_0000_0000;
    }
    if pw < -5200 {
        return sign;
    }
    let mut d: u128 = 0;
    for &v in &dig[..nk] {
        d = d * 10 + v as u128;
    }
    let sh = d.leading_zeros() - 48;
    let mut x = Ext { m: d << sh, e: 16383 + 79 - sh as i32 };
    let mut n = pw.unsigned_abs();
    let mut g = 0;
    while n != 0 {
        let dd = (n & 7) as usize;
        if dd != 0 {
            let (m, e) = if pw < 0 { pow10::NEG[g * 7 + dd - 1] } else { pow10::POS[g * 7 + dd - 1] };
            x = mul(x, Ext { m, e: e as i32 });
        }
        n >>= 3;
        g += 1;
    }
    sign | to_double(x)
}
