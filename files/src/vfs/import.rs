//! Turns an HPI-family archive into a mod of data files: a manifest and its parts, written to a mod store
//! (`specs/mods.md`, sections 2 and 4.2).
//!
//! Every file of the archive becomes a synced `data` part, in the archive's stored order, so the game lists and reads them
//! as it would from an archive mounted before all others. The manifest is a function of the archive's bytes, the name and
//! the version alone, so every player who imports the same archive gets the same mod digest.

use std::io;
use std::path::{Path, PathBuf};

use super::hpi::{HpiRecord, TreeDir, TreeEntry, TreeKind};
use super::{Archive, ArchiveOptions};
use crate::digest::{hex, sha256};

/// The most parts a manifest may have.
const MAX_PARTS: usize = 4096;

/// What to import, and as what.
#[derive(Debug, Clone, Default)]
pub struct ImportOptions {
    /// The mod's name: the archive's file name when `None`.
    pub name: Option<String>,
    /// The mod's version: the first 12 digits of the archive's own digest when `None`.
    pub version: Option<String>,
    /// Leaves out the files whose paths a manifest can't hold, in place of refusing the archive.
    pub leave_out: bool,
    /// Directories of the archive's root to import under another name, as `(from, to)`: for a game program that was changed to
    /// read `from` where the game reads `to`. The archive's own files under `to`, which that program never reads, are not
    /// imported.
    pub rename: Vec<(String, String)>,
    /// The manifest's `hides`: files and directories of the game's own data that the mod takes away.
    pub hide: Vec<String>,
}

/// An imported mod.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imported {
    /// The mod digest, as text.
    pub digest: String,
    pub name: String,
    pub version: String,
    /// The number of its parts.
    pub parts: usize,
    /// The files left out, as `ImportOptions::leave_out` allows.
    pub left_out: Vec<String>,
}

/// Imports the archive at `archive` into the store `store`, which is made when it isn't there.
pub fn import(archive: &Path, store: &Path, options: &ImportOptions) -> Result<Imported, String> {
    let whole = std::fs::read(archive).map_err(|e| format!("{}: {e}", archive.display()))?;
    let name = match &options.name {
        Some(name) => name.clone(),
        None => archive
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
    };
    let version = match &options.version {
        Some(version) => version.clone(),
        None => hex(&sha256(&whole)).chars().take(12).collect(),
    };
    people_text("name", &name, 64)?;
    people_text("version", &version, 32)?;

    for path in &options.hide {
        let components: Vec<Vec<u8>> = path.split('/').map(|c| c.as_bytes().to_vec()).collect();
        if data_path(&components).is_none() {
            return Err(format!("{path:?} is not a path a manifest can hide"));
        }
    }

    let size = whole.len() as u64;
    let read = Archive::new(archive, whole, size, ArchiveOptions::default())
        .map_err(|e| format!("{}: {e}", archive.display()))?;
    let mut found = Vec::new();
    walk(read.tree(), 0, &[], &mut found);
    rename(&mut found, &options.rename)?;

    let mut files = Vec::with_capacity(found.len());
    let mut left_out = Vec::new();
    for (components, record) in found {
        match data_path(&components) {
            Some(path) => files.push((path, record)),
            None => left_out.push(components.join(&b'/').escape_ascii().to_string()),
        }
    }
    if !left_out.is_empty() && !options.leave_out {
        return Err(format!(
            "a manifest can't hold these paths (nothing outside printable ASCII, none of \\ / : * ?, and no space at either end of a name), and --leave-out imports the rest:\n  {}",
            left_out.join("\n  ")
        ));
    }
    if files.is_empty() {
        return Err("the archive has no file to import".to_string());
    }
    if files.len() > MAX_PARTS {
        return Err(format!(
            "the archive has {} files, and a mod holds at most {MAX_PARTS}",
            files.len()
        ));
    }

    let mut parts = Vec::with_capacity(files.len());
    for (path, record) in &files {
        let bytes = if record.size == 0 {
            Vec::new()
        } else {
            read.read_record_range(*record, 0, None)
                .map_err(|e| format!("{path}: {e}"))?
        };
        let digest = put(store, &bytes)?;
        parts.push(format!(
            "    {{\"kind\": \"data\", \"digest\": \"{digest}\", \"path\": {}}}",
            json_text(path)
        ));
    }
    let hides = match options.hide.as_slice() {
        [] => String::new(),
        paths => {
            let paths: Vec<String> = paths.iter().map(|p| json_text(p)).collect();
            format!("\n  \"hides\": [{}],", paths.join(", "))
        }
    };
    // The manifest goes in last, so a mod whose manifest is in the store is whole.
    let manifest = format!(
        "{{\n  \"format\": 1,\n  \"name\": {},\n  \"version\": {},{hides}\n  \"parts\": [\n{}\n  ]\n}}\n",
        json_text(&name),
        json_text(&version),
        parts.join(",\n")
    );
    Ok(Imported {
        digest: put(store, manifest.as_bytes())?,
        name,
        version,
        parts: files.len(),
        left_out,
    })
}

