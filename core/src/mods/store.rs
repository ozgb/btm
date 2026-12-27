//! The local store (`specs/mods.md`, section 4.2): a folder btm only reads, each file at `blobs/<2 hex>/<64 hex>`.
use super::{gamedata, hex, sha256, stored, Digest};
use files::vfs::ModFile;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError, Weak};

/// The files that `Store::read_shared` gave and something still holds, by digest. It keeps none of them.
static HELD: Mutex<BTreeMap<Digest, Weak<Vec<u8>>>> = Mutex::new(BTreeMap::new());

fn held() -> std::sync::MutexGuard<'static, BTreeMap<Digest, Weak<Vec<u8>>>> {
    HELD.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone, Debug, Default)]
pub struct Store {
    pub root: Option<PathBuf>,
    /// The mod folders of the launch arguments, whose files are looked for before the store's.
    pub folders: Vec<Arc<BTreeMap<Digest, Vec<u8>>>>,
}

/// Why a file of the store can't be read.
#[derive(Debug, PartialEq)]
pub enum Missing {
    NotThere,
    /// The file is there, or may be, and reading it failed: why.
    Unreadable(String),
    /// The file's bytes don't have the digest of its name.
    Mismatch,
}

impl Missing {
    pub fn text(&self, d: &Digest) -> String {
        match self {
            Missing::NotThere => format!("{} is not in the store", hex(d)),
            Missing::Unreadable(why) => format!("{} in the store can't be read: {why}", hex(d)),
            Missing::Mismatch => format!("{} in the store doesn't match its digest", hex(d)),
        }
    }
}

/// A failed read of the store's file: only a file that isn't found is not there.
impl From<std::io::Error> for Missing {
    fn from(e: std::io::Error) -> Missing {
        match e.kind() {
            std::io::ErrorKind::NotFound => Missing::NotThere,
            _ => Missing::Unreadable(e.to_string()),
        }
    }
}

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.is_empty())
}

impl Store {
    /// The store: `--mod-store`, else `BTM_MOD_STORE`, else the per-user data folder of the system.
    pub fn locate(arg: Option<&str>) -> Store {
        if let Some(a) = arg {
            return Store::at(a);
        }
        if let Some(e) = env("BTM_MOD_STORE") {
            return Store::at(e);
        }
        Store { root: default_root(), ..Default::default() }
    }

    pub fn at(dir: impl Into<PathBuf>) -> Store {
        Store { root: Some(dir.into()), ..Default::default() }
    }

    pub fn path_of(&self, d: &Digest) -> Option<PathBuf> {
        let h = hex(d);
        Some(self.root.as_ref()?.join("blobs").join(&h[..2]).join(&h))
    }

    /// The file of digest `d`, its digest checked.
    pub fn read(&self, d: &Digest) -> Result<Vec<u8>, Missing> {
        if let Some(b) = self.folders.iter().find_map(|f| f.get(d)) {
            return Ok(b.clone());
        }
        let p = self.path_of(d).ok_or(Missing::NotThere)?;
        let b = std::fs::read(p)?;
        if sha256(&b) != *d {
            return Err(Missing::Mismatch);
        }
        Ok(b)
    }

    /// The file of digest `d`, refused as `read` refuses it, in the one copy that the program holds: that of an earlier call while
    /// something still holds it. A match resolves its set more than once, and holds one set while it resolves the next.
    pub fn read_shared(&self, d: &Digest) -> Result<Arc<Vec<u8>>, Missing> {
        let kept = held().get(d).and_then(Weak::upgrade);
        if let Some(b) = kept {
            self.check(d)?;
            return Ok(b);
        }
        let b = Arc::new(self.read(d)?);
        let mut held = held();
        held.retain(|_, w| w.strong_count() > 0);
        held.insert(*d, Arc::downgrade(&b));
        Ok(b)
    }

    /// The file of digest `d` as a part that is read when it is first opened (a map's `.tnt`, `specs/mods.md`, section 4.2):
    /// read through and refused now as `read` refuses it, and not held in memory: Windows holds it open, and elsewhere it is
    /// opened again by its path (`stored.rs`). A file that Windows can't hold open, and one of a mod folder, is held in memory
    /// as `read_shared` gives it.
    pub fn open_part(&self, d: &Digest) -> Result<ModFile, Missing> {
        self.open_within(d, stored::HELD_OPEN_MAX)
    }

    pub(super) fn open_within(&self, d: &Digest, most: usize) -> Result<ModFile, Missing> {
        let path = self.path_of(d).filter(|_| !self.folders.iter().any(|f| f.contains_key(d)));
        let Some(path) = path else { return Ok(self.read_shared(d)?) };
        if let Some(f) = stored::held(d) {
            self.check(d)?;
            return Ok(f);
        }
        Ok(match stored::Stored::open(path, d, most)? {
            Some(f) => f,
            None => self.read_shared(d)?,
        })
    }

    /// Whether `read` would give the file of digest `d`: the same checks, with no copy of the file made.
    fn check(&self, d: &Digest) -> Result<(), Missing> {
        if self.folders.iter().any(|f| f.contains_key(d)) {
            return Ok(());
        }
        let p = self.path_of(d).ok_or(Missing::NotThere)?;
        let found = gamedata::file_digest(&p, &mut vec![0; 1 << 16])?;
        (found == *d).then_some(()).ok_or(Missing::Mismatch)
    }
}

