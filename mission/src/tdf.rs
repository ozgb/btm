//! TDF text, read in place (`kit:docs/files-gate.md`, "The TDF reading").
//!
//! A file is the bytes of a `SimAlloc` buffer. `Doc::open` blanks the comments in the buffer and checks the grammar once; the lookups then
//! walk the text with the same tokenizer and keep no tree. A key's value is that of the last assignment of the name in the record (the
//! reading keeps a case variant in front of the earlier ones and a repeat of the same case in place, so the last assignment is the one a
//! lookup finds).
use crate::mem::*;

/// A run of bytes of the memory, `s` to `e` (exclusive). `s` of 0 is none: no text lies at address 0.
#[derive(Clone, Copy, Default)]
pub struct Span {
    pub s: u32,
    pub e: u32,
}

impl Span {
    pub const NONE: Span = Span { s: 0, e: 0 };

    #[inline(always)]
    pub fn len(self) -> u32 {
        self.e - self.s
    }

    #[inline(always)]
    pub fn present(self) -> bool {
        self.s != 0
    }

    /// The `n` bytes at the address, or fewer when the text ends first.
    pub fn of_cstr(a: u32) -> Span {
        Span { s: a, e: a + cstr_len(a) }
    }

    pub fn of(bytes: &[u8]) -> Span {
        Span { s: addr_of(bytes), e: addr_of(bytes) + bytes.len() as u32 }
    }

    /// At most `n` bytes of the span.
    pub fn clamp(self, n: u32) -> Span {
        Span { s: self.s, e: self.e.min(self.s + n) }
    }

    pub fn byte(self, i: u32) -> u8 {
        rd8(self.s + i)
    }
}

#[inline(always)]
fn fold(b: u8) -> u8 {
    if b.is_ascii_uppercase() {
        b + 32
    } else {
        b
    }
}

/// Whether the span equals the text, ignoring the case of the ASCII letters.
#[inline(never)]
pub fn eq_ic(sp: Span, text: &[u8]) -> bool {
    if sp.len() != text.len() as u32 {
        return false;
    }
    let mut i = 0;
    while i < text.len() {
        if fold(sp.byte(i as u32)) != fold(text[i]) {
            return false;
        }
        i += 1;
    }
    true
}

/// Whether the two spans are equal, ignoring case.
pub fn eq_spans_ic(a: Span, b: Span) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if fold(a.byte(i)) != fold(b.byte(i)) {
            return false;
        }
        i += 1;
    }
    true
}

/// Whether the span starts with the text, ignoring case.
pub fn starts_ic(sp: Span, text: &[u8]) -> bool {
    sp.len() >= text.len() as u32 && eq_ic(Span { s: sp.s, e: sp.s + text.len() as u32 }, text)
}

#[inline(always)]
fn is_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n')
}

fn trim(sp: Span) -> Span {
    let (mut s, mut e) = (sp.s, sp.e);
    while s < e && is_ws(rd8(s)) {
        s += 1;
    }
    while e > s && is_ws(rd8(e - 1)) {
        e -= 1;
    }
    Span { s, e }
}

enum Tok {
    Eof,
    Bad,
    /// A `}` at the address, and where the text goes on.
    Close { at: u32, next: u32 },
    /// A `[name]{`, and where the body starts.
    Open { name: Span, body: u32 },
    Field { key: Span, val: Span, next: u32 },
}

#[inline(never)]
fn tok(p: u32, end: u32) -> Tok {
    let mut p = p;
    while p < end && is_ws(rd8(p)) {
        p += 1;
    }
    if p >= end {
        return Tok::Eof;
    }
    match rd8(p) {
        b'}' => {
            let mut q = p + 1;
            if q < end && rd8(q) == b';' {
                q += 1;
            }
            Tok::Close { at: p, next: q }
        }
        b'[' => {
            let mut q = p + 1;
            while q < end && rd8(q) != b']' {
                q += 1;
            }
            if q >= end {
                return Tok::Bad;
            }
            let name = trim(Span { s: p + 1, e: q });
            q += 1;
            while q < end && is_ws(rd8(q)) {
                q += 1;
            }
            if q >= end || rd8(q) != b'{' {
                return Tok::Bad;
            }
            Tok::Open { name, body: q + 1 }
        }
        _ => {
            let mut q = p;
            while q < end && rd8(q) != b'=' {
                q += 1;
            }
            if q >= end {
                return Tok::Bad;
            }
            let key = trim(Span { s: p, e: q });
            q += 1;
            let vs = q;
            while q < end && rd8(q) != b';' {
                q += 1;
            }
            if q >= end {
                return Tok::Bad;
            }
            Tok::Field { key, val: trim(Span { s: vs, e: q }), next: q + 1 }
        }
    }
}

