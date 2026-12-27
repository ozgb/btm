//! A part that is not held in memory (`specs/mods.md`, section 4.2): the store's file, held open from the resolution of the set
//! and read when it is first opened.
use super::{gamedata, hex, Digest};
use files::vfs::{ModData, ModFile};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

/// The most files held open at once; a part past it is held in memory. Unix limits the files a program has open, to 256 as
/// shipped on macOS, and btm needs some for itself.
#[cfg(windows)]
pub(super) const HELD_OPEN_MAX: usize = 4096;
#[cfg(not(windows))]
pub(super) const HELD_OPEN_MAX: usize = 128;

static OPEN: AtomicUsize = AtomicUsize::new(0);
/// The files held open, by digest. It keeps none of them.
static OPENED: Mutex<BTreeMap<Digest, Weak<Stored>>> = Mutex::new(BTreeMap::new());
/// The file read last. A match reads its own map at its load, and again as it goes (the terrain, the minimap, the Megamap, the
/// sounds' limits): kept, none of these reads the store, so that nothing about the store can happen to a match that is on.
static LAST: Mutex<Option<(Digest, Arc<Vec<u8>>)>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug)]
pub(super) struct Stored {
    digest: Digest,
    size: u64,
    path: PathBuf,
    file: Mutex<File>,
}

/// The file of digest `d`, while something still holds it open.
pub(super) fn held(d: &Digest) -> Option<ModFile> {
    let f = lock(&OPENED).get(d).and_then(Weak::upgrade)?;
    Some(f)
}

/// Opens a file to hold. Windows lets no one write to it while it is held, and still lets it be deleted or replaced, which
/// leaves what this handle reads as it is. Unix lets it be deleted or replaced with the same effect; it can't stop a program
/// that writes into the file itself, which the digest checked at the read catches.
fn open_to_hold(path: &Path) -> std::io::Result<File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ and FILE_SHARE_DELETE
        options.share_mode(1 | 4);
    }
    options.open(path)
}

impl Stored {
    /// Holds the store's file at `path`, which must have the digest `d`. None when it can't be held open: `most` are held
    /// already, or the system refuses the hold (on Windows, while a program has the file open for writing).
    pub(super) fn open(path: PathBuf, d: &Digest, most: usize) -> Result<Option<Arc<Stored>>, super::store::Missing> {
        use super::store::Missing;
        if OPEN.load(Ordering::Relaxed) >= most {
            return Ok(None);
        }
        let Ok(mut file) = open_to_hold(&path) else { return Ok(None) };
        let found = gamedata::reader_digest(&mut file, &mut vec![0; 1 << 16]).map_err(|_| Missing::NotThere)?;
        if found != *d {
            return Err(Missing::Mismatch);
        }
        let size = file.metadata().map_err(|_| Missing::NotThere)?.len();
        OPEN.fetch_add(1, Ordering::Relaxed);
        let stored = Arc::new(Stored { digest: *d, size, path, file: Mutex::new(file) });
        let mut opened = lock(&OPENED);
        opened.retain(|_, w| w.strong_count() > 0);
        opened.insert(*d, Arc::downgrade(&stored));
        Ok(Some(stored))
    }

    /// The file through the handle, its digest checked again: an error when it isn't the file that was resolved.
    fn read(&self) -> Result<Vec<u8>, String> {
        let mut file = lock(&self.file);
        let mut bytes = Vec::with_capacity(self.size as usize);
        file.seek(SeekFrom::Start(0)).and_then(|_| file.read_to_end(&mut bytes)).map_err(|e| format!("mods: cannot read {}: {e}", self.path.display()))?;
        if super::sha256(&bytes) != self.digest {
            return Err(format!("mods: the part {} in the store no longer matches its digest ({})", hex(&self.digest), self.path.display()));
        }
        Ok(bytes)
    }
}

impl Drop for Stored {
    fn drop(&mut self) {
        OPEN.fetch_sub(1, Ordering::Relaxed);
    }
}

impl ModData for Stored {
    fn size(&self) -> u64 {
        self.size
    }

