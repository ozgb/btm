//! The file that keeps what the player set in the game's menus, and the campaign's progress, between runs
//! (docs/multiplayer-implementation.md, section 10.3). Its bytes are the presentation module's block (specs/presentation-frontend.md,
//! 4.D.11), which this file neither reads nor writes into: it only never leaves half of one behind.
use engine_core::play::settings::{Keeper, MAX};
use std::io::{ErrorKind, Read as _};
use std::path::{Path, PathBuf};

/// The file's name, beside btm-config.toml.
pub const NAME: &str = "player-settings.bin";

/// The tries to read the file at the start.
const TRIES: u32 = 10;

pub struct File {
    path: PathBuf,
    block: Vec<u8>,
    /// The file is there and could not be read: it is not replaced.
    unread: bool,
}

impl File {
    /// Reads the file: a missing one gives nothing, and one that can't be read or is too long is said and ignored. A program that
    /// holds it, such as a backup or a virus scanner, often lets go at once, so it is tried for half a second; never later in the
    /// run, where it would take the place of what the player has set since.
    pub fn open(path: PathBuf) -> File {
        let mut tries = (1..=TRIES).map(|n| {
            if n > 1 {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            (n, read(&path))
        });
        let last = tries.find(|(n, r)| *n == TRIES || !r.as_ref().is_err_and(|e| e.kind() != ErrorKind::InvalidData));
        let (block, unread) = match last.expect("a try").1 {
            Ok(block) => (block, false),
            Err(e) => {
                eprintln!("btm-playtest: warning: {}: {e}; the settings start from their defaults", path.display());
                (Vec::new(), true)
            }
        };
        File { path, block, unread }
    }

    /// Before the first write over a file that was never read: nothing in the block comes from it, so it is moved to a backup name,
    /// whether or not it can be read by now.
    fn set_aside(&mut self) -> std::io::Result<()> {
        let backup = beside(&self.path, "bak");
        match std::fs::rename(&self.path, &backup) {
            Ok(()) => eprintln!("btm-playtest: warning: {} could not be read; it is kept as {}", self.path.display(), backup.display()),
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        self.unread = false;
        Ok(())
    }
}

/// `path` with `.suffix` added.
fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(suffix);
    PathBuf::from(name)
}

fn read(path: &Path) -> std::io::Result<Vec<u8>> {
    let file = match std::fs::File::open(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        other => other?,
    };
    let mut block = Vec::new();
    file.take(MAX as u64 + 1).read_to_end(&mut block)?;
    if block.len() > MAX {
        return Err(std::io::Error::new(ErrorKind::InvalidData, "too long to be a settings file"));
    }
    Ok(block)
}

/// Writes a file of its own beside `path` and renames it over, so that a crash leaves the old file or the new one. The process's number
/// keeps two programs out of each other's way.
fn write(path: &Path, block: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let temporary = beside(path, &format!("{}.tmp", std::process::id()));
    let done = std::fs::File::create(&temporary)
        .and_then(|mut f| std::io::Write::write_all(&mut f, block).and_then(|()| f.sync_all()))
        .and_then(|()| std::fs::rename(&temporary, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    done
}

impl Keeper for File {
    fn load(&mut self) -> Vec<u8> {
        self.block.clone()
    }

    fn store(&mut self, block: &[u8]) -> bool {
        // what a match wrote is what the menus take, whether or not the disk has it
        self.block = block.to_vec();
        let aside = if self.unread { self.set_aside() } else { Ok(()) };
        match aside.and_then(|()| write(&self.path, block)) {
            Ok(()) => true,
            Err(e) => {
                eprintln!("btm-playtest: warning: the settings are not kept: {}: {e}", self.path.display());
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Dir {
            let dir = std::env::temp_dir().join(format!("btm-player-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            Dir(dir)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_block_is_kept_for_the_next_run_and_replaced_whole() {
        let dir = Dir::new("kept");
        let path = dir.0.join("btm").join(NAME);
        let mut file = File::open(path.clone());
        assert_eq!(file.load(), b"");
        assert!(!dir.0.exists(), "reading makes nothing");
        assert!(file.store(b"first and longer"));
        assert!(file.store(b"second"));
        assert_eq!(File::open(path.clone()).load(), b"second");
        let names: Vec<_> = std::fs::read_dir(path.parent().unwrap()).unwrap().map(|f| f.unwrap().file_name()).collect();
        assert_eq!(names, [NAME], "no temporary file is left");
    }

    #[test]
    fn a_file_that_is_too_long_gives_the_defaults_and_is_set_aside() {
        let dir = Dir::new("long");
        std::fs::create_dir_all(&dir.0).unwrap();
        let path = dir.0.join(NAME);
        std::fs::write(&path, vec![0; MAX + 1]).unwrap();
        let mut file = File::open(path.clone());
        assert_eq!(file.load(), b"");
        assert!(file.store(b"block"));
        assert_eq!(std::fs::read(&path).unwrap(), b"block");
        assert_eq!(std::fs::read(beside(&path, "bak")).unwrap().len(), MAX + 1);
    }

    /// A directory in the file's place stands for a read that fails.
    #[test]
    fn a_file_that_could_not_be_read_is_never_replaced() {
        let dir = Dir::new("unread");
        let path = dir.0.join(NAME);
        std::fs::create_dir_all(&path).unwrap();
        let mut file = File::open(path.clone());
        assert_eq!(file.load(), b"");
        std::fs::create_dir_all(path.join("inside")).unwrap();
        assert!(file.store(b"block"));
        assert!(beside(&path, "bak").join("inside").is_dir());
        assert_eq!(std::fs::read(&path).unwrap(), b"block");
    }

    #[cfg(windows)]
    #[test]
    fn a_file_that_another_program_holds_is_left_alone() {
        use std::os::windows::fs::OpenOptionsExt as _;
        let dir = Dir::new("held");
        std::fs::create_dir_all(&dir.0).unwrap();
        let path = dir.0.join(NAME);
        std::fs::write(&path, b"good").unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
        let mut file = File::open(path.clone());
        assert_eq!(file.load(), b"");
        assert!(!file.store(b"new"));
        drop(held);
        assert_eq!(std::fs::read(&path).unwrap(), b"good");
        assert_eq!(file.load(), b"new", "what the player set since holds for the run");
        assert_eq!(File::open(path.clone()).load(), b"good");

        // one that lets go soon is waited for
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
        let released = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(120));
            drop(held);
        });
        assert_eq!(File::open(path).load(), b"good");
        released.join().unwrap();
    }
}
