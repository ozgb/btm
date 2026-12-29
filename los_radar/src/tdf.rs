//! The TDF text of the line of sight file (`specs/los_radar.md`, "The TDF text").

/// The text of a TDF file, without its comments.
#[derive(Clone, Copy)]
pub struct Tdf<'a>(&'a [u8]);

/// What a section has between its braces.
#[derive(Clone, Copy)]
pub struct Section<'a>(&'a [u8]);

/// The name of a section or a field of a series: a word and a number.
pub struct Name {
    text: [u8; 16],
    length: usize,
}

impl Name {
    /// `word` has up to 6 letters.
    pub fn numbered(word: &[u8], number: u32) -> Self {
        let mut name = Name { text: [0; 16], length: word.len() };
        name.text[..word.len()].copy_from_slice(word);
        let mut place = 1;
        while number / place >= 10 {
            place *= 10;
        }
        while place > 0 {
            name.text[name.length] = b'0' + (number / place % 10) as u8;
            name.length += 1;
            place /= 10;
        }
        name
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.text[..self.length]
    }
}

impl<'a> Tdf<'a> {
    /// Reads a file's text, whose comments become blanks in place.
    pub fn new(text: &'a mut [u8]) -> Self {
        let mut start = 0;
        while start < text.len() {
            let rest = &text[start..];
            let length = match rest {
                [b'/', b'/', ..] => position(rest, b'\n').unwrap_or(rest.len()),
                [b'/', b'*', inner @ ..] => inner.windows(2).position(|pair| pair == b"*/").map_or(rest.len(), |end| end + 4),
                _ => {
                    start += 1;
                    continue;
                }
            };
            text[start..start + length].fill(b' ');
            start += length;
        }
        Tdf(text)
    }

    /// The first section of a name.
    pub fn section(self, name: &[u8]) -> Option<Section<'a>> {
        let mut rest = self.0;
        loop {
            let (_, after) = split_at_byte(rest, b'[')?;
            let (title, after) = split_at_byte(after, b']')?;
            let body = trim_start(after).strip_prefix(b"{")?;
            let (fields, after) = split_at_byte(body, b'}').unwrap_or((body, &[]));
            if trim(title).eq_ignore_ascii_case(name) {
                return Some(Section(fields));
            }
            rest = after;
        }
    }
}

impl<'a> Section<'a> {
    /// The value of the last field of a name.
    pub fn field(self, name: &[u8]) -> Option<&'a [u8]> {
        let mut rest = self.0;
        let mut found = None;
        while let Some((key, after)) = split_at_byte(rest, b'=') {
            let (value, after) = split_at_byte(after, b';').unwrap_or((after, &[]));
            if trim(key).eq_ignore_ascii_case(name) {
                found = Some(trim(value));
            }
            rest = after;
        }
        found
    }

    /// The integer in a field, or 0 without the field.
    pub fn int(self, name: &[u8]) -> i32 {
        self.field(name).map_or(0, atoi)
    }
}

/// The integers of a text, split at runs of commas and spaces.
pub struct Ints<'a>(pub &'a [u8]);

impl Ints<'_> {
    /// The next integer, or 0 after the last.
    pub fn take(&mut self) -> i32 {
        let is_gap = |byte: &u8| matches!(byte, b',' | b' ');
        let start = self.0.iter().position(|byte| !is_gap(byte)).unwrap_or(self.0.len());
        let text = &self.0[start..];
        let (token, rest) = text.split_at(text.iter().position(is_gap).unwrap_or(text.len()));
        self.0 = rest;
        atoi(token)
    }
}

fn position(text: &[u8], byte: u8) -> Option<usize> {
    text.iter().position(|other| *other == byte)
}

/// The text before the first `byte`, and that after it.
fn split_at_byte(text: &[u8], byte: u8) -> Option<(&[u8], &[u8])> {
    let at = position(text, byte)?;
    Some((&text[..at], &text[at + 1..]))
}

fn is_blank(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

fn trim_start(mut text: &[u8]) -> &[u8] {
    while let [first, rest @ ..] = text {
        if !is_blank(*first) {
            break;
        }
        text = rest;
    }
    text
}

fn trim(text: &[u8]) -> &[u8] {
    let mut text = trim_start(text);
    while let [rest @ .., last] = text {
        if !is_blank(*last) {
            break;
        }
        text = rest;
    }
    text
}

/// The integer a text starts with, as C's `atoi` reads it.
fn atoi(text: &[u8]) -> i32 {
    const VERTICAL_TAB: u8 = 11;
    const FORM_FEED: u8 = 12;
    let start = text.iter().position(|byte| !is_blank(*byte) && !matches!(*byte, VERTICAL_TAB | FORM_FEED));
    let text = &text[start.unwrap_or(text.len())..];
    let (is_negative, digits) = match text {
        [b'-', digits @ ..] => (true, digits),
        [b'+', digits @ ..] => (false, digits),
        digits => (false, digits),
    };
    let mut value = 0i32;
    for digit in digits.iter().take_while(|byte| byte.is_ascii_digit()) {
        value = value.wrapping_mul(10).wrapping_add((digit - b'0') as i32);
    }
    if is_negative {
        value.wrapping_neg()
    } else {
        value
    }
}