    /// The file, which ends the program when it can't give what was resolved: a match can neither go on with other contents
    /// than its players agreed on nor without the file. It exits and doesn't panic, as some of the readers catch a panic.
    fn bytes(self: Arc<Self>) -> Arc<Vec<u8>> {
        let mut last = lock(&LAST);
        if let Some((_, b)) = last.as_ref().filter(|(d, _)| *d == self.digest) {
            return b.clone();
        }
        let bytes = match self.read() {
            Ok(b) => Arc::new(b),
            Err(why) => {
                eprintln!("{why}: btm can't go on");
                std::process::exit(1);
            }
        };
        *last = Some((self.digest, bytes.clone()));
        bytes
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
    fn a_part_is_held_open_and_read_when_asked_for() {
        let _one = lock(&ONE_READER);
        let t = TestStore::new("held-open");
        let d = t.put(b"terrain of a test");
        let f = t.store().open_part(&d).unwrap();
        assert_eq!((f.held(), f.digest(), f.size()), (None, Some(&d), 17));
        assert!(Arc::ptr_eq(&f, &t.store().open_part(&d).unwrap()));
        let bytes = f.clone().bytes();
        assert_eq!(*bytes, b"terrain of a test");
        // the file read last is not read again, whatever has become of the store
        std::fs::remove_file(t.store().path_of(&d).unwrap()).unwrap();
        assert!(Arc::ptr_eq(&bytes, &f.clone().bytes()));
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
        assert_eq!(s.open_part(&d).err(), Some(Missing::NotThere));
    }

    /// The lobby removes files of the store, and puts new ones in by renaming them into place.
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

    /// A handle that shares the file with writers, as every one does on Unix: what Windows refuses can then be done to it.
    fn unguarded(s: &Store, d: &Digest) -> Arc<Stored> {
        let path = s.path_of(d).unwrap();
        let file = File::open(&path).unwrap();
        Arc::new(Stored { digest: *d, size: file.metadata().unwrap().len(), path, file: Mutex::new(file) })
    }

    #[test]
    fn a_held_part_that_was_written_into_is_refused_at_its_read() {
        let t = TestStore::new("written-into");
        let d = t.put(b"terrain to write into");
        let held = unguarded(&t.store(), &d);
        OPEN.fetch_add(1, Ordering::Relaxed);
        for other in [&b"other contents, longer"[..], b"short", b""] {
            std::fs::write(t.store().path_of(&d).unwrap(), other).unwrap();
            assert!(held.read().unwrap_err().contains("no longer matches its digest"));
        }
    }

    /// Run by the test below in a program of its own, which it ends.
    #[test]
    fn a_reader_of_a_part_that_was_written_into() {
        let Some(dir) = std::env::var_os("BTM_TEST_PART_STORE") else { return };
        let s = Store::at(dir);
        let d = super::super::sha256(b"terrain that changes");
        let held = unguarded(&s, &d);
        std::fs::write(s.path_of(&d).unwrap(), b"changed").unwrap();
        ModData::bytes(held);
    }

    #[test]
    fn reading_a_part_that_was_written_into_ends_the_program() {
        let t = TestStore::new("ends");
        t.put(b"terrain that changes");
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "mods::stored::tests::a_reader_of_a_part_that_was_written_into", "--nocapture"])
            .env("BTM_TEST_PART_STORE", &t.dir)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{said}");
        assert!(said.contains("no longer matches its digest") && said.contains("btm can't go on"), "{said}");
    }

    #[test]
    fn a_part_past_the_most_held_open_and_one_of_a_folder_are_held_in_memory() {
        let t = TestStore::new("held-most");
        let d = t.put(b"terrain past the most");
        assert_eq!(t.store().open_within(&d, 0).unwrap().held(), Some(&b"terrain past the most"[..]));
        let bytes = b"terrain of a folder".to_vec();
        let d = super::super::sha256(&bytes);
        let folder = Store { folders: vec![Arc::new(BTreeMap::from([(d, bytes)]))], ..Default::default() };
        assert_eq!(folder.open_part(&d).unwrap().held(), Some(&b"terrain of a folder"[..]));
    }
}
