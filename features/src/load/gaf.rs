//! A GAF in the load region, with addresses in place of its offsets (`specs/features.md`, "A loaded GAF").
use super::{is_named, LoadedFile};
use btm_abi::{Frame, FrameRef, Gaf, Record, Sequence, SequenceFrame, SequenceRef, Table};
use core::ffi::CStr;

/// Loads a file. `None` when it is missing or doesn't hold together: its types then have no pictures.
pub fn load(path: &CStr) -> Option<Gaf> {
    /// A sequence and the duration of its first frame.
    const SEQUENCE: u32 = 46;
    let file = LoadedFile::read(path)?;
    if !file.holds(0, Gaf::SIZE) {
        return None;
    }
    // SAFETY: the file is as large as the record.
    let gaf = unsafe { file.start::<Gaf>() };
    let count = gaf.count().get().max(0) as u32;
    if !file.holds(Gaf::SIZE, SequenceRef::SIZE * count) {
        return None;
    }
    for index in 0..count {
        let sequence = file.locate(gaf.sequences().nth(index).sequence(), SEQUENCE)?;
        let frames = sequence.count().get() as u32;
        if !file.holds_at(sequence.frames().nth(0).addr(), SequenceFrame::SIZE * frames) {
            return None;
        }
        for index in 0..frames {
            locate_frame(file, sequence.frames().nth(index))?;
        }
    }
    Some(gaf)
}

fn locate_frame(file: LoadedFile, entry: SequenceFrame) -> Option<()> {
    /// The bytes of a frame that the module looks at.
    const FRAME: u32 = 20;
    let frame: Frame = file.locate(entry.frame(), FRAME)?;
    let data = file.locate(frame.data(), 0)?;
    let layers = frame.layers().get() as u32;
    if layers == 0 {
        return Some(());
    }
    if !file.holds_at(data.addr(), FrameRef::SIZE * layers) {
        return None;
    }
    // SAFETY: the file holds as many.
    let refs = unsafe { Table::<FrameRef>::at(data.addr()) };
    for index in 0..layers {
        let layer = file.locate(refs.nth(index).frame(), FRAME)?;
        file.locate(layer.data(), 0)?;
    }
    Some(())
}

pub fn find_sequence(gaf: Gaf, name: &[u8]) -> Option<Sequence> {
    (0..gaf.count().get().max(0) as u32)
        // SAFETY: `load` made each of them the address of a sequence.
        .filter_map(|index| unsafe { gaf.sequences().nth(index).sequence().get().get() })
        .find(|sequence| is_named(sequence.name(), name))
}
