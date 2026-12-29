//! The TDF text: records of fields, and the sections in them.
use super::atof::{atof, atoi};
use super::text::{compare, Bytes, StoredBytes};
use super::Loader;
use crate::import::load_slice;
use btm_abi::Pod;

#[repr(C)]
#[derive(Clone, Copy)]
struct Field {
    name: StoredBytes,
    value: StoredBytes,
}

// SAFETY: four words.
unsafe impl Pod for Field {}

/// The fields of one section, in the order of their names without regard to case.
pub struct Fields {
    all: &'static mut [Field],
    count: usize,
}

impl Fields {
    /// A section keeps no more.
    const MOST: usize = 2048;

    pub fn new() -> Self {
        Fields { all: load_slice(Self::MOST), count: 0 }
    }

    pub fn clear(&mut self) {
        self.count = 0;
    }

    pub fn names(&self) -> impl Iterator<Item = Bytes> + '_ {
        self.all[..self.count].iter().map(|field| field.name.get())
    }

    /// The place of the first field whose name is not below `name`.
    fn place(&self, name: &[u8]) -> usize {
        self.all[..self.count].partition_point(|field| compare(field.name.get(), name).is_lt())
    }

    /// Adds a field before the first one not below it, or gives that one the value when it has the same name, case included.
    fn insert(&mut self, name: Bytes, value: Bytes) {
        if self.count >= Self::MOST {
            return;
        }
        let place = self.place(name);
        let value = StoredBytes::new(value);
        if place < self.count && self.all[place].name.get() == name {
            self.all[place].value = value;
            return;
        }
        self.all.copy_within(place..self.count, place + 1);
        self.all[place] = Field { name: StoredBytes::new(name), value };
        self.count += 1;
    }

    /// The value of the first field of this name, without regard to case.
    pub fn find(&self, name: &[u8]) -> Option<Bytes> {
        let field = self.all[..self.count].get(self.place(name))?;
        field.name.get().eq_ignore_ascii_case(name).then(|| field.value.get())
    }

    pub fn int_or(&self, name: &[u8], default: i32) -> i32 {
        self.find(name).map_or(default, atoi)
    }

    pub fn double_or(&self, name: &[u8], default: f64) -> f64 {
        self.find(name).map_or(default, atof)
    }
}

/// Makes blanks of the comments.
fn blank_comments(text: &mut [u8]) {
    let len = text.len();
    let mut at = 0;
    while at < len {
        match (text[at], text.get(at + 1)) {
            (b'/', Some(b'/')) => {
                while at < len && text[at] != b'\n' {
                    text[at] = b' ';
                    at += 1;
                }
            }
            (b'/', Some(b'*')) => {
                text[at..at + 2].copy_from_slice(b"  ");
                at += 2;
                while at < len && !(text[at] == b'*' && text.get(at + 1) == Some(&b'/')) {
                    text[at] = b' ';
                    at += 1;
                }
                if at < len {
                    text[at..at + 2].copy_from_slice(b"  ");
                    at += 2;
                }
            }
            _ => at += 1,
        }
    }
}

fn is_blank(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

fn trim(text: Bytes) -> Bytes {
    let start = text.iter().position(|&byte| !is_blank(byte)).unwrap_or(text.len());
    let end = text.iter().rposition(|&byte| !is_blank(byte)).map_or(start, |last| last + 1);
    &text[start..end]
}

/// A text and how far it is read. A text that breaks off is read to its end.
pub struct Tdf {
    text: Bytes,
    at: usize,
}

impl Tdf {
    pub fn new(text: &'static mut [u8]) -> Self {
        blank_comments(text);
        Tdf { text, at: 0 }
    }

    /// Reads the next record into the loader's fields. Gives its name, or `None` when there are no more.
    pub fn next_record(&mut self, loader: &mut Loader) -> Option<Bytes> {
        loop {
            match self.skip_blanks()? {
                b'}' => return None,
                b'[' => {
                    let name = self.read_head()?;
                    loader.fields.clear();
                    loader.damage.clear();
                    loader.has_damage = false;
                    self.read_sections(loader);
                    return Some(name);
                }
                _ => self.read_field()?,
            };
        }
    }

    /// Reads a record up to its `}`. The sections in it only count for their `}`, but for the first `[DAMAGE]`.
    fn read_sections(&mut self, loader: &mut Loader) -> Option<()> {
        let mut depth = 1;
        let mut is_in_damage = false;
        loop {
            match self.skip_blanks()? {
                b'}' => {
                    self.at += 1;
                    depth -= 1;
                    match depth {
                        0 => return Some(()),
                        1 => is_in_damage = false,
                        _ => (),
                    }
                }
                b'[' => {
                    let name = self.read_head()?;
                    if depth == 1 && !loader.has_damage && name.eq_ignore_ascii_case(b"damage") {
                        loader.has_damage = true;
                        is_in_damage = true;
                    }
                    depth += 1;
                }
                _ => {
                    let (name, value) = self.read_field()?;
                    match depth {
                        1 => loader.fields.insert(name, value),
                        2 if is_in_damage => loader.damage.insert(name, value),
                        _ => (),
                    }
                }
            }
        }
    }

    /// The byte after the blanks here.
    fn skip_blanks(&mut self) -> Option<u8> {
        while let Some(&byte) = self.text.get(self.at) {
            if !is_blank(byte) {
                return Some(byte);
            }
            self.at += 1;
        }
        None
    }

    /// The text up to the next `stop`, which is read too.
    fn read_until(&mut self, stop: u8) -> Option<Bytes> {
        let rest = &self.text[self.at..];
        let Some(len) = rest.iter().position(|&byte| byte == stop) else {
            self.at = self.text.len();
            return None;
        };
        self.at += len + 1;
        Some(trim(&rest[..len]))
    }

    fn read_field(&mut self) -> Option<(Bytes, Bytes)> {
        let name = self.read_until(b'=')?;
        Some((name, self.read_until(b';')?))
    }

    /// Reads a section's name in brackets, and its `{`.
    fn read_head(&mut self) -> Option<Bytes> {
        self.at += 1;
        let name = self.read_until(b']')?;
        if self.skip_blanks() != Some(b'{') {
            self.at = self.text.len();
            return None;
        }
        self.at += 1;
        Some(name)
    }
}
