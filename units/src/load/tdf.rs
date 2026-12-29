//! The TDF text: fields, and sections with fields and sections of their own.
use super::atof::{atof, atoi};
use super::text::{cut, is_blank, trim, Bytes, StoredBytes};

/// Makes blanks of the comments.
fn blank_comments(text: &mut [u8]) {
    let mut at = 0;
    while at + 1 < text.len() {
        let rest = &text[at..];
        let len = match (rest[0], rest[1]) {
            (b'/', b'/') => rest.iter().position(|&byte| byte == b'\n'),
            (b'/', b'*') => rest[2..].windows(2).position(|pair| pair == b"*/").map(|len| 2 + len + 2),
            _ => {
                at += 1;
                continue;
            }
        };
        let end = len.map_or(text.len(), |len| at + len);
        text[at..end].fill(b' ');
        at = end;
    }
}

/// An item of a text, with its name.
pub enum Item {
    Field(Bytes, Bytes),
    /// A section and its text, without the braces.
    Section(Bytes, Bytes),
}

/// A text and how far it is read, as an iterator over its items up to its `}`. A text that breaks off is read to its end.
#[derive(Clone)]
pub struct Tdf {
    text: Bytes,
    at: usize,
}

impl Tdf {
    /// Reads a file, whose comments it takes out.
    pub fn new(file: &'static mut [u8]) -> Self {
        blank_comments(file);
        Self::of(file)
    }

    /// Reads the text of a section.
    pub fn of(text: Bytes) -> Self {
        Tdf { text, at: 0 }
    }

    pub fn sections(self) -> impl Iterator<Item = (Bytes, Bytes)> {
        self.filter_map(|item| match item {
            Item::Section(name, text) => Some((name, text)),
            Item::Field(..) => None,
        })
    }

    pub fn fields(self) -> impl Iterator<Item = (Bytes, Bytes)> + Clone {
        self.filter_map(|item| match item {
            Item::Field(name, value) => Some((name, value)),
            Item::Section(..) => None,
        })
    }

    /// The text of the first section of this name, without regard to case.
    pub fn find_section(self, name: &[u8]) -> Option<Bytes> {
        self.sections().find(|(other, _)| other.eq_ignore_ascii_case(name)).map(|(_, text)| text)
    }

    /// The byte after the blanks here.
    fn skip_blanks(&mut self) -> Option<u8> {
        let rest = self.text.get(self.at..)?;
        let blanks = rest.iter().position(|&byte| !is_blank(byte))?;
        self.at += blanks;
        Some(rest[blanks])
    }

    /// The text up to the next `stop`, which is read too.
    fn read_until(&mut self, stop: u8) -> Option<Bytes> {
        let rest = &self.text[self.at..];
        let len = rest.iter().position(|&byte| byte == stop)?;
        self.at += len + 1;
        Some(&rest[..len])
    }

    fn read_field(&mut self) -> Option<(Bytes, Bytes)> {
        let name = self.read_until(b'=')?;
        Some((name, self.read_until(b';')?))
    }

    /// Reads a section's name in brackets, and its `{`.
    fn read_head(&mut self) -> Option<Bytes> {
        self.at += 1;
        let name = self.read_until(b']')?;
        (self.skip_blanks()? == b'{').then(|| self.at += 1)?;
        Some(name)
    }

    /// Reads up to the `}` of the section here.
    fn read_section(&mut self) -> Option<()> {
        /// Sections in each other, which a text with more breaks off at.
        const DEEPEST: usize = 24;
        let mut depth = 1;
        while depth > 0 {
            match self.skip_blanks()? {
                b'}' => {
                    self.at += 1;
                    depth -= 1;
                }
                b'[' => {
                    self.read_head()?;
                    if depth == DEEPEST {
                        return None;
                    }
                    depth += 1;
                }
                _ => {
                    self.read_field()?;
                }
            }
        }
        Some(())
    }

    fn read_item(&mut self) -> Option<Item> {
        match self.skip_blanks()? {
            b'}' => None,
            b'[' => {
                let name = trim(self.read_head()?);
                let start = self.at;
                if self.read_section().is_none() {
                    self.at = self.text.len();
                }
                let text = &self.text[start..self.at];
                Some(Item::Section(name, text.strip_suffix(b"}").unwrap_or(text)))
            }
            _ => self.read_field().map(|(name, value)| Item::Field(trim(name), trim(value))),
        }
    }
}

impl Iterator for Tdf {
    type Item = Item;

    fn next(&mut self) -> Option<Item> {
        let item = self.read_item();
        if item.is_none() {
            self.at = self.text.len();
        }
        item
    }
}

#[derive(Clone, Copy)]
struct Field {
    name: StoredBytes,
    value: StoredBytes,
}

/// The fields of a section in their order, so that a search of one doesn't read the text.
pub struct Fields {
    all: [Field; 256],
}

/// A section whose fields are searched: in the list of them, or in the text when it has more than a list holds.
#[derive(Clone, Copy)]
pub struct Section<'a> {
    text: Bytes,
    listed: Option<&'a [Field]>,
}

impl Fields {
    pub const fn new() -> Self {
        Fields { all: [Field { name: StoredBytes::NONE, value: StoredBytes::NONE }; 256] }
    }

    pub fn list(&mut self, text: Bytes) -> Section<'_> {
        let mut count = 0;
        for (name, value) in Tdf::of(text).fields() {
            let Some(place) = self.all.get_mut(count) else { return Section::of(text) };
            *place = Field { name: StoredBytes::new(name), value: StoredBytes::new(value) };
            count += 1;
        }
        Section { text, listed: Some(&self.all[..count]) }
    }
}

impl<'a> Section<'a> {
    pub fn of(text: Bytes) -> Self {
        Section { text, listed: None }
    }

    #[cfg(all(test, feature = "mods"))]
    pub fn is_listed(self) -> bool {
        self.listed.is_some()
    }

    /// The value of the last field of this name, without regard to case.
    pub fn find(self, name: &[u8]) -> Option<Bytes> {
        match self.listed {
            Some(fields) => {
                let field = fields.iter().rev().find(|field| field.name.get().eq_ignore_ascii_case(name))?;
                Some(field.value.get())
            }
            None => Tdf::of(self.text).fields().filter(|(other, _)| other.eq_ignore_ascii_case(name)).last().map(|(_, value)| value),
        }
    }

    pub fn int_or(self, name: &[u8], default: i32) -> i32 {
        self.find(name).map_or(default, atoi)
    }

    pub fn int(self, name: &[u8]) -> i32 {
        self.int_or(name, 0)
    }

    pub fn double(self, name: &[u8]) -> Option<f64> {
        self.find(name).map(atof)
    }

    /// The value cut to `room` bytes with a NUL after it.
    pub fn text(self, name: &[u8], room: usize) -> Option<Bytes> {
        self.find(name).map(|value| cut(value, room - 1))
    }
}