/// Replaces the comments by blanks, in place and as the reading does: `//` to the end of the line, `/* */` but for its newlines, and an
/// unfinished block but its last byte.
fn blank_comments(s: u32, len: u32) {
    let mut i = 0;
    while i < len {
        if rd8(s + i) != b'/' {
            i += 1;
            continue;
        }
        let next = if i + 1 < len { rd8(s + i + 1) } else { 0 };
        if next == b'/' {
            let mut j = i;
            while j < len && rd8(s + j) != b'\n' {
                wr8(s + j, b' ');
                j += 1;
            }
            i += 1;
        } else if next == b'*' {
            let mut end = len;
            if i + 2 < end {
                end -= 1;
            }
            let mut j = i + 2;
            while j + 1 < len {
                if rd8(s + j) == b'*' && rd8(s + j + 1) == b'/' {
                    end = j + 2;
                    break;
                }
                j += 1;
            }
            let mut k = i;
            while k < end {
                if rd8(s + k) != b'\n' {
                    wr8(s + k, b' ');
                }
                k += 1;
            }
            i = end;
        } else {
            i += 1;
        }
    }
}

/// A file read and checked.
#[derive(Clone, Copy)]
pub struct Doc {
    /// The end of the text.
    end: u32,
    /// The records of the top level.
    pub root: Span,
}

impl Doc {
    /// Reads the text of `len` bytes at `s`, or `None` when it can't be parsed.
    pub fn open(s: u32, len: u32) -> Option<Doc> {
        blank_comments(s, len);
        let end = s + len;
        let mut p = s;
        let mut depth = 0u32;
        let root_end;
        loop {
            match tok(p, end) {
                Tok::Eof => {
                    if depth > 0 {
                        return None;
                    }
                    root_end = end;
                    break;
                }
                Tok::Bad => return None,
                Tok::Close { at, next } => {
                    if depth == 0 {
                        root_end = at;
                        break;
                    }
                    depth -= 1;
                    p = next;
                }
                Tok::Open { body, .. } => {
                    depth += 1;
                    p = body;
                }
                Tok::Field { next, .. } => p = next,
            }
        }
        Some(Doc { end, root: Span { s, e: root_end } })
    }

    pub fn iter(&self, body: Span) -> Iter {
        Iter { p: body.s, body_end: body.e, end: self.end }
    }

    /// The body of the first sub-record of the name.
    pub fn record(&self, body: Span, name: &[u8]) -> Option<Span> {
        let mut it = self.iter(body);
        while let Some(item) = it.next() {
            if let Item::Record(n, b) = item {
                if eq_ic(n, name) {
                    return Some(b);
                }
            }
        }
        None
    }

    /// The values of the keys in one pass over the record's fields: the last assignment of each.
    pub fn keys<const N: usize>(&self, body: Span, names: [&[u8]; N]) -> [Span; N] {
        let mut out = [Span::NONE; N];
        self.scan(body, &names, &mut out);
        out
    }

    #[inline(never)]
    fn scan(&self, body: Span, names: &[&[u8]], out: &mut [Span]) {
        let mut it = self.iter(body);
        while let Some(item) = it.next() {
            if let Item::Field(k, v) = item {
                let mut i = 0;
                while i < names.len() {
                    if eq_ic(k, names[i]) {
                        out[i] = v;
                    }
                    i += 1;
                }
            }
        }
    }
}

pub enum Item {
    /// A field's key and value.
    Field(Span, Span),
    /// A sub-record's name and body (between its braces).
    Record(Span, Span),
}

pub struct Iter {
    p: u32,
    body_end: u32,
    end: u32,
}

