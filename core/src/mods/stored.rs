//! A part that is not held in memory (`specs/mods.md`, section 4.2): a file of the store that was checked when the set was
//! resolved and is read when it is first opened. Windows holds it open meanwhile; elsewhere it is opened again by its path.
use super::{gamedata, hex, Digest};
use files::vfs::{ModData, ModFile};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

/// The most files held open at once, on Windows; a part past it is held in memory. No file is held open elsewhere: Unix
/// limits the files a program has open (256 as shipped on macOS), the game's archives need some of them, and a held file
/// could still be written into.
pub(super) const HELD_OPEN_MAX: usize = 4096;

static OPEN: AtomicUsize = AtomicUsize::new(0);
/// The parts in use, by digest. It keeps none of them.
static OPENED: Mutex<BTreeMap<Digest, Weak<Stored>>> = Mutex::new(BTreeMap::new());
/// The file read last. A menu reads a map's header and then its picture: kept, the store is read once for them.
static LAST: Mutex<Option<(Digest, Arc<Vec<u8>>)>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug)]
pub(super) struct Stored {
    digest: Digest,
    size: u64,
    path: PathBuf,
    /// The handle the file is held by; None where it is opened again by its path.
    file: Option<Mutex<File>>,
    /// The bytes while anything holds them: a match keeps its map's, so that nothing about the store can happen to it.
    loaded: Mutex<Weak<Vec<u8>>>,
}

/// The part of digest `d`, while something still holds it.
pub(super) fn held(d: &Digest) -> Option<ModFile> {
    let f = lock(&OPENED).get(d).and_then(Weak::upgrade)?;
    Some(f)
}

/// Opens a file of the store. Windows lets no one write to it while it is open this way, and still lets it be deleted or
/// replaced, which leaves what the handle reads as it is.
fn open_to_hold(path: &Path) -> std::io::Result<File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ and FILE_SHARE_DELETE, not FILE_SHARE_WRITE
        options.share_mode(0x1 | 0x4);
    }
    options.open(path)
}

impl Stored {
    /// Checks that the store's file at `path` has the digest `d`, and on Windows holds it open. None when it has to be held and
    /// can't be: `most` are held already, or the system refuses the hold (while a program has the file open for writing).
    pub(super) fn open(path: PathBuf, d: &Digest, most: usize) -> Result<Option<Arc<Stored>>, super::store::Missing> {
        use super::store::Missing;
        let hold = cfg!(windows);
        if hold && OPEN.load(Ordering::Relaxed) >= most {
            return Ok(None);
        }
        let Ok(mut file) = open_to_hold(&path) else { return Ok(None) };
        let found = gamedata::reader_digest(&mut file, &mut vec![0; 1 << 16])?;
        if found != *d {
            return Err(Missing::Mismatch);
        }
        let size = file.metadata()?.len();
        let file = hold.then(|| Mutex::new(file));
        let stored = Arc::new(Stored::new(*d, size, path, file));
        let mut opened = lock(&OPENED);
        opened.retain(|_, w| w.strong_count() > 0);
        opened.insert(*d, Arc::downgrade(&stored));
        Ok(Some(stored))
    }

    fn new(digest: Digest, size: u64, path: PathBuf, file: Option<Mutex<File>>) -> Stored {
        if file.is_some() {
            OPEN.fetch_add(1, Ordering::Relaxed);
        }
        Stored { digest, size, path, file, loaded: Mutex::default() }
    }

    /// The file, its digest checked again: an error when it isn't the file that was resolved, or can't be read.
    fn read(&self) -> Result<Vec<u8>, String> {
        let cannot = |e: std::io::Error| format!("mods: cannot read {}: {e}", self.path.display());
        let mut bytes = Vec::new();
        // no room for the file is an error like another, and not the end of the program
        bytes.try_reserve_exact(self.size as usize + 1).map_err(|_| cannot(std::io::ErrorKind::OutOfMemory.into()))?;
        // one byte more than there should be shows a file that grew
        let most = self.size + 1;
        match &self.file {
            Some(held) => {
                let mut file = lock(held);
                file.seek(SeekFrom::Start(0)).map_err(cannot)?;
                (&mut *file).take(most).read_to_end(&mut bytes).map_err(cannot)?;
            }
            None => {
                File::open(&self.path).map_err(cannot)?.take(most).read_to_end(&mut bytes).map_err(cannot)?;
            }
        }
        if super::sha256(&bytes) != self.digest {
            return Err(format!("mods: the part {} in the store no longer matches its digest ({})", hex(&self.digest), self.path.display()));
        }
        Ok(bytes)
    }
}

