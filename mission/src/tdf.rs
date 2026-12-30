//! TDF text, read in place (`kit:docs/files-gate.md`, "The TDF reading").
//!
//! A file is the bytes of a `SimAlloc` buffer. `Doc::open` blanks the comments in the buffer and checks the grammar once; the lookups then
//! walk the text with the same tokenizer and keep no tree. A key's value is that of the last assignment of the name in the record (the
//! reading keeps a case variant in front of the earlier ones and a repeat of the same case in place, so the last assignment is the one a
//! lookup finds).
use crate::atoi_core::atoi_at;
use crate::imp;
use crate::mem::*;
use crate::num::atof_bits;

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

/// The address of the first `c` from `p` to `end`, or `end`: eight bytes a step.
#[inline(never)]
fn find(p: u32, end: u32, c: u8) -> u32 {
    const ONES: u64 = 0x0101_0101_0101_0101;
    let pat = c as u64 * ONES;
    let mut p = p;
    while p.wrapping_add(8) <= end {
        // SAFETY: eight bytes inside the text, which `end` bounds.
        let x = unsafe { (p as usize as *const u64).read_unaligned() } ^ pat;
        let t = x.wrapping_sub(ONES) & !x & (ONES << 7);
        if t != 0 {
            return p + (t.trailing_zeros() >> 3);
        }
        p += 8;
    }
    while p < end {
        if rd8(p) == c {
            return p;
        }
        p += 1;
    }
    end
}

