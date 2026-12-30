//! The file that keeps what the player set in the game's menus, and the campaign's progress, between runs
//! (docs/multiplayer-implementation.md, section 10.3). Its bytes are the presentation module's block (specs/presentation-frontend.md,
//! 4.D.11), which this file neither reads nor writes into: it only never leaves half of one behind.
use engine_core::play::settings::{Keeper, MAX};
use std::io::{ErrorKind, Read as _};
use std::path::{Path, PathBuf};

/// The file's name, beside btm-config.toml.
pub const NAME: &str = "player-settings.bin";

pub struct File {
    path: PathBuf,
    block: Vec<u8>,
}

impl File {
    /// Reads the file, once: a missing one gives nothing, and one that can't be read or is too long is said and ignored.
    pub fn open(path: PathBuf) -> File {
        let block = read(&path).unwrap_or_else(|e| {
            eprintln!("btm-playtest: warning: {}: {e}; the settings start from their defaults", path.display());
            Vec::new()
        });
        File { path, block }
    }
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
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(format!(".{}.tmp", std::process::id()));
    let temporary = PathBuf::from(temporary);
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
        match write(&self.path, block) {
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
    fn a_file_that_is_too_long_or_no_file_gives_the_defaults() {
        let dir = Dir::new("long");
        std::fs::create_dir_all(&dir.0).unwrap();
        let path = dir.0.join(NAME);
        std::fs::write(&path, vec![0; MAX + 1]).unwrap();
        assert_eq!(File::open(path).load(), b"");
        // a directory in the file's place can be neither read nor written over
        let taken = dir.0.join("taken");
        std::fs::create_dir_all(taken.join("inside")).unwrap();
        let mut file = File::open(taken.clone());
        assert_eq!(file.load(), b"");
        assert!(!file.store(b"block"));
        assert_eq!(file.load(), b"block", "the run keeps it");
        let left = std::fs::read_dir(&dir.0).unwrap().filter(|f| f.as_ref().unwrap().path().extension().is_some_and(|e| e == "tmp")).count();
        assert_eq!(left, 0);
    }
}
