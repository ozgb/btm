//! The list of the feature files, and the index of the records in them.
use super::tdf::{self, Tdf};
use super::join;
use crate::import::{load_slice, load_value, read_file, FoundFile, Search, Source};
use btm_abi::{Pod, Static};
use core::ffi::CStr;

const DIRECTORY: &[u8] = b"features";
/// The longest path that the host takes.
const LONGEST_PATH: usize = 255;
/// What a search adds to the path of its directory.
const EVERYTHING: &[u8] = b"\\*";
/// How many files the list has room for at first. It doubles when it is full.
const FIRST_ROOM: usize = 4096;

/// A file in the load region.
#[repr(C)]
#[derive(Clone, Copy)]
struct FeatureFile {
    addr: u32,
    size: u32,
}

/// Where a record is.
#[repr(C)]
#[derive(Clone, Copy)]
struct IndexEntry {
    name_hash: u32,
    file: u32,
    body: u32,
    name: u32,
}

// SAFETY: words, without padding.
unsafe impl Pod for FeatureFile {}
// SAFETY: as above.
unsafe impl Pod for IndexEntry {}

impl FeatureFile {
    fn new(bytes: &'static [u8]) -> Self {
        FeatureFile { addr: bytes.as_ptr() as u32, size: bytes.len() as u32 }
    }

    fn text(self) -> Tdf {
        // SAFETY: the bytes that `new` was given, which nothing writes again.
        Tdf::new(unsafe { core::slice::from_raw_parts(self.addr as *const u8, self.size as usize) })
    }
}

/// What the load keeps between its slots.
#[derive(Clone, Copy)]
struct Records {
    files: &'static [FeatureFile],
    /// The records, in the order in which they are looked for.
    index: &'static [IndexEntry],
}

impl Records {
    const NONE: Self = Records { files: &[], index: &[] };

    fn get() -> Self {
        // SAFETY: the reference ends here, and `set` has none while this runs.
        unsafe { *RECORDS.borrow() }
    }

    fn set(self) {
        // SAFETY: as in `get`.
        unsafe { *RECORDS.borrow() = self }
    }
}

static RECORDS: Static<Records> = Static::new(Records::NONE);

/// The files as the walk finds them.
struct FileList {
    files: &'static mut [FeatureFile],
    count: usize,
}

impl FileList {
    /// Adds a file, unless it is empty or not readable.
    fn add(&mut self, path: &CStr) {
        let Some(bytes) = read_file(path) else { return };
        if self.count == self.files.len() {
            let larger = load_slice(2 * self.count);
            larger[..self.count].copy_from_slice(self.files);
            self.files = larger;
        }
        self.files[self.count] = FeatureFile::new(bytes);
        self.count += 1;
    }

    /// Adds the feature files of a directory and of those below it.
    fn walk(&mut self, directory: &[u8], source: Source) {
        let area = load_value::<WalkArea>();
        let Some(search) = Search::open(join(&mut area.pattern, [directory, EVERYTHING, b""]), &mut area.found, source, false) else {
            return;
        };
        loop {
            let name = area.found.name();
            // The host refuses a longer path, so such an entry is passed over.
            if name != b"." && name != b".." && directory.len() + 1 + name.len() <= LONGEST_PATH {
                let path = join(&mut area.path, [directory, b"\\", name]);
                if area.found.is_directory() {
                    let path = path.to_bytes();
                    if path.len() + EVERYTHING.len() <= LONGEST_PATH {
                        self.walk(path, source);
                    }
                } else if name.last_chunk::<4>().is_some_and(|end| end.eq_ignore_ascii_case(b".tdf")) {
                    self.add(path);
                }
            }
            if !search.next(&mut area.found) {
                break;
            }
        }
        search.close();
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct WalkArea {
    pattern: [u8; 304],
    found: FoundFile,
    unused: [u8; 16],
    path: [u8; 424],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CountArea {
    pattern: [u8; 304],
    found: FoundFile,
    unused: [u8; 16],
}

// SAFETY: bytes and a `Pod` whose size is a multiple of its alignment, at offsets that are too: no padding.
unsafe impl Pod for WalkArea {}
// SAFETY: as above.
unsafe impl Pod for CountArea {}

/// The number of entries that the archives from the position `first` on have below the directory.
fn count_entries(first: i32) -> i32 {
    let area = load_value::<CountArea>();
    let Some(search) = Search::open(join(&mut area.pattern, [DIRECTORY, EVERYTHING, b""]), &mut area.found, Source::Archives(first), true) else {
        return 0;
    };
    let mut count = 1;
    while search.next(&mut area.found) {
        count += 1;
    }
    search.close();
    count
}

pub fn list_files() {
    const MOST_ARCHIVES: i32 = 4096;
    let mut list = FileList { files: load_slice(FIRST_ROOM), count: 0 };
    list.walk(DIRECTORY, Source::Disk);
    // An archive that has entries is one from which on there are more than after it.
    let mut entries = count_entries(0);
    let mut archive = 0;
    while entries > 0 && archive < MOST_ARCHIVES {
        let after = count_entries(archive + 1);
        if entries > after {
            list.walk(DIRECTORY, Source::Archives(archive));
        }
        archive += 1;
        entries = after;
    }
    let FileList { files, count } = list;
    let files = &files[..count];
    Records { files, index: index(files) }.set();
}

fn index(files: &[FeatureFile]) -> &'static [IndexEntry] {
    let most: usize = files.iter().map(|file| file.text().count_brackets()).sum();
    let index = load_slice(most + 1);
    let mut count = 0;
    for (number, file) in files.iter().enumerate() {
        let text = file.text();
        let mut at = 0;
        while let Some(section) = text.next_section(at) {
            index[count] = IndexEntry {
                name_hash: tdf::hash(section.name.as_bytes()),
                file: number as u32,
                body: section.body as u32,
                name: section.name_at as u32,
            };
            count += 1;
            at = text.skip_section(section.body);
        }
    }
    &index[..count]
}

pub fn forget_files() {
    Records::NONE.set();
}

/// The record of this name that comes first.
pub fn find_record(name: &[u8]) -> Option<tdf::Record> {
    let records = Records::get();
    let hash = tdf::hash(name);
    records.index.iter().filter(|entry| entry.name_hash == hash).find_map(|entry| {
        let text = records.files[entry.file as usize].text();
        text.name_at(entry.name as usize).is(name).then(|| text.record(entry.body as usize))
    })
}