fn trim(sp: Span) -> Span {
    let (mut s, mut e) = (sp.s, sp.e);
    if s < e && is_ws(rd8(s)) {
        while s < e && is_ws(rd8(s)) {
            s += 1;
        }
    }
    if e > s && is_ws(rd8(e - 1)) {
        while e > s && is_ws(rd8(e - 1)) {
            e -= 1;
        }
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
            let mut q = find(p + 1, end, b']');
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
            let mut q = find(p, end, b'=');
            if q >= end {
                return Tok::Bad;
            }
            let key = trim(Span { s: p, e: q });
            q += 1;
            let vs = q;
            q = find(q, end, b';');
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
        i = find(s + i, s + len, b'/') - s;
        if i >= len {
            break;
        }
        let next = if i + 1 < len { rd8(s + i + 1) } else { 0 };
        if next == b'/' {
            let j = find(s + i, s + len, b'\n') - s;
            fill(s + i, j - i, b' ');
            i += 1;
        } else if next == b'*' {
            let mut end = len;
            if i + 2 < end {
                end -= 1;
            }
            let mut j = i + 2;
            while j + 1 < len {
                j = find(s + j, s + len - 1, b'*') - s;
                if j + 1 >= len {
                    break;
                }
                if rd8(s + j + 1) == b'/' {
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
    /// The body of the first top-level record `GlobalHeader`, or none.
    pub header: Span,
}

/// What the walk keeps of a schema, in words: its body, its `type` key, and the bodies of its `specials`, `units` and `features`.
pub const SCHEMA_WORDS: u32 = 10;
pub const SCHEMA_BYTES: u32 = 4 * SCHEMA_WORDS;
const SUB_NAMES: [&[u8]; 3] = [b"specials", b"units", b"features"];

/// The table of the schemas of a header: an entry for each *n* below the number of `Schema` records the header has (the schemas 0, 1, 2, ...
/// that a choice takes stop at the first missing one, so a larger *n* is never reached). An allocation of the block, zeroed.
#[derive(Clone, Copy)]
pub struct Schemas {
    at: u32,
    cap: u32,
}

impl Schemas {
    /// Counts the records `Schema <n>` of the header and allocates the table.
    pub fn new(doc: &Doc) -> Schemas {
        let cap = doc.count_schemas();
        let at = imp::alloc(SCHEMA_BYTES * cap + 1);
        fill(at, SCHEMA_BYTES * cap + 1, 0);
        Schemas { at, cap }
    }

    pub fn free(self) {
        imp::free(self.at);
    }
}

/// The `Schema` the table holds for `n`, or none (no `Schema n` in the header, or an *n* the table doesn't hold).
#[derive(Clone, Copy)]
pub struct Schema {
    pub body: Span,
    pub kind: Span,
    pub specials: Span,
    pub units: Span,
    pub features: Span,
}

fn span_at(a: u32) -> Span {
    Span { s: rd32(a), e: rd32(a + 4) }
}

/// The schema `n` of the table (zeroed before the walk).
pub fn schema_at(table: Schemas, n: u32) -> Option<Schema> {
    if n >= table.cap {
        return None;
    }
    let a = table.at + SCHEMA_BYTES * n;
    let body = span_at(a);
    body.present().then(|| Schema { body, kind: span_at(a + 8), specials: span_at(a + 16), units: span_at(a + 24), features: span_at(a + 32) })
}

impl Doc {
    /// Reads the text of `len` bytes at `s`, or `None` when it can't be parsed.
    pub fn open(s: u32, len: u32) -> Option<Doc> {
        blank_comments(s, len);
        let end = s + len;
        let mut p = s;
        let mut depth = 0u32;
        let mut header = Span::NONE;
        let mut in_header = false;
        let mut seen = false;
        loop {
            match tok(p, end) {
                Tok::Eof => {
                    if depth > 0 {
                        return None;
                    }
                    break;
                }
                Tok::Bad => return None,
                Tok::Close { at, next } => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                    if depth == 0 && in_header {
                        header.e = at;
                        in_header = false;
                    }
                    p = next;
                }
                Tok::Open { name, body } => {
                    if depth == 0 && !seen && eq_ic(name, b"GlobalHeader") {
                        seen = true;
                        in_header = true;
                        header = Span { s: body, e: body };
                    }
                    depth += 1;
                    p = body;
                }
                Tok::Field { next, .. } => p = next,
            }
        }
        Some(Doc { end, header })
    }

    /// One walk of the header: the values of the keys `names` of the header itself (the last assignment of each), and the table at `table`
    /// (zeroed) of its records `Schema n`, the first of each *n*: the `type` key (the last assignment) and the first
    /// `specials`, `units` and `features` of each.
    pub fn header_walk<const N: usize>(&self, names: [&[u8]; N], table: Schemas) -> [Span; N] {
        let mut out = [Span::NONE; N];
        let header = self.header;
        let (mut p, mut depth) = (header.s, 0u32);
        // The entry of the schema being read, and the sub-record being read (0 to 2, 3 for none).
        let (mut entry, mut sub) = (0u32, 3usize);
        while p < header.e {
            match tok(p, self.end) {
                Tok::Field { key, val, next } => {
                    if depth == 0 {
                        let mut i = 0;
                        while i < N {
                            if eq_ic(key, names[i]) {
                                out[i] = val;
                            }
                            i += 1;
                        }
                    } else if depth == 1 && entry != 0 && eq_ic(key, b"type") {
                        wr32(entry + 8, val.s);
                        wr32(entry + 12, val.e);
                    }
                    p = next;
                }
                Tok::Open { name, body } => {
                    if depth == 0 {
                        if let Some(n) = schema_index(name) {
                            if n < table.cap as u64 && rd32(table.at + SCHEMA_BYTES * n as u32) == 0 {
                                entry = table.at + SCHEMA_BYTES * n as u32;
                                wr32(entry, body);
                            }
                        }
                    } else if depth == 1 && entry != 0 {
                        let mut i = 0;
                        while i < 3 {
                            if eq_ic(name, SUB_NAMES[i]) && rd32(entry + 16 + 8 * i as u32) == 0 {
                                sub = i;
                                wr32(entry + 16 + 8 * i as u32, body);
                            }
                            i += 1;
                        }
                    }
                    depth += 1;
                    p = body;
                }
                Tok::Close { at, next } => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                    if depth == 1 && sub != 3 {
                        wr32(entry + 20 + 8 * sub as u32, at);
                        sub = 3;
                    } else if depth == 0 && entry != 0 {
                        wr32(entry + 4, at);
                        entry = 0;
                    }
                    p = next;
                }
                _ => break,
            }
        }
        out
    }

    /// The number of records `Schema <n>` at the top of the header.
    pub fn count_schemas(&self) -> u32 {
        let header = self.header;
        let (mut p, mut depth, mut count) = (header.s, 0u32, 0u32);
        while p < header.e {
            match tok(p, self.end) {
                Tok::Field { next, .. } => p = next,
                Tok::Open { name, body } => {
                    if depth == 0 && schema_index(name).is_some() {
                        count += 1;
                    }
                    depth += 1;
                    p = body;
                }
                Tok::Close { next, .. } => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                    p = next;
                }
                _ => break,
            }
        }
        count
    }

    /// Whether the header holds the text `word` anywhere, ignoring case: a cheap test that no value of it can be `word`.
    pub fn header_has(&self, word: &[u8]) -> bool {
        let h = self.header;
        let mut p = h.s;
        while p + word.len() as u32 <= h.e {
            if fold(rd8(p)) == fold(word[0]) && eq_ic(Span { s: p, e: p + word.len() as u32 }, word) {
                return true;
            }
            p += 1;
        }
        false
    }

    pub fn iter(&self, body: Span) -> Iter {
        Iter { p: body.s, body_end: body.e, end: self.end }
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
    /// A sub-record's body (between its braces).
    Record(Span),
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
            Tok::Open { body, .. } => {
                let mut depth = 1u32;
                let mut q = body;
                loop {
                    match tok(q, self.end) {
                        Tok::Close { at, next } => {
                            depth -= 1;
                            if depth == 0 {
                                self.p = next;
                                return Some(Item::Record(Span { s: body, e: at }));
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
    atoi_at(sp.len(), |i| rd8(sp.s + i))
}

/// C's `atof` of the value (the kit's text-to-number rule, `num.rs`): 0.0 for an absent value.
pub fn atof(sp: Span) -> f64 {
    if !sp.present() {
        return 0.0;
    }
    f64::from_bits(atof_bits(sp.len(), |i| rd8(sp.s + i)))
}

/// *n* of a record name `Schema <n>` (decimal, no leading zeros).
pub fn schema_index(name: Span) -> Option<u64> {
    if !starts_ic(name, b"Schema ") || name.len() < 8 {
        return None;
    }
    let digits = Span { s: name.s + 7, e: name.e };
    if digits.len() > 10 || (digits.len() > 1 && digits.byte(0) == b'0') {
        return None;
    }
    let mut v = 0u64;
    let mut i = 0;
    while i < digits.len() {
        let b = digits.byte(i);
        if !b.is_ascii_digit() {
            return None;
        }
        v = v * 10 + (b - b'0') as u64;
        i += 1;
    }
    Some(v)
}
