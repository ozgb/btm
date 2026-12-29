//! The text of a TDF file (`specs/features.md`, "The text of a TDF file").
use super::number;

const NAME_SIZE: usize = 64;

fn is_blank(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

macro_rules! keys {
    ($($key:ident = $name:literal,)*) => {
        /// The keys that the load reads from a feature's record.
        #[derive(Clone, Copy)]
        pub enum Key {
            $($key,)*
        }

        impl Key {
            const COUNT: usize = [$(Key::$key,)*].len();

            /// The key of this name, which is in lower case.
            fn named(name: &[u8]) -> Option<Self> {
                match name {
                    $($name => Some(Key::$key),)*
                    _ => None,
                }
            }
        }
    };
}

keys! {
    BurnWeapon = b"burnweapon",
    Description = b"description",
    FootprintX = b"footprintx",
    FootprintZ = b"footprintz",
    Height = b"height",
    SpreadChance = b"spreadchance",
    Reproduce = b"reproduce",
    ReproduceArea = b"reproducearea",
    Metal = b"metal",
    Energy = b"energy",
    Damage = b"damage",
    SparkTime = b"sparktime",
    Animating = b"animating",
    AnimTrans = b"animtrans",
    ShadTrans = b"shadtrans",
    Flamable = b"flamable",
    Geothermal = b"geothermal",
    Blocking = b"blocking",
    Reclaimable = b"reclaimable",
    AutoReclaimable = b"autoreclaimable",
    Indestructible = b"indestructible",
    NoDisplayInfo = b"nodisplayinfo",
    NoDrawUnderGray = b"nodrawundergray",
    Object = b"object",
    Filename = b"filename",
    SeqName = b"seqname",
    SeqNameShad = b"seqnameshad",
    SeqNameBurn = b"seqnameburn",
    SeqNameBurnShad = b"seqnameburnshad",
    SeqNameDie = b"seqnamedie",
    SeqNameDieShad = b"seqnamedieshad",
    SeqNameReclamate = b"seqnamereclamate",
    SeqNameReclamateShad = b"seqnamereclamateshad",
    FeatureDead = b"featuredead",
    FeatureReclamate = b"featurereclamate",
    FeatureBurnt = b"featureburnt",
}

/// The length of the longest key.
const LONGEST_KEY: usize = 20;

/// Where a value is in the text.
#[derive(Clone, Copy)]
struct Span {
    start: usize,
    end: usize,
}

/// The name of a section, of which the first 64 bytes count.
pub struct SectionName {
    bytes: [u8; NAME_SIZE],
    length: usize,
}

impl SectionName {
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.length]
    }

    pub fn is(&self, name: &[u8]) -> bool {
        self.as_bytes().eq_ignore_ascii_case(&name[..name.len().min(NAME_SIZE)])
    }
}

/// A hash of the bytes of a name that count, whatever the case.
pub fn hash(name: &[u8]) -> u32 {
    name.iter().take(NAME_SIZE).fold(0x811c_9dc5, |hash, byte| (hash ^ byte.to_ascii_lowercase() as u32).wrapping_mul(16_777_619))
}

/// A section of the root.
pub struct Section {
    pub name: SectionName,
    /// Where the name starts.
    pub name_at: usize,
    /// Where the fields start.
    pub body: usize,
}

