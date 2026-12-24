//! A mod from a folder (`specs/mods.md`, section 4.2, "A mod folder"): the files as its maker edits them, read whole at once, with
//! their digests worked out.
use super::json::{self, Json};
use super::{hex, manifest, sha256, Digest};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// A folder as it was when it was read.
#[derive(Clone, Debug)]
pub struct Folder {
    pub path: String,
    /// The mod's digest.
    pub digest: Digest,
    /// It is a client mod.
    pub client: bool,
    /// The manifest, with its parts' digests filled in, and the parts' files, by digest.
    pub files: Arc<BTreeMap<Digest, Vec<u8>>>,
    stamp: Stamp,
}

impl PartialEq for Folder {
    fn eq(&self, o: &Folder) -> bool {
        (&self.path, self.digest) == (&o.path, o.digest)
    }
}

/// Each file of a mod with its size and its time of change, None for one that can't be read: another stamp shows that one changed.
pub type Stamp = Vec<(PathBuf, Option<(u64, SystemTime)>)>;

fn look(p: PathBuf) -> (PathBuf, Option<(u64, SystemTime)>) {
    let seen = std::fs::metadata(&p).ok().and_then(|m| Some((m.len(), m.modified().ok()?)));
    (p, seen)
}

fn member<'a>(v: &'a Json, key: &str) -> Option<&'a Json> {
    match v {
        Json::Obj(keys) => keys.iter().find(|(k, _)| k == key).map(|(_, v)| v),
        _ => None,
    }
}

fn text<'a>(v: &'a Json, key: &str) -> Option<&'a str> {
    match member(v, key) {
        Some(Json::Str(s)) => Some(s),
        _ => None,
    }
}

/// The path in the folder of a part's file: its `name`, else its `path`.
fn part_file(part: &Json) -> Option<PathBuf> {
    let p = PathBuf::from(text(part, "name").or_else(|| text(part, "path"))?.replace('\\', "/"));
    p.components().all(|c| matches!(c, Component::Normal(_))).then_some(p)
}

/// A manifest's text with its parts' digests, in order, and nothing else changed. A part without one gets the key first.
fn with_digests(manifest: &[u8], digests: &[Digest]) -> Vec<u8> {
    let whole = json::places(manifest);
    let Some((_, parts)) = whole.iter().find(|(k, _)| k == "parts") else { return manifest.to_vec() };
    let mut out = manifest.to_vec();
    for ((_, at), d) in json::places(&manifest[parts.clone()]).iter().zip(digests).rev() {
        let part = parts.start + at.start..parts.start + at.end;
        match json::places(&manifest[part.clone()]).iter().find(|(k, _)| k == "digest") {
            Some((_, v)) => out.splice(part.start + v.start..part.start + v.end, format!("\"{}\"", hex(d)).into_bytes()),
            None => out.splice(part.start + 1..part.start + 1, format!("\"digest\": \"{}\", ", hex(d)).into_bytes()),
        };
    }
    out
}

impl Folder {
    pub fn read(path: &str) -> Result<Folder, String> {
        let root = Path::new(path);
        let at = root.join("mod.json");
        let mut stamp = vec![look(at.clone())];
        let bytes = std::fs::read(&at).map_err(|e| format!("mods: {}: {e}", at.display()))?;
        if let Some(n) = json::error_line(&bytes) {
            return Err(format!("mods: {}:{n}: this is not JSON", at.display()));
        }
        let mut files = BTreeMap::new();
        let mut digests = Vec::new();
        if let Some(Json::Arr(parts)) = json::parse(&bytes).ok().as_ref().and_then(|m| member(m, "parts")) {
            for (i, part) in parts.iter().enumerate() {
                let file = part_file(part).ok_or_else(|| format!("mods: {}: part {} has no name or path of a file in the folder", at.display(), i + 1))?;
                let file = root.join(file);
                stamp.push(look(file.clone()));
                let b = std::fs::read(&file).map_err(|e| format!("mods: {}: {e}", file.display()))?;
                digests.push(sha256(&b));
                files.insert(sha256(&b), b);
            }
        }
        let bytes = with_digests(&bytes, &digests);
        let m = manifest::read(&bytes).map_err(|b| format!("mods: {}: {}", at.display(), b.what))?;
        let digest = sha256(&bytes);
        files.insert(digest, bytes);
        Ok(Folder { path: path.to_string(), digest, client: m.is_client_mod(), files: Arc::new(files), stamp })
    }

