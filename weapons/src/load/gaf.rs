//! The GAF files of the explosions, which are loaded once and stay.
use super::text::{bytes_at, compare, cut, stem, Bytes, StoredBytes};
use super::Loader;
use crate::import::load_slice;
use btm_abi::{Field, Frame, FrameRef, Gaf, LoadRef, Pod, Record, Sequence};

#[repr(C)]
#[derive(Clone, Copy)]
struct LoadedGaf {
    name: StoredBytes,
    file: LoadRef<Gaf>,
}

// SAFETY: three words.
unsafe impl Pod for LoadedGaf {}

pub struct Gafs {
    all: &'static mut [LoadedGaf],
    count: usize,
}

impl Gafs {
    /// More files are loaded again for each use.
    const MOST: usize = 512;

    pub fn new() -> Self {
        Gafs { all: load_slice(Self::MOST), count: 0 }
    }

    fn find(&self, name: &[u8]) -> Option<Gaf> {
        let gaf = self.all[..self.count].iter().find(|gaf| gaf.name.get().eq_ignore_ascii_case(name))?;
        // SAFETY: `add` was given a file.
        unsafe { gaf.file.get() }
    }

    fn add(&mut self, name: Bytes, file: Gaf) {
        if let Some(place) = self.all.get_mut(self.count) {
            *place = LoadedGaf { name: StoredBytes::new(name), file: LoadRef::to(file) };
            self.count += 1;
        }
    }
}

/// A file that is being loaded, whose references still are offsets in it.
struct RawFile {
    first: u32,
    end: u32,
}

impl RawFile {
    /// Makes an address of a reference's offset, and gives the record it refers to, or `None` when either is outside the file.
    fn relocate<R: Record>(&self, reference: Field<LoadRef<R>>) -> Option<R> {
        if !(self.first..=self.end.wrapping_sub(4)).contains(&reference.addr()) {
            return None;
        }
        let addr = self.first.wrapping_add(reference.bits().get());
        reference.set(LoadRef::new(addr));
        // SAFETY: the offsets of a GAF file are of records in it.
        (self.first..self.end).contains(&addr).then(|| unsafe { R::at(addr) })
    }

    fn relocate_all(&self) -> Gaf {
        // SAFETY: a file starts with its header.
        let gaf = unsafe { Gaf::at(self.first) };
        // a damaged file can count more sequences than it has room for
        let room = self.end.saturating_sub(gaf.sequences().nth(0).addr()) / 4;
        let count = (gaf.count().get().max(0) as u32).min(room);
        if count as i16 != gaf.count().get() {
            gaf.count().set(count as i16);
        }
        for number in 0..count {
            let reference = gaf.sequences().nth(number).sequence();
            let Some(sequence) = self.relocate(reference) else {
                reference.set(LoadRef::NULL);
                continue;
            };
            for index in 0..sequence.count().get() as u32 {
                if let Some(frame) = self.relocate(sequence.frames().nth(index).frame()) {
                    self.relocate_layers(frame);
                }
            }
        }
        gaf
    }

    fn relocate_layers(&self, frame: Frame) {
        let Some(first) = self.relocate(frame.data()) else { return };
        for layer in 0..frame.layers().get() as u32 {
            // SAFETY: a frame with layers has a reference to each, in a row.
            let layer = unsafe { FrameRef::at(first.addr().wrapping_add(FrameRef::SIZE * layer)) };
            if let Some(frame) = self.relocate(layer.frame()) {
                self.relocate(frame.data());
            }
        }
    }
}

/// The sequence of this name, made to play once.
fn find_sequence(gaf: Gaf, name: &[u8]) -> Option<Sequence> {
    let sequence = (0..gaf.count().get().max(0) as u32)
        // SAFETY: the file's references are to its sequences now.
        .filter_map(|number| unsafe { gaf.sequences().nth(number).sequence().get().get() })
        // SAFETY: a sequence has a text for its name, which nothing writes.
        .find(|sequence| compare(unsafe { bytes_at(sequence.name().addr()) }, name).is_eq())?;
    sequence.loops().set(0);
    Some(sequence)
}

impl Loader {
    /// The sequence that two fields of the record name, by its file and its name in there. Null unless it has both.
    pub fn sequence(&mut self, file_field: &[u8], name_field: &[u8]) -> LoadRef<Sequence> {
        self.find_sequence(file_field, name_field).map_or(LoadRef::NULL, LoadRef::to)
    }

    fn find_sequence(&mut self, file_field: &[u8], name_field: &[u8]) -> Option<Sequence> {
        const LONGEST: usize = 255;
        let (file, name) = (self.fields.find(file_field)?, self.fields.find(name_field)?);
        let file = cut(file, LONGEST);
        let gaf = match self.gafs.find(stem(file)) {
            Some(gaf) => gaf,
            None => {
                let bytes = self.files.read(b"anims\\", file, b".GAF")?;
                let first = bytes.as_mut_ptr() as usize as u32;
                let gaf = RawFile { first, end: first.wrapping_add(bytes.len() as u32) }.relocate_all();
                self.gafs.add(stem(file), gaf);
                gaf
            }
        };
        find_sequence(gaf, cut(name, LONGEST))
    }
}