#[cfg(windows)]
fn default_root() -> Option<PathBuf> {
    env("LOCALAPPDATA").map(|a| PathBuf::from(a).join("btm").join("store"))
}

#[cfg(target_os = "macos")]
fn default_root() -> Option<PathBuf> {
    env("HOME").map(|h| PathBuf::from(h).join("Library").join("Application Support").join("btm").join("store"))
}

#[cfg(not(any(windows, target_os = "macos")))]
fn default_root() -> Option<PathBuf> {
    match env("XDG_DATA_HOME") {
        Some(x) => Some(PathBuf::from(x).join("btm").join("store")),
        None => env("HOME").map(|h| PathBuf::from(h).join(".local").join("share").join("btm").join("store")),
    }
}

/// The player's own folder for what client mods keep, beside the default store (`specs/client-lua.md`, section 4.3).
pub fn client_saves() -> Option<PathBuf> {
    default_root().map(|r| r.with_file_name("client-saves"))
}

/// A store in a fresh folder of the system's temporary directory, for tests.
#[cfg(test)]
pub struct TestStore {
    pub dir: PathBuf,
}

#[cfg(test)]
impl TestStore {
    pub fn new(tag: &str) -> TestStore {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("btm-mods-{tag}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TestStore { dir }
    }
    pub fn store(&self) -> Store {
        Store::at(&self.dir)
    }
    /// Puts `bytes` in the store under their digest.
    pub fn put(&self, bytes: &[u8]) -> Digest {
        let d = sha256(bytes);
        let h = hex(&d);
        let p = self.dir.join("blobs").join(&h[..2]);
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join(&h), bytes).unwrap();
        d
    }
}

#[cfg(test)]
impl Drop for TestStore {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_read_by_its_digest_and_checked() {
        let t = TestStore::new("read");
        let d = t.put(b"hello");
        let s = t.store();
        assert_eq!(s.read(&d).unwrap(), b"hello");
        let h = hex(&d);
        assert!(s.path_of(&d).unwrap().ends_with(format!("blobs/{}/{h}", &h[..2])));
        assert_eq!(s.read(&sha256(b"other")), Err(Missing::NotThere));
        std::fs::write(s.path_of(&d).unwrap(), b"tampered").unwrap();
        assert_eq!(s.read(&d), Err(Missing::Mismatch));
        assert!(Missing::Mismatch.text(&d).contains("doesn't match"));
    }

    #[test]
    fn a_file_that_is_still_held_is_shared_and_still_checked() {
        let t = TestStore::new("shared");
        let d = t.put(b"a file that is held");
        let s = t.store();
        let first = s.read_shared(&d).unwrap();
        assert!(Arc::ptr_eq(&first, &s.read_shared(&d).unwrap()));
        assert_eq!(*first, b"a file that is held");
        // the store is looked at again, so that it is refused as at a first read
        std::fs::write(s.path_of(&d).unwrap(), b"tampered").unwrap();
        assert_eq!(s.read_shared(&d), Err(Missing::Mismatch));
        std::fs::remove_file(s.path_of(&d).unwrap()).unwrap();
        assert_eq!(s.read_shared(&d), Err(Missing::NotThere));
        assert_eq!(Store::default().read_shared(&d), Err(Missing::NotThere));
    }

    #[test]
    fn a_shared_file_is_not_kept_once_nothing_holds_it() {
        let t = TestStore::new("dropped");
        let d = t.put(b"a file that is dropped");
        let weak = Arc::downgrade(&t.store().read_shared(&d).unwrap());
        assert!(weak.upgrade().is_none());
        assert_eq!(*t.store().read_shared(&d).unwrap(), b"a file that is dropped");
    }

    #[test]
    fn a_folder_s_file_is_shared_and_does_not_stand_for_the_store_s() {
        let bytes = b"a file of a folder".to_vec();
        let d = sha256(&bytes);
        let folder = Store { folders: vec![Arc::new(BTreeMap::from([(d, bytes)]))], ..Default::default() };
        let held = folder.read_shared(&d).unwrap();
        assert!(Arc::ptr_eq(&held, &folder.read_shared(&d).unwrap()));
        // a store without the folder doesn't have the file, though the program holds it
        assert_eq!(TestStore::new("no-folder").store().read_shared(&d), Err(Missing::NotThere));
    }

    #[test]
    fn a_file_that_is_there_and_cannot_be_read_is_not_called_missing() {
        let t = TestStore::new("unreadable");
        let d = sha256(b"a folder in the file's place");
        std::fs::create_dir_all(t.store().path_of(&d).unwrap()).unwrap();
        let e = t.store().read(&d).unwrap_err();
        assert!(matches!(e, Missing::Unreadable(_)), "{e:?}");
        assert!(e.text(&d).contains("in the store can't be read: "), "{}", e.text(&d));
        let out_of_memory = std::io::Error::from(std::io::ErrorKind::OutOfMemory);
        assert_eq!(Missing::from(out_of_memory), Missing::Unreadable("out of memory".to_string()));
    }

    #[test]
    fn the_argument_comes_before_the_environment() {
        assert_eq!(Store::locate(Some("/x/store")).root, Some(PathBuf::from("/x/store")));
    }
}