    /// The stamp of the folder's files now, and of those that a manifest that has changed since names: one of them may not be
    /// there yet, and the folder is read again when it is.
    pub fn look(&self) -> Stamp {
        let mut now: Stamp = self.stamp.iter().map(|(p, _)| look(p.clone())).collect();
        if now.first() == self.stamp.first() {
            return now;
        }
        let root = Path::new(&self.path);
        let manifest = std::fs::read(root.join("mod.json")).ok().and_then(|b| json::parse(&b).ok());
        if let Some(Json::Arr(parts)) = manifest.as_ref().and_then(|m| member(m, "parts")) {
            for file in parts.iter().filter_map(part_file).map(|f| root.join(f)) {
                if !now.iter().any(|(p, _)| *p == file) {
                    now.push(look(file));
                }
            }
        }
        now
    }

    /// The stamp of the files as they were read.
    pub fn stamp(&self) -> &Stamp {
        &self.stamp
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A folder with these files in the system's temporary directory, for a test.
    pub struct TestFolder(pub PathBuf);

    impl TestFolder {
        pub fn new(tag: &str, files: &[(&str, &str)]) -> TestFolder {
            static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let t = TestFolder(std::env::temp_dir().join(format!("btm-folder-{tag}-{}-{n}", std::process::id())));
            let _ = std::fs::remove_dir_all(&t.0);
            files.iter().for_each(|(name, text)| t.write(name, text));
            t
        }
        pub fn write(&self, name: &str, text: &str) {
            let p = self.0.join(name);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        pub fn path(&self) -> &str {
            self.0.to_str().unwrap()
        }
        pub fn read(&self) -> Result<Folder, String> {
            Folder::read(self.path())
        }
    }

    impl Drop for TestFolder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    pub const CLIENT: &str = r#"{"format": 1, "name": "Own", "version": "1",
 "parts": [{"kind": "lua", "name": "main.lua", "synced": false}]}"#;

    #[test]
    fn a_folder_is_read_with_its_digests_worked_out() {
        let json = r#"{"format": 1, "name": "M", "version": "1", "requires": {"lua": 1},
  "parts": [ {"kind": "lua", "digest" : "0", "name": "a.lua"},
    {"kind": "data", "path": "units/x.fbi"} ],
  "hooks": [{"hook": "UnitCreated", "part": "a.lua"}]}"#;
        let t = TestFolder::new("read", &[("mod.json", json), ("a.lua", "x = 1"), ("units/x.fbi", "[UNITINFO]")]);
        let f = t.read().unwrap();
        let (a, x) = (hex(&sha256(b"x = 1")), hex(&sha256(b"[UNITINFO]")));
        let filled = json.replace(r#""0""#, &format!("\"{a}\"")).replace(r#"{"kind": "data""#, &format!(r#"{{"digest": "{x}", "kind": "data""#));
        assert_eq!(f.digest, sha256(filled.as_bytes()));
        assert_eq!(f.files.len(), 3);
        assert!(!f.client);
        assert_eq!(&f.look(), f.stamp());
        t.write("a.lua", "x = 10");
        assert_ne!(&f.look(), f.stamp());
        assert_ne!(t.read().unwrap().digest, f.digest);
    }

    #[test]
    fn a_bad_folder_says_what_is_wrong() {
        let t = TestFolder::new("bad", &[("mod.json", CLIENT)]);
        assert!(t.read().unwrap_err().contains("main.lua: "), "a part's file is missing");
        t.write("main.lua", "");
        assert!(t.read().unwrap().client);
        t.write("mod.json", "{\"format\": 1,\n \"name\" \"x\"}");
        assert!(t.read().unwrap_err().ends_with("mod.json:2: this is not JSON"));
        t.write("mod.json", &CLIENT.replace("main.lua", "../main.lua"));
        assert!(t.read().unwrap_err().contains("part 1 has no name or path of a file in the folder"));
        t.write("mod.json", &CLIENT.replace("\"format\": 1", "\"format\": 2"));
        assert!(t.read().unwrap_err().contains("format"));
        assert!(Folder::read("no such folder").unwrap_err().starts_with("mods: "));
    }
}