/// Puts the mod of the folder `dir` in the store: its `mod.json` as it is, and every other file directly in the folder. Each
/// digest that `mod.json` names must be of one of those files. Gives the mod digest.
pub fn import_folder(dir: &Path, store: &Path) -> Result<String, String> {
    let at = |path: &Path, e: io::Error| format!("{}: {e}", path.display());
    let path = dir.join("mod.json");
    let manifest = std::fs::read(&path).map_err(|e| at(&path, e))?;
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|e| at(dir, e))? {
        let file = entry.map_err(|e| at(dir, e))?.path();
        if file.is_file() && file != path {
            files.push(std::fs::read(&file).map_err(|e| at(&file, e))?);
        }
    }
    let digests: Vec<String> = files.iter().map(|bytes| hex(&sha256(bytes))).collect();
    let is_digest =
        |t: &&str| t.len() == 64 && t.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    let text = String::from_utf8_lossy(&manifest);
    let named: Vec<&str> = text.split('"').filter(is_digest).collect();
    if let Some(missing) = named
        .iter()
        .find(|d| !digests.iter().any(|have| have == *d))
    {
        return Err(format!(
            "{} names {missing}, which is the digest of no file beside it",
            path.display()
        ));
    }
    for (bytes, digest) in files.iter().zip(&digests) {
        if named.contains(&digest.as_str()) {
            put(store, bytes)?;
        }
    }
    put(store, &manifest)
}

/// Applies `ImportOptions::rename` to the files `walk` found.
fn rename(
    found: &mut Vec<(Vec<Vec<u8>>, HpiRecord)>,
    names: &[(String, String)],
) -> Result<(), String> {
    let under = |path: &[Vec<u8>], dir: &str| {
        path.len() > 1
            && path
                .first()
                .is_some_and(|c| c.eq_ignore_ascii_case(dir.as_bytes()))
    };
    for (n, (from, to)) in names.iter().enumerate() {
        if from.eq_ignore_ascii_case(to) {
            return Err(format!("{from:?} can't be renamed to itself"));
        }
        let same =
            |(f, t): &(String, String)| f.eq_ignore_ascii_case(from) || t.eq_ignore_ascii_case(to);
        if names.iter().skip(n + 1).any(same) {
            return Err(format!(
                "{from:?} to {to:?} shares a directory with another rename"
            ));
        }
        if !found.iter().any(|(path, _)| under(path, from)) {
            return Err(format!("the archive has no directory {from:?} to rename"));
        }
    }
    found.retain_mut(|(path, _)| {
        if let Some((_, to)) = names.iter().find(|(from, _)| under(path, from)) {
            if let Some(first) = path.first_mut() {
                *first = to.as_bytes().to_vec();
            }
            return true;
        }
        !names.iter().any(|(_, to)| under(path, to))
    });
    Ok(())
}

/// The files under directory `at`, depth first in stored order, each with the components of its path. Of the entries of a
/// directory with one name, without regard to case, only the last is taken, as only that one is reached in a mounted
/// archive: the files of two directories of one name are not merged.
fn walk(tree: &[TreeDir], at: usize, above: &[Vec<u8>], out: &mut Vec<(Vec<Vec<u8>>, HpiRecord)>) {
    let entries = tree.get(at).map_or(&[][..], |d| &d.entries);
    for (n, entry) in entries.iter().enumerate() {
        let same = |later: &TreeEntry| later.name.eq_ignore_ascii_case(&entry.name);
        if entries.iter().skip(n + 1).any(same) {
            continue;
        }
        let mut path = above.to_vec();
        path.push(entry.name.clone());
        match entry.kind {
            TreeKind::Dir(dir) => walk(tree, dir, &path, out),
            TreeKind::File(record) => out.push((path, record)),
        }
    }
}

/// The `path` of a data part made of `components`, or `None` when a manifest can't hold it.
fn data_path(components: &[Vec<u8>]) -> Option<String> {
    let fits = components.iter().all(|c| {
        !c.is_empty()
            && c != b"."
            && c != b".."
            && !c.starts_with(b" ")
            && !c.ends_with(b" ")
            && c.iter().all(|b| {
                (0x20..=0x7e).contains(b) && !matches!(b, b'/' | b'\\' | b':' | b'*' | b'?')
            })
    });
    let path = String::from_utf8(components.join(&b'/')).ok()?;
    (fits && (1..=255).contains(&path.len())).then_some(path)
}

fn people_text(what: &str, text: &str, max: usize) -> Result<(), String> {
    if (1..=max).contains(&text.len()) && text.bytes().all(|b| b >= 0x20 && b != 0x7f) {
        Ok(())
    } else {
        Err(format!(
            "the {what} {text:?} is not 1 to {max} bytes of text"
        ))
    }
}

/// `text`, which has no control character, as a JSON string.
fn json_text(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Puts `bytes` in the store under their digest, which it returns. A file is written beside the blobs and then renamed into
/// place, so a reader never sees half of one.
fn put(store: &Path, bytes: &[u8]) -> Result<String, String> {
    let digest = hex(&sha256(bytes));
    let dir: PathBuf = store
        .join("blobs")
        .join(digest.chars().take(2).collect::<String>());
    let path = dir.join(&digest);
    if std::fs::read(&path).is_ok_and(|there| there == bytes) {
        return Ok(digest);
    }
    let temporary = store.join(format!("{digest}.{}.tmp", std::process::id()));
    let write = || -> io::Result<()> {
        std::fs::create_dir_all(&dir)?;
        std::fs::write(&temporary, bytes)?;
        std::fs::rename(&temporary, &path)
    };
    write().map_err(|e| {
        let _ = std::fs::remove_file(&temporary);
        format!("{}: {e}", path.display())
    })?;
    Ok(digest)
}