impl Iter {
    pub fn next(&mut self) -> Option<Item> {
        if self.p >= self.body_end {
            return None;
        }
        match tok(self.p, self.end) {
            Tok::Field { key, val, next } => {
                self.p = next;
                Some(Item::Field(key, val))
            }
            Tok::Open { name, body } => {
                let mut depth = 1u32;
                let mut q = body;
                loop {
                    match tok(q, self.end) {
                        Tok::Close { at, next } => {
                            depth -= 1;
                            if depth == 0 {
                                self.p = next;
                                return Some(Item::Record(name, Span { s: body, e: at }));
                            }
                            q = next;
                        }
                        Tok::Open { body, .. } => {
                            depth += 1;
                            q = body;
                        }
                        Tok::Field { next, .. } => q = next,
                        _ => {
                            self.p = self.body_end;
                            return None;
                        }
                    }
                }
            }
            _ => {
                self.p = self.body_end;
                None
            }
        }
    }
}

/// C's `atoi` of the value: 0 for an absent one.
pub fn atoi(sp: Span) -> i32 {
    if !sp.present() {
        return 0;
    }
    let (mut p, e) = (sp.s, sp.e);
    while p < e && matches!(rd8(p), b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
        p += 1;
    }
    let mut neg = false;
    if p < e && matches!(rd8(p), b'+' | b'-') {
        neg = rd8(p) == b'-';
        p += 1;
    }
    let mut m: u32 = 0;
    while p < e && rd8(p).is_ascii_digit() {
        m = m.wrapping_mul(10).wrapping_add((rd8(p) - b'0') as u32);
        p += 1;
    }
    let v = m as i32;
    if neg {
        v.wrapping_neg()
    } else {
        v
    }
}

/// C's `atof` of the value, by the decimal digits it holds: exact for what a double holds exactly (up to 19 digits and a power of ten to
/// 22), the nearest the arithmetic gives otherwise. 0.0 for an absent value.
pub fn atof(sp: Span) -> f64 {
    if !sp.present() {
        return 0.0;
    }
    let (mut p, e) = (sp.s, sp.e);
    while p < e && matches!(rd8(p), b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
        p += 1;
    }
    let mut neg = false;
    if p < e && matches!(rd8(p), b'+' | b'-') {
        neg = rd8(p) == b'-';
        p += 1;
    }
    let mut m: u64 = 0;
    let mut kept = 0u32;
    let mut exp: i32 = 0;
    let mut seen = false;
    while p < e && rd8(p).is_ascii_digit() {
        seen = true;
        if kept < 19 {
            m = m * 10 + (rd8(p) - b'0') as u64;
            if m != 0 {
                kept += 1;
            }
        } else {
            exp += 1;
        }
        p += 1;
    }
    if p < e && rd8(p) == b'.' {
        let mut q = p + 1;
        while q < e && rd8(q).is_ascii_digit() {
            seen = true;
            if kept < 19 {
                m = m * 10 + (rd8(q) - b'0') as u64;
                if m != 0 {
                    kept += 1;
                }
                exp -= 1;
            }
            q += 1;
        }
        p = q;
    }
    if !seen {
        return 0.0;
    }
    if p < e && matches!(rd8(p), b'e' | b'E' | b'd' | b'D') {
        let mut q = p + 1;
        let mut eneg = false;
        if q < e && matches!(rd8(q), b'+' | b'-') {
            eneg = rd8(q) == b'-';
            q += 1;
        }
        if q < e && rd8(q).is_ascii_digit() {
            let mut v: i32 = 0;
            while q < e && rd8(q).is_ascii_digit() {
                if v < 5200 {
                    v = v * 10 + (rd8(q) - b'0') as i32;
                }
                q += 1;
            }
            exp += if eneg { -v } else { v };
        }
    }
    let mut v = m as f64;
    if m != 0 && exp != 0 {
        let mut n = exp.unsigned_abs();
        let mut scale = 1.0f64;
        let mut base = 10.0f64;
        while n > 0 {
            if n & 1 != 0 {
                scale *= base;
            }
            base *= base;
            n >>= 1;
        }
        v = if exp > 0 { v * scale } else { v / scale };
    }
    if neg {
        -v
    } else {
        v
    }
}