#[derive(Clone, Copy)]
pub struct Tdf(&'static [u8]);

impl Tdf {
    pub fn new(bytes: &'static [u8]) -> Self {
        Tdf(bytes)
    }

    fn byte(self, at: usize) -> u8 {
        self.0.get(at).copied().unwrap_or(0)
    }

    /// The character at `at` and the place after it. A comment is one blank.
    #[inline(always)]
    fn read(self, at: usize) -> (u8, usize) {
        let byte = self.byte(at);
        if byte == b'/' {
            match self.byte(at + 1) {
                b'/' => {
                    let mut end = at + 2;
                    while end < self.0.len() && self.byte(end) != b'\n' {
                        end += 1;
                    }
                    return (b' ', end);
                }
                b'*' => {
                    let mut end = at + 2;
                    while end < self.0.len() {
                        if self.byte(end) == b'*' && self.byte(end + 1) == b'/' {
                            return (b' ', end + 2);
                        }
                        end += 1;
                    }
                    return (b' ', end.min(self.0.len()));
                }
                _ => {}
            }
        }
        (byte, at + 1)
    }

    #[inline(always)]
    fn skip_blanks(self, mut at: usize) -> usize {
        while at < self.0.len() {
            let (byte, next) = self.read(at);
            if !is_blank(byte) {
                break;
            }
            at = next;
        }
        at
    }

    /// The first place from `at` that has the byte `a` or `b`, or the text's end. Looks at eight bytes at a time: the files are megabytes, and
    /// each pass of a loop costs fuel.
    fn find(self, mut at: usize, a: u8, b: u8) -> usize {
        const ONES: u64 = 0x0101_0101_0101_0101;
        const LOW_7: u64 = 0x7f7f_7f7f_7f7f_7f7f;
        /// The high bit of each byte that is 0.
        fn zeroes(word: u64) -> u64 {
            !(((word & LOW_7) + LOW_7) | word | LOW_7)
        }
        while let Some(&chunk) = self.0.get(at..).and_then(|rest| rest.first_chunk()) {
            let word = u64::from_le_bytes(chunk);
            let found = zeroes(word ^ (ONES * a as u64)) | zeroes(word ^ (ONES * b as u64));
            if found != 0 {
                return at + (found.trailing_zeros() >> 3) as usize;
            }
            at += 8;
        }
        while at < self.0.len() && self.0[at] != a && self.0[at] != b {
            at += 1;
        }
        at
    }

    /// The place after the next `stop` that is in no comment, or the text's end.
    #[inline(always)]
    fn skip_past(self, mut at: usize, stop: u8) -> usize {
        at = self.find(at, stop, b'/');
        if self.byte(at) == b'/' {
            at = self.find_past_slashes(at, stop);
        }
        self.0.len().min(at + 1)
    }

    /// The next `stop` that is in no comment, from a slash at `at`. Apart from `skip_past`, so that a field without a slash costs no pass of
    /// this loop.
    #[inline(never)]
    fn find_past_slashes(self, mut at: usize, stop: u8) -> usize {
        while self.byte(at) == b'/' {
            at = self.find(self.read(at).1, stop, b'/');
        }
        at
    }

    /// At least the number of sections in the text.
    pub fn count_brackets(self) -> usize {
        let mut count = 0;
        let mut at = self.find(0, b'[', b'[');
        while at < self.0.len() {
            count += 1;
            at = self.find(at + 1, b'[', b'[');
        }
        count
    }

    /// The name that starts at `at`, after a `[`, and the place after its `]`.
    fn read_name(self, mut at: usize) -> (SectionName, usize) {
        let mut name = SectionName { bytes: [0; NAME_SIZE], length: 0 };
        let mut read = 0;
        while at < self.0.len() {
            let (byte, next) = self.read(at);
            at = next;
            if byte == b']' {
                break;
            }
            if read == 0 && is_blank(byte) {
                continue;
            }
            if let Some(place) = name.bytes.get_mut(read) {
                *place = byte;
                read += 1;
                if !is_blank(byte) {
                    name.length = read;
                }
            }
        }
        (name, at)
    }

    pub fn name_at(self, at: usize) -> SectionName {
        self.read_name(at).0
    }

    /// The place after the `{` that comes next, if one does.
    #[inline(always)]
    fn enter(self, at: usize) -> Option<usize> {
        let at = self.skip_blanks(at);
        if at >= self.0.len() {
            return None;
        }
        let (byte, next) = self.read(at);
        (byte == b'{').then_some(next)
    }

    /// The section that comes next in the root.
    pub fn next_section(self, at: usize) -> Option<Section> {
        let at = self.skip_blanks(at);
        if at >= self.0.len() {
            return None;
        }
        let (byte, name_at) = self.read(at);
        if byte != b'[' {
            return None;
        }
        let (name, at) = self.read_name(name_at);
        Some(Section { name, name_at, body: self.enter(at)? })
    }

    /// The place after the `}` of the section whose fields start at `at`.
    pub fn skip_section(self, mut at: usize) -> usize {
        let mut depth = 1;
        loop {
            at = self.skip_blanks(at);
            if at >= self.0.len() {
                return at;
            }
            let (byte, next) = self.read(at);
            match byte {
                b'}' => {
                    at = next;
                    depth -= 1;
                    if depth == 0 {
                        return at;
                    }
                }
                b'[' => {
                    at = self.skip_past(next, b']');
                    if let Some(body) = self.enter(at) {
                        at = body;
                        depth += 1;
                    }
                }
                _ => {
                    at = self.skip_past(at, b'=');
                    at = self.skip_past(at, b';');
                }
            }
        }
    }

    /// Reads the fields of the section that starts at `at`, but not those of its sections.
    pub fn record(self, mut at: usize) -> Record {
        let mut record = Record { text: self, fields: [None; Key::COUNT] };
        let mut depth = 1;
        loop {
            at = self.skip_blanks(at);
            if at >= self.0.len() {
                return record;
            }
            let (byte, next) = self.read(at);
            match byte {
                b'}' => {
                    at = next;
                    depth -= 1;
                    if depth == 0 {
                        return record;
                    }
                }
                b'[' => {
                    at = self.skip_past(next, b']');
                    if let Some(body) = self.enter(at) {
                        at = body;
                        depth += 1;
                    }
                }
                _ => {
                    let (key, start) = self.read_key(at);
                    let (end, next) = self.value_end(start);
                    at = next;
                    if depth == 1 {
                        if let Some(key) = key {
                            record.fields[key as usize] = Some(Span { start, end });
                        }
                    }
                }
            }
        }
    }

    /// The key at `at`, if it is one that the load reads, and the place after its `=`.
    #[inline(always)]
    fn read_key(self, mut at: usize) -> (Option<Key>, usize) {
        /// A key that is longer, with the blanks before its `=`, is none that the load reads.
        const ROOM: usize = 32;
        let mut key = [0; LONGEST_KEY];
        // How many bytes are read, and how many up to the last that isn't blank.
        let (mut read, mut length) = (0, 0);
        while at < self.0.len() {
            let (byte, next) = self.read(at);
            at = next;
            if byte == b'=' {
                break;
            }
            if let Some(place) = key.get_mut(read) {
                *place = byte.to_ascii_lowercase();
            }
            read += 1;
            if !is_blank(byte) {
                length = read;
            }
        }
        let key = key.get(..length).filter(|_| read <= ROOM);
        (key.and_then(Key::named), at)
    }

    /// The place of the `;` that ends the value at `at`, and the place after it.
    #[inline(always)]
    fn value_end(self, mut at: usize) -> (usize, usize) {
        while at < self.0.len() {
            let (byte, next) = self.read(at);
            if byte == b';' {
                return (at, next);
            }
            at = next;
        }
        (at, at)
    }

    /// Writes the value without the blanks around it to `out`, as much as fits, and a NUL. Gives its length there.
    fn write(self, value: Span, out: &mut [u8]) -> usize {
        let room = out.len() - 1;
        let mut at = value.start;
        let (mut read, mut length) = (0, 0);
        while at < value.end {
            let (byte, next) = self.read(at);
            at = next;
            if read == 0 && is_blank(byte) {
                continue;
            }
            if read < room {
                out[read] = byte;
            }
            read += 1;
            if !is_blank(byte) {
                length = read;
            }
        }
        let length = length.min(room);
        out[length] = 0;
        length
    }
}

/// The fields of a feature's record.
pub struct Record {
    text: Tdf,
    /// By key, the value that comes last in the text.
    fields: [Option<Span>; Key::COUNT],
}

impl Record {
    pub fn has(&self, key: Key) -> bool {
        self.fields[key as usize].is_some()
    }

    /// Writes a value to `out`, as much as fits, and a NUL. Gives its length there, 0 for a field that is absent.
    pub fn text(&self, key: Key, out: &mut [u8]) -> usize {
        match self.fields[key as usize] {
            Some(value) => self.text.write(value, out),
            None => {
                out[0] = 0;
                0
            }
        }
    }

    pub fn int(&self, key: Key, default: i32) -> i32 {
        self.number(key).map_or(default, |number| number::int(number.as_bytes()))
    }

    /// The value as a double, 0 for a field that is absent.
    pub fn double(&self, key: Key) -> f64 {
        self.number(key).map_or(0.0, |number| number::double(number.as_bytes()))
    }

    fn number(&self, key: Key) -> Option<NumberText> {
        let value = self.fields[key as usize]?;
        let mut number = NumberText { bytes: [0; 65], length: 0 };
        number.length = self.text.write(value, &mut number.bytes);
        Some(number)
    }
}

/// The text of a number, of which the first 64 bytes count.
struct NumberText {
    bytes: [u8; 65],
    length: usize,
}

impl NumberText {
    fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.length]
    }
}