impl Drop for Stored {
    fn drop(&mut self) {
        if self.file.is_some() {
            OPEN.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

impl ModData for Stored {
    fn size(&self) -> u64 {
        self.size
    }

    fn bytes(self: Arc<Self>) -> Result<Arc<Vec<u8>>, String> {
        let mut last = lock(&LAST);
        let mut loaded = lock(&self.loaded);
        let bytes = match loaded.upgrade() {
            Some(b) => b,
            None => Arc::new(self.read()?),
        };
        *loaded = Arc::downgrade(&bytes);
        *last = Some((self.digest, bytes.clone()));
        Ok(bytes)
    }

    fn held(&self) -> Option<&[u8]> {
        None
    }

    fn digest(&self) -> Option<&[u8; 32]> {
        Some(&self.digest)
    }
}

/// Held by the tests that read a part, which all change the file read last.
#[cfg(test)]
pub(super) static ONE_READER: Mutex<()> = Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::store::{Missing, Store, TestStore};

    fn hold(s: &Store, d: &Digest) -> Arc<Stored> {
        Stored::open(s.path_of(d).unwrap(), d, HELD_OPEN_MAX).unwrap().unwrap()
    }

    #[test]
    fn a_part_is_read_when_asked_for_and_once() {
        let _one = lock(&ONE_READER);
        let t = TestStore::new("held-open");
        let d = t.put(b"terrain of a test");
        let f = t.store().open_part(&d).unwrap();
        assert_eq!((f.held(), f.digest(), f.size()), (None, Some(&d), 17));
        assert!(Arc::ptr_eq(&f, &t.store().open_part(&d).unwrap()));
        let bytes = f.clone().bytes().unwrap();
        assert_eq!(*bytes, b"terrain of a test");
        // what something holds is not read again, whatever has become of the store and whatever was read since
        std::fs::remove_file(t.store().path_of(&d).unwrap()).unwrap();
        let other = t.put(b"another terrain");
        t.store().open_part(&other).unwrap().bytes().unwrap();
        assert!(Arc::ptr_eq(&bytes, &f.clone().bytes().unwrap()));
    }

    #[test]
    fn a_part_is_refused_as_a_file_read_whole_is() {
        let t = TestStore::new("held-refused");
        let d = t.put(b"terrain to refuse");
        let s = t.store();
        let held = s.open_part(&d).unwrap();
        // still held, the store is looked at again
        std::fs::remove_file(s.path_of(&d).unwrap()).unwrap();
        assert_eq!(s.open_part(&d).err(), Some(Missing::NotThere));
        std::fs::write(s.path_of(&d).unwrap(), b"tampered").unwrap();
        assert_eq!(s.open_part(&d).err(), Some(Missing::Mismatch));
        drop(held);
        assert_eq!(s.open_part(&d).err(), Some(Missing::Mismatch));
        assert_eq!(Store::default().open_part(&d).err(), Some(Missing::NotThere));
        std::fs::remove_file(s.path_of(&d).unwrap()).unwrap();
        std::fs::create_dir(s.path_of(&d).unwrap()).unwrap();
        assert!(matches!(s.open_part(&d).err(), Some(Missing::Unreadable(_))));
    }

    /// The lobby removes files of the store, and puts new ones in by renaming them into place.
    #[cfg(windows)]
    #[test]
    fn a_held_part_reads_as_resolved_when_its_file_is_deleted_or_replaced() {
        let t = TestStore::new("held-replaced");
        let d = t.put(b"terrain to replace");
        let s = t.store();
        let path = s.path_of(&d).unwrap();
        let held = hold(&s, &d);
        std::fs::write(t.dir.join("new"), b"another").unwrap();
        std::fs::rename(t.dir.join("new"), &path).unwrap();
        assert_eq!(held.read().unwrap(), b"terrain to replace");
        std::fs::remove_file(&path).unwrap();
        assert_eq!(held.read().unwrap(), b"terrain to replace");
    }

    #[cfg(windows)]
    #[test]
    fn no_one_can_write_to_a_held_part() {
        let t = TestStore::new("held-written");
        let d = t.put(b"terrain to write to");
        let path = t.store().path_of(&d).unwrap();
        let held = hold(&t.store(), &d);
        assert!(std::fs::write(&path, b"tampered").is_err());
        assert!(std::fs::OpenOptions::new().append(true).open(&path).is_err());
        // by its new name neither
        let moved = t.dir.join("moved");
        std::fs::rename(&path, &moved).unwrap();
        assert!(std::fs::write(&moved, b"tampered").is_err());
        assert_eq!(held.read().unwrap(), b"terrain to write to");
    }

    #[cfg(windows)]
    #[test]
    fn a_part_that_a_program_is_writing_to_is_held_in_memory() {
        let t = TestStore::new("being-written");
        let d = t.put(b"terrain being written");
        let writer = std::fs::OpenOptions::new().write(true).open(t.store().path_of(&d).unwrap()).unwrap();
        assert_eq!(t.store().open_part(&d).unwrap().held(), Some(&b"terrain being written"[..]));
        drop(writer);
    }

    /// A part whose file others can write to: one that is opened again by its path, or held by a handle that shares it with
    /// writers, as a held file is where the system can't refuse them.
    fn unguarded(s: &Store, d: &Digest, held: bool) -> Arc<Stored> {
        let path = s.path_of(d).unwrap();
        let file = File::open(&path).unwrap();
        let size = file.metadata().unwrap().len();
        Arc::new(Stored::new(*d, size, path, held.then(|| Mutex::new(file))))
    }

    #[test]
    fn a_part_that_was_written_into_or_is_gone_is_an_error_at_its_read() {
        let t = TestStore::new("written-into");
        for held in [false, true] {
            let d = t.put(b"terrain to write into");
            let part = unguarded(&t.store(), &d, held);
            let path = t.store().path_of(&d).unwrap();
            for other in [&b"other contents, longer than the part was"[..], b"short", b""] {
                std::fs::write(&path, other).unwrap();
                assert!(part.clone().bytes().unwrap_err().contains("no longer matches its digest"));
            }
            std::fs::write(&path, b"terrain to write into").unwrap();
            if !held {
                std::fs::remove_file(&path).unwrap();
                assert!(part.clone().bytes().unwrap_err().contains("cannot read"));
                std::fs::write(&path, b"terrain to write into").unwrap();
            }
            assert_eq!(*part.clone().bytes().unwrap(), b"terrain to write into");
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn no_file_is_held_open() {
        let t = TestStore::new("not-held");
        let d = t.put(b"terrain not held open");
        let part = Stored::open(t.store().path_of(&d).unwrap(), &d, 0).unwrap().unwrap();
        assert!(part.file.is_none());
    }

    #[test]
    fn a_part_past_the_most_held_open_and_one_of_a_folder_are_held_in_memory() {
        let t = TestStore::new("held-most");
        let d = t.put(b"terrain past the most");
        if cfg!(windows) {
            assert_eq!(t.store().open_within(&d, 0).unwrap().held(), Some(&b"terrain past the most"[..]));
        }
        let bytes = b"terrain of a folder".to_vec();
        let d = super::super::sha256(&bytes);
        let folder = Store { folders: vec![Arc::new(BTreeMap::from([(d, bytes)]))], ..Default::default() };
        assert_eq!(folder.open_part(&d).unwrap().held(), Some(&b"terrain of a folder"[..]));
    }
}
