//! The game data digest (`specs/mods.md`, section 5.2): the archives the mount sequence mounted, by name and content.
use super::{sha256, Digest};
use sha2::Digest as _;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The most archives hashed at once. With the files in the system's cache the hashing is what takes the time, and the largest
/// archive of the game is a sixth of them all; a disk that has to seek reads more slowly the more files are read at once.
const THREADS: usize = 4;
/// The bytes of an archive read at a time: each thread holds one such piece. It is large so that a disk that seeks between the
/// threads' files spends most of its time reading.
const PIECE: usize = 1 << 22;

/// The digest of the archives `(file name, bytes)`, in mount order.
pub fn digest_of(archives: &[(String, Vec<u8>)]) -> Digest {
    of_digests(&archives.iter().map(|(name, bytes)| (name.as_str(), sha256(bytes))).collect::<Vec<_>>())
}

/// The digest of the archives `(file name, the digest of its file)`, in mount order.
fn of_digests(archives: &[(&str, Digest)]) -> Digest {
    let mut b = b"btm game data ".to_vec();
    b.extend_from_slice(&1u32.to_le_bytes());
    b.extend_from_slice(&(archives.len() as u32).to_le_bytes());
    for (name, digest) in archives {
        let n = name.to_ascii_lowercase();
        b.extend_from_slice(&(n.len() as u32).to_le_bytes());
        b.extend_from_slice(n.as_bytes());
        b.extend_from_slice(digest);
    }
    sha256(&b)
}

/// The game data digest of a mounted namespace. The archives are read in pieces, several at once.
pub fn of_files(files: &files::vfs::GameFiles) -> Result<Digest, String> {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    of_paths(&files.mounted_archives(), cores.min(THREADS))
}

/// The digest of the archive files `(file name, path)`, in mount order, hashed on `threads` threads, this one among them. Of
/// several files that cannot be read, the first in mount order is the one named.
fn of_paths(archives: &[(String, PathBuf)], threads: usize) -> Result<Digest, String> {
    // the largest first, so that no thread is left to start a large one when the others are done
    let mut order: Vec<usize> = (0..archives.len()).collect();
    order.sort_by_cached_key(|&i| std::cmp::Reverse(std::fs::metadata(&archives[i].1).map_or(0, |m| m.len())));
    let next = AtomicUsize::new(0);
    let work = || {
        let mut piece = vec![0; PIECE];
        let mut done = Vec::new();
        while let Some(&i) = order.get(next.fetch_add(1, Ordering::Relaxed)) {
            done.push((i, file_digest(&archives[i].1, &mut piece)));
        }
        done
    };
    let mut done = std::thread::scope(|s| {
        // a thread that cannot be started is done without: the others take its files
        let others: Vec<_> = (1..threads.min(archives.len())).filter_map(|_| std::thread::Builder::new().spawn_scoped(s, work).ok()).collect();
        let mut done = work();
        for t in others {
            done.extend(t.join().unwrap_or_else(|p| std::panic::resume_unwind(p)));
        }
        done
    });
    done.sort_unstable_by_key(|d| d.0);
    let mut digests = Vec::with_capacity(done.len());
    for (i, read) in done {
        let (name, path) = &archives[i];
        let digest = read.map_err(|e| format!("mods: cannot read the archive {}: {e}", path.display()))?;
        digests.push((name.as_str(), digest));
    }
    Ok(of_digests(&digests))
}

/// The digest of a file's bytes, to its end, read into `piece` a part at a time.
pub(super) fn file_digest(path: &Path, piece: &mut [u8]) -> std::io::Result<Digest> {
    reader_digest(&mut std::fs::File::open(path)?, piece)
}

/// The digest of what `file` gives, to its end, read into `piece` a part at a time.
pub(super) fn reader_digest(file: &mut impl Read, piece: &mut [u8]) -> std::io::Result<Digest> {
    let mut hash = sha2::Sha256::new();
    loop {
        match file.read(piece) {
            Ok(0) => return Ok(hash.finalize().into()),
            Ok(n) => hash.update(&piece[..n]),
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_encoding_is_pinned() {
        let mut want = b"btm game data ".to_vec();
        want.extend_from_slice(&[1, 0, 0, 0, 1, 0, 0, 0, 9, 0, 0, 0]);
        want.extend_from_slice(b"rev31.gp3");
        want.extend_from_slice(&sha256(b"abc"));
        assert_eq!(digest_of(&[("REV31.GP3".to_string(), b"abc".to_vec())]), sha256(&want));
        assert_eq!(super::super::hex(&digest_of(&[])), super::super::hex(&sha256(b"btm game data \x01\0\0\0\0\0\0\0")));
    }

    /// A folder of archive files in the system's temporary directory.
    struct Folder(PathBuf);

    impl Folder {
        fn new(tag: &str) -> Folder {
            let dir = std::env::temp_dir().join(format!("btm-game-data-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Folder(dir)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Files whose lengths are at and about the piece's, more of them than threads, none the same as another.
    #[test]
    fn files_hashed_in_pieces_on_threads_give_the_digest_of_their_bytes() {
        let t = Folder::new("same");
        let lengths = [5, 0, PIECE, 1, PIECE + 1, 3 * PIECE + 7, PIECE - 1, 2 * PIECE, 100, 4096, 9];
        let whole: Vec<(String, Vec<u8>)> =
            lengths.iter().enumerate().map(|(i, &n)| (format!("A{i}.UFO"), (0..n).map(|k| (k * 31 + k / PIECE + i) as u8).collect())).collect();
        let archives: Vec<(String, PathBuf)> = whole
            .iter()
            .map(|(name, bytes)| {
                std::fs::write(t.0.join(name), bytes).unwrap();
                (name.clone(), t.0.join(name))
            })
            .collect();
        for threads in [0, 1, 2, 4, 8, 64] {
            assert_eq!(of_paths(&archives, threads), Ok(digest_of(&whole)), "{threads} threads");
        }
        assert_eq!(of_paths(&[], 4), Ok(digest_of(&[])));
    }

    #[test]
    fn the_first_archive_in_mount_order_that_cannot_be_read_is_named() {
        let t = Folder::new("unread");
        let there = t.0.join("there.hpi");
        std::fs::write(&there, vec![1; 2 * PIECE]).unwrap();
        let (dir, gone) = (t.0.join("folder.hpi"), t.0.join("gone.hpi"));
        std::fs::create_dir(&dir).unwrap();
        let named = |p: &Path| format!("mods: cannot read the archive {}: {}", p.display(), std::fs::read(p).unwrap_err());
        // the one named is the first in mount order, whichever the threads came to first
        for (list, first) in [([&there, &dir, &gone], &dir), ([&gone, &there, &dir], &gone)] {
            let archives: Vec<(String, PathBuf)> = list.iter().map(|p| ("x.hpi".to_string(), p.to_path_buf())).collect();
            for threads in [1, 4] {
                assert_eq!(of_paths(&archives, threads), Err(named(first)), "{threads} threads");
            }
        }
    }
}
